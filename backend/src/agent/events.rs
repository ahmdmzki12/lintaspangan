use axum::response::sse::Event;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::error::AppError;

/// One persisted line of the agent trace. Mirrors the `agent_events` table and
/// the SSE envelope in PRD §7.4.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEvent {
    pub run_id: Uuid,
    pub seq: i64,
    #[serde(rename = "type")]
    pub event_type: String,
    pub payload: Value,
    pub created_at: DateTime<Utc>,
}

impl AgentEvent {
    pub fn sse(&self) -> Event {
        Event::default()
            .id(self.seq.to_string())
            .event(self.event_type.clone())
            .json_data(&self.payload)
            .unwrap_or_else(|_| {
                Event::default()
                    .id(self.seq.to_string())
                    .event(self.event_type.clone())
                    .data("{}")
            })
    }
}

/// Redis sequence key from PRD §6.2; INCR gives a gap-free per-run counter even
/// when two workers race. If Redis is absent we fall back to `max(seq)+1`.
pub fn seq_key(run_id: Uuid) -> String {
    format!("agent:seq:{run_id}")
}

pub fn channel(run_id: Uuid) -> String {
    format!("agent:events:{run_id}")
}

pub const GLOBAL_CHANNEL: &str = "agent:events";

pub fn envelope(run_id: Uuid, seq: i64, event_type: &str, payload: Value) -> AgentEvent {
    AgentEvent {
        run_id,
        seq,
        event_type: event_type.to_string(),
        payload,
        created_at: Utc::now(),
    }
}

/// Persist, broadcast in-process, and publish to Redis for replay across
/// processes. `broadcast` is best-effort: a slow SSE client must never stall
/// the orchestrator.
pub async fn append(
    db: &PgPool,
    redis: Option<&fred::clients::RedisClient>,
    tx: &broadcast::Sender<AgentEvent>,
    run_id: Uuid,
    event_type: &str,
    payload: Value,
) -> Result<AgentEvent, AppError> {
    use fred::interfaces::KeysInterface;

    let seq = match redis {
        Some(redis) => redis
            .incr::<i64, _>(seq_key(run_id))
            .await
            .map_err(|err| AppError::Redis(err.to_string()))?,
        None => {
            sqlx::query_scalar::<_, i32>(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM agent_events WHERE run_id = $1",
            )
            .bind(run_id)
            .fetch_one(db)
            .await? as i64
        }
    };

    sqlx::query(
        r#"INSERT INTO agent_events (run_id, seq, type, payload)
           VALUES ($1,$2,$3,$4)
           ON CONFLICT (run_id, seq) DO NOTHING"#,
    )
    .bind(run_id)
    .bind(seq as i32)
    .bind(event_type)
    .bind(&payload)
    .execute(db)
    .await?;

    let event = envelope(run_id, seq, event_type, payload);
    let _ = tx.send(event.clone());

    if let Some(redis) = redis {
        use fred::interfaces::PubsubInterface;
        let body = serde_json::to_string(&event).unwrap_or_default();
        let _: i64 = redis
            .publish(channel(run_id), body.clone())
            .await
            .unwrap_or(0);
        let _: i64 = redis.publish(GLOBAL_CHANNEL, body).await.unwrap_or(0);
    }

    Ok(event)
}

/// Replay rows after `after_seq`; used by `Last-Event-ID`.
pub async fn replay(
    db: &PgPool,
    run_id: Uuid,
    after_seq: i64,
    limit: i64,
) -> Result<Vec<AgentEvent>, AppError> {
    let rows: Vec<(Uuid, i32, String, Value, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT run_id, seq, type, payload, created_at
           FROM agent_events
           WHERE run_id = $1 AND seq > $2
           ORDER BY seq ASC
           LIMIT $3"#,
    )
    .bind(run_id)
    .bind(after_seq as i32)
    .bind(limit)
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(run_id, seq, event_type, payload, created_at)| AgentEvent {
                run_id,
                seq: seq as i64,
                event_type,
                payload,
                created_at,
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redis_keys_are_run_scoped() {
        let id = Uuid::nil();
        assert_eq!(
            seq_key(id),
            "agent:seq:00000000-0000-0000-0000-000000000000"
        );
        assert_eq!(
            channel(id),
            "agent:events:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn envelope_keeps_type_and_payload() {
        let event = envelope(Uuid::nil(), 7, "tool.finished", json!({"tool":"T1"}));
        assert_eq!(event.seq, 7);
        assert_eq!(event.event_type, "tool.finished");
        assert_eq!(event.payload["tool"], "T1");
    }
}

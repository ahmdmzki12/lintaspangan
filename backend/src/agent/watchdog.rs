use std::sync::Arc;

use chrono::{Duration as ChronoDuration, Utc};
use uuid::Uuid;

use crate::state::AppState;

pub const WATCH_DUE: &str = "watch:due";

/// Register a shipment after the approval transaction commits. The DB column is
/// authoritative; Redis is the fast index used by the watchdog loop.
pub async fn register(state: Arc<AppState>, shipment_id: Uuid, due_at: chrono::DateTime<Utc>) {
    let _ = sqlx::query("UPDATE shipments SET next_scan_at = $2 WHERE id = $1")
        .bind(shipment_id)
        .bind(due_at)
        .execute(&state.db)
        .await;

    if let Some(redis) = state.redis.as_deref() {
        use fred::interfaces::SortedSetsInterface;
        let member = shipment_id.to_string();
        let score = due_at.timestamp() as f64;
        let _: Result<i64, _> = redis
            .zadd(WATCH_DUE, None, None, false, false, (score, member))
            .await;
    }
}

/// Keep the next scan cadence aligned with risk: red 2 min, amber 5 min, green
/// 10 min (PRD §5.4). Manual scans bypass this.
pub fn interval_for_risk(risk: f64) -> ChronoDuration {
    if risk >= 60.0 {
        ChronoDuration::minutes(2)
    } else if risk >= 30.0 {
        ChronoDuration::minutes(5)
    } else {
        ChronoDuration::minutes(10)
    }
}

pub fn spawn(state: Arc<AppState>) {
    tokio::spawn(async move {
        // Sweep active shipments that have no scheduled scan after a restart.
        let _ = sqlx::query(
            r#"UPDATE shipments SET next_scan_at = now()
               WHERE status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED')
                 AND (next_scan_at IS NULL OR next_scan_at < now() - INTERVAL '15 minutes')"#,
        )
        .execute(&state.db)
        .await;

        loop {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            let ids = match due_shipments(&state).await {
                Ok(ids) => ids,
                Err(err) => {
                    tracing::warn!(%err, "watchdog tidak bisa membaca due shipments");
                    continue;
                }
            };
            for id in ids {
                let state_scan = state.clone();
                match crate::agent::rescue::scan_shipment(state_scan, id, "SCHEDULED", false).await
                {
                    Ok(Some(run_id)) => {
                        tracing::info!(%run_id, %id, "watchdog memulai rescue run");
                    }
                    Ok(None) => {}
                    Err(err) => tracing::warn!(%err, %id, "watchdog scan gagal"),
                }
                reschedule(&state, id).await;
            }
        }
    });
}

async fn due_shipments(state: &AppState) -> anyhow::Result<Vec<Uuid>> {
    if let Some(redis) = state.redis.as_deref() {
        use fred::interfaces::SortedSetsInterface;
        let now = Utc::now().timestamp() as f64;
        let popped: Vec<(String, f64)> =
            redis.zpopmin(WATCH_DUE, Some(8)).await.unwrap_or_default();
        let mut ids = Vec::new();
        for (member, score) in popped {
            if score <= now {
                if let Ok(id) = Uuid::parse_str(&member) {
                    ids.push(id);
                }
            } else {
                let _: Result<i64, _> = redis
                    .zadd(WATCH_DUE, None, None, false, false, (score, member))
                    .await;
            }
        }
        if !ids.is_empty() {
            let rows: Vec<(Uuid,)> = sqlx::query_as(
                r#"SELECT id FROM shipments
                   WHERE id = ANY($1)
                     AND status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED')
                     AND (next_scan_at IS NULL OR next_scan_at <= now())"#,
            )
            .bind(&ids)
            .fetch_all(&state.db)
            .await?;
            return Ok(rows.into_iter().map(|(id,)| id).collect());
        }
    }

    let rows: Vec<(Uuid,)> = sqlx::query_as(
        r#"SELECT id FROM shipments
           WHERE status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED')
             AND (next_scan_at IS NULL OR next_scan_at <= now())
           ORDER BY COALESCE(next_scan_at, now()) ASC
           LIMIT 8"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

async fn reschedule(state: &AppState, shipment_id: Uuid) {
    let row: Option<(f64,)> =
        sqlx::query_as("SELECT risk_score::float8 FROM shipments WHERE id = $1")
            .bind(shipment_id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
    let risk = row.map(|r| r.0).unwrap_or(0.0);
    let due = Utc::now() + interval_for_risk(risk);
    if let Err(err) = sqlx::query("UPDATE shipments SET next_scan_at = $2 WHERE id = $1")
        .bind(shipment_id)
        .bind(due)
        .execute(&state.db)
        .await
    {
        tracing::warn!(%err, %shipment_id, "gagal menjadwalkan scan berikutnya");
    }
    if let Some(redis) = state.redis.as_deref() {
        use fred::interfaces::SortedSetsInterface;
        let _: Result<i64, _> = redis
            .zadd(
                WATCH_DUE,
                None,
                None,
                false,
                false,
                (due.timestamp() as f64, shipment_id.to_string()),
            )
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_sets_scan_cadence() {
        assert_eq!(interval_for_risk(75.0), ChronoDuration::minutes(2));
        assert_eq!(interval_for_risk(45.0), ChronoDuration::minutes(5));
        assert_eq!(interval_for_risk(5.0), ChronoDuration::minutes(10));
    }
}

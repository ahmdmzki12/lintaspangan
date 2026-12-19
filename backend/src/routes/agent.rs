use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures::{stream, Stream, StreamExt};
use serde::Deserialize;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::agent::events::{self, AgentEvent};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct StreamQuery {
    pub last_event_id: Option<i64>,
}

fn last_event_id(q: &StreamQuery, headers: &HeaderMap) -> i64 {
    q.last_event_id
        .or_else(|| {
            headers
                .get("last-event-id")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

fn live_stream(
    rx: broadcast::Receiver<AgentEvent>,
    run_id: Option<Uuid>,
) -> impl Stream<Item = AgentEvent> {
    stream::unfold((rx, run_id), |(mut rx, run_id)| async move {
        loop {
            match rx.recv().await {
                Ok(event) if run_id.is_none() || Some(event.run_id) == run_id => {
                    return Some((event, (rx, run_id)))
                }
                Ok(_) => continue,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(
                        skipped,
                        "SSE client tertinggal; melanjutkan dari event terbaru"
                    );
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    })
}

/// GET /api/agent/runs/:id/stream
pub async fn run_stream(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<Uuid>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let after = last_event_id(&q, &headers);
    let replay = events::replay(&state.db, run_id, after, 500)
        .await
        .unwrap_or_default();
    let rx = state.events.subscribe();
    let combined = stream::iter(replay)
        .chain(live_stream(rx, Some(run_id)))
        .map(|event| Ok::<Event, Infallible>(event.sse()));

    Sse::new(combined).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

/// GET /api/agent/stream — all runs, used by the dashboard ledger.
pub async fn global_stream(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let after = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    // Global replay has no run id; query the newest events across runs.
    let rows: Vec<(Uuid, i32, String, serde_json::Value)> = sqlx::query_as(
        r#"SELECT run_id, seq, type, payload FROM agent_events
           WHERE id > $1 ORDER BY id ASC LIMIT 200"#,
    )
    .bind(after)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let replay = rows
        .into_iter()
        .map(|(run_id, seq, event_type, payload)| AgentEvent {
            run_id,
            seq: seq as i64,
            event_type,
            payload,
            created_at: chrono::Utc::now(),
        });
    let rx = state.events.subscribe();
    let combined = stream::iter(replay)
        .chain(live_stream(rx, None))
        .map(|event| Ok::<Event, Infallible>(event.sse()));

    Sse::new(combined).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_event_header_wins_over_empty_query() {
        let mut headers = HeaderMap::new();
        headers.insert("last-event-id", "42".parse().unwrap());
        assert_eq!(
            last_event_id(
                &StreamQuery {
                    last_event_id: None
                },
                &headers
            ),
            42
        );
        assert_eq!(
            last_event_id(
                &StreamQuery {
                    last_event_id: Some(7)
                },
                &headers
            ),
            7
        );
    }
}

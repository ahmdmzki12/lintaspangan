use std::sync::Arc;

use fred::interfaces::{KeysInterface, ListInterface};
use fred::types::{Expiration, SetOptions};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::agent::events::AgentEvent;
use crate::agent::orchestrator;
use crate::state::AppState;

pub const RUN_QUEUE: &str = "run_queue";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunJob {
    pub run_id: Uuid,
    pub allocation_id: Uuid,
}

pub fn lock_key(allocation_id: Uuid) -> String {
    format!("lock:agent:allocation:{allocation_id}")
}

async fn acquire(redis: &fred::clients::RedisClient, key: &str, owner: &str, ttl_ms: i64) -> bool {
    let acquired: Option<String> = redis
        .set(
            key,
            owner,
            Some(Expiration::PX(ttl_ms)),
            Some(SetOptions::NX),
            false,
        )
        .await
        .unwrap_or(None);
    acquired.is_some()
}

async fn release(redis: &fred::clients::RedisClient, key: &str, owner: &str) {
    let current: Option<String> = redis.get(key).await.unwrap_or(None);
    if current.as_deref() == Some(owner) {
        let _: i64 = redis.del(key).await.unwrap_or(0);
    }
}

/// Push a job onto `run_queue`; used by POST /allocations/analyze.
pub async fn enqueue(
    redis: &fred::clients::RedisClient,
    job: &RunJob,
) -> Result<(), fred::error::RedisError> {
    let body = serde_json::to_string(job).unwrap_or_default();
    let _: i64 = redis.lpush(RUN_QUEUE, body).await?;
    Ok(())
}

/// Start the queue consumer plus restart recovery. Without Redis the API runs
/// the orchestrator inline, so the demo still works.
pub fn spawn_worker(state: Arc<AppState>, tx: broadcast::Sender<AgentEvent>) {
    let Some(redis) = state.redis.clone() else {
        tracing::warn!("worker tidak aktif: Redis tidak tersedia");
        return;
    };

    tokio::spawn(async move {
        match orchestrator::recover_runs(&state.db).await {
            Ok(runs) if !runs.is_empty() => {
                tracing::info!(count = runs.len(), "memulihkan run non-terminal");
                for run_id in runs {
                    if let Ok(Some(allocation_id)) = sqlx::query_scalar::<_, Uuid>(
                        "SELECT allocation_id FROM agent_runs WHERE id = $1",
                    )
                    .bind(run_id)
                    .fetch_optional(&state.db)
                    .await
                    {
                        let _ = enqueue(
                            &redis,
                            &RunJob {
                                run_id,
                                allocation_id,
                            },
                        )
                        .await;
                    }
                }
            }
            Ok(_) => {}
            Err(err) => tracing::warn!(%err, "recovery run gagal"),
        }

        loop {
            let job = match redis.lpop::<Option<String>, _>(RUN_QUEUE, None).await {
                Ok(Some(body)) => body,
                Ok(None) => {
                    tokio::time::sleep(std::time::Duration::from_millis(750)).await;
                    continue;
                }
                Err(err) => {
                    tracing::warn!(%err, "run_queue tidak terbaca");
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    continue;
                }
            };
            let Ok(job) = serde_json::from_str::<RunJob>(&job) else {
                tracing::warn!("job run_queue tidak valid");
                continue;
            };

            let key = lock_key(job.allocation_id);
            let owner = Uuid::new_v4().to_string();
            if !acquire(&redis, &key, &owner, 30_000).await {
                // A live worker already owns this allocation; re-queue once.
                let _ = enqueue(&redis, &job).await;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                continue;
            }

            let heartbeat = {
                let redis = redis.clone();
                let key = key.clone();
                tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                        let _: i64 = redis.expire(&key, 30).await.unwrap_or(0);
                    }
                })
            };

            let state = state.clone();
            let tx = tx.clone();
            let run_id = job.run_id;
            let result = orchestrator::drive_pre_dispatch(state, tx, run_id).await;
            heartbeat.abort();
            release(&redis, &key, &owner).await;
            if let Err(err) = result {
                tracing::warn!(%err, %run_id, "run gagal diproses worker");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_key_is_allocation_scoped() {
        let id = Uuid::nil();
        assert_eq!(
            lock_key(id),
            "lock:agent:allocation:00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn job_round_trips_json() {
        let job = RunJob {
            run_id: Uuid::nil(),
            allocation_id: Uuid::nil(),
        };
        let raw = serde_json::to_string(&job).unwrap();
        let back: RunJob = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.run_id, job.run_id);
    }
}

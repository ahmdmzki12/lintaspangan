use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::agent::events::AgentEvent;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    /// `None` in demo mode when Redis is not reachable. The price/hub API still
    /// works; HITL tokens and SSE remain disabled until Redis is available.
    pub redis: Option<Arc<fred::clients::RedisClient>>,
    pub config: Arc<crate::config::Config>,
    /// In-process fan-out for SSE. Persisted events in `agent_events` remain the
    /// source of truth for replay after a `Last-Event-ID`.
    pub events: broadcast::Sender<AgentEvent>,
}

pub type SharedState = Arc<AppState>;

pub mod agent;
pub mod allocations;
pub mod approvals;
pub mod auth;
pub mod bmkg;
pub mod commodities;
pub mod demo;
pub mod health;
pub mod hubs;
pub mod payments;
pub mod prices;
pub mod ratelimit;
pub mod shipments;
pub mod wa;

use axum::extract::{Request, State};
use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::state::AppState;

/// Shared projection for allocation candidates in API responses. SQLx tuples
/// stop at arity 16, so the full evidence row uses a named struct.
#[derive(Debug, sqlx::FromRow)]
pub struct CandidateRow {
    pub id: uuid::Uuid,
    pub hub_code: String,
    pub city: String,
    pub leg_kind: String,
    pub price_per_kg: rust_decimal::Decimal,
    pub price_source: String,
    pub price_age_s: i32,
    pub distance_km: rust_decimal::Decimal,
    pub duration_h: rust_decimal::Decimal,
    pub qty_arrive_kg: rust_decimal::Decimal,
    pub shrinkage_kg: rust_decimal::Decimal,
    pub remaining_hours_on_arrival: rust_decimal::Decimal,
    pub unsold_kg: rust_decimal::Decimal,
    pub quality_factor: rust_decimal::Decimal,
    pub revenue_idr: rust_decimal::Decimal,
    pub transport_cost_idr: rust_decimal::Decimal,
    pub handling_cost_idr: rust_decimal::Decimal,
    pub escrow_fee_idr: rust_decimal::Decimal,
    pub net_margin_idr: rust_decimal::Decimal,
    pub margin_pct: rust_decimal::Decimal,
    pub rank: i16,
    pub policy_passed: bool,
    pub policy_notes: serde_json::Value,
}

async fn api_latency(State(state): State<Arc<AppState>>, request: Request, next: Next) -> Response {
    if state.config.demo_mode {
        if let Some(redis) = state.redis.as_deref() {
            use fred::interfaces::KeysInterface;
            if let Ok(Ok(Some(raw))) = tokio::time::timeout(
                std::time::Duration::from_millis(250),
                redis.get::<Option<String>, _>("demo:api_latency"),
            )
            .await
            {
                if let Ok(ms) = raw.parse::<u64>() {
                    tokio::time::sleep(std::time::Duration::from_millis(ms.min(3000))).await;
                }
            }
        }
    }
    next.run(request).await
}

async fn require_demo_mode(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Result<Response, crate::error::AppError> {
    if !state.config.demo_mode {
        return Err(crate::error::AppError::NotFound);
    }
    Ok(next.run(request).await)
}

/// Demo-only routes live in their own router so the `DEMO_MODE` gate never
/// leaks onto real API paths such as `/healthz` or `/api/hubs`.
fn demo_router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/demo/inject", post(demo::inject))
        .route("/api/demo/injections", get(demo::injections))
        .route("/api/demo/offline-mode", post(demo::offline_mode))
        .route("/api/demo/reset", post(demo::reset))
        .route("/api/demo/preset/:id", post(demo::apply_preset))
        .route_layer(middleware::from_fn_with_state(state, require_demo_mode))
}

pub fn router(state: Arc<AppState>) -> Router {
    // Public surface: health, reference data, regional prices and the auth
    // entry points. Everything that mutates or exposes a shipment/decision
    // requires a valid session.
    let public = Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/api/hubs", get(hubs::list))
        .route("/api/commodities", get(commodities::list))
        .route("/api/prices", get(prices::list))
        .route("/api/prices/refresh", post(prices::refresh))
        .route("/api/bmkg/forecast", get(bmkg::forecast))
        .route("/api/bmkg/quake", get(bmkg::quake))
        .route("/api/bmkg/wave-warnings", get(bmkg::wave_warnings))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        // Midtrans calls this webhook itself; it authenticates with the
        // signature_key, not a user session.
        .route(
            "/api/payments/midtrans/webhook",
            post(payments::midtrans_webhook),
        )
        // One-time WhatsApp approval link (token-authenticated).
        .route("/a/:token", get(wa::approval_link));

    let protected = Router::new()
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/tenant", get(auth::tenant))
        .route("/api/auth/logout", post(auth::logout))
        .route(
            "/api/allocations",
            get(allocations::list).post(allocations::analyze),
        )
        .route("/api/allocations/analyze", post(allocations::analyze))
        .route("/api/allocations/:id", get(allocations::get_one))
        .route(
            "/api/allocations/:id/:action",
            post(approvals::allocation_action),
        )
        .route("/api/approvals/:id", get(approvals::get_one))
        .route("/api/approvals/:id/approve", post(approvals::approve))
        .route("/api/approvals/:id/adjust", post(approvals::adjust))
        .route("/api/approvals/:id/reject", post(approvals::reject))
        .route(
            "/api/shipments",
            get(shipments::list).post(shipments::create),
        )
        .route("/api/shipments/:id", get(shipments::get_one))
        .route("/api/shipments/:id/scan", post(shipments::scan))
        .route("/api/shipments/:id/arrive", post(shipments::arrive))
        .route(
            "/api/shipments/:id/invoice",
            post(shipments::create_invoice),
        )
        .route("/api/agent/scan", post(shipments::scan_all))
        .route("/api/payments", get(payments::list))
        .route("/api/payments/:order_id/simulate", post(payments::simulate))
        .route("/api/wa/webhook", get(wa::verify).post(wa::webhook))
        .route("/api/wa/simulate", post(wa::simulate))
        .route("/api/wa/outbox", get(wa::outbox))
        .route("/api/agent/runs/:id/stream", get(agent::run_stream))
        .route("/api/agent/stream", get(agent::global_stream))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::auth::require_auth,
        ));

    let app = Router::new()
        .merge(public)
        .merge(protected)
        .merge(demo_router(state.clone()));

    let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "./static".to_string());
    let static_index = std::path::PathBuf::from(&static_dir).join("index.html");
    let app = if static_index.is_file() {
        tracing::info!(dir = %static_dir, "serving static frontend SPA");
        app.fallback_service(ServeDir::new(&static_dir).fallback(ServeFile::new(static_index)))
    } else {
        app
    };

    app.layer(middleware::from_fn_with_state(
            std::sync::Arc::new(ratelimit::RateLimiter::new(std::time::Duration::from_secs(
                60,
            ))),
            ratelimit::enforce,
        ))
        .layer(middleware::from_fn_with_state(state.clone(), api_latency))
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(
                    std::env::var("CORS_ALLOWED_ORIGINS")
                        .unwrap_or_else(|_| "http://localhost:5173".to_string())
                        .split(',')
                        .filter_map(|origin| HeaderValue::from_str(origin.trim()).ok())
                        .collect::<Vec<_>>(),
                )
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                .allow_headers([
                    header::CONTENT_TYPE,
                    header::AUTHORIZATION,
                    HeaderName::from_static("last-event-id"),
                    HeaderName::from_static("x-approval-token"),
                ]),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request as HttpRequest, StatusCode};
    use tower::ServiceExt;

    fn test_state(demo_mode: bool) -> Arc<AppState> {
        let (events, _) = tokio::sync::broadcast::channel(8);
        Arc::new(AppState {
            db: sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://unused:unused@127.0.0.1:1/unused")
                .expect("lazy pool"),
            redis: None,
            config: Arc::new(crate::config::Config {
                database_url: "postgres://unused".into(),
                redis_url: "redis://unused".into(),
                bind_addr: "127.0.0.1:0".parse().unwrap(),
                demo_mode,
                app_secret: "test-secret".into(),
                osrm_url: None,
                midtrans_server_key: None,
                midtrans_snap_url: "https://example.invalid".into(),
                wa_app_secret: None,
                wa_verify_token: "test".into(),
                wa_access_token: None,
                wa_phone_number_id: None,
                weather_live: false,
                bmkg_live: false,
                public_base_url: "http://localhost:5173".into(),
            }),
            events,
        })
    }

    async fn status(demo_mode: bool, uri: &str) -> StatusCode {
        router(test_state(demo_mode))
            .oneshot(HttpRequest::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn health_stays_reachable_when_demo_mode_is_off() {
        assert_eq!(status(false, "/healthz").await, StatusCode::OK);
    }

    #[tokio::test]
    async fn demo_routes_are_gated_without_touching_real_api() {
        assert_eq!(
            status(false, "/api/demo/injections").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status(true, "/api/demo/injections").await,
            StatusCode::NOT_FOUND
        );
    }
}

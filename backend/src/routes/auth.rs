use std::sync::Arc;

use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

use crate::auth::{self, AuthResponse, AuthUser, TenantInfo};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct RegisterBody {
    pub email: String,
    pub name: String,
    pub password: String,
    pub tenant_code: Option<String>,
    pub tenant_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginBody {
    pub email: String,
    pub password: String,
    pub remember_me: Option<bool>,
}

/// POST /api/auth/register
pub async fn register(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RegisterBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let response = auth::register_user(
        &state.db,
        &body.email,
        &body.name,
        &body.password,
        body.tenant_code.as_deref(),
        body.tenant_name.as_deref(),
    )
    .await?;
    Ok(Json(response))
}

/// POST /api/auth/login
pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LoginBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let remember_me = body.remember_me.unwrap_or(true);
    let response = auth::login_user(&state.db, &body.email, &body.password, remember_me).await?;
    Ok(Json(response))
}

/// GET /api/auth/me — the middleware injected [`AuthUser`].
pub async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

/// GET /api/auth/tenant — shared workspace quota and member roster (max 3).
pub async fn tenant(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<TenantInfo>, AppError> {
    let info = auth::get_tenant_info(&state.db, user.tenant_id).await?;
    Ok(Json(info))
}

/// POST /api/auth/logout
pub async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| AppError::Unauthorized("token sesi tidak ada".into()))?;
    auth::logout_user(&state.db, token).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

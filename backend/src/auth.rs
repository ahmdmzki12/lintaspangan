use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::Uri;
use axum::middleware::Next;
use axum::response::Response;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::fmt::Write as _;
use std::sync::Arc;
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;

const SESSION_DAYS_LONG: i64 = 30;
const SESSION_DAYS_SHORT: i64 = 1;
const HASH_ROUNDS: u32 = 60_000;
pub const DEFAULT_TENANT_ID: Uuid = Uuid::from_u128(1);
pub const DEFAULT_TENANT_CODE: &str = "LP-DEFAULT";

/// Authenticated user attached to the request by [`require_auth`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub tenant_id: Uuid,
    pub tenant_code: String,
    pub tenant_name: String,
}

#[axum::async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or_else(|| AppError::Unauthorized("sesi tidak ditemukan".into()))
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn random_hex(len: usize) -> String {
    let bytes: Vec<u8> = (0..len).map(|_| rand::random::<u8>()).collect();
    hex(&bytes)
}

fn hash_password(password: &str, salt: &str) -> String {
    let mut digest = Sha256::digest(format!("{salt}:{password}").as_bytes());
    for _ in 0..HASH_ROUNDS {
        let mut hasher = Sha256::new();
        hasher.update(digest);
        hasher.update(salt.as_bytes());
        digest = hasher.finalize();
    }
    hex(&digest)
}

fn hash_token(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn verify_password(password: &str, salt: &str, expected: &str) -> bool {
    let actual = hash_password(password, salt);
    if actual.len() != expected.len() {
        return false;
    }
    actual
        .bytes()
        .zip(expected.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn bearer_token(request: &Request) -> Option<String> {
    if let Some(token) = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        return Some(token.to_string());
    }
    query_token(request.uri())
}

fn query_token(uri: &Uri) -> Option<String> {
    uri.query()?.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        if key == "token" && !value.is_empty() {
            Some(value.to_string())
        } else {
            None
        }
    })
}

async fn user_for_token(state: &AppState, token: &str) -> Result<Option<AuthUser>, AppError> {
    let hash = hash_token(token);
    let row: Option<(Uuid, String, String, String, Uuid, String, String)> = sqlx::query_as(
        r#"SELECT u.id, u.email, u.name, u.role, t.id, t.code, t.name
           FROM sessions s
           JOIN users u ON u.id = s.user_id
           JOIN tenants t ON t.id = u.tenant_id
           WHERE s.token_hash = $1 AND s.expires_at > now()"#,
    )
    .bind(&hash)
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(
        |(id, email, name, role, tenant_id, tenant_code, tenant_name)| AuthUser {
            id,
            email,
            name,
            role,
            tenant_id,
            tenant_code,
            tenant_name,
        },
    ))
}

/// Middleware: resolve the bearer token, attach [`AuthUser`], reject otherwise.
pub async fn require_auth(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = bearer_token(&request)
        .ok_or_else(|| AppError::Unauthorized("token sesi tidak ada".into()))?;
    let user = user_for_token(&state, &token)
        .await?
        .ok_or_else(|| AppError::Unauthorized("sesi tidak valid atau kedaluwarsa".into()))?;
    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: AuthUser,
}

#[derive(Debug, Serialize)]
pub struct TenantMember {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TenantInfo {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub max_members: i32,
    pub member_count: i64,
    pub members: Vec<TenantMember>,
}

async fn create_session(db: &PgPool, user_id: Uuid, remember_me: bool) -> Result<String, AppError> {
    let token = random_hex(32);
    let hash = hash_token(&token);
    let days = if remember_me {
        SESSION_DAYS_LONG
    } else {
        SESSION_DAYS_SHORT
    };
    let expires = Utc::now() + Duration::days(days);
    sqlx::query("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES($1,$2,$3)")
        .bind(&hash)
        .bind(user_id)
        .bind(expires)
        .execute(db)
        .await?;
    Ok(token)
}

pub async fn register_user(
    db: &PgPool,
    email: &str,
    name: &str,
    password: &str,
    tenant_code: Option<&str>,
    tenant_name: Option<&str>,
) -> Result<AuthResponse, AppError> {
    let email = email.trim().to_lowercase();
    let name = name.trim();
    if !email.contains('@') || email.len() < 5 {
        return Err(AppError::BadRequest("email tidak valid".into()));
    }
    if name.len() < 2 {
        return Err(AppError::BadRequest("nama minimal 2 karakter".into()));
    }
    if password.len() < 6 {
        return Err(AppError::BadRequest("password minimal 6 karakter".into()));
    }

    let mut tx = db.begin().await?;
    let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("email sudah terdaftar".into()));
    }

    let requested_code = tenant_code
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase);

    let (tenant_id, resolved_code, resolved_tenant_name, role): (Uuid, String, String, String) =
        if let Some(code) = requested_code {
            let tenant: Option<(Uuid, String, String, i32)> = sqlx::query_as(
                "SELECT id, code, name, max_members FROM tenants WHERE code = $1 FOR UPDATE",
            )
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?;

            let Some((tid, tcode, tname, max_members)) = tenant else {
                return Err(AppError::BadRequest(format!(
                    "kode ruang kerja {code} tidak ditemukan"
                )));
            };
            let current_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE tenant_id = $1")
                    .bind(tid)
                    .fetch_one(&mut *tx)
                    .await?;
            if current_count >= i64::from(max_members) {
                return Err(AppError::Conflict(format!(
                    "kuota akun ruang kerja {tcode} maksimal {max_members} anggota sudah penuh"
                )));
            }
            let assigned_role = if current_count == 0 {
                "admin".to_string()
            } else {
                "operator".to_string()
            };
            (tid, tcode, tname, assigned_role)
        } else {
            let new_code = format!("LP-{}", random_hex(3).to_uppercase());
            let clean_tname = tenant_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Koperasi {name}"));
            let (tid,): (Uuid,) = sqlx::query_as(
                "INSERT INTO tenants(code, name, max_members) VALUES($1,$2,3) RETURNING id",
            )
            .bind(&new_code)
            .bind(&clean_tname)
            .fetch_one(&mut *tx)
            .await?;
            (tid, new_code, clean_tname, "admin".to_string())
        };

    let salt = random_hex(16);
    let hash = hash_password(password, &salt);
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users(email, name, password_hash, password_salt, role, tenant_id)
         VALUES($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(&email)
    .bind(name)
    .bind(&hash)
    .bind(&salt)
    .bind(&role)
    .bind(tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    let token = create_session(db, id, true).await?;
    Ok(AuthResponse {
        token,
        user: AuthUser {
            id,
            email,
            name: name.to_string(),
            role,
            tenant_id,
            tenant_code: resolved_code,
            tenant_name: resolved_tenant_name,
        },
    })
}

type LoginUserRow = (
    Uuid,
    String,
    String,
    String,
    String,
    String,
    Uuid,
    String,
    String,
);

pub async fn login_user(
    db: &PgPool,
    email: &str,
    password: &str,
    remember_me: bool,
) -> Result<AuthResponse, AppError> {
    let email = email.trim().to_lowercase();
    let row: Option<LoginUserRow> = sqlx::query_as(
        r#"SELECT u.id, u.email, u.name, u.role, u.password_hash, u.password_salt,
                      t.id, t.code, t.name
               FROM users u
               JOIN tenants t ON t.id = u.tenant_id
               WHERE u.email = $1"#,
    )
    .bind(&email)
    .fetch_optional(db)
    .await?;
    let Some((
        id,
        email,
        name,
        role,
        password_hash,
        password_salt,
        tenant_id,
        tenant_code,
        tenant_name,
    )) = row
    else {
        return Err(AppError::Unauthorized("email atau password salah".into()));
    };
    if !verify_password(password, &password_salt, &password_hash) {
        return Err(AppError::Unauthorized("email atau password salah".into()));
    }
    let token = create_session(db, id, remember_me).await?;
    Ok(AuthResponse {
        token,
        user: AuthUser {
            id,
            email,
            name,
            role,
            tenant_id,
            tenant_code,
            tenant_name,
        },
    })
}

pub async fn logout_user(db: &PgPool, token: &str) -> Result<(), AppError> {
    let hash = hash_token(token);
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(&hash)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_tenant_info(db: &PgPool, tenant_id: Uuid) -> Result<TenantInfo, AppError> {
    let tenant: Option<(Uuid, String, String, i32)> =
        sqlx::query_as("SELECT id, code, name, max_members FROM tenants WHERE id = $1")
            .bind(tenant_id)
            .fetch_optional(db)
            .await?;
    let Some((id, code, name, max_members)) = tenant else {
        return Err(AppError::NotFound);
    };
    let rows: Vec<(Uuid, String, String, String, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT id, email, name, role, created_at
           FROM users WHERE tenant_id = $1 ORDER BY created_at ASC"#,
    )
    .bind(tenant_id)
    .fetch_all(db)
    .await?;
    let members: Vec<TenantMember> = rows
        .into_iter()
        .map(|(id, email, name, role, created_at)| TenantMember {
            id,
            email,
            name,
            role,
            created_at,
        })
        .collect();
    let member_count = members.len() as i64;
    Ok(TenantInfo {
        id,
        code,
        name,
        max_members,
        member_count,
        members,
    })
}

/// First-run convenience: seed one demo account on the shared default tenant.
pub async fn ensure_demo_user(db: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        r#"INSERT INTO tenants (id, code, name, max_members)
           VALUES ($1, $2, 'Koperasi Lintas Pangan Nusantara', 3)
           ON CONFLICT (code) DO NOTHING"#,
    )
    .bind(DEFAULT_TENANT_ID)
    .bind(DEFAULT_TENANT_CODE)
    .execute(db)
    .await?;

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(db)
        .await?;
    if count == 0 {
        let salt = random_hex(16);
        let hash = hash_password("admin123", &salt);
        sqlx::query(
            "INSERT INTO users(email, name, password_hash, password_salt, role, tenant_id)
             VALUES('admin@untungsampai.id','Bu Ratna', $1, $2, 'admin', $3)
             ON CONFLICT (email) DO NOTHING",
        )
        .bind(&hash)
        .bind(&salt)
        .bind(DEFAULT_TENANT_ID)
        .execute(db)
        .await?;
        tracing::info!(
            "akun demo dibuat: admin@untungsampai.id / admin123 (tenant {DEFAULT_TENANT_CODE})"
        );
    }
    Ok(())
}

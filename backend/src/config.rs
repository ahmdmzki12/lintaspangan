use std::env;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: String,
    pub bind_addr: SocketAddr,
    pub demo_mode: bool,
    pub app_secret: String,
    /// Optional OSRM base URL. Absent means the great-circle ×1.3 fallback.
    pub osrm_url: Option<String>,
    /// Midtrans Sandbox server key. Absent means a labelled SIMULASI payment.
    pub midtrans_server_key: Option<String>,
    pub midtrans_snap_url: String,
    /// WhatsApp Cloud API secrets. Absent means the in-app simulator only.
    pub wa_app_secret: Option<String>,
    pub wa_verify_token: String,
    /// WhatsApp Cloud API send credentials. Both must be set for a real send.
    pub wa_access_token: Option<String>,
    pub wa_phone_number_id: Option<String>,
    /// Opt in to live Open-Meteo calls; otherwise weather is deterministic SIMULASI.
    pub weather_live: bool,
    /// Opt in to live BMKG open data (forecast, quake, marine warnings).
    pub bmkg_live: bool,
    /// Base URL used in simulated WhatsApp approval links.
    pub public_base_url: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let bind = env::var("BIND_ADDR").unwrap_or_else(|_| {
            let port = env::var("PORT").unwrap_or_else(|_| "8080".into());
            format!("0.0.0.0:{port}")
        });
        Ok(Self {
            database_url: env::var("DATABASE_URL")?,
            redis_url: env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into()),
            bind_addr: bind.parse()?,
            demo_mode: env::var("DEMO_MODE").map(|v| v == "true").unwrap_or(false),
            app_secret: env::var("APP_SECRET").unwrap_or_else(|_| "dev-only-change-me".into()),
            osrm_url: env::var("OSRM_URL").ok().filter(|v| !v.trim().is_empty()),
            midtrans_server_key: env::var("MIDTRANS_SERVER_KEY")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            midtrans_snap_url: env::var("MIDTRANS_SNAP_URL")
                .unwrap_or_else(|_| "https://app.sandbox.midtrans.com/snap/v1/transactions".into()),
            wa_app_secret: env::var("WA_APP_SECRET")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            wa_verify_token: env::var("WA_VERIFY_TOKEN")
                .unwrap_or_else(|_| "untungsampai-demo".into()),
            wa_access_token: env::var("WA_ACCESS_TOKEN")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            wa_phone_number_id: env::var("WA_PHONE_NUMBER_ID")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            weather_live: env::var("WEATHER_LIVE")
                .map(|v| v == "true")
                .unwrap_or(false),
            bmkg_live: env::var("BMKG_LIVE").map(|v| v == "true").unwrap_or(false),
            public_base_url: env::var("PUBLIC_BASE_URL")
                .unwrap_or_else(|_| "http://localhost:5173".into()),
        })
    }
}

fn redact(set: bool) -> &'static str {
    if set {
        "<redacted>"
    } else {
        "<unset>"
    }
}

/// Secrets never appear in `{:?}` output, so an accidental `tracing::info!(?config)`
/// cannot leak them (W4-08).
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &redact(!self.database_url.is_empty()))
            .field("redis_url", &redact(!self.redis_url.is_empty()))
            .field("bind_addr", &self.bind_addr)
            .field("demo_mode", &self.demo_mode)
            .field("app_secret", &redact(true))
            .field(
                "midtrans_server_key",
                &redact(self.midtrans_server_key.is_some()),
            )
            .field("wa_app_secret", &redact(self.wa_app_secret.is_some()))
            .field("wa_access_token", &redact(self.wa_access_token.is_some()))
            .field("wa_phone_number_id", &self.wa_phone_number_id)
            .field("public_base_url", &self.public_base_url)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// True when the HMAC secret is still the built-in development default.
    pub fn uses_default_secret(&self) -> bool {
        self.app_secret == "dev-only-change-me"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_redacts_secrets() {
        let cfg = Config {
            database_url: "postgres://user:hunter2@host/db".into(),
            redis_url: "rediss://:topsecret@host:6379".into(),
            bind_addr: "127.0.0.1:8080".parse().unwrap(),
            demo_mode: true,
            app_secret: "super-secret-hmac".into(),
            osrm_url: None,
            midtrans_server_key: Some("SB-Mid-server-xyz".into()),
            midtrans_snap_url: String::new(),
            wa_app_secret: Some("wa-secret".into()),
            wa_verify_token: String::new(),
            wa_access_token: Some("EAAG-token".into()),
            wa_phone_number_id: None,
            weather_live: false,
            bmkg_live: false,
            public_base_url: "http://localhost:5173".into(),
        };
        let shown = format!("{cfg:?}");
        for secret in [
            "hunter2",
            "topsecret",
            "super-secret-hmac",
            "SB-Mid",
            "wa-secret",
            "EAAG",
        ] {
            assert!(!shown.contains(secret), "leaked {secret}: {shown}");
        }
        assert!(shown.contains("<redacted>"));
    }
}

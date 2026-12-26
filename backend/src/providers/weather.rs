use rust_decimal::Decimal;

use crate::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Weather {
    pub wave_m: f64,
    pub wind_kmh: f64,
    pub risk_score: f64,
    pub source: String,
    pub is_simulated: bool,
    pub warning: Option<BmkgWarning>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BmkgWarning {
    pub level: String,
    pub text: String,
    pub source: String,
}

/// Marine weather for the shipment position. Live Open-Meteo is opt-in
/// (`WEATHER_LIVE=true`); without it, and whenever the network fails, the value
/// is deterministic SIMULASI so the demo never presents invented data as live.
pub async fn snapshot(state: &AppState, lat: f64, lon: f64) -> Weather {
    if let Some(storm) = injection_storm(state).await {
        let wave = 2.5 + storm * 3.0;
        let wind = 35.0 + storm * 35.0;
        return Weather {
            wave_m: round1(wave),
            wind_kmh: round1(wind),
            risk_score: round1((wave * 18.0 + wind * 0.4).min(100.0)),
            source: "SIMULASI_INJECTOR".into(),
            is_simulated: true,
            warning: Some(BmkgWarning {
                level: if wave > 4.5 { "AWAS" } else { "WASPADA" }.into(),
                text: format!(
                    "Gelombang {wave:.1} m dan angin {wind:.0} km/jam di posisi muatan (skenario SIMULASI)."
                ),
                source: "SIMULASI".into(),
            }),
        };
    }

    if state.config.weather_live && in_indonesia(lat, lon) {
        if let Ok(live) = open_meteo(lat, lon).await {
            return live;
        }
    }

    let seed =
        (lat.abs() * 131.0 + lon.abs() * 17.0 + chrono::Utc::now().timestamp() as f64 / 3600.0)
            .sin()
            .abs();
    let wave = 0.4 + seed * 1.6;
    let wind = 8.0 + seed * 22.0;
    Weather {
        wave_m: round1(wave),
        wind_kmh: round1(wind),
        risk_score: round1((wave * 15.0 + wind * 0.3).min(55.0)),
        source: "SIMULASI".into(),
        is_simulated: true,
        warning: if wave > 1.5 {
            Some(BmkgWarning {
                level: "WASPADA".into(),
                text: "Gelombang moderat; pantau rute laut (data SIMULASI).".into(),
                source: "SIMULASI".into(),
            })
        } else {
            None
        },
    }
}

async fn injection_storm(state: &AppState) -> Option<f64> {
    use fred::interfaces::KeysInterface;
    let redis = state.redis.as_deref()?;
    let raw: Option<String> = redis.get("demo:weather:storm").await.ok().flatten();
    raw.and_then(|v| v.parse::<f64>().ok())
        .map(|v| v.clamp(0.0, 1.0))
}

fn current_hour_index(body: &serde_json::Value) -> usize {
    body.get("hourly")
        .and_then(|h| h.get("time"))
        .and_then(|t| t.as_array())
        .map(|times| {
            let now = chrono::Utc::now()
                .with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).expect("WIB"))
                .format("%Y-%m-%dT%H:00")
                .to_string();
            times
                .iter()
                .position(|t| {
                    t.as_str()
                        .map(|s| s.starts_with(&now[..13]))
                        .unwrap_or(false)
                })
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

async fn fetch_json(client: &reqwest::Client, url: String) -> anyhow::Result<serde_json::Value> {
    Ok(client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

async fn open_meteo(lat: f64, lon: f64) -> anyhow::Result<Weather> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()?;
    let marine_url = format!(
        "https://marine-api.open-meteo.com/v1/marine?latitude={lat}&longitude={lon}&hourly=wave_height&forecast_days=1&timezone=Asia%2FJakarta"
    );
    let wind_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&hourly=wind_speed_10m&forecast_days=1&timezone=Asia%2FJakarta"
    );
    let (marine_res, wind_res) = tokio::join!(
        fetch_json(&client, marine_url),
        fetch_json(&client, wind_url)
    );
    let marine_body = marine_res?;
    let m_idx = current_hour_index(&marine_body);
    let wave = marine_body
        .get("hourly")
        .and_then(|h| h.get("wave_height"))
        .and_then(|w| w.get(m_idx))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    let wind = wind_res
        .ok()
        .and_then(|wind_body| {
            let w_idx = current_hour_index(&wind_body);
            wind_body
                .get("hourly")
                .and_then(|h| h.get("wind_speed_10m"))
                .and_then(|w| w.get(w_idx))
                .and_then(serde_json::Value::as_f64)
        })
        .unwrap_or(0.0);
    Ok(Weather {
        wave_m: round1(wave),
        wind_kmh: round1(wind),
        risk_score: round1((wave * 18.0 + wind * 0.4).min(100.0)),
        source: "OPEN_METEO".into(),
        is_simulated: false,
        warning: if wave > 2.5 {
            Some(BmkgWarning {
                level: "WASPADA".into(),
                text: format!("Gelombang {wave:.1} m di posisi muatan (Open-Meteo)."),
                source: "OPEN_METEO".into(),
            })
        } else {
            None
        },
    })
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// PRD T5 bbox guard: live marine weather is only requested inside Indonesia.
pub fn in_indonesia(lat: f64, lon: f64) -> bool {
    (-11.5..=6.5).contains(&lat) && (94.5..=141.5).contains(&lon)
}

/// BMKG live forecast warning when enabled and reachable. Otherwise the
/// derived warning stays explicitly labelled SIMULASI and never claims to be
/// an official BMKG alert.
pub async fn bmkg_warning(state: &AppState, lat: f64, lon: f64, weather: &Weather) -> BmkgWarning {
    if let Some(live) = crate::providers::bmkg::warning_for_point(state, lat, lon).await {
        return BmkgWarning {
            level: live.level.into(),
            text: live.text,
            source: "BMKG".into(),
        };
    }
    if let Some(warning) = &weather.warning {
        return warning.clone();
    }
    BmkgWarning {
        level: "AMAN".into(),
        text: "Tidak ada peringatan gelombang tinggi pada posisi ini (SIMULASI).".into(),
        source: "SIMULASI".into(),
    }
}

pub fn weather_risk_percent(weather: &Weather) -> Decimal {
    Decimal::from_f64_retain(weather.risk_score)
        .unwrap_or_default()
        .round_dp(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_one_decimal() {
        assert_eq!(round1(2.46), 2.5);
        assert_eq!(round1(0.01), 0.0);
    }
}

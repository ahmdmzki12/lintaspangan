//! Live BMKG open-data provider.
//!
//! Sources (all public, no API key):
//! - village forecast: `api.bmkg.go.id/publik/prakiraan-cuaca?adm4=...`
//! - earthquakes: `data.bmkg.go.id/DataMKG/TEWS/autogempa.json`
//! - marine warnings: `dataweb.bmkg.go.id/maritim/fisp/multi-api/wave-warning.json`
//!
//! BMKG asks every consumer to credit BMKG as the data source. Payloads carry
//! `source: "BMKG"` and the UI/README do the same. Responses are cached in
//! Redis so the 60-requests/minute/IP budget is never approached by a single
//! instance. When the network or `BMKG_LIVE` is unavailable, callers must keep
//! using labelled SIMULASI fallbacks rather than inventing values.
//!
//! Village codes (`adm4`) are stored on `hubs` (migration `0004_hub_adm4.sql`).
//! They come from the Kemendagri level-IV list and were each verified against
//! the BMKG forecast endpoint; we do not scrape BMKG's Cloudflare-protected
//! area-search endpoint.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::state::AppState;

const FORECAST_URL: &str = "https://api.bmkg.go.id/publik/prakiraan-cuaca";
const QUAKE_URL: &str = "https://data.bmkg.go.id/DataMKG/TEWS/autogempa.json";
const WAVE_WARNING_URL: &str =
    "https://dataweb.bmkg.go.id/maritim/fisp/multi-api/wave-warning.json";
const SHAKEMAP_BASE: &str = "https://data.bmkg.go.id/DataMKG/TEWS/";

const FORECAST_TTL_S: i64 = 30 * 60;
const QUAKE_TTL_S: i64 = 60;
const WAVE_TTL_S: i64 = 30 * 60;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Area {
    #[serde(default)]
    pub adm1: String,
    #[serde(default)]
    pub adm2: String,
    #[serde(default)]
    pub adm3: String,
    #[serde(default)]
    pub adm4: String,
    #[serde(default)]
    pub provinsi: String,
    #[serde(default)]
    pub kotkab: String,
    #[serde(default)]
    pub kecamatan: String,
    #[serde(default)]
    pub desa: String,
    #[serde(default)]
    pub lat: f64,
    #[serde(default)]
    pub lon: f64,
    #[serde(default)]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Slot {
    #[serde(default)]
    pub local_datetime: Option<String>,
    #[serde(default)]
    pub utc_datetime: Option<String>,
    #[serde(default)]
    pub t: Option<f64>,
    #[serde(default)]
    pub hu: Option<f64>,
    #[serde(default)]
    pub ws: Option<f64>,
    #[serde(default)]
    pub wd: Option<String>,
    #[serde(default)]
    pub weather_desc: Option<String>,
    #[serde(default)]
    pub tcc: Option<f64>,
    #[serde(default)]
    pub vs_text: Option<String>,
    #[serde(default)]
    pub tp: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DayForecast {
    pub date: String,
    pub slots: Vec<Slot>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Forecast {
    pub source: String,
    pub area: Area,
    pub days: Vec<DayForecast>,
    pub fetched_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Quake {
    #[serde(rename = "Tanggal", default)]
    pub tanggal: String,
    #[serde(rename = "Jam", default)]
    pub jam: String,
    #[serde(rename = "DateTime", default)]
    pub datetime: String,
    #[serde(rename = "Coordinates", default)]
    pub coordinates: String,
    #[serde(rename = "Magnitude", default)]
    pub magnitude: String,
    #[serde(rename = "Kedalaman", default)]
    pub kedalaman: String,
    #[serde(rename = "Wilayah", default)]
    pub wilayah: String,
    #[serde(rename = "Potensi", default)]
    pub potensi: String,
    #[serde(rename = "Dirasakan", default)]
    pub dirasakan: String,
    #[serde(rename = "Shakemap", default)]
    pub shakemap: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuakeReport {
    pub source: String,
    pub gempa: Quake,
    pub shakemap_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WaveArea {
    pub code: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WaveRegion {
    pub region: String,
    pub valid_from: String,
    pub valid_until: String,
    pub time_zone: String,
    pub synoptic: String,
    pub areas: Vec<WaveArea>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WaveWarnings {
    pub source: String,
    pub title: String,
    pub regions: Vec<WaveRegion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ForecastWarning {
    /// `AMAN`, `WASPADA`, or `AWAS`.
    pub level: &'static str,
    pub text: String,
    pub area: Area,
}

fn http() -> anyhow::Result<reqwest::Client> {
    use reqwest::header::{ACCEPT, REFERER};

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(ACCEPT, "application/json".parse().unwrap());
    headers.insert(REFERER, "https://data.bmkg.go.id/".parse().unwrap());
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .default_headers(headers)
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .build()?)
}

fn mem_cache() -> &'static Mutex<HashMap<String, (Instant, String)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn cached<T: Serialize + for<'de> Deserialize<'de>>(
    state: &AppState,
    key: &str,
    ttl_s: i64,
    fetch: impl std::future::Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T> {
    use fred::interfaces::KeysInterface;

    {
        let mut guard = mem_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((expires_at, raw)) = guard.get(key) {
            if Instant::now() < *expires_at {
                if let Ok(parsed) = serde_json::from_str::<T>(raw) {
                    return Ok(parsed);
                }
            } else {
                guard.remove(key);
            }
        }
    }

    if let Some(redis) = state.redis.as_deref() {
        if let Ok(Ok(Some(raw))) = tokio::time::timeout(
            Duration::from_millis(600),
            redis.get::<Option<String>, _>(key),
        )
        .await
        {
            if let Ok(parsed) = serde_json::from_str::<T>(&raw) {
                let mut guard = mem_cache().lock().unwrap_or_else(|e| e.into_inner());
                guard.insert(
                    key.to_string(),
                    (
                        Instant::now() + Duration::from_secs(ttl_s.max(1) as u64),
                        raw,
                    ),
                );
                return Ok(parsed);
            }
        }
    }

    let value = fetch.await?;
    if let Ok(raw) = serde_json::to_string(&value) {
        {
            let mut guard = mem_cache().lock().unwrap_or_else(|e| e.into_inner());
            guard.insert(
                key.to_string(),
                (
                    Instant::now() + Duration::from_secs(ttl_s.max(1) as u64),
                    raw.clone(),
                ),
            );
        }
        if let Some(redis) = state.redis.as_deref() {
            let _: Result<Result<Option<String>, _>, _> = tokio::time::timeout(
                Duration::from_millis(600),
                redis.set(
                    key,
                    raw,
                    Some(fred::types::Expiration::EX(ttl_s)),
                    None,
                    false,
                ),
            )
            .await;
        }
    }
    Ok(value)
}

/// Three-day, 3-hourly village forecast for one `adm4` code.
pub async fn forecast(state: &AppState, adm4: &str) -> anyhow::Result<Forecast> {
    let key = format!("bmkg:fc:{adm4}");
    let adm4 = adm4.to_string();
    cached(state, &key, FORECAST_TTL_S, async move {
        let client = http()?;
        let body: Value = client
            .get(FORECAST_URL)
            .query(&[("adm4", adm4.as_str())])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("balasan prakiraan BMKG tidak valid")?;
        let area: Area = serde_json::from_value(
            body.get("lokasi")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({ "adm4": adm4 })),
        )
        .unwrap_or_else(|_| Area {
            adm4: adm4.clone(),
            ..empty_area()
        });
        let mut slots: Vec<Slot> = Vec::new();
        if let Some(groups) = body.get("data").and_then(Value::as_array) {
            for group in groups {
                if let Some(days) = group.get("cuaca").and_then(Value::as_array) {
                    for day in days {
                        if let Some(items) = day.as_array() {
                            for item in items {
                                if let Ok(slot) = serde_json::from_value::<Slot>(item.clone()) {
                                    slots.push(slot);
                                }
                            }
                        }
                    }
                }
            }
        }
        if slots.is_empty() {
            return Err(anyhow!("prakiraan BMKG kosong untuk {adm4}"));
        }
        let mut by_day: BTreeMap<String, Vec<Slot>> = BTreeMap::new();
        for slot in slots {
            let date = slot
                .local_datetime
                .as_deref()
                .or(slot.utc_datetime.as_deref())
                .and_then(|s| s.get(..10))
                .unwrap_or("unknown")
                .to_string();
            by_day.entry(date).or_default().push(slot);
        }
        Ok::<_, anyhow::Error>(Forecast {
            source: "BMKG".to_string(),
            area,
            days: by_day
                .into_iter()
                .map(|(date, slots)| DayForecast { date, slots })
                .collect(),
            fetched_at: chrono::Utc::now(),
        })
    })
    .await
}

pub async fn latest_quake(state: &AppState) -> anyhow::Result<QuakeReport> {
    cached(state, "bmkg:quake:latest", QUAKE_TTL_S, async {
        let client = http()?;
        let body: Value = client
            .get(QUAKE_URL)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("balasan gempa BMKG tidak valid")?;
        let gempa: Quake = serde_json::from_value(
            body.get("Infogempa")
                .and_then(|v| v.get("gempa"))
                .cloned()
                .ok_or_else(|| anyhow!("payload gempa BMKG tidak memuat Infogempa.gempa"))?,
        )?;
        let shakemap_url =
            (!gempa.shakemap.is_empty()).then(|| format!("{SHAKEMAP_BASE}{}", gempa.shakemap));
        Ok::<_, anyhow::Error>(QuakeReport {
            source: "BMKG".to_string(),
            gempa,
            shakemap_url,
        })
    })
    .await
}

/// High-wave early warnings, flattened per region and category.
pub async fn wave_warnings(state: &AppState) -> anyhow::Result<WaveWarnings> {
    cached(state, "bmkg:wave:latest", WAVE_TTL_S, async {
        let client = http()?;
        let resp = match client.get(WAVE_WARNING_URL).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                tracing::warn!(status = %r.status(), "endpoint gelombang maritim BMKG mengembalikan non-2xx; daftar wilayah dikosongkan");
                return Ok(WaveWarnings {
                    source: "BMKG".to_string(),
                    title: "Peringatan Gelombang Tinggi (sedang dibatasi)".to_string(),
                    regions: Vec::new(),
                });
            }
            Err(err) => {
                tracing::warn!(%err, "endpoint gelombang maritim BMKG tidak terjangkau");
                return Ok(WaveWarnings {
                    source: "BMKG".to_string(),
                    title: "Peringatan Gelombang Tinggi (tidak terjangkau)".to_string(),
                    regions: Vec::new(),
                });
            }
        };
        let body: Value = resp
            .json()
            .await
            .context("balasan peringatan gelombang BMKG tidak valid")?;
        let title = body
            .get("title")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("Peringatan Gelombang Tinggi")
            .to_string();
        let mut regions = Vec::new();
        if let Some(map) = body.get("regions").and_then(Value::as_object) {
            for region in map.values() {
                let name = region
                    .get("region")
                    .and_then(Value::as_str)
                    .unwrap_or("Wilayah")
                    .to_string();
                let synoptic = region
                    .get("synoptic")
                    .and_then(|s| s.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let mut areas = Vec::new();
                if let Some(warning) = region.get("warning").and_then(Value::as_object) {
                    for (category, list) in warning {
                        if let Some(list) = list.as_array() {
                            for item in list {
                                let code = item
                                    .get("code")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string();
                                let item_name = item
                                    .get("id")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string();
                                if !item_name.is_empty() {
                                    areas.push(WaveArea {
                                        code,
                                        name: item_name,
                                        category: category.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
                regions.push(WaveRegion {
                    region: name,
                    valid_from: region
                        .get("valid_from")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    valid_until: region
                        .get("valid_until")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    time_zone: region
                        .get("time_zone")
                        .and_then(Value::as_str)
                        .unwrap_or("WIB")
                        .to_string(),
                    synoptic,
                    areas,
                });
            }
        }
        regions.sort_by(|a, b| a.region.cmp(&b.region));
        Ok::<_, anyhow::Error>(WaveWarnings {
            source: "BMKG".to_string(),
            title,
            regions,
        })
    })
    .await
}

fn empty_area() -> Area {
    Area {
        adm1: String::new(),
        adm2: String::new(),
        adm3: String::new(),
        adm4: String::new(),
        provinsi: String::new(),
        kotkab: String::new(),
        kecamatan: String::new(),
        desa: String::new(),
        lat: 0.0,
        lon: 0.0,
        timezone: None,
    }
}

/// Nearest seeded hub (with its adm4) for an arbitrary point. A shipment at
/// sea uses the closest hub's village forecast; the warning text names that
/// village so the proxy is explicit.
pub async fn nearest_hub(
    db: &sqlx::PgPool,
    lat: f64,
    lon: f64,
) -> anyhow::Result<(String, Option<String>, f64, f64)> {
    let hubs: Vec<(String, Option<String>, f64, f64)> =
        sqlx::query_as("SELECT city, adm4, lat, lon FROM hubs")
            .fetch_all(db)
            .await?;
    hubs.into_iter()
        .min_by(|a, b| haversine(lat, lon, a.2, a.3).total_cmp(&haversine(lat, lon, b.2, b.3)))
        .ok_or_else(|| anyhow!("tidak ada hub untuk resolusi wilayah BMKG"))
}

/// Warning derived from the next forecast slots at a point. Returns `None`
/// when live BMKG is disabled or unreachable, so callers keep SIMULASI labels.
pub async fn warning_for_point(state: &AppState, lat: f64, lon: f64) -> Option<ForecastWarning> {
    if !state.config.bmkg_live {
        return None;
    }
    let result: anyhow::Result<Option<ForecastWarning>> = async {
        let (city, adm4, _hlat, _hlon) = nearest_hub(&state.db, lat, lon).await?;
        let Some(adm4) = adm4 else {
            return Err(anyhow!("hub {city} belum memiliki kode adm4 BMKG"));
        };
        let forecast = forecast(state, &adm4).await?;
        let upcoming: Vec<&Slot> = forecast
            .days
            .iter()
            .flat_map(|d| d.slots.iter())
            .take(8)
            .collect();
        let Some(first) = upcoming.first() else {
            return Ok(None);
        };
        let mut level = "AMAN";
        for slot in &upcoming {
            let desc = slot.weather_desc.as_deref().unwrap_or("").to_lowercase();
            if desc.contains("badai") || desc.contains("petir") || desc.contains("lebat") {
                level = "AWAS";
                break;
            }
            if desc.contains("hujan") {
                level = "WASPADA";
            }
        }
        let desc = first.weather_desc.as_deref().unwrap_or("tidak tersedia");
        let temp = first
            .t
            .map(|t| format!("{t:.0}°C"))
            .unwrap_or_else(|| "-".into());
        let wind = first
            .ws
            .map(|w| format!("{w:.0} km/jam"))
            .unwrap_or_else(|| "-".into());
        let when = first.local_datetime.as_deref().unwrap_or("");
        let area = forecast.area;
        Ok(Some(ForecastWarning {
            level,
            text: format!(
                "BMKG {}, {} (desa terdekat dari {city}): {} pukul {} (suhu {temp}, angin {wind}).",
                area.desa, area.kecamatan, desc, when
            ),
            area,
        }))
    }
    .await;
    match result {
        Ok(Some(warning)) => Some(warning),
        Ok(None) => None,
        Err(err) => {
            tracing::warn!(%err, "BMKG live tidak tersedia; memakai fallback SIMULASI");
            None
        }
    }
}

/// Evaluates whether BMKG's latest M5+ earthquake poses a tsunami or nearby
/// seismic hazard for a shipment coordinate `(lat, lon)`.
pub async fn quake_hazard_for_point(
    state: &AppState,
    lat: f64,
    lon: f64,
) -> Option<(f64, String, QuakeReport)> {
    if !state.config.bmkg_live {
        return None;
    }
    let report = latest_quake(state).await.ok()?;
    let mut parts = report
        .gempa
        .coordinates
        .split(',')
        .map(str::trim)
        .filter_map(|v| v.parse::<f64>().ok());
    let (qlat, qlon) = (parts.next()?, parts.next()?);
    let km = haversine(lat, lon, qlat, qlon);
    let mag: f64 = report.gempa.magnitude.trim().parse().unwrap_or(0.0);
    let tsunami = report.gempa.potensi.to_lowercase().contains("tsunami")
        && !report
            .gempa
            .potensi
            .to_lowercase()
            .contains("tidak berpotensi");

    if tsunami {
        let boost = if km < 900.0 { 55.0 } else { 35.0 };
        let msg = format!(
            "Peringatan gempa BMKG M{:.1} berpotensi tsunami ({}, jarak ±{:.0} km).",
            mag, report.gempa.wilayah, km
        );
        return Some((boost, msg, report));
    }
    if mag >= 5.0 && km <= 450.0 {
        let boost = ((450.0 - km) / 15.0 + (mag - 5.0) * 8.0).clamp(15.0, 45.0);
        let msg = format!(
            "Gempa BMKG M{:.1} dekat jalur ({}, jarak ±{:.0} km, {}).",
            mag, report.gempa.wilayah, km, report.gempa.potensi
        );
        return Some((boost, msg, report));
    }
    None
}

fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsers_handle_nested_forecast_payload() {
        let raw = r#"{
          "lokasi": {"adm1":"31","adm2":"31.71","adm3":"31.71.03","adm4":"31.71.03.1001",
            "provinsi":"DKI Jakarta","kotkab":"Jakarta Pusat","kecamatan":"Kemayoran",
            "desa":"Kemayoran","lat":-6.16,"lon":106.84,"timezone":"Asia/Jakarta"},
          "data": [{"cuaca": [[{"local_datetime":"2026-12-09 18:00:00","t":28,"hu":84,
            "ws":0.9,"wd":"W","weather_desc":"Berawan","tp":0.2},
            {"local_datetime":"2026-12-09 21:00:00","t":27,"weather_desc":"Hujan Ringan"}]]}]
        }"#;
        let area: Area =
            serde_json::from_value(serde_json::from_str::<Value>(raw).unwrap()["lokasi"].clone())
                .unwrap();
        assert_eq!(area.adm4, "31.71.03.1001");
        let group: Value = serde_json::from_str(raw).unwrap();
        let slots: Vec<Slot> = group["data"][0]["cuaca"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| serde_json::from_value(v.clone()).unwrap())
            .collect();
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[1].weather_desc.as_deref(), Some("Hujan Ringan"));
    }

    #[test]
    fn quake_envelope_is_flattened() {
        let raw = r#"{"Infogempa":{"gempa":{"Tanggal":"09 Des 2026","Jam":"18:07:17 WIB",
          "Magnitude":"5.3","Kedalaman":"534 km","Wilayah":"TAHUNA","Potensi":"Tidak berpotensi tsunami",
          "Dirasakan":"-","Shakemap":"20261209181006.mmi.jpg"}}}"#;
        let body: Value = serde_json::from_str(raw).unwrap();
        let gempa: Quake = serde_json::from_value(body["Infogempa"]["gempa"].clone()).unwrap();
        assert_eq!(gempa.magnitude, "5.3");
        assert_eq!(gempa.wilayah, "TAHUNA");
    }

    #[test]
    fn distance_ranks_the_nearest_area() {
        let jakarta = haversine(-6.2, 106.8, -6.16, 106.84);
        let surabaya = haversine(-6.2, 106.8, -7.25, 112.75);
        assert!(jakarta < surabaya);
    }
}

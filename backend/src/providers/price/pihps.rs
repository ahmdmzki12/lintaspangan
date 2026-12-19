use std::collections::HashMap;
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::providers::price::bapanas::Quote;

const BASE_URL: &str = "https://www.bi.go.id/hargapangan/WebSite/Home/GetGridData1";

/// Hub code -> PIHPS Bank Indonesia `ProvID`.
pub const HUB_PROVINCES: &[(&str, i64)] = &[
    ("BTJ", 1),
    ("MDN", 2),
    ("PDG", 3),
    ("PKU", 4),
    ("BTH", 5),
    ("PLG", 8),
    ("TKG", 10),
    ("BDG", 12),
    ("JKT", 13),
    ("SMG", 14),
    ("BRB", 14),
    ("JOG", 15),
    ("SUB", 16),
    ("BATU", 16),
    ("DPS", 17),
    ("MTR", 18),
    ("KPG", 19),
    ("PTK", 20),
    ("BDJ", 21),
    ("PKY", 22),
    ("BPN", 23),
    ("TRK", 24),
    ("MKS", 26),
    ("KDI", 27),
    ("PLW", 28),
    ("BTG", 29),
    ("BTL", 29),
    ("MDC", 29),
    ("AMQ", 31),
    ("TTE", 32),
    ("DJJ", 33),
    ("MKQ", 33),
    ("SOQ", 34),
    ("DJB", 6),
    ("BKS", 7),
    ("PGK", 9),
    ("SRG", 11),
    ("GTO", 25),
    ("MJU", 30),
    ("MKW", 34),
    ("TIM", 33),
    ("WMX", 33),
];

/// App commodity id -> (PIHPS `com_N` id, is_proxy).
pub const COMMODITIES: &[(i16, &str, bool)] = &[
    (1, "com_16", false),  // Cabai rawit merah
    (2, "com_11", false),  // Bawang merah
    (7, "com_8", false),   // Daging sapi segar (Kualitas 1)
    (12, "com_12", false), // Bawang putih bonggol
    (13, "com_14", false), // Cabai merah keriting
    (14, "com_13", false), // Cabai merah besar
    (15, "com_7", false),  // Daging ayam ras
    (16, "com_10", false), // Telur ayam ras
    (17, "com_9", true),   // Daging kerbau segar -> Daging Sapi Kualitas 2 (proxy)
    (18, "com_9", true),   // Daging kerbau beku -> Daging Sapi Kualitas 2 (proxy)
    (19, "com_5", false),  // Beras premium -> Beras Kualitas Super I
    (20, "com_3", false),  // Beras medium -> Beras Kualitas Medium I
    (22, "com_4", false),  // Beras medium non SPHP -> Beras Kualitas Medium II
    (23, "com_6", false),  // Beras khusus lokal -> Beras Kualitas Super II
    (26, "com_21", false), // Gula konsumsi -> Gula Pasir Lokal
    (27, "com_18", false), // Minyak goreng kemasan -> Bermerk 1
    (28, "com_17", false), // Minyak goreng curah
    (33, "com_15", false), // Cabai rawit hijau
];

#[derive(Debug, Deserialize)]
struct PihpsEnvelope {
    data: Option<Vec<PihpsRow>>,
}

#[derive(Debug, Deserialize)]
struct PihpsRow {
    #[serde(rename = "ProvID")]
    prov_id: Option<i64>,
    #[serde(rename = "Komoditas")]
    komoditas: Option<String>,
    #[serde(rename = "Nilai")]
    nilai: Option<f64>,
}

/// Formats `NaiveDate` as `"Dec 18, 2026"` as expected by PIHPS `GetGridData1`.
pub fn format_pihps_date(date: NaiveDate) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS[(date.month0() as usize).min(11)];
    format!("{} {}, {}", month, date.day(), date.year())
}

#[derive(Clone)]
pub struct PihpsClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for PihpsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl PihpsClient {
    pub fn new() -> Self {
        Self::with_base_url(BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("Mozilla/5.0 (compatible; LintasPangan/1.0)")
            .build()
            .expect("reqwest client");
        Self {
            http,
            base_url: base_url.into(),
        }
    }

    /// Fetches all provinces for one PIHPS commodity (`provId=0`, `priceType=1`).
    pub async fn fetch_commodity(
        &self,
        commodity_code: &str,
        date: NaiveDate,
    ) -> anyhow::Result<HashMap<i64, Quote>> {
        let res = self
            .http
            .get(&self.base_url)
            .header("Referer", "https://www.bi.go.id/hargapangan")
            .header("X-Requested-With", "XMLHttpRequest")
            .query(&[
                ("tanggal", format_pihps_date(date)),
                ("commodity", commodity_code.to_string()),
                ("priceType", "1".to_string()),
                ("isPasokan", "1".to_string()),
                ("jenis", "1".to_string()),
                ("periode", "1".to_string()),
                ("provId", "0".to_string()),
            ])
            .send()
            .await?;

        if !res.status().is_success() {
            anyhow::bail!("PIHPS HTTP {}", res.status());
        }

        let body: PihpsEnvelope = res.json().await?;
        let mut by_prov = HashMap::new();
        for row in body.data.unwrap_or_default() {
            let Some(prov_id) = row.prov_id else {
                continue;
            };
            let Some(nilai) = row.nilai else {
                continue;
            };
            if nilai <= 0.0 || !nilai.is_finite() {
                continue;
            }
            if let Some(price) = Decimal::from_f64_retain(nilai).map(|d| d.round_dp(2)) {
                by_prov.insert(
                    prov_id,
                    Quote {
                        name: row
                            .komoditas
                            .unwrap_or_else(|| commodity_code.to_string())
                            .trim()
                            .to_string(),
                        price,
                    },
                );
            }
        }
        Ok(by_prov)
    }
}

/// Resolves the latest non-empty weekday date for PIHPS (tries `date`, then up to 3 days back).
pub async fn resolve_latest_date(client: &PihpsClient, date: NaiveDate) -> Option<NaiveDate> {
    for back in 0..=3 {
        let candidate = date - chrono::Duration::days(back);
        if let Ok(rows) = client.fetch_commodity("com_14", candidate).await {
            if !rows.is_empty() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Fetches only the requested PIHPS commodity codes in parallel, keyed by `pihps_id`.
pub async fn fetch_many(
    date: NaiveDate,
    needed_codes: Vec<String>,
) -> (Option<NaiveDate>, HashMap<String, HashMap<i64, Quote>>) {
    if needed_codes.is_empty() {
        return (None, HashMap::new());
    }
    let client = PihpsClient::new();
    let Some(effective_date) = resolve_latest_date(&client, date).await else {
        return (None, HashMap::new());
    };

    let mut unique = needed_codes;
    unique.sort_unstable();
    unique.dedup();

    let mut map = HashMap::new();
    let mut set = tokio::task::JoinSet::new();
    for code in unique {
        let client = client.clone();
        set.spawn(async move {
            let res = client.fetch_commodity(&code, effective_date).await;
            (code, res)
        });
    }
    while let Some(joined) = set.join_next().await {
        if let Ok((code, Ok(by_prov))) = joined {
            if !by_prov.is_empty() {
                map.insert(code, by_prov);
            }
        }
    }
    (Some(effective_date), map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn formats_pihps_date() {
        assert_eq!(
            format_pihps_date(NaiveDate::from_ymd_opt(2026, 12, 18).unwrap()),
            "Dec 18, 2026"
        );
    }

    #[tokio::test]
    async fn parses_grid_data_by_province() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/GetGridData1"))
            .and(query_param("commodity", "com_13"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": [
                    { "ProvID": 13, "Komoditas": "Cabai Merah Besar ", "Nilai": 54500.0 },
                    { "ProvID": 16, "Komoditas": "Cabai Merah Besar ", "Nilai": 0.0 }
                ]
            })))
            .mount(&server)
            .await;

        let client = PihpsClient::with_base_url(format!("{}/GetGridData1", server.uri()));
        let out = client
            .fetch_commodity("com_13", NaiveDate::from_ymd_opt(2026, 12, 18).unwrap())
            .await
            .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[&13].price, dec!(54500.00));
        assert_eq!(out[&13].name, "Cabai Merah Besar");
    }
}

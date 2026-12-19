use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use std::time::Duration;

use chrono::{FixedOffset, NaiveDate, Utc};
use futures::{stream, StreamExt};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;

use crate::providers::price::PriceSource;

const BASE_URL: &str = "https://api-panelhargav2.badanpangan.go.id/api";

/// Hub code → Bapanas province id. The table mirrors `docs/api-research.md`.
pub const HUB_PROVINCES: &[(&str, i64)] = &[
    ("JKT", 11),
    ("BDG", 12),
    ("SMG", 13),
    ("JOG", 14),
    ("SUB", 15),
    ("BRB", 13),
    ("BATU", 15),
    ("DPS", 17),
    ("MTR", 18),
    ("KPG", 19),
    ("BTJ", 1),
    ("MDN", 2),
    ("PDG", 3),
    ("PKU", 4),
    ("PLG", 6),
    ("TKG", 8),
    ("BTH", 10),
    ("PTK", 20),
    ("PKY", 21),
    ("BDJ", 22),
    ("BPN", 23),
    ("TRK", 24),
    ("MKS", 27),
    ("BTG", 25),
    ("BTL", 25),
    ("MDC", 25),
    ("PLW", 26),
    ("KDI", 28),
    ("AMQ", 31),
    ("TTE", 32),
    ("DJJ", 34),
    ("SOQ", 35),
    ("MKQ", 38),
    ("DJB", 5),
    ("BKS", 7),
    ("PGK", 9),
    ("SRG", 16),
    ("GTO", 29),
    ("MJU", 30),
    ("MKW", 33),
    ("WMX", 36),
    ("TIM", 37),
];

/// App commodity id → nearest public Bapanas series.
pub const COMMODITIES: &[(i16, i64, bool)] = &[
    (1, 33, false),   // Cabai rawit merah
    (2, 30, false),   // Bawang merah
    (4, 105, true),   // Ikan cakalang → Ikan Tongkol (proxy)
    (7, 34, false),   // Daging sapi segar
    (9, 104, false),  // Ikan kembung
    (10, 105, false), // Ikan tongkol
    (11, 106, false), // Ikan bandeng
    (12, 31, false),  // Bawang putih bonggol
    (13, 32, false),  // Cabai merah keriting
    (14, 126, false), // Cabai merah besar
    (15, 35, false),  // Daging ayam ras
    (16, 36, false),  // Telur ayam ras
    (17, 152, false), // Daging kerbau segar (lokal)
    (18, 149, false), // Daging kerbau beku (impor)
    (19, 27, false),  // Beras premium
    (20, 28, false),  // Beras medium
    (21, 109, false), // Beras SPHP
    (22, 165, false), // Beras medium non SPHP
    (23, 166, false), // Beras khusus lokal
    (24, 102, false), // Jagung tk peternak
    (25, 29, false),  // Kedelai biji kering
    (26, 37, false),  // Gula konsumsi
    (27, 38, false),  // Minyak goreng kemasan
    (28, 101, false), // Minyak goreng curah
    (29, 127, false), // Minyakita
    (30, 40, false),  // Tepung terigu curah
    (31, 108, false), // Tepung terigu kemasan
    (32, 107, false), // Garam konsumsi
];

#[derive(Debug, Clone)]
pub struct Quote {
    pub name: String,
    pub price: Decimal,
}

#[derive(Debug, Serialize)]
pub struct RefreshReport {
    pub date: NaiveDate,
    pub status: &'static str,
    pub rows: usize,
    pub bapanas_rows: usize,
    pub pihps_rows: usize,
    pub pihps_date: Option<NaiveDate>,
    pub hubs: usize,
    pub commodities: usize,
    pub provinces_ok: usize,
    pub provinces_failed: usize,
    pub coverage: BTreeMap<i16, usize>,
    pub errors: Vec<String>,
}

#[derive(Clone)]
pub struct BapanasClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for BapanasClient {
    fn default() -> Self {
        Self::new()
    }
}

impl BapanasClient {
    pub fn new() -> Self {
        Self::with_base_url(BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("UntungSampai-demo/0.1 (+regional price snapshot)")
            .build()
            .expect("reqwest client");
        Self {
            http,
            base_url: base_url.into(),
        }
    }

    /// Fetch every commodity at consumer level for one province and date.
    pub async fn fetch_province(
        &self,
        province_id: i64,
        date: NaiveDate,
    ) -> anyhow::Result<HashMap<i64, Quote>> {
        let url = format!("{}/front/harga-pangan-informasi", self.base_url);
        let res = self
            .http
            .get(url)
            .query(&[
                ("level_harga_id", "3"),
                ("province_id", &province_id.to_string()),
                ("period_date", &format_bapanas_date(date)),
            ])
            .send()
            .await?;

        if !res.status().is_success() {
            anyhow::bail!("Bapanas HTTP {}", res.status());
        }

        let body: Envelope = res.json().await?;
        if body.status.as_deref() != Some("success") {
            anyhow::bail!(
                "Bapanas status {} {}",
                body.status.unwrap_or_default(),
                body.message.unwrap_or_default()
            );
        }
        let rows = body.data.unwrap_or_default();
        let mut by_id = HashMap::with_capacity(rows.len());
        for row in rows {
            if let Some(price) = row.today.as_ref().and_then(parse_money) {
                if price > Decimal::ZERO {
                    by_id.insert(
                        row.id,
                        Quote {
                            name: row.name.trim().to_string(),
                            price,
                        },
                    );
                }
            }
        }
        Ok(by_id)
    }
}

#[derive(Debug, Deserialize)]
struct Envelope {
    status: Option<String>,
    message: Option<String>,
    data: Option<Vec<Row>>,
}

#[derive(Debug, Deserialize)]
struct Row {
    id: i64,
    name: String,
    today: Option<Value>,
}

fn parse_money(value: &Value) -> Option<Decimal> {
    match value {
        Value::Number(n) => Decimal::from_str(&n.to_string()).ok(),
        Value::String(s) => {
            let cleaned = s.trim();
            Decimal::from_str(cleaned)
                .ok()
                .or_else(|| Decimal::from_str(&cleaned.replace(['.', ','], "")).ok())
        }
        _ => None,
    }
}

pub fn format_bapanas_date(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

/// Today in WIB; Bapanas publishes on Jakarta dates, not UTC.
pub fn jakarta_today() -> NaiveDate {
    let offset = FixedOffset::east_opt(7 * 3600).expect("WIB offset");
    Utc::now().with_timezone(&offset).date_naive()
}

/// Fetch Bapanas prices for every mapped hub and upsert SNAPSHOT rows.
///
/// Synthetic rows for the same commodity/hub/date are deleted so `/api/prices`
/// never returns two competing prices for one cell. Commodities without a public
/// match are left untouched and keep their SYNTHETIC_REF rows.
pub async fn refresh_snapshots(db: &PgPool, date: NaiveDate) -> anyhow::Result<RefreshReport> {
    let client = BapanasClient::new();

    let hubs: HashMap<String, i16> =
        sqlx::query_as::<_, (String, i16)>("SELECT code, id FROM hubs")
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();

    let unique_provinces: Vec<i64> = {
        let mut ids: Vec<i64> = HUB_PROVINCES
            .iter()
            .filter(|(code, _)| hubs.contains_key(*code))
            .map(|(_, id)| *id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };

    let results: Vec<(i64, anyhow::Result<HashMap<i64, Quote>>)> = stream::iter(
        unique_provinces
            .iter()
            .map(|province| {
                let client = client.clone();
                let province = *province;
                async move { (province, client.fetch_province(province, date).await) }
            })
            .collect::<Vec<_>>(),
    )
    .buffer_unordered(8)
    .collect()
    .await;

    let mut by_province: HashMap<i64, HashMap<i64, Quote>> = HashMap::new();
    let mut errors = Vec::new();
    let mut provinces_failed = 0usize;
    for (province, result) in results {
        match result {
            Ok(quotes) => {
                by_province.insert(province, quotes);
            }
            Err(err) => {
                provinces_failed += 1;
                errors.push(format!("provinsi {province}: {err}"));
            }
        }
    }
    let provinces_ok = by_province.len();

    let mut coverage: BTreeMap<i16, usize> = BTreeMap::new();
    let mut touched_hubs = std::collections::BTreeSet::new();
    let mut filled_cells = std::collections::HashSet::<(i16, String)>::new();

    let mut c_ids = Vec::new();
    let mut h_ids = Vec::new();
    let mut prices = Vec::new();
    let mut raws = Vec::new();

    for (app_id, bapanas_id, proxy) in COMMODITIES {
        for (hub_code, province_id) in HUB_PROVINCES {
            let Some(hub_id) = hubs.get(*hub_code) else {
                continue;
            };
            let Some(quote) = by_province
                .get(province_id)
                .and_then(|quotes| quotes.get(bapanas_id))
            else {
                continue;
            };
            c_ids.push(*app_id);
            h_ids.push(*hub_id);
            prices.push(quote.price);
            raws.push(serde_json::json!({
                "provider": "BAPANAS",
                "provider_commodity": quote.name,
                "proxy": proxy,
            }));
            filled_cells.insert((*app_id, (*hub_code).to_string()));
            touched_hubs.insert(*hub_code);
            *coverage.entry(*app_id).or_default() += 1;
        }
    }
    let bapanas_rows = c_ids.len();

    // Secondary gap-filler: PIHPS Bank Indonesia `GetGridData1` fills missing (commodity, hub) cells.
    let mut needed_pihps_codes = Vec::new();
    for (app_id, pihps_code, _) in crate::providers::price::pihps::COMMODITIES {
        let missing_any = hubs
            .keys()
            .any(|code| !filled_cells.contains(&(*app_id, code.clone())));
        if missing_any {
            needed_pihps_codes.push((*pihps_code).to_string());
        }
    }
    let (pihps_date, pihps_by_code) =
        crate::providers::price::pihps::fetch_many(date, needed_pihps_codes).await;
    let pihps_prov_map: HashMap<&'static str, i64> =
        crate::providers::price::pihps::HUB_PROVINCES
            .iter()
            .copied()
            .collect();
    let mut pihps_rows = 0usize;
    if let Some(p_date) = pihps_date {
        for (app_id, pihps_code, proxy) in crate::providers::price::pihps::COMMODITIES {
            let Some(by_prov) = pihps_by_code.get(*pihps_code) else {
                continue;
            };
            for (hub_code, hub_id) in &hubs {
                if filled_cells.contains(&(*app_id, hub_code.clone())) {
                    continue;
                }
                let Some(prov_id) = pihps_prov_map.get(hub_code.as_str()) else {
                    continue;
                };
                let Some(quote) = by_prov.get(prov_id) else {
                    continue;
                };
                c_ids.push(*app_id);
                h_ids.push(*hub_id);
                prices.push(quote.price);
                raws.push(serde_json::json!({
                    "provider": "PIHPS",
                    "provider_commodity": quote.name,
                    "proxy": proxy,
                    "source_date": p_date.to_string(),
                }));
                if let Some((static_code, _)) = crate::providers::price::pihps::HUB_PROVINCES
                    .iter()
                    .find(|(c, _)| *c == hub_code.as_str())
                {
                    touched_hubs.insert(*static_code);
                }
                *coverage.entry(*app_id).or_default() += 1;
                pihps_rows += 1;
            }
        }
    }

    let rows = c_ids.len();
    if rows > 0 {
        let mut tx = db.begin().await?;
        sqlx::query(
            r#"DELETE FROM regional_market_prices AS p
               USING UNNEST($1::int2[], $2::int2[]) AS t(c, h)
               WHERE p.commodity_id = t.c
                 AND p.hub_id = t.h
                 AND p.price_date = $3
                 AND p.source = 'SYNTHETIC_REF'"#,
        )
        .bind(&c_ids)
        .bind(&h_ids)
        .bind(date)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"INSERT INTO regional_market_prices
                 (commodity_id, hub_id, price_date, price_per_kg, source, raw)
               SELECT c, h, $3, p, $4::price_source, r
               FROM UNNEST($1::int2[], $2::int2[], $5::numeric[], $6::jsonb[]) AS t(c, h, p, r)
               ON CONFLICT (commodity_id, hub_id, price_date, source)
               DO UPDATE SET price_per_kg = EXCLUDED.price_per_kg,
                             raw = EXCLUDED.raw,
                             fetched_at = now()"#,
        )
        .bind(&c_ids)
        .bind(&h_ids)
        .bind(date)
        .bind(PriceSource::Snapshot.as_str())
        .bind(&prices)
        .bind(&raws)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
    }

    let status = if rows == 0 {
        "failed"
    } else if provinces_failed == 0 {
        "ok"
    } else {
        "partial"
    };

    Ok(RefreshReport {
        date,
        status,
        rows,
        bapanas_rows,
        pihps_rows,
        pihps_date,
        hubs: touched_hubs.len(),
        commodities: coverage.len(),
        provinces_ok,
        provinces_failed,
        coverage,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn formats_indonesian_date() {
        assert_eq!(
            format_bapanas_date(NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()),
            "08/12/2026"
        );
    }

    #[test]
    fn maps_only_public_commodities() {
        assert_eq!(COMMODITIES.len(), 28);
        assert!(COMMODITIES
            .iter()
            .any(|(app, b, proxy)| *app == 4 && *b == 105 && *proxy));
        assert!(HUB_PROVINCES
            .iter()
            .any(|(code, id)| *code == "PTK" && *id == 20));
        assert!(HUB_PROVINCES
            .iter()
            .any(|(code, id)| *code == "DJJ" && *id == 34));
    }

    #[test]
    fn parses_money_shapes() {
        assert_eq!(
            parse_money(&serde_json::json!(85500.0)),
            Some(dec!(85500.0))
        );
        assert_eq!(
            parse_money(&serde_json::json!("41667.00")),
            Some(dec!(41667.00))
        );
        assert_eq!(parse_money(&serde_json::json!("")), None);
        assert_eq!(parse_money(&serde_json::json!(null)), None);
    }

    #[tokio::test]
    async fn fetches_and_parses_province_payload() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/front/harga-pangan-informasi"))
            .and(query_param("level_harga_id", "3"))
            .and(query_param("province_id", "11"))
            .and(query_param("period_date", "08/12/2026"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "success",
                "data": [
                    { "id": 33, "name": "Cabai Rawit Merah", "today": 85500.0 },
                    { "id": 34, "name": "Daging Sapi Murni", "today": "147800.00" },
                    { "id": 35, "name": "Daging Ayam Ras", "today": null }
                ]
            })))
            .mount(&server)
            .await;

        let client = BapanasClient::with_base_url(server.uri());
        let quotes = client
            .fetch_province(11, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap())
            .await
            .expect("payload parses");
        assert_eq!(quotes.get(&33).unwrap().price, dec!(85500.0));
        assert_eq!(quotes.get(&34).unwrap().name, "Daging Sapi Murni");
        assert!(!quotes.contains_key(&35));
    }

    #[tokio::test]
    async fn rejects_unsuccessful_envelope() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/front/harga-pangan-informasi"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "error",
                "message": "tanggal tidak valid",
                "data": []
            })))
            .mount(&server)
            .await;

        let client = BapanasClient::with_base_url(server.uri());
        let err = client
            .fetch_province(11, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("tanggal tidak valid"));
    }
}

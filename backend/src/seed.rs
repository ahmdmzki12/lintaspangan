use std::collections::HashMap;

use rand::Rng;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rust_decimal::Decimal;
use serde::Deserialize;
use sqlx::PgPool;

use crate::providers::price::synthetic;

#[derive(Deserialize)]
pub struct HubSeed {
    pub code: String,
    pub name: String,
    pub city: String,
    pub kind: String,
    pub is_market: bool,
    pub island: String,
    pub lat: f64,
    pub lon: f64,
    /// BMKG level-IV (desa/kelurahan) code used by the public forecast API.
    #[serde(default)]
    pub adm4: Option<String>,
}

#[derive(Deserialize)]
pub struct CommoditySeed {
    pub id: i16,
    pub name: String,
    pub class: String,
    pub requires_cold_chain: bool,
    pub target_temp_c: Decimal,
    pub ref_temp_c: Decimal,
    pub shelf_life_ref_h: Decimal,
    pub q10: Decimal,
    pub q_full_h: Decimal,
    pub critical_threshold_h: Decimal,
    pub min_arrival_shelf_h: Decimal,
    pub max_transit_h: Decimal,
    pub shrink_rate_per_h: Decimal,
    pub reference_price_per_kg: Decimal,
    pub handling_per_kg: Decimal,
}

/// Seed reference data plus the demo fleet. Safe to call repeatedly: hubs,
/// commodities, prices and buyers are upserted, shipments use `ref_code`.
pub async fn seed_all(db: &PgPool) -> anyhow::Result<()> {
    let hubs: Vec<HubSeed> = serde_json::from_str(include_str!("../seeds/hubs.json"))?;
    let commodities: Vec<CommoditySeed> =
        serde_json::from_str(include_str!("../seeds/commodities.json"))?;

    seed_hubs(db, &hubs).await?;
    seed_commodities(db, &commodities).await?;

    let hub_id: HashMap<String, i16> =
        sqlx::query_as::<_, (String, i16)>("SELECT code, id FROM hubs")
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();

    seed_sea_lanes(db, &hubs, &hub_id).await?;
    seed_prices(db, &hubs, &commodities, &hub_id).await?;
    seed_buyers(db, &hubs, &commodities, &hub_id).await?;
    seed_vehicles(db).await?;
    seed_shipments(db, &hub_id).await?;
    Ok(())
}

const VOLATILE_TABLES: &[&str] = &[
    "notifications",
    "transactions",
    "contracts",
    "approvals",
    "options",
    "tool_calls",
    "agent_events",
    "agent_runs",
    "candidate_buyer_allocations",
    "allocation_candidates",
    "allocations",
    "shipments",
    "weather_snapshots",
    "demo_injections",
    "outbox",
    "used_tokens",
];

/// Demo reset: one transaction truncates every mutable table, then reference
/// data and the six demo shipments are seeded again. Redis keys are cleared by
/// the route so the idempotency locks from the previous demo do not linger.
pub async fn reset_and_seed(db: &PgPool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("SET LOCAL statement_timeout = '2500ms'")
        .execute(&mut *tx)
        .await?;
    let list = VOLATILE_TABLES.join(", ");
    sqlx::query(&format!("TRUNCATE TABLE {list} RESTART IDENTITY CASCADE"))
        .execute(&mut *tx)
        .await?;
    // Reference data (hubs, prices, buyers, lanes) is never truncated, so the
    // reset only re-inserts the six demo shipments — inside the same
    // transaction, in one round trip, to stay under the 3-second budget.
    let hub_id: HashMap<String, i16> =
        sqlx::query_as::<_, (String, i16)>("SELECT code, id FROM hubs")
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
    if hub_id.is_empty() {
        tx.commit().await?;
        return seed_all(db).await;
    }
    insert_demo_shipments(&mut tx, &hub_id).await?;
    tx.commit().await?;
    Ok(())
}

async fn seed_hubs(db: &PgPool, hubs: &[HubSeed]) -> anyhow::Result<()> {
    for h in hubs {
        sqlx::query(
            r#"INSERT INTO hubs (code, name, city, kind, is_market, lat, lon, adm4)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
               ON CONFLICT (code) DO UPDATE SET name=EXCLUDED.name, city=EXCLUDED.city,
                 kind=EXCLUDED.kind, is_market=EXCLUDED.is_market, lat=EXCLUDED.lat,
                 lon=EXCLUDED.lon, adm4=EXCLUDED.adm4"#,
        )
        .bind(&h.code)
        .bind(&h.name)
        .bind(&h.city)
        .bind(&h.kind)
        .bind(h.is_market)
        .bind(h.lat)
        .bind(h.lon)
        .bind(&h.adm4)
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn seed_commodities(db: &PgPool, list: &[CommoditySeed]) -> anyhow::Result<()> {
    for c in list {
        sqlx::query(
            r#"INSERT INTO commodities (id, name, class, requires_cold_chain, target_temp_c, ref_temp_c,
                 shelf_life_ref_h, q10, q_full_h, critical_threshold_h, min_arrival_shelf_h, max_transit_h,
                 shrink_rate_per_h, reference_price_per_kg, handling_per_kg)
               VALUES ($1,$2,$3::commodity_class,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
               ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, class=EXCLUDED.class,
                 requires_cold_chain=EXCLUDED.requires_cold_chain, target_temp_c=EXCLUDED.target_temp_c,
                 shelf_life_ref_h=EXCLUDED.shelf_life_ref_h, q10=EXCLUDED.q10, q_full_h=EXCLUDED.q_full_h,
                 critical_threshold_h=EXCLUDED.critical_threshold_h, min_arrival_shelf_h=EXCLUDED.min_arrival_shelf_h,
                 max_transit_h=EXCLUDED.max_transit_h, shrink_rate_per_h=EXCLUDED.shrink_rate_per_h,
                 reference_price_per_kg=EXCLUDED.reference_price_per_kg, handling_per_kg=EXCLUDED.handling_per_kg"#,
        )
        .bind(c.id)
        .bind(&c.name)
        .bind(&c.class)
        .bind(c.requires_cold_chain)
        .bind(c.target_temp_c)
        .bind(c.ref_temp_c)
        .bind(c.shelf_life_ref_h)
        .bind(c.q10)
        .bind(c.q_full_h)
        .bind(c.critical_threshold_h)
        .bind(c.min_arrival_shelf_h)
        .bind(c.max_transit_h)
        .bind(c.shrink_rate_per_h)
        .bind(c.reference_price_per_kg)
        .bind(c.handling_per_kg)
        .execute(db)
        .await?;
    }
    Ok(())
}

fn haversine_km(a: &HubSeed, b: &HubSeed) -> f64 {
    let r = 6371.0_f64;
    let dlat = (b.lat - a.lat).to_radians();
    let dlon = (b.lon - a.lon).to_radians();
    let s = (dlat / 2.0).sin().powi(2)
        + a.lat.to_radians().cos() * b.lat.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * s.sqrt().asin()
}

async fn seed_sea_lanes(
    db: &PgPool,
    hubs: &[HubSeed],
    hub_id: &HashMap<String, i16>,
) -> anyhow::Result<()> {
    let mut from_ids = Vec::new();
    let mut to_ids = Vec::new();
    let mut nms = Vec::new();
    let mut durs = Vec::new();
    let mut rates = Vec::new();
    let mut fees = Vec::new();

    for a in hubs {
        for b in hubs {
            if a.code == b.code || a.island == b.island {
                continue;
            }
            if !hub_id.contains_key(&a.code) || !hub_id.contains_key(&b.code) {
                continue;
            }
            let km = haversine_km(a, b) * 1.25;
            let nm = km / 1.852;
            let duration_h = nm / 12.0;
            from_ids.push(hub_id[&a.code]);
            to_ids.push(hub_id[&b.code]);
            nms.push(Decimal::from_f64_retain((nm * 10.0).round() / 10.0).unwrap_or_default());
            durs.push(
                Decimal::from_f64_retain((duration_h * 10.0).round() / 10.0).unwrap_or_default(),
            );
            rates.push(Decimal::new(15, 0));
            fees.push(Decimal::new(250_000, 0));
        }
    }

    if !from_ids.is_empty() {
        sqlx::query(
            r#"INSERT INTO sea_lanes (from_hub_id, to_hub_id, distance_nm, duration_h, rate_per_kg_nm, port_fee_idr)
               SELECT * FROM UNNEST($1::int2[], $2::int2[], $3::numeric[], $4::numeric[], $5::numeric[], $6::numeric[])
               ON CONFLICT DO NOTHING"#,
        )
        .bind(&from_ids)
        .bind(&to_ids)
        .bind(&nms)
        .bind(&durs)
        .bind(&rates)
        .bind(&fees)
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn seed_prices(
    db: &PgPool,
    hubs: &[HubSeed],
    commodities: &[CommoditySeed],
    hub_id: &HashMap<String, i16>,
) -> anyhow::Result<()> {
    let today = chrono::Utc::now().date_naive();
    let mut c_ids = Vec::new();
    let mut h_ids = Vec::new();
    let mut dates = Vec::new();
    let mut prices = Vec::new();

    for day in 0..14 {
        let date = today - chrono::Duration::days(day);
        for c in commodities {
            for h in hubs.iter().filter(|h| h.is_market) {
                let price = synthetic::synthetic_price(c.reference_price_per_kg, c.id, &h.code);
                c_ids.push(c.id);
                h_ids.push(hub_id[&h.code]);
                dates.push(date);
                prices.push(price);
            }
        }
    }

    for chunk in (0..c_ids.len()).collect::<Vec<_>>().chunks(2000) {
        let cs: Vec<i16> = chunk.iter().map(|&i| c_ids[i]).collect();
        let hs: Vec<i16> = chunk.iter().map(|&i| h_ids[i]).collect();
        let ds: Vec<chrono::NaiveDate> = chunk.iter().map(|&i| dates[i]).collect();
        let ps: Vec<Decimal> = chunk.iter().map(|&i| prices[i]).collect();
        sqlx::query(
            r#"INSERT INTO regional_market_prices (commodity_id, hub_id, price_date, price_per_kg, source)
               SELECT c, h, d, p, 'SYNTHETIC_REF'
               FROM UNNEST($1::int2[], $2::int2[], $3::date[], $4::numeric[]) AS t(c, h, d, p)
               ON CONFLICT (commodity_id, hub_id, price_date, source) DO NOTHING"#,
        )
        .bind(&cs)
        .bind(&hs)
        .bind(&ds)
        .bind(&ps)
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn seed_buyers(
    db: &PgPool,
    hubs: &[HubSeed],
    commodities: &[CommoditySeed],
    hub_id: &HashMap<String, i16>,
) -> anyhow::Result<()> {
    let mut rng = ChaCha8Rng::seed_from_u64(2026);
    let first = ["CV", "UD", "PT", "Koperasi", "Toko", "Grosir"];
    let second = [
        "Segar", "Makmur", "Jaya", "Sentosa", "Bersama", "Niaga", "Tani", "Laut",
    ];
    let types = [
        "RESTORAN",
        "HOTEL",
        "PASAR_INDUK",
        "PENGOLAH",
        "RETAIL",
        "KOPERASI",
        "GROSIR",
    ];

    for h in hubs.iter().filter(|h| h.is_market) {
        let hid = hub_id[&h.code];
        let mut hub_buyers: Vec<uuid::Uuid> =
            sqlx::query_scalar("SELECT id FROM buyers WHERE hub_id = $1")
                .bind(hid)
                .fetch_all(db)
                .await?;

        if hub_buyers.is_empty() {
            let n = rng.gen_range(3..=6);
            for _ in 0..n {
                let name = format!(
                    "{} {} {}",
                    first[rng.gen_range(0..first.len())],
                    second[rng.gen_range(0..second.len())],
                    h.city
                );
                let typ = types[rng.gen_range(0..types.len())];
                let lat = h.lat + rng.gen_range(-0.05..0.05);
                let lon = h.lon + rng.gen_range(-0.05..0.05);
                let cold = rng.gen_bool(0.6);
                let rel = Decimal::new(rng.gen_range(70..=99), 2);
                let wholesale = rng.gen_bool(0.7);
                let spot = rng.gen_bool(0.4);
                let buyer_id: uuid::Uuid = sqlx::query_scalar(
                    r#"INSERT INTO buyers (name, type, hub_id, lat, lon, has_cold_storage, reliability_score,
                         is_wholesale, is_spot_buyer, wa_msisdn)
                       VALUES ($1,$2::text,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id"#,
                )
                .bind(&name)
                .bind(typ)
                .bind(hid)
                .bind(lat)
                .bind(lon)
                .bind(cold)
                .bind(rel)
                .bind(wholesale)
                .bind(spot)
                .bind(format!("+62812{:07}", rng.gen_range(0..9_999_999)))
                .fetch_one(db)
                .await?;
                hub_buyers.push(buyer_id);
            }
        }

        let existing_pairs: std::collections::HashMap<i16, i64> = sqlx::query_as::<_, (i16, i64)>(
            r#"SELECT bcp.commodity_id, count(*)
               FROM buyer_commodity_profiles bcp
               JOIN buyers b ON b.id = bcp.buyer_id
               WHERE b.hub_id = $1
               GROUP BY bcp.commodity_id"#,
        )
        .bind(hid)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();

        let mut p_buyers = Vec::new();
        let mut p_comms = Vec::new();
        let mut p_mins = Vec::new();
        let mut p_maxs = Vec::new();
        let mut p_pfs = Vec::new();
        let mut p_terms = Vec::new();

        for c in commodities {
            if existing_pairs.get(&c.id).copied().unwrap_or(0) >= 2 {
                continue;
            }
            for &buyer_id in hub_buyers.iter().take(3) {
                let max_qty = rng.gen_range(12..=50) as i64 * 100;
                let min_qty = rng.gen_range(1..=4) as i64 * 50;
                let pf = Decimal::new(rng.gen_range(950..=1250), 3);
                let terms = [0i16, 7, 14, 30][rng.gen_range(0..4)];
                p_buyers.push(buyer_id);
                p_comms.push(c.id);
                p_mins.push(Decimal::from(min_qty));
                p_maxs.push(Decimal::from(max_qty));
                p_pfs.push(pf);
                p_terms.push(terms);
            }
        }

        if !p_buyers.is_empty() {
            sqlx::query(
                r#"INSERT INTO buyer_commodity_profiles (buyer_id, commodity_id, min_qty_kg, max_qty_kg, price_factor, payment_terms_days)
                   SELECT * FROM UNNEST($1::uuid[], $2::int2[], $3::numeric[], $4::numeric[], $5::numeric[], $6::int2[])
                   ON CONFLICT DO NOTHING"#,
            )
            .bind(&p_buyers)
            .bind(&p_comms)
            .bind(&p_mins)
            .bind(&p_maxs)
            .bind(&p_pfs)
            .bind(&p_terms)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

async fn seed_vehicles(db: &PgPool) -> anyhow::Result<()> {
    let existing: i64 = sqlx::query_scalar("SELECT count(*) FROM vehicles")
        .fetch_one(db)
        .await?;
    if existing > 0 {
        return Ok(());
    }
    let rows = [
        ("TRK-01 Brebes", "TRUK_REEFER", 3500.0, 4200.0),
        ("TRK-02 Malang", "TRUK_REEFER", 2500.0, 3800.0),
        ("BOX-01 Bitung", "PICKUP_BOX", 800.0, 2600.0),
        ("KPL-01 Samudra", "KAPAL_REEFER", 30000.0, 900.0),
    ];
    for (name, kind, cap, cost) in rows {
        sqlx::query(
            r#"INSERT INTO vehicles (plate_or_name, kind, capacity_kg, cost_per_km)
               VALUES ($1,$2,$3,$4) ON CONFLICT (plate_or_name) DO NOTHING"#,
        )
        .bind(name)
        .bind(kind)
        .bind(Decimal::new((cap * 100.0) as i64, 2))
        .bind(Decimal::new((cost * 100.0) as i64, 2))
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn seed_shipments(db: &PgPool, hub_id: &HashMap<String, i16>) -> anyhow::Result<()> {
    let existing: i64 = sqlx::query_scalar("SELECT count(*) FROM shipments")
        .fetch_one(db)
        .await?;
    if existing > 0 {
        return Ok(());
    }
    let mut conn = db.acquire().await?;
    insert_demo_shipments(&mut conn, hub_id).await
}

/// Six demo shipments inserted with a single multi-row statement.
async fn insert_demo_shipments(
    conn: &mut sqlx::PgConnection,
    hub_id: &HashMap<String, i16>,
) -> anyhow::Result<()> {
    let hubs: Vec<HubSeed> = serde_json::from_str(include_str!("../seeds/hubs.json"))?;
    let by_code: HashMap<&str, &HubSeed> = hubs.iter().map(|h| (h.code.as_str(), h)).collect();
    let now = chrono::Utc::now();
    let rows = [
        ("SHP-0001", "BRB", "JKT", 1i16, 2000.0),
        ("SHP-0002", "BATU", "BDJ", 3i16, 5000.0),
        ("SHP-0003", "BTL", "MKS", 4i16, 5000.0),
        ("SHP-0004", "BTG", "SUB", 5i16, 1500.0),
        ("SHP-0005", "MDN", "JKT", 7i16, 800.0),
        ("SHP-0006", "BRB", "DPS", 1i16, 1200.0),
    ];
    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "INSERT INTO shipments (ref_code, commodity_id, origin_hub_id, dest_hub_id, qty_kg, \
         cargo_value, expected_revenue_idr, departed_at, eta, route_geojson, status, risk_score) ",
    );
    qb.push_values(rows, |mut b, (ref_code, o, d, cid, qty)| {
        let ha = by_code[o];
        let hb = by_code[d];
        let route = serde_json::json!({
            "type": "LineString",
            "coordinates": [[ha.lon, ha.lat], [(ha.lon + hb.lon) / 2.0, (ha.lat + hb.lat) / 2.0], [hb.lon, hb.lat]]
        });
        b.push_bind(ref_code)
            .push_bind(cid)
            .push_bind(hub_id[o])
            .push_bind(hub_id[d])
            .push_bind(Decimal::new((qty * 100.0) as i64, 2))
            .push_bind(Decimal::new((qty * 40000.0) as i64, 2))
            .push_bind(Decimal::new((qty * 60000.0) as i64, 2))
            .push_bind(now - chrono::Duration::hours(6))
            .push_bind(now + chrono::Duration::hours(18))
            .push_bind(route)
            .push("'IN_TRANSIT'")
            .push_bind(Decimal::new(45, 1));
    });
    qb.push(" ON CONFLICT (ref_code) DO NOTHING");
    qb.build().execute(conn).await?;
    Ok(())
}

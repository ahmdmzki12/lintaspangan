use rust_decimal::Decimal;

/// Great-circle distance in kilometres.
pub fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let r = 6371.0_f64;
    let dlat = (b.0 - a.0).to_radians();
    let dlon = (b.1 - a.1).to_radians();
    let s = (dlat / 2.0).sin().powi(2)
        + a.0.to_radians().cos() * b.0.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * s.sqrt().asin()
}

/// Canonical Indonesian island grouping used to decide whether a corridor can
/// stay overland by truck or must cross water by ship/Ro-Ro.
pub fn hub_island(code: &str, lat: f64, lon: f64) -> &'static str {
    match code {
        "JKT" | "SUB" | "SMG" | "BRB" | "BATU" | "BDG" | "JOG" | "SRG" => "Jawa",
        "MDN" | "BTJ" | "PDG" | "PKU" | "PLG" | "TKG" | "DJB" | "BKS" => "Sumatera",
        "BTH" => "Kepri",
        "PGK" => "Babel",
        "DPS" => "Bali",
        "MTR" => "NTB",
        "KPG" => "NTT",
        "BDJ" | "BPN" | "PTK" | "PKY" | "TRK" => "Kalimantan",
        "MKS" | "BTG" | "BTL" | "MDC" | "PLW" | "KDI" | "GTO" | "MJU" => "Sulawesi",
        "AMQ" => "Maluku",
        "TTE" => "Maluku Utara",
        "SOQ" | "DJJ" | "MKQ" | "MKW" | "TIM" | "WMX" => "Papua",
        _ => {
            if lon < 106.0 && lat > -6.0 {
                "Sumatera"
            } else if lon <= 114.6 && lat < -5.5 {
                "Jawa"
            } else if lon <= 116.5 && lat < -7.5 {
                "Bali"
            } else if lon <= 118.9 && lat > -4.5 {
                "Kalimantan"
            } else if lon <= 125.8 {
                "Sulawesi"
            } else if lon <= 132.0 {
                "Maluku"
            } else {
                "Papua"
            }
        }
    }
}

pub fn is_inland_hub(code: &str) -> bool {
    matches!(code, "BDG" | "BRB" | "BATU" | "JOG" | "PKU" | "PKY" | "WMX")
}

pub fn same_island(a_code: &str, a: (f64, f64), b_code: &str, b: (f64, f64)) -> bool {
    hub_island(a_code, a.0, a.1) == hub_island(b_code, b.0, b.1)
}

/// Resolves the effective transport mode for a pair of hubs:
/// - Same island: stays overland (`reefer_truck` or `pickup_box`, unless explicit
///   long coastal `reefer_ship` between coastal ports >= 220 km).
/// - Cross island: automatically boards a ship (`reefer_ship` for port-to-port,
///   `multimodal` when inland truck feeder or truck-to-ship Ro-Ro is used).
pub fn resolve_leg_kind(
    requested: &str,
    a_code: &str,
    a: (f64, f64),
    b_code: &str,
    b: (f64, f64),
) -> &'static str {
    if same_island(a_code, a, b_code, b) {
        return match requested {
            "pickup_box" => "pickup_box",
            "reefer_ship"
                if !is_inland_hub(a_code)
                    && !is_inland_hub(b_code)
                    && haversine_km(a, b) >= 220.0 =>
            {
                "reefer_ship"
            }
            _ => "reefer_truck",
        };
    }

    match requested {
        "reefer_ship" if !is_inland_hub(a_code) && !is_inland_hub(b_code) => "reefer_ship",
        "auto" if !is_inland_hub(a_code) && !is_inland_hub(b_code) => "reefer_ship",
        "reefer_truck" | "pickup_box" | "auto" | "multimodal" => "multimodal",
        _ => "reefer_ship",
    }
}

/// Nearest port hub coordinates `(lat, lon)` for an inland hub so multimodal routes
/// connect overland to the port before boarding the ship.
fn feeder_port_for(code: &str) -> Option<(f64, f64)> {
    match code {
        "BDG" => Some((-6.281, 106.87)), // Jakarta / Tj. Priok
        "BRB" => Some((-6.97, 110.42)),  // Semarang / Tj. Emas
        "JOG" => Some((-6.97, 110.42)),  // Semarang / Tj. Emas
        "BATU" => Some((-7.25, 112.75)), // Surabaya / Tj. Perak
        "PKU" => Some((1.14, 104.01)),   // Selat Malaka / Batam feeder
        "PKY" => Some((-3.32, 114.59)),  // Banjarmasin / Trisakti
        "WMX" => Some((-2.6, 140.68)),   // Jayapura
        _ => None,
    }
}

/// Overland road waypoints `[lon, lat]` keeping same-island routes on land.
pub fn road_waypoints(a_code: &str, a: (f64, f64), b_code: &str, b: (f64, f64)) -> Vec<[f64; 2]> {
    if hub_island(a_code, a.0, a.1) == "Jawa" && hub_island(b_code, b.0, b.1) == "Jawa" {
        let mid_lon = (a.1 + b.1) / 2.0;
        let mid_lat = (a.0 + b.0) / 2.0 - 0.12;
        return vec![[a.1, a.0], [mid_lon, mid_lat], [b.1, b.0]];
    }
    vec![
        [a.1, a.0],
        [(a.1 + b.1) / 2.0, (a.0 + b.0) / 2.0],
        [b.1, b.0],
    ]
}

/// Integrated waypoints `[lon, lat]`: road corridor for same-island routes, or
/// feeder road + navigable sea corridor when crossing between islands.
pub fn integrated_waypoints(
    a_code: &str,
    a: (f64, f64),
    b_code: &str,
    b: (f64, f64),
    effective_leg: &str,
) -> Vec<[f64; 2]> {
    if matches!(effective_leg, "reefer_truck" | "pickup_box") {
        return road_waypoints(a_code, a, b_code, b);
    }

    let mut coords = Vec::new();
    let sea_start = if let Some(port) = feeder_port_for(a_code) {
        coords.push([a.1, a.0]);
        port
    } else {
        a
    };
    let sea_end = feeder_port_for(b_code).unwrap_or(b);
    let sea_pts = sea_lane_waypoints(sea_start, sea_end);
    for pt in sea_pts {
        if coords.last() != Some(&pt) {
            coords.push(pt);
        }
    }
    if feeder_port_for(b_code).is_some() && coords.last() != Some(&[b.1, b.0]) {
        coords.push([b.1, b.0]);
    }
    coords
}

/// Maritime corridor nodes `(lat, lon)` across Indonesian seas & straits so
/// inter-island GeoJSON routes follow navigable sea lanes instead of crossing land.
const SEA_NODES: &[(f64, f64)] = &[
    (1.8, 102.6),  // 0: Selat Malaka Selatan
    (0.9, 105.4),  // 1: Laut Natuna / Kepri
    (-2.4, 108.2), // 2: Selat Karimata
    (-5.9, 105.8), // 3: Selat Sunda
    (-5.7, 107.6), // 4: Laut Jawa Barat (Utara Jakarta)
    (-5.9, 110.5), // 5: Laut Jawa Tengah (Utara Semarang)
    (-6.4, 113.5), // 6: Laut Jawa Timur (Utara Surabaya/Madura)
    (-4.8, 118.2), // 7: Selat Makassar Selatan
    (-1.1, 118.4), // 8: Selat Makassar Tengah
    (2.1, 121.6),  // 9: Laut Sulawesi
    (-4.8, 123.6), // 10: Laut Banda Barat
    (-8.1, 116.2), // 11: Selat Lombok / Laut Bali
    (-9.3, 121.5), // 12: Laut Sawu / Flores (NTB-NTT)
    (0.4, 126.4),  // 13: Laut Maluku / Halmahera
    (-1.6, 130.5), // 14: Laut Seram / Sorong
    (-1.3, 136.5), // 15: Teluk Cenderawasih / Papua Utara
    (-6.2, 134.5), // 16: Laut Arafura (Aru-Merauke)
];

const SEA_EDGES: &[(usize, usize)] = &[
    (0, 1),
    (1, 2),
    (2, 3),
    (2, 4),
    (3, 4),
    (4, 5),
    (5, 6),
    (6, 7),
    (6, 11),
    (7, 8),
    (7, 10),
    (8, 9),
    (9, 13),
    (10, 11),
    (10, 12),
    (10, 13),
    (10, 14),
    (10, 16),
    (11, 12),
    (13, 14),
    (14, 15),
    (14, 16),
    (1, 4),
];

/// Returns GeoJSON `[lon, lat]` coordinates following Indonesian sea corridors.
pub fn sea_lane_waypoints(a: (f64, f64), b: (f64, f64)) -> Vec<[f64; 2]> {
    if haversine_km(a, b) < 220.0 {
        return vec![[a.1, a.0], [b.1, b.0]];
    }

    let nearest = |pt: (f64, f64)| -> usize {
        SEA_NODES
            .iter()
            .enumerate()
            .min_by(|(_, x), (_, y)| {
                haversine_km(pt, **x)
                    .partial_cmp(&haversine_km(pt, **y))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(idx, _)| idx)
            .unwrap_or(0)
    };

    let start = nearest(a);
    let goal = nearest(b);
    let n = SEA_NODES.len();
    let mut dist = vec![f64::INFINITY; n];
    let mut prev = vec![None::<usize>; n];
    let mut visited = vec![false; n];
    dist[start] = 0.0;

    for _ in 0..n {
        let mut u = None;
        let mut best = f64::INFINITY;
        for i in 0..n {
            if !visited[i] && dist[i] < best {
                best = dist[i];
                u = Some(i);
            }
        }
        let Some(u) = u else { break };
        if u == goal {
            break;
        }
        visited[u] = true;
        for &(x, y) in SEA_EDGES {
            let v = if x == u {
                y
            } else if y == u {
                x
            } else {
                continue;
            };
            let w = haversine_km(SEA_NODES[u], SEA_NODES[v]);
            if dist[u] + w < dist[v] {
                dist[v] = dist[u] + w;
                prev[v] = Some(u);
            }
        }
    }

    let mut path = Vec::new();
    let mut cur = Some(goal);
    while let Some(node) = cur {
        path.push(node);
        if node == start {
            break;
        }
        cur = prev[node];
    }
    path.reverse();

    let mut coords = Vec::with_capacity(path.len() + 2);
    coords.push([a.1, a.0]);
    for idx in path {
        let (lat, lon) = SEA_NODES[idx];
        if haversine_km(a, (lat, lon)) > 45.0 && haversine_km(b, (lat, lon)) > 45.0 {
            coords.push([lon, lat]);
        }
    }
    coords.push([b.1, b.0]);
    coords
}

#[derive(Debug, Clone, Copy)]
pub struct Route {
    pub distance_km: Decimal,
    pub duration_h: Decimal,
    pub transport_cost_idr: Decimal,
    pub feasible: bool,
}

/// Road fallback when OSRM is unavailable: great-circle × 1.3, 45 km/h reefer.
pub fn road_route(a: (f64, f64), b: (f64, f64), cost_per_km: Decimal) -> Route {
    road_route_speed(a, b, cost_per_km, 45)
}

pub fn road_route_speed(
    a: (f64, f64),
    b: (f64, f64),
    cost_per_km: Decimal,
    speed_kmh: i64,
) -> Route {
    let distance = haversine_km(a, b) * 1.3;
    let distance_km = Decimal::from_f64_retain(distance)
        .unwrap_or_default()
        .round_dp(2);
    let duration_h = (distance_km / Decimal::from(speed_kmh.max(1))).round_dp(2);
    let transport = (distance_km * cost_per_km).round_dp(2);
    Route {
        distance_km,
        duration_h,
        transport_cost_idr: transport,
        feasible: distance_km > Decimal::ZERO,
    }
}

/// Fallback inter-island sea crossing when no explicit `sea_lanes` row exists
/// (e.g. inland sentra hubs added after initial seed).
pub fn fallback_sea_route(
    a_code: &str,
    a: (f64, f64),
    b_code: &str,
    b: (f64, f64),
    qty_kg: Decimal,
    road_cost_per_km: Decimal,
) -> Route {
    let mut total_km = Decimal::ZERO;
    let mut total_h = Decimal::ZERO;
    let mut total_cost = Decimal::ZERO;

    let sea_start = if let Some(port) = feeder_port_for(a_code) {
        let feeder = road_route_speed(a, port, road_cost_per_km, 48);
        total_km += feeder.distance_km;
        total_h += feeder.duration_h;
        total_cost += feeder.transport_cost_idr;
        port
    } else {
        a
    };

    let sea_end = if let Some(port) = feeder_port_for(b_code) {
        let last_mile = road_route_speed(port, b, road_cost_per_km, 48);
        total_km += last_mile.distance_km;
        total_h += last_mile.duration_h;
        total_cost += last_mile.transport_cost_idr;
        port
    } else {
        b
    };

    let sea_km = haversine_km(sea_start, sea_end) * 1.25;
    let sea_nm = Decimal::from_f64_retain(sea_km / 1.852)
        .unwrap_or_default()
        .round_dp(1);
    let sea_h = (sea_nm / Decimal::from(12)).round_dp(1);
    let sea = sea_route(
        sea_nm,
        sea_h,
        Decimal::new(15, 0),
        Decimal::new(250_000, 0),
        qty_kg,
    );
    Route {
        distance_km: (total_km + sea.distance_km).round_dp(2),
        duration_h: (total_h + sea.duration_h).round_dp(2),
        transport_cost_idr: (total_cost + sea.transport_cost_idr).round_dp(2),
        feasible: sea.feasible,
    }
}

pub fn sea_route(
    distance_nm: Decimal,
    duration_h: Decimal,
    rate_per_kg_nm: Decimal,
    port_fee_idr: Decimal,
    qty_kg: Decimal,
) -> Route {
    let distance_km = (distance_nm * Decimal::new(1852, 3)).round_dp(2);
    let transport = (distance_nm * rate_per_kg_nm * qty_kg + port_fee_idr).round_dp(2);
    Route {
        distance_km,
        duration_h: duration_h.round_dp(2),
        transport_cost_idr: transport,
        feasible: distance_nm > Decimal::ZERO && duration_h > Decimal::ZERO,
    }
}

/// Optional OSRM `/route` lookup. A missing or dead OSRM must never block the
/// run: callers fall back to `road_route`.
pub async fn osrm_route(
    base_url: &str,
    a: (f64, f64),
    b: (f64, f64),
) -> anyhow::Result<(Decimal, Decimal)> {
    let url = format!(
        "{}/route/v1/driving/{},{};{},{}?overview=false",
        base_url.trim_end_matches('/'),
        a.1,
        a.0,
        b.1,
        b.0
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()?;
    let body: serde_json::Value = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let route = body
        .get("routes")
        .and_then(|v| v.as_array())
        .and_then(|v| v.first())
        .ok_or_else(|| anyhow::anyhow!("OSRM tanpa rute"))?;
    let metres = route
        .get("distance")
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| anyhow::anyhow!("OSRM distance kosong"))?;
    let seconds = route
        .get("duration")
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| anyhow::anyhow!("OSRM duration kosong"))?;
    Ok((
        Decimal::from_f64_retain(metres / 1000.0)
            .unwrap_or_default()
            .round_dp(2),
        Decimal::from_f64_retain(seconds / 3600.0)
            .unwrap_or_default()
            .round_dp(2),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn jakarta_surabaya_road_is_plausible() {
        let route = road_route((-6.2, 106.8), (-7.2, 112.7), dec!(4200));
        assert!(route.distance_km > dec!(700));
        assert!(route.distance_km < dec!(950));
        assert!(route.feasible);
        assert!(route.duration_h > Decimal::ZERO);
    }

    #[test]
    fn sea_lane_cost_includes_port_fee() {
        let route = sea_route(dec!(500), dec!(40), dec!(15), dec!(250000), dec!(2000));
        assert_eq!(route.distance_km, dec!(926.00));
        assert_eq!(route.duration_h, dec!(40.00));
        assert_eq!(route.transport_cost_idr, dec!(15250000.00));
        assert!(route.feasible);
    }

    #[test]
    fn zero_length_route_is_not_feasible() {
        let route = road_route((-6.2, 106.8), (-6.2, 106.8), dec!(4200));
        assert!(!route.feasible);
    }

    #[test]
    fn same_island_auto_uses_truck_and_cross_island_boards_ship() {
        assert_eq!(
            resolve_leg_kind("auto", "JKT", (-6.281, 106.87), "SUB", (-7.25, 112.75)),
            "reefer_truck"
        );
        assert_eq!(
            resolve_leg_kind("auto", "BDG", (-6.92, 107.62), "SUB", (-7.25, 112.75)),
            "reefer_truck"
        );
        assert_eq!(
            resolve_leg_kind("auto", "SUB", (-7.25, 112.75), "MKS", (-5.14, 119.42)),
            "reefer_ship"
        );
        assert_eq!(
            resolve_leg_kind(
                "reefer_truck",
                "SUB",
                (-7.25, 112.75),
                "MKS",
                (-5.14, 119.42)
            ),
            "multimodal"
        );
        assert_eq!(
            resolve_leg_kind("auto", "BDG", (-6.92, 107.62), "MKS", (-5.14, 119.42)),
            "multimodal"
        );
    }
}

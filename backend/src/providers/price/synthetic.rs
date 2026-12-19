use rand::Rng;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rust_decimal::Decimal;

/// Deterministic per-city factor in [0.85, 1.25], seeded by commodity+hub so
/// snapshots stay stable across runs (PRD §6.2).
pub fn city_factor(commodity_id: i16, hub_code: &str) -> Decimal {
    let mut seed = 2026u64;
    for b in hub_code.bytes() {
        seed = seed.wrapping_mul(31).wrapping_add(b as u64);
    }
    seed = seed.wrapping_mul(131).wrapping_add(commodity_id as u64);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let f: f64 = rng.gen_range(0.85..=1.25);
    Decimal::try_from(f).unwrap_or(Decimal::ONE)
}

pub fn synthetic_price(
    reference_price_per_kg: Decimal,
    commodity_id: i16,
    hub_code: &str,
) -> Decimal {
    (reference_price_per_kg * city_factor(commodity_id, hub_code)).round_dp(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn factor_is_deterministic_and_bounded() {
        for hub in ["JKT", "SUB", "MKS", "BDJ", "DPS", "AMQ"] {
            let a = city_factor(1, hub);
            let b = city_factor(1, hub);
            assert_eq!(a, b);
            assert!(
                a >= dec!(0.85) && a <= dec!(1.25),
                "factor out of band: {a}"
            );
        }
    }

    #[test]
    fn price_scales_reference() {
        let p = synthetic_price(dec!(60000), 1, "JKT");
        assert!(p >= dec!(51000) && p <= dec!(75000));
    }
}

use rust_decimal::Decimal;

/// Traditional-market comparator (PRD §7.3): the nearest market pays a thin
/// spot price and gives no cold-chain premium. Kept pure so the API can return
/// the same arithmetic the UI used to mirror in the browser.
const TRADITIONAL_MARKET_FACTOR: Decimal = Decimal::from_parts(7, 0, 0, false, 1); // 0.7
const TRADITIONAL_MARKET_QUALITY: Decimal = Decimal::from_parts(85, 0, 0, false, 2); // 0.85

#[derive(Debug, Clone)]
pub struct MarketQuote {
    pub hub_code: String,
    pub city: String,
    pub price_per_kg: Decimal,
}

#[derive(Debug, Clone)]
pub struct TraditionalBaseline {
    pub hub_code: String,
    pub city: String,
    pub price_per_kg: Decimal,
    pub net_margin_idr: Decimal,
}

/// Net margin if the load is sold at the nearest traditional market instead of
/// being shipped through the cold chain.
pub fn traditional_baseline(
    qty_kg: Decimal,
    cost_per_kg: Decimal,
    handling_per_kg: Decimal,
    nearest: &MarketQuote,
) -> TraditionalBaseline {
    let price = (nearest.price_per_kg * TRADITIONAL_MARKET_FACTOR).round_dp(2);
    let revenue = (qty_kg * price * TRADITIONAL_MARKET_QUALITY).round_dp(2);
    let cogs = (qty_kg * cost_per_kg).round_dp(2);
    let handling = (qty_kg * handling_per_kg).round_dp(2);
    TraditionalBaseline {
        hub_code: nearest.hub_code.clone(),
        city: nearest.city.clone(),
        price_per_kg: price,
        net_margin_idr: (revenue - cogs - handling).round_dp(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn baseline_uses_thin_spot_price_and_no_cold_premium() {
        let nearest = MarketQuote {
            hub_code: "BRB".into(),
            city: "Brebes".into(),
            price_per_kg: dec!(10000),
        };
        let baseline = traditional_baseline(dec!(1000), dec!(4000), dec!(300), &nearest);
        assert_eq!(baseline.price_per_kg, dec!(7000.00));
        // 1000 × 7000 × 0.85 − 1000 × 4000 − 1000 × 300
        assert_eq!(baseline.net_margin_idr, dec!(1650000.00));
    }

    #[test]
    fn baseline_can_be_negative() {
        let nearest = MarketQuote {
            hub_code: "SUB".into(),
            city: "Surabaya".into(),
            price_per_kg: dec!(5000),
        };
        let baseline = traditional_baseline(dec!(2000), dec!(4000), dec!(300), &nearest);
        assert_eq!(baseline.net_margin_idr, dec!(-2650000.00));
    }
}

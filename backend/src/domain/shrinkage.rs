use rust_decimal::Decimal;

/// Weight that arrives after linear shrinkage over the transit duration.
/// qty_arrive = Q * (1 - shrink_rate_per_h * d), clamped at 0.
pub fn qty_arrive_kg(qty_kg: Decimal, shrink_rate_per_h: Decimal, duration_h: Decimal) -> Decimal {
    let retained = Decimal::ONE - shrink_rate_per_h * duration_h;
    let retained = if retained < Decimal::ZERO {
        Decimal::ZERO
    } else {
        retained
    };
    qty_kg * retained
}

pub fn shrinkage_kg(qty_kg: Decimal, qty_arrive_kg: Decimal) -> Decimal {
    let loss = qty_kg - qty_arrive_kg;
    if loss < Decimal::ZERO {
        Decimal::ZERO
    } else {
        loss
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn two_tonnes_truck_five_hours() {
        // 2000 kg, 0.2%/h, 5.8 h → retains 98.84%
        let arrive = qty_arrive_kg(dec!(2000), dec!(0.002), dec!(5.8));
        assert_eq!(arrive, dec!(1976.8));
        assert_eq!(shrinkage_kg(dec!(2000), arrive), dec!(23.2));
    }

    #[test]
    fn long_trip_clamps_at_zero() {
        let arrive = qty_arrive_kg(dec!(100), dec!(0.02), dec!(60));
        assert_eq!(arrive, dec!(0));
        assert_eq!(shrinkage_kg(dec!(100), arrive), dec!(100));
    }

    #[test]
    fn zero_duration_preserves_weight() {
        assert_eq!(qty_arrive_kg(dec!(500), dec!(0.01), dec!(0)), dec!(500));
    }
}

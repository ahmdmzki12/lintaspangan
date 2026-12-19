use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;

/// Round to 2 decimal places (rupiah), half-up.
pub fn idr(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Clamp a decimal into [min, max].
pub fn clamp(v: Decimal, min: Decimal, max: Decimal) -> Decimal {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn rounds_half_up() {
        assert_eq!(idr(dec!(1.234)), dec!(1.23));
        assert_eq!(idr(dec!(1.235)), dec!(1.24));
        assert_eq!(idr(dec!(-1.235)), dec!(-1.24));
    }

    #[test]
    fn clamps() {
        assert_eq!(clamp(dec!(5), dec!(0), dec!(1)), dec!(1));
        assert_eq!(clamp(dec!(-1), dec!(0), dec!(1)), dec!(0));
        assert_eq!(clamp(dec!(0.5), dec!(0), dec!(1)), dec!(0.5));
    }
}

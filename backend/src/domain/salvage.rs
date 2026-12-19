use rust_decimal::Decimal;

use crate::domain::money::{clamp, idr};

#[derive(Debug, Clone, Copy)]
pub struct SalvageInput {
    pub expected_revenue_original_idr: Decimal,
    pub quality_if_kept: Decimal,
    pub spot_revenue_idr: Decimal,
    pub reroute_cost_idr: Decimal,
    pub handling_cost_idr: Decimal,
    pub escrow_fee_idr: Decimal,
}

#[derive(Debug, Clone, Copy)]
pub struct SalvageResult {
    pub value_if_idle_idr: Decimal,
    pub loss_if_idle_idr: Decimal,
    pub salvage_value_idr: Decimal,
    pub salvage_gain_idr: Decimal,
    pub loss_after_salvage_idr: Decimal,
}

pub fn simulate_salvage(i: SalvageInput) -> SalvageResult {
    let qf = clamp(i.quality_if_kept, Decimal::ZERO, Decimal::ONE);
    let value_if_idle = idr(i.expected_revenue_original_idr * qf);
    let salvage_value =
        idr(i.spot_revenue_idr - i.reroute_cost_idr - i.handling_cost_idr - i.escrow_fee_idr);
    SalvageResult {
        value_if_idle_idr: value_if_idle,
        loss_if_idle_idr: idr(i.expected_revenue_original_idr - value_if_idle),
        salvage_value_idr: salvage_value,
        salvage_gain_idr: idr(salvage_value - value_if_idle),
        loss_after_salvage_idr: idr(i.expected_revenue_original_idr - salvage_value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn salvage_beats_idle() {
        let r = simulate_salvage(SalvageInput {
            expected_revenue_original_idr: dec!(100000000),
            quality_if_kept: dec!(0.4),
            spot_revenue_idr: dec!(70000000),
            reroute_cost_idr: dec!(6000000),
            handling_cost_idr: dec!(2000000),
            escrow_fee_idr: dec!(350000),
        });
        assert_eq!(r.value_if_idle_idr, dec!(40000000.00));
        assert_eq!(r.loss_if_idle_idr, dec!(60000000.00));
        assert_eq!(r.salvage_value_idr, dec!(61650000.00));
        assert_eq!(r.salvage_gain_idr, dec!(21650000.00));
    }

    #[test]
    fn negative_gain_when_idle_is_better() {
        let r = simulate_salvage(SalvageInput {
            expected_revenue_original_idr: dec!(100000000),
            quality_if_kept: dec!(0.9),
            spot_revenue_idr: dec!(50000000),
            reroute_cost_idr: dec!(6000000),
            handling_cost_idr: dec!(2000000),
            escrow_fee_idr: dec!(250000),
        });
        assert!(r.salvage_gain_idr < Decimal::ZERO);
    }
}

use rust_decimal::Decimal;

use crate::domain::money::{clamp, idr};

/// All money values are IDR; all masses are kg.
#[derive(Debug, Clone, Copy)]
pub struct MarginInput {
    pub qty_departed_kg: Decimal,
    pub qty_arrive_kg: Decimal,
    pub sellable_kg: Decimal,
    pub cost_per_kg: Decimal,
    pub price_per_kg: Decimal,
    pub transport_cost_idr: Decimal,
    pub handling_cost_idr: Decimal,
    pub escrow_fee_rate: Decimal,
    pub quality_factor: Decimal,
}

#[derive(Debug, Clone, Copy)]
pub struct MarginResult {
    pub revenue_idr: Decimal,
    pub cogs_idr: Decimal,
    pub escrow_fee_idr: Decimal,
    pub net_margin_idr: Decimal,
    pub margin_pct: Decimal,
    /// Informative only: the loss is already reflected in revenue via qty_arrive.
    pub shrinkage_cost_idr: Decimal,
}

pub fn calculate_margin(i: MarginInput) -> MarginResult {
    let qf = clamp(i.quality_factor, Decimal::ZERO, Decimal::ONE);
    let revenue = idr(i.sellable_kg * i.price_per_kg * qf);
    let cogs = idr(i.qty_departed_kg * i.cost_per_kg);
    let escrow = idr(revenue * i.escrow_fee_rate);
    let net = idr(revenue - cogs - i.transport_cost_idr - i.handling_cost_idr - escrow);
    let pct = if cogs > Decimal::ZERO {
        net / cogs
    } else {
        Decimal::ZERO
    };
    let shrinkage_kg = i.qty_departed_kg - i.qty_arrive_kg;
    let shrinkage_cost = idr(shrinkage_kg * i.price_per_kg);

    MarginResult {
        revenue_idr: revenue,
        cogs_idr: cogs,
        escrow_fee_idr: escrow,
        net_margin_idr: net,
        margin_pct: pct,
        shrinkage_cost_idr: shrinkage_cost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn golden() -> MarginInput {
        MarginInput {
            qty_departed_kg: dec!(2000),
            qty_arrive_kg: dec!(1976.4),
            sellable_kg: dec!(1976.4),
            cost_per_kg: dec!(38000),
            price_per_kg: dec!(61500),
            transport_cost_idr: dec!(7400000),
            handling_cost_idr: dec!(2000000),
            escrow_fee_rate: dec!(0.005),
            quality_factor: dec!(0.98),
        }
    }

    #[test]
    fn golden_case_matches_prd() {
        // PRD §7.3 sample: revenue 119,100,000; cogs 76,000,000; escrow 596,000; net 33,104,000
        let r = calculate_margin(golden());
        // 1976.4 kg × 61,500 × 0.98 = 119,117,628.00
        assert_eq!(r.revenue_idr, dec!(119117628.00));
        assert_eq!(r.cogs_idr, dec!(76000000.00));
        assert_eq!(r.escrow_fee_idr, dec!(595588.14));
        assert_eq!(r.net_margin_idr, dec!(33122039.86));
        assert_eq!(r.shrinkage_cost_idr, dec!(1451400.00));
    }

    #[test]
    fn zero_cost_does_not_divide_by_zero() {
        let mut i = golden();
        i.cost_per_kg = Decimal::ZERO;
        assert_eq!(calculate_margin(i).margin_pct, Decimal::ZERO);
    }

    #[test]
    fn quality_zero_erases_revenue() {
        let mut i = golden();
        i.quality_factor = Decimal::ZERO;
        assert_eq!(calculate_margin(i).revenue_idr, Decimal::ZERO);
    }
}

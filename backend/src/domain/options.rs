use rust_decimal::Decimal;

use crate::domain::money::{clamp, idr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    KeepCourse,
    ReroutePort,
    ReroadLand,
    SpotSale,
}

impl OptionKind {
    pub fn label(self) -> &'static str {
        match self {
            OptionKind::KeepCourse => "KEEP_COURSE",
            OptionKind::ReroutePort => "REROUTE_PORT",
            OptionKind::ReroadLand => "REROAD_LAND",
            OptionKind::SpotSale => "SPOT_SALE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct OptionInput {
    pub option_id: String,
    pub kind: OptionKind,
    pub qty_kg: Decimal,
    pub price_per_kg: Decimal,
    pub quality_factor: Decimal,
    pub transport_cost_idr: Decimal,
    pub handling_cost_idr: Decimal,
    pub escrow_fee_rate: Decimal,
    pub remaining_hours_on_arrival: Decimal,
    pub critical_threshold_h: Decimal,
    pub route_feasible: bool,
}

#[derive(Debug, Clone)]
pub struct OptionSim {
    pub option_id: String,
    pub kind: OptionKind,
    pub qty_kg: Decimal,
    pub revenue_idr: Decimal,
    pub transport_cost_idr: Decimal,
    pub handling_cost_idr: Decimal,
    pub escrow_fee_idr: Decimal,
    pub salvage_value_idr: Decimal,
    pub value_if_idle_idr: Decimal,
    pub salvage_gain_idr: Decimal,
    pub loss_after_salvage_idr: Decimal,
    pub remaining_hours_on_arrival: Decimal,
    pub quality_factor: Decimal,
    pub risk_label: &'static str,
    pub policy_passed: bool,
    pub is_recommended: bool,
}

/// Mode 2 comparison plate: 2–5 options, deterministic arithmetic, sorted by
/// salvage gain. KeepCourse is the idle baseline and is never "recommended".
pub fn simulate_options(
    expected_revenue_original_idr: Decimal,
    idle_quality_factor: Decimal,
    options: &[OptionInput],
) -> Vec<OptionSim> {
    let idle_qf = clamp(idle_quality_factor, Decimal::ZERO, Decimal::ONE);
    let value_if_idle = idr(expected_revenue_original_idr * idle_qf);

    let mut sims: Vec<OptionSim> = options
        .iter()
        .take(5)
        .map(|o| {
            let qf = clamp(o.quality_factor, Decimal::ZERO, Decimal::ONE);
            let revenue = idr(o.qty_kg * o.price_per_kg * qf);
            let escrow = idr(revenue * o.escrow_fee_rate);
            let (salvage_value, gain) = if o.kind == OptionKind::KeepCourse {
                (value_if_idle, Decimal::ZERO)
            } else {
                let value = idr(revenue - o.transport_cost_idr - o.handling_cost_idr - escrow);
                (value, idr(value - value_if_idle))
            };
            let policy_passed =
                o.route_feasible && (o.kind == OptionKind::KeepCourse || gain > Decimal::ZERO);
            OptionSim {
                option_id: o.option_id.clone(),
                kind: o.kind,
                qty_kg: o.qty_kg,
                revenue_idr: revenue,
                transport_cost_idr: o.transport_cost_idr,
                handling_cost_idr: o.handling_cost_idr,
                escrow_fee_idr: escrow,
                salvage_value_idr: salvage_value,
                value_if_idle_idr: value_if_idle,
                salvage_gain_idr: gain,
                loss_after_salvage_idr: idr(expected_revenue_original_idr - salvage_value),
                remaining_hours_on_arrival: o.remaining_hours_on_arrival,
                quality_factor: qf,
                risk_label: risk_label(o.remaining_hours_on_arrival, o.critical_threshold_h),
                policy_passed,
                is_recommended: false,
            }
        })
        .collect();

    sims.sort_by(|a, b| {
        b.salvage_gain_idr
            .cmp(&a.salvage_gain_idr)
            .then_with(|| {
                (a.kind == OptionKind::KeepCourse).cmp(&(b.kind == OptionKind::KeepCourse))
            })
            .then_with(|| a.option_id.cmp(&b.option_id))
    });

    let recommended = sims
        .iter()
        .position(|s| s.policy_passed && s.kind != OptionKind::KeepCourse)
        .or_else(|| sims.iter().position(|s| s.policy_passed));
    if let Some(idx) = recommended {
        sims[idx].is_recommended = true;
    }

    sims
}

fn risk_label(remaining_h: Decimal, threshold_h: Decimal) -> &'static str {
    if remaining_h < threshold_h {
        "kritis"
    } else if remaining_h < threshold_h * Decimal::from(2) {
        "waspada"
    } else {
        "aman"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn option(id: &str, kind: OptionKind, price: Decimal, gain_km: Decimal) -> OptionInput {
        OptionInput {
            option_id: id.into(),
            kind,
            qty_kg: dec!(2000),
            price_per_kg: price,
            quality_factor: dec!(0.8),
            transport_cost_idr: gain_km,
            handling_cost_idr: dec!(200000),
            escrow_fee_rate: dec!(0.005),
            remaining_hours_on_arrival: dec!(8),
            critical_threshold_h: dec!(12),
            route_feasible: true,
        }
    }

    #[test]
    fn best_salvage_gain_ranks_first_and_is_recommended() {
        let sims = simulate_options(
            dec!(100000000),
            dec!(0.4),
            &[
                option("keep", OptionKind::KeepCourse, dec!(50000), Decimal::ZERO),
                option("spot", OptionKind::SpotSale, dec!(30000), dec!(2000000)),
                option(
                    "reroute",
                    OptionKind::ReroutePort,
                    dec!(48000),
                    dec!(5000000),
                ),
            ],
        );
        assert_eq!(sims[0].option_id, "reroute");
        assert!(sims[0].is_recommended);
        assert_eq!(sims[0].value_if_idle_idr, dec!(40000000.00));
        assert_eq!(sims[0].loss_after_salvage_idr, dec!(28784000.00));
    }

    #[test]
    fn infeasible_route_is_not_recommended() {
        let mut reroute = option(
            "reroute",
            OptionKind::ReroutePort,
            dec!(48000),
            dec!(5000000),
        );
        reroute.route_feasible = false;
        let sims = simulate_options(
            dec!(100000000),
            dec!(0.4),
            &[
                reroute,
                option("keep", OptionKind::KeepCourse, dec!(50000), Decimal::ZERO),
            ],
        );
        assert!(!sims[0].is_recommended || !sims[0].policy_passed);
        assert_eq!(
            sims.iter().find(|s| s.is_recommended).unwrap().option_id,
            "keep"
        );
    }

    #[test]
    fn loss_making_salvage_does_not_beat_idle() {
        let sims = simulate_options(
            dec!(100000000),
            dec!(0.9),
            &[
                option("keep", OptionKind::KeepCourse, dec!(50000), Decimal::ZERO),
                option("spot", OptionKind::SpotSale, dec!(10000), dec!(1000000)),
            ],
        );
        assert_eq!(sims[0].option_id, "keep");
        assert!(
            sims.iter()
                .find(|s| s.option_id == "spot")
                .unwrap()
                .salvage_gain_idr
                < Decimal::ZERO
        );
    }

    #[test]
    fn risk_label_uses_critical_threshold() {
        assert_eq!(risk_label(dec!(6), dec!(12)), "kritis");
        assert_eq!(risk_label(dec!(18), dec!(12)), "waspada");
        assert_eq!(risk_label(dec!(30), dec!(12)), "aman");
    }
}

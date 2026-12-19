use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::agent::state_machine::ArbitrageMode;

pub const FRESH_PRICE_HOURS: Decimal = Decimal::from_parts(6, 0, 0, false, 0);
pub const STALE_PRICE_HOURS: Decimal = Decimal::from_parts(72, 0, 0, false, 0);
pub const MIN_ARRIVAL_SHELF_HOURS: Decimal = Decimal::from_parts(12, 0, 0, false, 0);
pub const BUYER_CAPACITY_PASS_PCT: Decimal = Decimal::from_parts(60, 0, 0, false, 0);
pub const BUYER_CAPACITY_PARTIAL_PCT: Decimal = Decimal::from_parts(30, 0, 0, false, 0);
pub const TRANSACTION_ESCALATION_IDR: Decimal = Decimal::from_parts(250_000_000, 0, 0, false, 0);
pub const PRICE_ANOMALY_PCT: Decimal = Decimal::from_parts(40, 0, 0, false, 0);
pub const CONCENTRATION_PCT: Decimal = Decimal::from_parts(80, 0, 0, false, 0);
pub const MAX_TOOL_CALLS: u32 = 25;
pub const MAX_REPLANS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyCode {
    P1,
    P2,
    P3,
    P4,
    P5,
    P6,
    P7,
    P8,
    P9,
    P10,
    P11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyAction {
    Drop,
    MarkPartial,
    NeedsSeniorApproval,
    FlagAnomaly,
    LowConfidence,
    SyntheticFallback,
    SplitAllocation,
    FailRun,
    RetryArguments,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyFinding {
    pub code: PolicyCode,
    pub action: PolicyAction,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityVerdict {
    Pass,
    Partial,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    Stale,
    Synthetic,
}

/// Everything POLICY_CHECK may inspect. `None` means the rule does not apply to
/// this run (for example a Mode 1 run has no salvage gain).
#[derive(Debug, Clone)]
pub struct PolicyInput {
    pub mode: ArbitrageMode,
    pub arrival_shelf_h: Option<Decimal>,
    pub min_arrival_shelf_h: Option<Decimal>,
    pub sellable_kg: Option<Decimal>,
    pub volume_kg: Option<Decimal>,
    pub salvage_gain_idr: Option<Decimal>,
    pub transaction_value_idr: Decimal,
    pub route_feasible: bool,
    /// Signed deviation from the reference price, in percent (e.g. -44.2).
    pub price_deviation_pct: Option<Decimal>,
    pub price_age_hours: Decimal,
    pub single_buyer_share_pct: Decimal,
    pub hub_active: bool,
    pub tool_calls: u32,
    pub replans: u32,
    pub args_valid: bool,
}

pub fn buyer_capacity(sellable_kg: Decimal, volume_kg: Decimal) -> CapacityVerdict {
    if volume_kg <= Decimal::ZERO
        || sellable_kg >= volume_kg * BUYER_CAPACITY_PASS_PCT / Decimal::ONE_HUNDRED
    {
        CapacityVerdict::Pass
    } else if sellable_kg >= volume_kg * BUYER_CAPACITY_PARTIAL_PCT / Decimal::ONE_HUNDRED {
        CapacityVerdict::Partial
    } else {
        CapacityVerdict::Reject
    }
}

pub fn price_freshness(age_hours: Decimal) -> Freshness {
    if age_hours <= FRESH_PRICE_HOURS {
        Freshness::Fresh
    } else if age_hours <= STALE_PRICE_HOURS {
        Freshness::Stale
    } else {
        Freshness::Synthetic
    }
}

pub fn is_price_anomaly(deviation_pct: Decimal) -> bool {
    deviation_pct.abs() > PRICE_ANOMALY_PCT
}

pub fn needs_senior_approval(value_idr: Decimal) -> bool {
    value_idr > TRANSACTION_ESCALATION_IDR
}

pub fn needs_split(single_buyer_share_pct: Decimal) -> bool {
    single_buyer_share_pct > CONCENTRATION_PCT
}

/// P1–P11 from PRD §5.5, in order. The caller persists each finding and applies
/// its action; this function is pure and deterministic.
pub fn evaluate_policies(input: &PolicyInput) -> Vec<PolicyFinding> {
    use PolicyAction::*;
    let mut out = Vec::new();

    // P1 — remaining shelf life on arrival.
    if let (Some(shelf), Some(min)) = (input.arrival_shelf_h, input.min_arrival_shelf_h) {
        if shelf < min {
            out.push(PolicyFinding {
                code: PolicyCode::P1,
                action: Drop,
                detail: format!("sisa umur tiba {shelf} jam < minimum {min} jam"),
            });
        }
    }

    // P2 — buyer capacity (Mode 1 only).
    if input.mode == ArbitrageMode::PreDispatch {
        if let (Some(sellable), Some(volume)) = (input.sellable_kg, input.volume_kg) {
            match buyer_capacity(sellable, volume) {
                CapacityVerdict::Pass => {}
                CapacityVerdict::Partial => out.push(PolicyFinding {
                    code: PolicyCode::P2,
                    action: MarkPartial,
                    detail: format!(
                        "kapasitas pembeli {sellable} kg < 60% dari {volume} kg; tandai sebagian"
                    ),
                }),
                CapacityVerdict::Reject => out.push(PolicyFinding {
                    code: PolicyCode::P2,
                    action: Drop,
                    detail: format!("kapasitas pembeli {sellable} kg < 30% dari {volume} kg"),
                }),
            }
        }
    }

    // P3 — salvage must beat doing nothing (Mode 2 only).
    if input.mode == ArbitrageMode::InTransitRescue {
        if let Some(gain) = input.salvage_gain_idr {
            if gain <= Decimal::ZERO {
                out.push(PolicyFinding {
                    code: PolicyCode::P3,
                    action: Drop,
                    detail: format!("salvage_gain {gain} <= 0; biarkan berjalan"),
                });
            }
        }
    }

    // P4 — transaction ceiling.
    if needs_senior_approval(input.transaction_value_idr) {
        out.push(PolicyFinding {
            code: PolicyCode::P4,
            action: NeedsSeniorApproval,
            detail: format!(
                "nilai transaksi {} > batas {}",
                input.transaction_value_idr, TRANSACTION_ESCALATION_IDR
            ),
        });
    }

    // P5 — route feasibility.
    if !input.route_feasible {
        out.push(PolicyFinding {
            code: PolicyCode::P5,
            action: Drop,
            detail: "rute tidak layak (NoRoute / durasi melebihi batas)".into(),
        });
    }

    // P6 — abnormal price.
    if let Some(dev) = input.price_deviation_pct {
        if is_price_anomaly(dev) {
            out.push(PolicyFinding {
                code: PolicyCode::P6,
                action: FlagAnomaly,
                detail: format!("harga menyimpang {dev}% dari acuan; butuh konfirmasi"),
            });
        }
    }

    // P7 — price age.
    match price_freshness(input.price_age_hours) {
        Freshness::Fresh => {}
        Freshness::Stale => out.push(PolicyFinding {
            code: PolicyCode::P7,
            action: LowConfidence,
            detail: format!(
                "harga berumur {} jam (> 6 jam); keyakinan rendah",
                input.price_age_hours
            ),
        }),
        Freshness::Synthetic => out.push(PolicyFinding {
            code: PolicyCode::P7,
            action: SyntheticFallback,
            detail: format!(
                "harga berumur {} jam (> 72 jam); jatuh ke SyntheticRef",
                input.price_age_hours
            ),
        }),
    }

    // P8 — buyer concentration.
    if needs_split(input.single_buyer_share_pct) {
        out.push(PolicyFinding {
            code: PolicyCode::P8,
            action: SplitAllocation,
            detail: format!(
                "{}% volume ke satu pembeli; pecah alokasi",
                input.single_buyer_share_pct
            ),
        });
    }

    // P9 — hub must be open.
    if !input.hub_active {
        out.push(PolicyFinding {
            code: PolicyCode::P9,
            action: Drop,
            detail: "hub berstatus HUB_CLOSED".into(),
        });
    }

    // P10 — iteration ceiling.
    if input.tool_calls > MAX_TOOL_CALLS || input.replans > MAX_REPLANS {
        out.push(PolicyFinding {
            code: PolicyCode::P10,
            action: FailRun,
            detail: format!(
                "{} tool call / {} replan melebihi batas",
                input.tool_calls, input.replans
            ),
        });
    }

    // P11 — schema-invalid agent arguments.
    if !input.args_valid {
        out.push(PolicyFinding {
            code: PolicyCode::P11,
            action: RetryArguments,
            detail: "argumen di luar skema; retry <= 2".into(),
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn base() -> PolicyInput {
        PolicyInput {
            mode: ArbitrageMode::PreDispatch,
            arrival_shelf_h: Some(dec!(30)),
            min_arrival_shelf_h: Some(dec!(12)),
            sellable_kg: Some(dec!(2000)),
            volume_kg: Some(dec!(2000)),
            salvage_gain_idr: None,
            transaction_value_idr: dec!(100_000_000),
            route_feasible: true,
            price_deviation_pct: Some(dec!(4)),
            price_age_hours: dec!(1),
            single_buyer_share_pct: dec!(50),
            hub_active: true,
            tool_calls: 4,
            replans: 0,
            args_valid: true,
        }
    }

    fn codes(input: &PolicyInput) -> Vec<PolicyCode> {
        evaluate_policies(input)
            .into_iter()
            .map(|f| f.code)
            .collect()
    }

    #[test]
    fn healthy_candidate_has_no_findings() {
        assert!(evaluate_policies(&base()).is_empty());
    }

    #[test]
    fn p1_drops_only_below_minimum() {
        let mut input = base();
        input.arrival_shelf_h = Some(dec!(11.99));
        assert_eq!(codes(&input), vec![PolicyCode::P1]);
        input.arrival_shelf_h = Some(dec!(12));
        assert!(evaluate_policies(&input).is_empty());
    }

    #[test]
    fn p2_partial_and_reject_bands() {
        let mut input = base();
        input.sellable_kg = Some(dec!(1199));
        assert_eq!(
            buyer_capacity(dec!(1199), dec!(2000)),
            CapacityVerdict::Partial
        );
        input.sellable_kg = Some(dec!(599));
        assert_eq!(
            buyer_capacity(dec!(599), dec!(2000)),
            CapacityVerdict::Reject
        );
        let findings = evaluate_policies(&input);
        assert_eq!(findings[0].action, PolicyAction::Drop);
    }

    #[test]
    fn p3_only_applies_in_transit() {
        let mut input = base();
        input.mode = ArbitrageMode::PreDispatch;
        input.salvage_gain_idr = Some(dec!(-1));
        assert!(!codes(&input).contains(&PolicyCode::P3));
        input.mode = ArbitrageMode::InTransitRescue;
        assert_eq!(codes(&input), vec![PolicyCode::P3]);
    }

    #[test]
    fn p4_boundary_is_inclusive() {
        assert!(!needs_senior_approval(dec!(250_000_000)));
        assert!(needs_senior_approval(dec!(250_000_001)));
    }

    #[test]
    fn p5_and_p9_drop_candidates() {
        let mut input = base();
        input.route_feasible = false;
        input.hub_active = false;
        assert_eq!(codes(&input), vec![PolicyCode::P5, PolicyCode::P9]);
    }

    #[test]
    fn p6_flags_above_forty_percent_either_direction() {
        let mut input = base();
        input.price_deviation_pct = Some(dec!(40.01));
        assert_eq!(codes(&input), vec![PolicyCode::P6]);
        input.price_deviation_pct = Some(dec!(-40.01));
        assert_eq!(codes(&input), vec![PolicyCode::P6]);
        input.price_deviation_pct = Some(dec!(40));
        assert!(evaluate_policies(&input).is_empty());
    }

    #[test]
    fn p7_fresh_stale_synthetic_bands() {
        assert_eq!(price_freshness(dec!(6)), Freshness::Fresh);
        assert_eq!(price_freshness(dec!(6.01)), Freshness::Stale);
        assert_eq!(price_freshness(dec!(72)), Freshness::Stale);
        assert_eq!(price_freshness(dec!(72.01)), Freshness::Synthetic);

        let mut input = base();
        input.price_age_hours = dec!(10);
        assert_eq!(
            evaluate_policies(&input)[0].action,
            PolicyAction::LowConfidence
        );
        input.price_age_hours = dec!(80);
        assert_eq!(
            evaluate_policies(&input)[0].action,
            PolicyAction::SyntheticFallback
        );
    }

    #[test]
    fn p8_splits_above_eighty_percent() {
        assert!(!needs_split(dec!(80)));
        assert!(needs_split(dec!(80.01)));
    }

    #[test]
    fn p10_fails_on_either_ceiling() {
        let mut input = base();
        input.tool_calls = 26;
        assert_eq!(codes(&input), vec![PolicyCode::P10]);
        input.tool_calls = 25;
        input.replans = 4;
        assert_eq!(codes(&input), vec![PolicyCode::P10]);
    }

    #[test]
    fn p11_retries_invalid_arguments() {
        let mut input = base();
        input.args_valid = false;
        let findings = evaluate_policies(&input);
        assert_eq!(findings[0].code, PolicyCode::P11);
        assert_eq!(findings[0].action, PolicyAction::RetryArguments);
    }
}

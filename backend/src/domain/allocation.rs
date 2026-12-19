use rust_decimal::Decimal;

use crate::agent::policy::{evaluate_policies, PolicyAction, PolicyFinding, PolicyInput};
use crate::agent::state_machine::ArbitrageMode;
use crate::domain::margin::{calculate_margin, MarginInput, MarginResult};
use crate::domain::shelf_life::{quality_factor, remaining_hours, TempSegment};
use crate::domain::shrinkage::qty_arrive_kg;

#[derive(Debug, Clone)]
pub struct BaseInput {
    pub qty_departed_kg: Decimal,
    pub cost_per_kg: Decimal,
    pub escrow_fee_rate: Decimal,
    pub min_arrival_shelf_h: Decimal,
    pub max_transit_h: Option<Decimal>,
    pub price_age_hours: Decimal,
}

#[derive(Debug, Clone)]
pub struct CandidateInput {
    pub hub_code: String,
    pub city: String,
    pub price_per_kg: Decimal,
    pub price_deviation_pct: Option<Decimal>,
    pub transport_cost_idr: Decimal,
    pub handling_cost_idr: Decimal,
    pub shrink_rate_per_h: Decimal,
    pub shelf_life_ref_h: Decimal,
    pub q10: Decimal,
    pub ref_temp_c: Decimal,
    pub transit_temp_c: Decimal,
    pub quality_full_h: Decimal,
    /// Sea-lane duration or OSRM ETA. `None` derives 45 km/h from distance.
    pub duration_h: Option<Decimal>,
    /// Cold-storage capacity the buyers at this hub can absorb.
    pub buyer_sellable_kg: Decimal,
    /// Great-circle / sea-lane distance; kept for the map and audit trail.
    pub distance_km: Decimal,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub hub_code: String,
    pub city: String,
    pub duration_h: Decimal,
    pub distance_km: Decimal,
    pub qty_arrive_kg: Decimal,
    pub sellable_kg: Decimal,
    pub arrival_shelf_h: Decimal,
    pub quality_factor: Decimal,
    pub margin: MarginResult,
    pub feasible: bool,
    pub findings: Vec<PolicyFinding>,
    pub rank: Option<usize>,
}

pub struct Ranked {
    pub candidates: Vec<Candidate>,
    pub top: Vec<Candidate>,
}

/// Deterministic Mode 1 ranking: shrink → shelf life → quality → policy → margin.
/// Never sorts on f64 and never lets the LLM supply the arithmetic.
pub fn rank_candidates(base: &BaseInput, inputs: &[CandidateInput]) -> Ranked {
    let mut candidates: Vec<Candidate> = inputs.iter().map(|input| evaluate(base, input)).collect();

    // Feasible first, then net margin descending; hub code breaks ties deterministically.
    candidates.sort_by(|a, b| {
        b.feasible
            .cmp(&a.feasible)
            .then_with(|| b.margin.net_margin_idr.cmp(&a.margin.net_margin_idr))
            .then_with(|| a.hub_code.cmp(&b.hub_code))
    });

    let mut rank = 0usize;
    for c in candidates.iter_mut().filter(|c| c.feasible) {
        rank += 1;
        c.rank = Some(rank);
    }

    let top = candidates
        .iter()
        .filter(|c| c.feasible)
        .take(3)
        .cloned()
        .collect();

    Ranked { candidates, top }
}

fn evaluate(base: &BaseInput, input: &CandidateInput) -> Candidate {
    let duration_h = input
        .duration_h
        .unwrap_or_else(|| input.distance_km / Decimal::from(45)); // 45 km/jam reefer average
    let qty_arrive = qty_arrive_kg(base.qty_departed_kg, input.shrink_rate_per_h, duration_h);
    let sellable = qty_arrive.min(input.buyer_sellable_kg);

    let segments = [TempSegment {
        duration_h,
        temp_c: input.transit_temp_c,
    }];
    let arrival_shelf = remaining_hours(
        input.shelf_life_ref_h,
        input.q10,
        input.ref_temp_c,
        &segments,
    );
    let quality = quality_factor(arrival_shelf, input.quality_full_h);

    let margin = calculate_margin(MarginInput {
        qty_departed_kg: base.qty_departed_kg,
        qty_arrive_kg: qty_arrive,
        sellable_kg: sellable,
        cost_per_kg: base.cost_per_kg,
        price_per_kg: input.price_per_kg,
        transport_cost_idr: input.transport_cost_idr,
        handling_cost_idr: input.handling_cost_idr,
        escrow_fee_rate: base.escrow_fee_rate,
        quality_factor: quality,
    });

    let route_ok = base
        .max_transit_h
        .map(|max| duration_h <= max)
        .unwrap_or(true);

    let findings = evaluate_policies(&PolicyInput {
        mode: ArbitrageMode::PreDispatch,
        arrival_shelf_h: Some(arrival_shelf),
        min_arrival_shelf_h: Some(base.min_arrival_shelf_h),
        sellable_kg: Some(sellable),
        volume_kg: Some(base.qty_departed_kg),
        salvage_gain_idr: None,
        transaction_value_idr: margin.revenue_idr,
        route_feasible: route_ok,
        price_deviation_pct: input.price_deviation_pct,
        price_age_hours: base.price_age_hours,
        single_buyer_share_pct: Decimal::ZERO,
        hub_active: true,
        tool_calls: 0,
        replans: 0,
        args_valid: true,
    });

    // A shipment that loses money is never a recommendation: the owner would
    // rather not send it. This mirrors the browser preview's feasibility rule
    // so the ranked list never surfaces a negative net margin as rank #1.
    let margin_ok = margin.net_margin_idr > Decimal::ZERO;
    let feasible = margin_ok
        && !findings
            .iter()
            .any(|f| matches!(f.action, PolicyAction::Drop | PolicyAction::FailRun));

    Candidate {
        hub_code: input.hub_code.clone(),
        city: input.city.clone(),
        duration_h,
        distance_km: input.distance_km,
        qty_arrive_kg: qty_arrive,
        sellable_kg: sellable,
        arrival_shelf_h: arrival_shelf,
        quality_factor: quality,
        margin,
        feasible,
        findings,
        rank: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn base() -> BaseInput {
        BaseInput {
            qty_departed_kg: dec!(2000),
            cost_per_kg: dec!(38000),
            escrow_fee_rate: dec!(0.005),
            min_arrival_shelf_h: dec!(12),
            max_transit_h: Some(dec!(72)),
            price_age_hours: dec!(2),
        }
    }

    fn candidate(code: &str, price: Decimal, km: Decimal, shelf: Decimal) -> CandidateInput {
        CandidateInput {
            hub_code: code.into(),
            city: code.into(),
            price_per_kg: price,
            price_deviation_pct: Some(dec!(3)),
            transport_cost_idr: dec!(1_000_000),
            handling_cost_idr: dec!(200_000),
            shrink_rate_per_h: dec!(0.002),
            shelf_life_ref_h: shelf,
            q10: dec!(2),
            ref_temp_c: dec!(4),
            transit_temp_c: dec!(6),
            quality_full_h: dec!(48),
            buyer_sellable_kg: dec!(2500),
            distance_km: km,
            duration_h: None,
        }
    }

    #[test]
    fn higher_net_margin_ranks_first() {
        let ranked = rank_candidates(
            &base(),
            &[
                candidate("MKS", dec!(65000), dec!(300), dec!(72)),
                candidate("BPN", dec!(73000), dec!(500), dec!(72)),
                candidate("SUB", dec!(61000), dec!(200), dec!(72)),
            ],
        );
        assert_eq!(ranked.top[0].hub_code, "BPN");
        assert_eq!(ranked.top[0].rank, Some(1));
        assert_eq!(ranked.top[1].hub_code, "MKS");
        assert_eq!(ranked.top[2].hub_code, "SUB");
    }

    #[test]
    fn shelf_life_policy_drops_short_candidates() {
        // 24 h shelf, 8 °C: warm segment burns 2.3 reference hours per real hour.
        let ranked = rank_candidates(
            &base(),
            &[candidate("JKT", dec!(70000), dec!(900), dec!(24))],
        );
        let c = &ranked.candidates[0];
        assert!(!c.feasible);
        assert!(c.findings.iter().any(|f| f.action == PolicyAction::Drop));
        assert!(ranked.top.is_empty());
    }

    #[test]
    fn partial_buyer_capacity_keeps_candidate_with_warning() {
        // Price high enough that selling 45% of the volume still nets a profit,
        // so the test isolates the partial-capacity policy from the margin rule.
        let mut input = candidate("SBY", dec!(90000), dec!(100), dec!(72));
        input.buyer_sellable_kg = dec!(900); // 45% of 2000 kg
        let ranked = rank_candidates(&base(), &[input]);
        let c = &ranked.candidates[0];
        assert!(c.feasible);
        assert!(c
            .findings
            .iter()
            .any(|f| f.action == PolicyAction::MarkPartial));
        assert_eq!(c.sellable_kg, dec!(900));
    }

    #[test]
    fn negative_margin_is_not_ranked() {
        // Selling below cost never becomes a destination recommendation, even
        // if it passes the shelf-life and route policies.
        let ranked = rank_candidates(
            &base(),
            &[candidate("LOSS", dec!(30000), dec!(100), dec!(72))],
        );
        assert!(ranked.top.is_empty());
        assert!(ranked.candidates[0].rank.is_none());
        assert!(ranked.candidates[0].margin.net_margin_idr <= Decimal::ZERO);
    }

    #[test]
    fn policy_findings_do_not_replace_arithmetic() {
        let ranked = rank_candidates(
            &base(),
            &[candidate("DPS", dec!(60000), dec!(150), dec!(72))],
        );
        let c = &ranked.candidates[0];
        // 2000 kg, 0.2%/h, 3.333... h → still positive arrival.
        assert!(c.qty_arrive_kg < dec!(2000));
        assert!(c.margin.net_margin_idr > Decimal::ZERO);
    }
}

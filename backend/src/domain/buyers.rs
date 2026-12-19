use rust_decimal::Decimal;

use crate::domain::money::clamp;

/// Weights are configuration, not LLM input; they mirror PRD §5.3 T4.
#[derive(Debug, Clone, Copy)]
pub struct BuyerWeights {
    pub capacity: Decimal,
    pub price_factor: Decimal,
    pub reliability: Decimal,
    pub cold_storage: Decimal,
    pub terms: Decimal,
}

impl Default for BuyerWeights {
    fn default() -> Self {
        Self {
            capacity: Decimal::new(40, 2),
            price_factor: Decimal::new(25, 2),
            reliability: Decimal::new(20, 2),
            cold_storage: Decimal::new(10, 2),
            terms: Decimal::new(5, 2),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BuyerInput {
    pub buyer_id: String,
    pub name: String,
    pub hub_code: String,
    pub accepts_commodity_class: bool,
    pub has_cold_storage: bool,
    pub is_active: bool,
    pub min_qty_kg: Decimal,
    pub max_qty_kg: Decimal,
    /// Relative price versus the hub reference, e.g. 1.03 = 3% premium.
    pub price_factor: Decimal,
    pub reliability: Decimal,
    pub cold_storage_fit: Decimal,
    pub terms_fit: Decimal,
}

#[derive(Debug, Clone)]
pub struct RankedBuyer {
    pub buyer_id: String,
    pub name: String,
    pub hub_code: String,
    pub alloc_kg: Decimal,
    pub match_score: Decimal,
}

#[derive(Debug, Clone)]
pub struct BuyerAllocation {
    pub buyers: Vec<RankedBuyer>,
    pub sellable_kg: Decimal,
    pub unsold_kg: Decimal,
}

/// Hard filters first (P8 class, cold chain, active, minimum order), then the
/// weighted match score, then greedy allocation capped at 80% per buyer.
/// Pure and deterministic: the same inputs always produce the same order.
pub fn rank_wholesale_buyers(
    qty_arrive_kg: Decimal,
    requires_cold_chain: bool,
    buyers: &[BuyerInput],
    weights: BuyerWeights,
    per_hub_limit: usize,
) -> BuyerAllocation {
    if qty_arrive_kg <= Decimal::ZERO {
        return BuyerAllocation {
            buyers: Vec::new(),
            sellable_kg: Decimal::ZERO,
            unsold_kg: Decimal::ZERO,
        };
    }

    let eligible: Vec<&BuyerInput> = buyers
        .iter()
        .filter(|b| b.is_active)
        .filter(|b| b.accepts_commodity_class)
        .filter(|b| !requires_cold_chain || b.has_cold_storage)
        .filter(|b| b.min_qty_kg <= qty_arrive_kg)
        .filter(|b| b.max_qty_kg > Decimal::ZERO)
        .collect();

    let max_factor = eligible
        .iter()
        .map(|b| b.price_factor)
        .max()
        .unwrap_or(Decimal::ONE);

    let mut scored: Vec<(Decimal, &BuyerInput)> = eligible
        .into_iter()
        .map(|b| {
            let capacity_fit = clamp(b.max_qty_kg / qty_arrive_kg, Decimal::ZERO, Decimal::ONE);
            let price_norm = if max_factor > Decimal::ZERO {
                clamp(b.price_factor / max_factor, Decimal::ZERO, Decimal::ONE)
            } else {
                Decimal::ONE
            };
            let score = weights.capacity * capacity_fit
                + weights.price_factor * price_norm
                + weights.reliability * clamp(b.reliability, Decimal::ZERO, Decimal::ONE)
                + weights.cold_storage * clamp(b.cold_storage_fit, Decimal::ZERO, Decimal::ONE)
                + weights.terms * clamp(b.terms_fit, Decimal::ZERO, Decimal::ONE);
            (clamp(score, Decimal::ZERO, Decimal::ONE), b)
        })
        .collect();

    // Highest score first, buyer id breaks ties so runs are reproducible.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.buyer_id.cmp(&b.1.buyer_id)));

    let per_buyer_cap = qty_arrive_kg * Decimal::new(80, 2);
    let mut remaining = qty_arrive_kg;
    let mut per_hub: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut allocated = Vec::new();

    for (score, buyer) in scored {
        if remaining <= Decimal::ZERO {
            break;
        }
        let used = per_hub.entry(buyer.hub_code.as_str()).or_insert(0);
        if *used >= per_hub_limit {
            continue;
        }
        let alloc = remaining.min(buyer.max_qty_kg).min(per_buyer_cap);
        if alloc <= Decimal::ZERO {
            continue;
        }
        *used += 1;
        remaining -= alloc;
        allocated.push(RankedBuyer {
            buyer_id: buyer.buyer_id.clone(),
            name: buyer.name.clone(),
            hub_code: buyer.hub_code.clone(),
            alloc_kg: alloc,
            match_score: score,
        });
    }

    BuyerAllocation {
        buyers: allocated,
        sellable_kg: qty_arrive_kg - remaining,
        unsold_kg: remaining,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn buyer(id: &str, hub: &str, max: Decimal, factor: Decimal) -> BuyerInput {
        BuyerInput {
            buyer_id: id.into(),
            name: id.into(),
            hub_code: hub.into(),
            accepts_commodity_class: true,
            has_cold_storage: true,
            is_active: true,
            min_qty_kg: dec!(100),
            max_qty_kg: max,
            price_factor: factor,
            reliability: dec!(0.9),
            cold_storage_fit: dec!(0.9),
            terms_fit: dec!(0.8),
        }
    }

    #[test]
    fn hard_filters_remove_inactive_class_and_cold_mismatch() {
        let mut inactive = buyer("B", "SUB", dec!(2000), dec!(1));
        inactive.is_active = false;
        let mut wrong_class = buyer("C", "SUB", dec!(2000), dec!(1));
        wrong_class.accepts_commodity_class = false;
        let mut no_cold = buyer("D", "SUB", dec!(2000), dec!(1));
        no_cold.has_cold_storage = false;

        let out = rank_wholesale_buyers(
            dec!(1000),
            true,
            &[
                buyer("A", "SUB", dec!(2000), dec!(1)),
                inactive,
                wrong_class,
                no_cold,
            ],
            BuyerWeights::default(),
            8,
        );
        assert_eq!(out.buyers.len(), 1);
        assert_eq!(out.buyers[0].buyer_id, "A");
    }

    #[test]
    fn higher_match_score_gets_allocated_first() {
        let out = rank_wholesale_buyers(
            dec!(1000),
            false,
            &[
                buyer("LOW", "SUB", dec!(1000), dec!(0.90)),
                buyer("HIGH", "SUB", dec!(1000), dec!(1.10)),
                buyer("MID", "SUB", dec!(1000), dec!(1.00)),
            ],
            BuyerWeights::default(),
            8,
        );
        assert_eq!(out.buyers[0].buyer_id, "HIGH");
        assert_eq!(out.buyers[0].alloc_kg, dec!(800));
        assert_eq!(out.buyers[1].buyer_id, "MID");
        assert_eq!(out.buyers[1].alloc_kg, dec!(200));
        assert_eq!(out.sellable_kg, dec!(1000));
        assert_eq!(out.unsold_kg, Decimal::ZERO);
    }

    #[test]
    fn concentration_cap_and_unsold_are_reported() {
        let out = rank_wholesale_buyers(
            dec!(1000),
            false,
            &[buyer("ONLY", "SUB", dec!(5000), dec!(1))],
            BuyerWeights::default(),
            8,
        );
        assert_eq!(out.sellable_kg, dec!(800));
        assert_eq!(out.unsold_kg, dec!(200));
        assert_eq!(out.buyers[0].alloc_kg, dec!(800));
    }

    #[test]
    fn per_hub_limit_is_respected() {
        let out = rank_wholesale_buyers(
            dec!(1000),
            false,
            &[
                buyer("A1", "SUB", dec!(400), dec!(1.1)),
                buyer("A2", "SUB", dec!(400), dec!(1.05)),
                buyer("A3", "SUB", dec!(400), dec!(1.0)),
            ],
            BuyerWeights::default(),
            2,
        );
        assert_eq!(out.buyers.len(), 2);
        assert_eq!(out.sellable_kg, dec!(800));
    }

    #[test]
    fn empty_or_zero_volume_stays_empty() {
        let out = rank_wholesale_buyers(
            Decimal::ZERO,
            false,
            &[buyer("A", "SUB", dec!(1000), dec!(1))],
            BuyerWeights::default(),
            8,
        );
        assert!(out.buyers.is_empty());
        assert_eq!(out.unsold_kg, Decimal::ZERO);
    }
}

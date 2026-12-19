use rust_decimal::Decimal;
use rust_decimal::MathematicalOps;

use crate::domain::money::clamp;

/// One temperature segment of the journey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempSegment {
    pub duration_h: Decimal,
    pub temp_c: Decimal,
}

/// Simplified Q10 decay: each hour at T burns Q10^((T - T_ref)/10) reference hours.
pub fn remaining_hours(
    shelf_life_ref_h: Decimal,
    q10: Decimal,
    ref_temp_c: Decimal,
    segments: &[TempSegment],
) -> Decimal {
    let mut used = Decimal::ZERO;
    for seg in segments {
        let exponent = (seg.temp_c - ref_temp_c) / Decimal::from(10);
        let factor = q10.powd(exponent);
        used += seg.duration_h * factor;
    }
    let remaining = shelf_life_ref_h - used;
    if remaining < Decimal::ZERO {
        Decimal::ZERO
    } else {
        remaining
    }
}

/// Quality factor in [0, 1] relative to the commodity's full-quality window.
pub fn quality_factor(remaining_h: Decimal, q_full_h: Decimal) -> Decimal {
    if q_full_h <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    clamp(remaining_h / q_full_h, Decimal::ZERO, Decimal::ONE)
}

/// T7 output: shelf life now, projected on ETA, and the critical flag.
/// `is_critical` is decided here in Rust, never by the LLM.
#[derive(Debug, Clone, Copy)]
pub struct ShelfLifeResult {
    pub remaining_hours_now: Decimal,
    pub remaining_hours_on_eta: Decimal,
    pub quality_factor_on_eta: Decimal,
    pub is_critical: bool,
}

pub fn compute_shelf_life(
    shelf_life_ref_h: Decimal,
    q10: Decimal,
    ref_temp_c: Decimal,
    elapsed_segments: &[TempSegment],
    eta_segments: &[TempSegment],
    quality_full_h: Decimal,
    critical_threshold_h: Decimal,
) -> ShelfLifeResult {
    let now = remaining_hours(shelf_life_ref_h, q10, ref_temp_c, elapsed_segments);
    let on_eta = remaining_hours(shelf_life_ref_h, q10, ref_temp_c, eta_segments);
    ShelfLifeResult {
        remaining_hours_now: now,
        remaining_hours_on_eta: on_eta,
        quality_factor_on_eta: quality_factor(on_eta, quality_full_h),
        is_critical: on_eta < critical_threshold_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn reefer_at_reference_temp_consumes_one_to_one() {
        let segs = [TempSegment {
            duration_h: dec!(10),
            temp_c: dec!(4),
        }];
        let r = remaining_hours(dec!(72), dec!(2), dec!(4), &segs);
        assert_eq!(r, dec!(62));
    }

    #[test]
    fn warmer_segment_decays_faster() {
        let segs = [TempSegment {
            duration_h: dec!(4),
            temp_c: dec!(14),
        }];
        // Q10 = 2, +10°C → factor 2 → 8 reference hours for 4 real hours
        let r = remaining_hours(dec!(72), dec!(2), dec!(4), &segs);
        assert_eq!(r, dec!(64));
    }

    #[test]
    fn quality_is_clamped() {
        assert_eq!(quality_factor(dec!(100), dec!(48)), dec!(1));
        assert_eq!(quality_factor(dec!(-5), dec!(48)), dec!(0));
        assert_eq!(quality_factor(dec!(24), dec!(48)), dec!(0.5));
    }

    #[test]
    fn exhausted_shelf_life_is_zero() {
        let segs = [TempSegment {
            duration_h: dec!(100),
            temp_c: dec!(4),
        }];
        assert_eq!(remaining_hours(dec!(72), dec!(2), dec!(4), &segs), dec!(0));
    }

    #[test]
    fn eta_projection_sets_critical_flag() {
        let elapsed = [TempSegment {
            duration_h: dec!(10),
            temp_c: dec!(4),
        }];
        let eta = [
            TempSegment {
                duration_h: dec!(10),
                temp_c: dec!(4),
            },
            TempSegment {
                duration_h: dec!(20),
                temp_c: dec!(14),
            },
        ];
        // ETA burns 10 + 40 = 50 reference hours, leaving 22 of 72.
        let r = compute_shelf_life(
            dec!(72),
            dec!(2),
            dec!(4),
            &elapsed,
            &eta,
            dec!(48),
            dec!(24),
        );
        assert_eq!(r.remaining_hours_now, dec!(62));
        assert_eq!(r.remaining_hours_on_eta, dec!(22));
        assert!(r.quality_factor_on_eta > dec!(0.45));
        assert!(r.quality_factor_on_eta < dec!(0.46));
        assert!(r.is_critical);
    }

    #[test]
    fn calm_eta_is_not_critical() {
        let eta = [TempSegment {
            duration_h: dec!(8),
            temp_c: dec!(4),
        }];
        let r = compute_shelf_life(dec!(72), dec!(2), dec!(4), &[], &eta, dec!(48), dec!(24));
        assert_eq!(r.remaining_hours_on_eta, dec!(64));
        assert!(!r.is_critical);
        assert_eq!(r.quality_factor_on_eta, Decimal::ONE);
    }
}

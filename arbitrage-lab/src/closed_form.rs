//! Closed-form candidate generation for smooth two-leg constant-product routes.
//!
//! This module is deliberately a *seed generator*, not an execution quote.
//! The returned amount is always re-evaluated by the exact integer venue
//! adapters and the normal optimizer admission gates. It is not used for
//! DLMM, CLMM, DAMM v2, Token-2022-capped fees, or piecewise fee schedules.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstantProductLeg {
    pub reserve_in: u128,
    pub reserve_out: u128,
    /// Proportional input fee numerator, in `fee_denominator` units.
    pub input_fee_numerator: u128,
    /// Proportional output fee numerator, in `fee_denominator` units.
    pub output_fee_numerator: u128,
    pub fee_denominator: u128,
}

impl ConstantProductLeg {
    fn effective_gamma(self) -> Option<f64> {
        if self.reserve_in == 0
            || self.reserve_out == 0
            || self.fee_denominator == 0
            || self.input_fee_numerator >= self.fee_denominator
            || self.output_fee_numerator >= self.fee_denominator
        {
            return None;
        }
        let d = self.fee_denominator as f64;
        let input = (self.fee_denominator - self.input_fee_numerator) as f64 / d;
        let output = (self.fee_denominator - self.output_fee_numerator) as f64 / d;
        let gamma = input * output;
        (gamma.is_finite() && gamma > 0.0).then_some(gamma)
    }
}

/// Approximate stationary point for a two-pool A->B->A constant-product cycle.
///
/// Formula uses the exact continuous CP model with proportional fee factors:
/// `q* = (sqrt(rin1*rout1*rin2*rout2*g1*g2/R) - rin1*rin2)
///       / (g1*rin2 + g1*g2*rout1)`.
///
/// `flash_fee_sf` is Kamino's U68F60 reserve fee parameter. Floating point is
/// used only to seed a candidate; the caller must exact-quote and refine it.
/// Returns `None` for invalid/unsupported inputs, disabled flash loans, or a
/// non-positive stationary point.
pub fn two_leg_cpmm_candidate(
    first: ConstantProductLeg,
    second: ConstantProductLeg,
    flash_fee_sf: u64,
    lo_raw: u128,
    hi_raw: u128,
) -> Option<u128> {
    if lo_raw == 0 || hi_raw < lo_raw || flash_fee_sf == u64::MAX {
        return None;
    }
    // f64 cannot represent every integer above 2^53. Since this is only a
    // seed (not an authoritative quote), decline to seed when reserve or
    // bound values exceed the exact-integer range instead of returning a
    // potentially materially displaced candidate. The integer optimizer
    // still searches the full permitted interval without this hint.
    const MAX_EXACT_F64_INTEGER: u128 = 1u128 << 53;
    if [first.reserve_in, first.reserve_out, second.reserve_in, second.reserve_out, lo_raw, hi_raw]
        .into_iter()
        .any(|v| v > MAX_EXACT_F64_INTEGER)
    {
        return None;
    }
    let g1 = first.effective_gamma()?;
    let g2 = second.effective_gamma()?;
    let scale = (1u128 << 60) as f64;
    let flash_rate = flash_fee_sf as f64 / scale;
    let repayment_factor = 1.0 + flash_rate;
    if !repayment_factor.is_finite() || repayment_factor <= 0.0 {
        return None;
    }

    let rin1 = first.reserve_in as f64;
    let rout1 = first.reserve_out as f64;
    let rin2 = second.reserve_in as f64;
    let rout2 = second.reserve_out as f64;

    // Rescale all reserve magnitudes by a common power of two before
    // multiplying. This preserves the stationary point while avoiding
    // unnecessary intermediate overflow in the floating-point seed.
    let max_reserve = rin1.max(rout1).max(rin2).max(rout2);
    if !max_reserve.is_finite() || max_reserve <= 0.0 {
        return None;
    }
    let exponent = max_reserve.log2().floor();
    let factor = 2.0f64.powf(exponent);
    let a = rin1 / factor;
    let b = rout1 / factor;
    let c = rin2 / factor;
    let d = rout2 / factor;

    let radicand = (a * b * c * d * g1 * g2 / repayment_factor).max(0.0);
    let numerator = radicand.sqrt() * factor * factor - rin1 * rin2;
    let denominator = g1 * rin2 + g1 * g2 * rout1;
    if !numerator.is_finite() || !denominator.is_finite() || denominator <= 0.0 {
        return None;
    }
    let q = numerator / denominator;
    if !q.is_finite() || q <= 0.0 || q > hi_raw as f64 {
        return None;
    }
    let candidate = q.floor() as u128;
    Some(candidate.clamp(lo_raw, hi_raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpmm_candidate_is_inside_bounds_and_positive() {
        let leg = |reserve_in, reserve_out| ConstantProductLeg {
            reserve_in,
            reserve_out,
            input_fee_numerator: 3_000,
            output_fee_numerator: 0,
            fee_denominator: 1_000_000,
        };
        let candidate = two_leg_cpmm_candidate(
            leg(10_000_000, 5_000_000),
            leg(5_000_000, 10_200_000),
            0,
            1,
            100_000,
        )
        .expect("mispriced CP cycle should have a stationary point");
        assert!((1..=100_000).contains(&candidate));
    }

    #[test]
    fn seed_is_skipped_when_raw_amounts_exceed_f64_exact_integer_range() {
        let leg = |reserve_in, reserve_out| ConstantProductLeg {
            reserve_in,
            reserve_out,
            input_fee_numerator: 3_000,
            output_fee_numerator: 0,
            fee_denominator: 1_000_000,
        };
        assert!(two_leg_cpmm_candidate(
            leg((1u128 << 53) + 1, 5_000_000),
            leg(5_000_000, 10_200_000),
            0,
            1,
            100_000,
        ).is_none());
        assert!(two_leg_cpmm_candidate(
            leg(10_000_000, 5_000_000),
            leg(5_000_000, 10_200_000),
            0,
            1,
            (1u128 << 53) + 1,
        ).is_none());
    }

    #[test]
    fn equal_price_cycle_has_no_positive_stationary_point() {
        let leg = |reserve_in, reserve_out| ConstantProductLeg {
            reserve_in,
            reserve_out,
            input_fee_numerator: 3_000,
            output_fee_numerator: 0,
            fee_denominator: 1_000_000,
        };
        assert!(two_leg_cpmm_candidate(
            leg(10_000_000, 5_000_000),
            leg(5_000_000, 10_000_000),
            0,
            1,
            100_000,
        )
        .is_none());
    }

    #[test]
    fn higher_kamino_fee_reduces_the_continuous_optimal_borrow_seed() {
        let leg = |reserve_in, reserve_out| ConstantProductLeg {
            reserve_in,
            reserve_out,
            input_fee_numerator: 2_500,
            output_fee_numerator: 0,
            fee_denominator: 1_000_000,
        };
        let first = leg(10_000_000, 5_000_000);
        let second = leg(5_000_000, 10_200_000);
        let free = two_leg_cpmm_candidate(first, second, 0, 1, 100_000).unwrap();
        // U68F60 representation of 0.001% (1e-5), for a deterministic
        // sizing test only; live callers pass the selected reserve's value.
        let kamino_fee_sf = 11_529_215_046_068;
        let charged = two_leg_cpmm_candidate(first, second, kamino_fee_sf, 1, 100_000).unwrap();
        assert!(charged < free);
    }
}

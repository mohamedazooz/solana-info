//! Venue adapters implementing `ExactRoute` for the pure crate.
//!
//! Quote math is ported (integer-only, overflow-safe U256 helpers) from the
//! verified `live-probe` implementations:
//! - DLMM: existing multi-bin engine (`dlmm.rs`) via `optimize::cycle_quote`.
//! - DAMM v2: raw-sqrt-price quote in `live-probe/src/decode.rs`
//!   (`A = L/S`, `B = L*S/2^128`; NOT Q64.64).
//! - Raydium CLMM: active-range-only quote in `live-probe/src/raydium.rs`;
//!   beyond the next tick sqrt price this adapter returns `None`
//!   (fail-closed) instead of extrapolating without tick-array liquidity.
//! - Raydium CPMM: net-vault `swap_base_input` quote (pending fees
//!   subtracted before quoting; trade fee ceil, sub-splits floor).
//!
//! Boundaries returned here are in the route-input (borrow) units of the
//! first leg. Account decoding/fetching stays in `live-probe`.

use std::collections::BTreeMap;

use crate::borrow_optimizer::ExactRoute;
use crate::closed_form::{two_leg_cpmm_candidate, ConstantProductLeg};
use crate::dlmm::{BinState, LbPairParams};
use crate::math::{
    bin_price_q64, dlmm_fee_amount, dlmm_pro_sqrt_price_q64, dlmm_swap_in_bin, dlmm_total_fee_rate,
    dlmm_variable_fee_rate, t22_gross_up_amount, DLMM_MAX_FEE_RATE, FEE_DENOMINATOR,
};
use crate::optimize::cycle_quote;
use crate::policy::ceil_div_u128;

// ---------------------------------------------------------------------------
// Overflow-safe 256-bit helpers (ported from live-probe/src/decode.rs).
// ---------------------------------------------------------------------------

fn mul_u128_to_u256(a: u128, b: u128) -> (u128, u128) {
    let a_lo = a & 0xffff_ffff_ffff_ffff;
    let a_hi = a >> 64;
    let b_lo = b & 0xffff_ffff_ffff_ffff;
    let b_hi = b >> 64;
    let p0 = a_lo * b_lo;
    let p1 = a_lo * b_hi;
    let p2 = a_hi * b_lo;
    let p3 = a_hi * b_hi;
    let mid = (p0 >> 64) + (p1 & 0xffff_ffff_ffff_ffff) + (p2 & 0xffff_ffff_ffff_ffff);
    let lo = (p0 & 0xffff_ffff_ffff_ffff) | (mid << 64);
    let hi = p3 + (p1 >> 64) + (p2 >> 64) + (mid >> 64);
    (hi, lo)
}

fn mul_shift_r64(a: u128, b: u128) -> Option<u128> {
    let (hi, lo) = mul_u128_to_u256(a, b);
    if hi >= (1u128 << 64) {
        return None;
    }
    Some((hi << 64) | (lo >> 64))
}

fn div_u256_by_u128(hi: u128, lo: u128, d: u128) -> Option<u128> {
    if d == 0 || hi >= d {
        return None;
    }
    let mut rem = hi;
    let mut q = 0u128;
    for i in (0..128).rev() {
        let bit = (lo >> i) & 1;
        let carry = rem >> 127;
        rem = (rem << 1) | bit;
        if carry != 0 || rem >= d {
            rem = rem.wrapping_sub(d);
            q |= 1u128 << i;
        }
    }
    Some(q)
}

fn mul_div_u128(a: u128, b: u128, d: u128) -> Option<u128> {
    let (hi, lo) = mul_u128_to_u256(a, b);
    div_u256_by_u128(hi, lo, d)
}

/// `ceil(a * b / d)` overflow-safe in U256.
fn mul_div_ceil_u128(a: u128, b: u128, d: u128) -> Option<u128> {
    if d == 0 {
        return None;
    }
    let (hi, lo) = mul_u128_to_u256(a, b);
    // Add (d - 1) to the 256-bit product.
    let (lo2, carry) = lo.overflowing_add(d - 1);
    let hi2 = hi.saturating_add(u128::from(carry));
    if carry && hi2 == hi {
        return None; // true product overflowed 256 bits
    }
    div_u256_by_u128(hi2, lo2, d)
}

fn shift_l64_div(a: u128, d: u128) -> Option<u128> {
    div_u256_by_u128(a >> 64, a << 64, d)
}

fn mul_shift_r128(a: u128, b: u128) -> Option<u128> {
    let (hi, _lo) = mul_u128_to_u256(a, b);
    Some(hi)
}

fn shift_l128_div(a: u128, d: u128) -> Option<u128> {
    div_u256_by_u128(a, 0, d)
}

/// Gross input that yields at least `net_in` after a fee-on-input at
/// `rate_1e9` (fee = ceil(gross * rate / 1e9)). U256-safe; the `+1` makes
/// the floored division a ceiling within one raw unit (boundary-grade).
fn gross_from_net_fee_on_input(net_in: u128, rate_1e9: u128) -> Option<u128> {
    if rate_1e9 >= FEE_DENOMINATOR {
        return None;
    }
    let denom = FEE_DENOMINATOR - rate_1e9;
    mul_div_u128(net_in, FEE_DENOMINATOR, denom).map(|q| q.saturating_add(1))
}

fn ceil_div_u128_checked(n: u128, d: u128) -> Option<u128> {
    if d == 0 {
        None
    } else {
        Some(ceil_div_u128(n, d))
    }
}

// ---------------------------------------------------------------------------
// Meteora DLMM two-pool cycle route (forward boundary inputs in borrow units)
// ---------------------------------------------------------------------------

/// Two-pool DLMM cycle X→Y→X (or Y→X→Y).
///
/// DIRECTION PRECONDITION: both pools must share the SAME token
/// orientation (`token_x`/`token_y` are the same pair of mints in the
/// same order). `forward_is_x_to_y` describes leg 1 relative to the
/// forward pool's X/Y; leg 2 is quoted with the INVERSE direction on
/// the backward pool (`cycle_quote`). `LbPairParams` carries no mint
/// ids, so orientation cannot be validated here. Differing pool
/// orientation is NOT supported by this route: swapping which pool is
/// forward/backward does not correct it (both leg directions are
/// derived from the single `forward_is_x_to_y` bool), so callers must
/// normalize orientation before constructing it or not use this route.
/// The live `LivePool::quote` path is immune: it dispatches on the
/// actual input mint and errors on mismatch.
pub struct DlmmCycleRoute<'a> {
    pub fwd_params: &'a LbPairParams,
    pub fwd_bins: &'a BTreeMap<i32, BinState>,
    pub bwd_params: &'a LbPairParams,
    pub bwd_bins: &'a BTreeMap<i32, BinState>,
    pub forward_is_x_to_y: bool,
    pub now: i64,
    pub max_bins: usize,
}

impl ExactRoute for DlmmCycleRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let c = cycle_quote(
            self.fwd_params,
            self.fwd_bins,
            self.bwd_params,
            self.bwd_bins,
            amount_in_raw,
            self.forward_is_x_to_y,
            self.now,
            self.max_bins,
        )?;
        if c.final_amount_raw == 0 {
            None
        } else {
            Some(c.final_amount_raw)
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        dlmm_forward_boundaries(
            self.fwd_params,
            self.fwd_bins,
            self.forward_is_x_to_y,
            self.now,
        )
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        None // probed by the optimizer (two-leg feasibility is conjunctive)
    }
}

/// Cumulative forward-leg inputs that exactly exhaust each consecutive DLMM
/// bin. Per-bin inverse uses a bounded doubling+binary search with the fee
/// rate at the snapshot volatility (DERIVED approximation of the boundary;
/// the exact quote engine remains authoritative for profit).
pub fn dlmm_forward_boundaries(
    params: &LbPairParams,
    bins: &BTreeMap<i32, BinState>,
    swap_for_y: bool,
    now: i64,
) -> Vec<u128> {
    let mut out = Vec::new();
    let base_fee = match params.base_fee_rate() {
        Ok(v) => v,
        Err(_) => return out,
    };
    // Per-bin fee rate: the program recomputes the volatility accumulator
    // at each bin from the decayed reference (`volatility_at`), so the
    // rate is evaluated inside the walk rather than frozen at entry.
    let fee_on_input = params.fee_on_input_for(swap_for_y);
    let step_out = |input: u128, price: u128, rate: u128| -> Option<u128> {
        if fee_on_input {
            let fee = dlmm_fee_amount(input, rate, true).ok()?;
            dlmm_swap_in_bin(input.checked_sub(fee)?, price, swap_for_y).ok()
        } else {
            let gross = dlmm_swap_in_bin(input, price, swap_for_y).ok()?;
            let fee = dlmm_fee_amount(gross, rate, false).ok()?;
            gross.checked_sub(fee)
        }
    };

    let direction: i32 = if swap_for_y { -1 } else { 1 };
    let mut cumulative: u128 = 0;
    let mut bin_id = params.active_id;
    for _ in 0..bins.len().saturating_add(1) {
        let Some(bin) = bins.get(&bin_id) else {
            break; // pure DLMM quote also fails closed here (IncompleteState)
        };
        let available_out = if swap_for_y {
            bin.amount_y
        } else {
            bin.amount_x
        };
        let price = match bin_price_q64(bin_id, params.bin_step_bps) {
            Ok(p) if p > 0 => p,
            _ => break,
        };
        let rate = match dlmm_total_fee_rate(
            base_fee,
            match params.volatility_at(now, bin_id) {
                Ok(v) => v,
                Err(_) => break,
            },
            u128::from(params.bin_step_bps),
            params.variable_fee_control,
            DLMM_MAX_FEE_RATE,
        ) {
            Ok(v) => v,
            Err(_) => break,
        };
        if available_out > 0 {
            // Smallest input whose step output reaches available_out.
            let mut lo = 0u128;
            let mut hi = 1u128;
            let mut found = false;
            for _ in 0..128 {
                match step_out(hi, price, rate) {
                    Some(o) if o >= available_out => {
                        found = true;
                        break;
                    }
                    _ => {
                        lo = hi;
                        match hi.checked_mul(2) {
                            Some(n) => hi = n,
                            None => break,
                        }
                    }
                }
            }
            if found {
                let mut l = lo;
                let mut r = hi;
                while l < r {
                    let mid = l + (r - l).div_ceil(2);
                    match step_out(mid, price, rate) {
                        Some(o) if o >= available_out => r = mid,
                        _ => l = mid,
                    }
                    if r.saturating_sub(l) <= 1 {
                        break;
                    }
                }
                cumulative = cumulative.saturating_add(r.max(1));
                out.push(cumulative);
            } else {
                break;
            }
        }
        bin_id = bin_id.saturating_add(direction);
    }
    out
}

// ---------------------------------------------------------------------------
// Meteora DAMM v2 (cp-amm) concentrated-range route, raw sqrt price.
// Semantics SOURCE_CODE_VERIFIED against MeteoraAg/cp-amm
// (state/pool.rs `get_swap_result_from_exact_input`, state/fee.rs
// `FeeMode::get_fee_mode` + `PoolFeesStruct`, base_fee/*_scheduler.rs):
// - CollectFeeMode fee side: BothToken(0) fee always on OUTPUT;
//   OnlyB(1)/Compounding(2) fee on output for A->B, on input for B->A.
// - Total numerator = min(base + dynamic, cap(fee_version)) with denom
//   1e9; cap V0=500_000_000 (50%), V1=990_000_000 (99%).
// - Base modes: 0 TimeLinear, 1 TimeExponential, 2 RateLimiter (flat
//   cliff), 3 MarketCapLinear, 4 MarketCapExponential.
// - Dynamic accumulator is refreshed at quote start
//   (`update_references` + `update_volatility_accumulator`): reference
//   sqrt resets to current when elapsed >= filter_period, reference
//   volatility decays in (filter, decay) else 0; delta-bin from sqrt
//   price ratio vs reference (x2).
// - Exact-in beyond the sqrt clamp leaves amount_left > 0 on-chain;
//   this route fails closed (None) instead of returning clamped output
//   as if fully consumed.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DammV2State {
    pub liquidity: u128,
    pub sqrt_price: u128,
    pub sqrt_min_price: u128,
    pub sqrt_max_price: u128,
    /// Scheduler starting numerator (flat base fee in RateLimiter mode).
    pub cliff_fee_numerator: u64,
    pub dynamic_fee_initialized: bool,
    pub variable_fee_control: u32,
    pub bin_step: u16,
    pub volatility_accumulator: u128,
    /// CollectFeeMode: 0 BothToken, 1 OnlyB, 2 Compounding.
    pub collect_fee_mode: u8,
    /// Pool fee version for the numerator cap: 0 => 50%, 1 => 99%.
    pub fee_version: u8,
    /// BaseFeeMode: 0 TimeLinear, 1 TimeExponential, 2 RateLimiter,
    /// 3 MarketCapLinear, 4 MarketCapExponential.
    pub base_fee_mode: u8,
    pub reduction_factor: u64,
    pub period_frequency: u64,
    pub number_of_period: u16,
    pub sqrt_price_step_bps: u32,
    pub scheduler_expiration_duration: u32,
    pub activation_point: u64,
    pub init_sqrt_price: u128,
    // Dynamic fee runtime state (DynamicFeeStruct).
    pub max_volatility_accumulator: u32,
    pub dyn_filter_period: u16,
    pub dyn_decay_period: u16,
    pub dyn_reduction_factor: u16,
    pub dyn_last_update_timestamp: u64,
    pub bin_step_u128: u128,
    pub sqrt_price_reference: u128,
    pub volatility_reference: u128,
    // Epoch-selected Token-2022 terms (caller resolves per mint/epoch).
    pub token_in_t22_fee_bps: u128,
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_fee_bps: u128,
    pub token_out_t22_max_fee_raw: Option<u128>,
}

/// Max total fee numerator by fee_version (denominator 1e9).
pub fn damm_fee_cap_numerator(fee_version: u8) -> Option<u128> {
    match fee_version {
        0 => Some(500_000_000),
        1 => Some(990_000_000),
        _ => None,
    }
}

/// Q64.64 binary exponentiation with floor mul-shift per step
/// (cp-amm `pow` semantics for bases < 1; exp 0 => 1.0).
fn damm_pow_q64(base: u128, exp: u32) -> Option<u128> {
    let mut result: u128 = 1 << 64;
    let mut b = base;
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            result = mul_div_u128(result, b, 1u128 << 64)?;
        }
        e >>= 1;
        if e > 0 {
            b = mul_div_u128(b, b, 1u128 << 64)?;
        }
    }
    Some(result)
}

/// Exponential scheduler numerator:
/// `cliff * (1 - reduction/10_000)^period` in Q64.64 (floor), mirroring
/// cp-amm `get_fee_in_period`.
fn damm_fee_in_period(cliff: u64, reduction: u64, period: u64) -> Option<u64> {
    if reduction == 0 {
        return Some(cliff);
    }
    if reduction > 10_000 {
        return None;
    }
    let period_u32 = u32::try_from(period).ok()?;
    let bps_q64 = mul_div_u128(reduction as u128, 1u128 << 64, 10_000)?;
    let base = (1u128 << 64).checked_sub(bps_q64)?;
    let powered = damm_pow_q64(base, period_u32)?;
    let fee = mul_div_u128(powered, cliff as u128, 1u128 << 64)?;
    u64::try_from(fee).ok()
}

fn damm_base_by_period(state: &DammV2State, period: u64) -> Option<u64> {
    let period = period.min(u64::from(state.number_of_period));
    match state.base_fee_mode {
        0 | 3 => state
            .cliff_fee_numerator
            .checked_sub(state.reduction_factor.checked_mul(period)?),
        1 | 4 => damm_fee_in_period(state.cliff_fee_numerator, state.reduction_factor, period),
        _ => None,
    }
}

/// Current base fee numerator by mode (cp-amm handlers).
pub fn damm_base_fee_numerator(state: &DammV2State, current_point: u64) -> Option<u64> {
    match state.base_fee_mode {
        2 => Some(state.cliff_fee_numerator),
        0 | 1 => {
            if state.period_frequency == 0 {
                return Some(state.cliff_fee_numerator);
            }
            let period = if current_point < state.activation_point {
                u64::from(state.number_of_period)
            } else {
                ((current_point - state.activation_point) / state.period_frequency)
                    .min(u64::from(state.number_of_period))
            };
            damm_base_by_period(state, period)
        }
        3 | 4 => {
            let expiration = state
                .activation_point
                .checked_add(u64::from(state.scheduler_expiration_duration))?;
            let period = if current_point > expiration || current_point < state.activation_point {
                u64::from(state.number_of_period)
            } else if state.sqrt_price <= state.init_sqrt_price || state.init_sqrt_price == 0 {
                if state.init_sqrt_price == 0 {
                    return None;
                }
                0
            } else {
                if state.sqrt_price_step_bps == 0 {
                    return None;
                }
                let changed_bps = mul_div_u128(
                    state.sqrt_price - state.init_sqrt_price,
                    10_000,
                    state.init_sqrt_price,
                )?;
                (changed_bps / u128::from(state.sqrt_price_step_bps))
                    .min(u128::from(state.number_of_period)) as u64
            };
            damm_base_by_period(state, period)
        }
        _ => None,
    }
}

/// Effective dynamic volatility accumulator at `now_ts`:
/// `update_references` (reference sqrt resets to current sqrt and
/// reference volatility decays when elapsed >= filter_period) followed
/// by `update_volatility_accumulator` (delta-bin vs reference sqrt).
pub fn damm_effective_accumulator(state: &DammV2State, now_ts: i64) -> Option<u128> {
    if !state.dynamic_fee_initialized {
        return Some(0);
    }
    let elapsed = now_ts
        .saturating_sub(state.dyn_last_update_timestamp as i64)
        .max(0) as u64;
    let (ref_sqrt, vol_ref) = if elapsed >= u64::from(state.dyn_filter_period) {
        let vref = if elapsed < u64::from(state.dyn_decay_period) {
            state.volatility_accumulator * u128::from(state.dyn_reduction_factor) / 10_000
        } else {
            0
        };
        (state.sqrt_price, vref)
    } else {
        (state.sqrt_price_reference, state.volatility_reference)
    };
    if ref_sqrt == 0 || state.bin_step_u128 == 0 {
        return None;
    }
    let (upper, lower) = if state.sqrt_price >= ref_sqrt {
        (state.sqrt_price, ref_sqrt)
    } else {
        (ref_sqrt, state.sqrt_price)
    };
    if lower == 0 {
        return None;
    }
    // price_ratio Q64 = floor(upper * 2^64 / lower); delta_bin =
    // ((ratio - 1.0) / bin_step_u128) * 2  (cp-amm get_delta_bin_id).
    let ratio = mul_div_u128(upper, 1u128 << 64, lower)?;
    let delta_bin = if ratio <= (1u128 << 64) {
        0
    } else {
        ((ratio - (1u128 << 64)) / state.bin_step_u128).checked_mul(2)?
    };
    let accum = vol_ref.checked_add(delta_bin.checked_mul(10_000)?)?;
    Some(accum.min(u128::from(state.max_volatility_accumulator)))
}

pub struct DammV2Route {
    pub state: DammV2State,
    /// `true`: token A in -> token B out.
    pub a_to_b: bool,
    /// Scheduler current point (slot or timestamp per pool
    /// activation_type; caller resolves).
    pub current_point: u64,
    /// Quote timestamp for dynamic-fee decay.
    pub now_ts: i64,
}

impl DammV2Route {
    fn total_rate(&self) -> Option<u128> {
        let cap = damm_fee_cap_numerator(self.state.fee_version)?;
        let base = u128::from(damm_base_fee_numerator(&self.state, self.current_point)?);
        let dynamic = if self.state.dynamic_fee_initialized {
            let accum = damm_effective_accumulator(&self.state, self.now_ts)?;
            dlmm_variable_fee_rate(
                accum,
                u128::from(self.state.bin_step),
                u128::from(self.state.variable_fee_control),
            )
            .ok()?
        } else {
            0
        };
        Some(base.checked_add(dynamic)?.min(cap))
    }

    /// Program `FeeMode::get_fee_mode` fee-side matrix.
    /// `None` = invalid collect_fee_mode (fail closed).
    fn fees_on_input(&self) -> Option<bool> {
        match (self.state.collect_fee_mode, self.a_to_b) {
            (0, _) => Some(false),
            (1, false) | (2, false) => Some(true),
            (1, true) | (2, true) => Some(false),
            _ => None,
        }
    }

    /// Net amount that drives sqrt price exactly to the clamp.
    /// `Some(0)` = already at clamp (no room); `Some(u128::MAX)` =
    /// clamp beyond u128 input range (unreachable: no amount_left
    /// restriction possible, and no representable boundary candidate);
    /// `None` = arithmetic failure (fail closed).
    fn clamp_net_needed(&self) -> Option<u128> {
        let l = self.state.liquidity;
        let sp = self.state.sqrt_price;
        if self.a_to_b {
            let sp_min = self.state.sqrt_min_price.max(1);
            if sp <= sp_min {
                return Some(0);
            }
            // ceil(L * (sp - sp_min) / (sp_min * sp)) via two ceil steps:
            // ceil(ceil(N/a)/b) == ceil(N/(a*b)).
            let t = mul_div_ceil_u128(l, sp - sp_min, sp)?;
            match mul_div_ceil_u128(t, 1, sp_min) {
                Some(v) => Some(v),
                None => Some(u128::MAX),
            }
        } else {
            let sp_max = self.state.sqrt_max_price.max(sp);
            if sp_max <= sp {
                return Some(0);
            }
            // net = ceil((sp_max - sp) * L / 2^128) via two ceil steps
            // (ceil(ceil(N/a)/b) == ceil(N/(a*b))); the price walk divides
            // by 2^128 (`shift_l128_div`), so a single /2^64 step would
            // inflate the bound by 2^64 and admit partially-consumed
            // inputs as fully consumed. Overflow => unreachable.
            match mul_div_ceil_u128(sp_max - sp, l, 1u128 << 64)
                .and_then(|t| mul_div_ceil_u128(t, 1, 1u128 << 64))
            {
                Some(v) => Some(v),
                None => Some(u128::MAX),
            }
        }
    }

    /// Gross (user-side) input that drives the sqrt price exactly to its
    /// clamp: pool-fee gross-up first, then Token-2022 input-fee gross-up,
    /// mirroring `final_out` (T22 fee excluded before the pool fee).
    fn boundary_gross(&self) -> Option<u128> {
        let net_needed = self.clamp_net_needed()?;
        if net_needed == 0 || net_needed == u128::MAX {
            return None;
        }
        let after_t22_needed = if self.fees_on_input()? {
            let rate = self.total_rate()?;
            gross_from_net_fee_on_input(net_needed, rate)?
        } else {
            net_needed
        };
        t22_gross_up_amount(
            after_t22_needed,
            self.state.token_in_t22_fee_bps,
            self.state.token_in_t22_max_fee_raw,
        )
    }
}

impl ExactRoute for DammV2Route {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if st.liquidity == 0 || st.sqrt_price == 0 || amount_in_raw == 0 {
            return None;
        }
        let rate = self.total_rate()?;
        if rate >= FEE_DENOMINATOR {
            return None;
        }
        let fees_on_input = self.fees_on_input()?;
        let net_needed = self.clamp_net_needed()?;
        // Token-2022 input fee first (program excludes it before pool fee).
        let t22_in = capped_t22_fee(
            amount_in_raw,
            st.token_in_t22_fee_bps,
            st.token_in_t22_max_fee_raw,
        )?;
        let after_t22_in = amount_in_raw.checked_sub(t22_in)?;
        if after_t22_in == 0 {
            return None;
        }
        let (curve_in, pool_fee) = if fees_on_input {
            let fee = dlmm_fee_amount(after_t22_in, rate, true).ok()?;
            let net = after_t22_in.checked_sub(fee)?;
            if net == 0 || net > net_needed {
                return None; // amount_left > 0 on-chain: not fully consumed
            }
            (net, fee)
        } else {
            if after_t22_in > net_needed {
                return None;
            }
            (after_t22_in, 0)
        };
        let _ = pool_fee;
        let l = st.liquidity;
        let sp = st.sqrt_price;
        let curve_out = if self.a_to_b {
            let sp_min = st.sqrt_min_price.max(1);
            let next_sp = match curve_in.checked_mul(sp) {
                Some(prod) => mul_div_u128(l, sp, l.checked_add(prod)?)?.max(sp_min),
                None => sp_min,
            };
            if next_sp >= sp {
                return None;
            }
            mul_shift_r128(l, sp - next_sp)?
        } else {
            let sp_max = st.sqrt_max_price.max(sp);
            let delta_sp = shift_l128_div(curve_in, l)?;
            let next_sp = sp.saturating_add(delta_sp).min(sp_max);
            if next_sp <= sp {
                return None;
            }
            let step1 = mul_div_u128(l, next_sp - sp, sp)?;
            div_u256_by_u128(0, step1, next_sp)?
        };
        // Pool fee on output side: excluded-fee style on curve output.
        let after_pool_fee = if fees_on_input {
            curve_out
        } else {
            let fee_out = dlmm_fee_amount(curve_out, rate, true).ok()?;
            curve_out.checked_sub(fee_out)?
        };
        let t22_out = capped_t22_fee(
            after_pool_fee,
            st.token_out_t22_fee_bps,
            st.token_out_t22_max_fee_raw,
        )?;
        let net_out = after_pool_fee.checked_sub(t22_out)?;
        if net_out == 0 {
            None
        } else {
            Some(net_out)
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        self.boundary_gross().into_iter().collect()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        self.boundary_gross()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaydiumClmmState {
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub trade_fee_rate_1e6: u32,
    /// Sqrt price X64 of the next tick boundary in the swap direction.
    /// `None` = caller asserts the whole quote stays in the active range.
    pub next_tick_sqrt_price_x64: Option<u128>,
    /// Epoch-selected Token-2022 terms for the INPUT mint of this swap
    /// direction (caller resolves by direction).
    pub token_in_t22_fee_bps: u128,
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_fee_bps: u128,
    pub token_out_t22_max_fee_raw: Option<u128>,
}

pub struct RaydiumClmmRoute {
    pub state: RaydiumClmmState,
    /// `true`: token0 in -> token1 out (price decreases).
    pub zero_for_one: bool,
}

pub const CLMM_FEE_DENOMINATOR: u128 = 1_000_000;

impl RaydiumClmmRoute {
    fn next_sp_and_out(&self, net_in: u128) -> Option<(u128, u128)> {
        let l = self.state.liquidity;
        let sp = self.state.sqrt_price_x64;
        if self.zero_for_one {
            let delta_denom = mul_shift_r64(net_in, sp)?;
            let denom = l.checked_add(delta_denom)?;
            let next_sp = mul_div_u128(l, sp, denom)?;
            if next_sp >= sp {
                return Some((sp, 0));
            }
            let out = mul_shift_r64(l, sp - next_sp)?;
            Some((next_sp, out))
        } else {
            let delta_sp = shift_l64_div(net_in, l)?;
            let next_sp = sp.checked_add(delta_sp)?;
            if next_sp <= sp {
                return Some((sp, 0));
            }
            let step1 = mul_div_u128(l, next_sp - sp, sp)?;
            let out = shift_l64_div(step1, next_sp)?;
            Some((next_sp, out))
        }
    }

    fn boundary_gross(&self) -> Option<u128> {
        let next = self.state.next_tick_sqrt_price_x64?;
        let l = self.state.liquidity;
        let sp = self.state.sqrt_price_x64;
        let fee_1e6 = u128::from(self.state.trade_fee_rate_1e6);
        if fee_1e6 >= CLMM_FEE_DENOMINATOR {
            return None;
        }
        let net_needed = if self.zero_for_one {
            if next >= sp {
                return None;
            }
            // net = L*(sp-next)*2^64 / (next*sp), floored in two steps.
            let t = mul_div_u128(l, sp - next, sp)?;
            shift_l64_div(t, next)?
        } else {
            if next <= sp {
                return None;
            }
            mul_shift_r64(next - sp, l)?
        };
        // Ceiling within one raw unit via floored U256 division + 1,
        // then Token-2022 input gross-up to the user-side amount.
        let after_t22 = mul_div_u128(
            net_needed,
            CLMM_FEE_DENOMINATOR,
            CLMM_FEE_DENOMINATOR - fee_1e6,
        )
        .map(|q| q.saturating_add(1))?;
        crate::math::t22_gross_up_amount(
            after_t22,
            self.state.token_in_t22_fee_bps,
            self.state.token_in_t22_max_fee_raw,
        )
    }
}

impl ExactRoute for RaydiumClmmRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if st.liquidity == 0 || st.sqrt_price_x64 == 0 {
            return None;
        }
        let fee_1e6 = u128::from(st.trade_fee_rate_1e6);
        if fee_1e6 >= CLMM_FEE_DENOMINATOR {
            return None;
        }
        let t22_in = capped_t22_fee(
            amount_in_raw,
            st.token_in_t22_fee_bps,
            st.token_in_t22_max_fee_raw,
        )?;
        let after_t22 = amount_in_raw.checked_sub(t22_in)?;
        let fee_in = ceil_div_u128_checked(after_t22.checked_mul(fee_1e6)?, CLMM_FEE_DENOMINATOR)?;
        let net_in = after_t22.checked_sub(fee_in)?;
        if net_in == 0 {
            return None;
        }
        let (next_sp, out) = self.next_sp_and_out(net_in)?;
        if out == 0 {
            return None;
        }
        if let Some(boundary) = st.next_tick_sqrt_price_x64 {
            let crossed = if self.zero_for_one {
                next_sp < boundary
            } else {
                next_sp > boundary
            };
            if crossed {
                return None; // beyond active range: fail closed
            }
        }
        let t22_out = capped_t22_fee(out, st.token_out_t22_fee_bps, st.token_out_t22_max_fee_raw)?;
        match out.checked_sub(t22_out) {
            Some(v) if v > 0 => Some(v),
            _ => None,
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        self.boundary_gross().into_iter().collect()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        self.boundary_gross()
    }
}

/// One fetched CLMM tick boundary. `liquidity_net` is the signed liquidity
/// delta applied when crossing this tick upward (price increasing):
/// lower endpoints carry `+L`, upper endpoints `-L`
/// (`knowledge/raydium/products/clmm/ticks-and-positions.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClmmTickBoundary {
    pub tick_index: i32,
    pub sqrt_price_x64: u128,
    pub liquidity_net: i128,
    /// Remaining limit-order maker input at this tick, in the MAKER's
    /// input token units (= taker OUTPUT token units for a swap crossing
    /// this tick in the filling direction):
    /// `orders_amount + part_filled_orders_remaining` from `TickState`
    /// (offsets 124/132; zero on ticks that never carried an order).
    /// Semantics SOURCE_CODE_VERIFIED against @raydium-io/raydium-sdk-V2
    /// `swapSimulator.ts`/`TickUtil.matchLimitOrder`.
    pub limit_orders_unfilled_raw: u128,
}

/// Parabolic dynamic-fee surcharge parameters (pool's snapshotted
/// `DynamicFeeInfo` calibration + runtime volatility accumulator).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClmmDynamicFeeParams {
    pub dynamic_fee_control: u128,
    /// Stored `volatility_accumulator` from the pool snapshot.
    pub volatility_accumulator: u128,
    /// Stored `volatility_reference` (pre-decay).
    pub volatility_reference: u128,
    pub tick_spacing_index_reference: i64,
    pub last_update_timestamp: i64,
    pub max_volatility_accumulator: u128,
    pub filter_period: u64,
    pub decay_period: u64,
    pub reduction_factor: u64,
}

/// Effective CLMM fee rate (out of 1_000_000):
/// `min(trade + ceil(control * (vol_acc * tick_spacing)^2 / (100_000 * 10_000^2)), 100_000)`.
/// The 10% cap matches `MAX_FEE_RATE_NUMERATOR` in Raydium CLMM.
pub fn clmm_effective_fee_rate_1e6(
    trade_fee_rate_1e6: u128,
    tick_spacing: u128,
    dyn_params: Option<&ClmmDynamicFeeParams>,
) -> Option<u128> {
    if trade_fee_rate_1e6 >= CLMM_FEE_DENOMINATOR {
        return None;
    }
    let surcharge = match dyn_params {
        Some(d)
            if d.dynamic_fee_control > 0 && d.volatility_accumulator > 0 && tick_spacing > 0 =>
        {
            // Saturating: any overflow only means the true surcharge far
            // exceeds the 10% cap applied below.
            let prod = d.volatility_accumulator.saturating_mul(tick_spacing);
            let sq = prod.saturating_mul(prod);
            let den: u128 = 100_000u128.saturating_mul(10_000u128.saturating_mul(10_000u128));
            ceil_div_u128_checked(d.dynamic_fee_control.saturating_mul(sq), den)?
        }
        _ => 0,
    };
    Some(trade_fee_rate_1e6.saturating_add(surcharge).min(100_000))
}

fn clmm_step_out(net_in: u128, sp: u128, l: u128, zero_for_one: bool) -> Option<(u128, u128)> {
    if l == 0 || sp == 0 {
        return None;
    }
    if zero_for_one {
        let delta_denom = mul_shift_r64(net_in, sp)?;
        let denom = l.checked_add(delta_denom)?;
        let next_sp = mul_div_u128(l, sp, denom)?;
        if next_sp >= sp {
            return Some((sp, 0));
        }
        Some((next_sp, mul_shift_r64(l, sp - next_sp)?))
    } else {
        let delta_sp = shift_l64_div(net_in, l)?;
        let next_sp = sp.checked_add(delta_sp)?;
        if next_sp <= sp {
            return Some((sp, 0));
        }
        let step1 = mul_div_u128(l, next_sp - sp, sp)?;
        Some((next_sp, shift_l64_div(step1, next_sp)?))
    }
}

/// Net input consumed exactly reaching `target` sqrt price from `sp` at
/// liquidity `l` (floored; boundary-grade within one raw unit).
fn clmm_net_to_sqrt(sp: u128, l: u128, target: u128, zero_for_one: bool) -> Option<u128> {
    if l == 0 || sp == 0 || target == 0 {
        return None;
    }
    if zero_for_one {
        if target >= sp {
            return None;
        }
        let t = mul_div_u128(l, sp - target, sp)?;
        shift_l64_div(t, target)
    } else {
        if target <= sp {
            return None;
        }
        mul_shift_r64(target - sp, l)
    }
}

/// Tick price in Q64.64 fixed point: `floor(sqrt^2 / 2^64)` (SDK
/// `getPriceAtTick(tick, false)`) or the ceiling variant (round_up=true).
fn clmm_tick_price_x64(sqrt_x64: u128, round_up: bool) -> Option<u128> {
    if round_up {
        mul_div_ceil_u128(sqrt_x64, sqrt_x64, 1u128 << 64)
    } else {
        mul_div_u128(sqrt_x64, sqrt_x64, 1u128 << 64)
    }
}

/// Taker output for `net_in` consumed by limit-order makers at exactly
/// this tick's price (SDK `TickUtil::getLimitOrderOutput`, exact-in):
/// zero_for_one uses the floored tick price, one_for_zero the ceiled.
fn clmm_limit_order_out(net_in: u128, sqrt_x64: u128, zero_for_one: bool) -> Option<u128> {
    if zero_for_one {
        let price = clmm_tick_price_x64(sqrt_x64, false)?;
        mul_div_u128(net_in, price, 1u128 << 64)
    } else {
        let price = clmm_tick_price_x64(sqrt_x64, true)?;
        if price == 0 {
            return None;
        }
        mul_div_u128(net_in, 1u128 << 64, price)
    }
}

/// Net taker input consumed when makers at this tick are fully filled,
/// i.e. taker output reaches `capacity_out` (SDK
/// `TickUtil::getLimitOrderInput(amountOut, tick, !swap_zero_for_one)`,
/// ceiling division). Inverse price rounding of `clmm_limit_order_out`.
fn clmm_limit_order_in_for_out(
    capacity_out: u128,
    sqrt_x64: u128,
    zero_for_one: bool,
) -> Option<u128> {
    // Exact inverse of `clmm_limit_order_out`: zero_for_one multiplies by
    // price going in, so the inverse divides by price (and vice versa).
    // Price rounding variant matches the forward conversion (program
    // `get_limit_order_input_with_price` reuses the same
    // `token_0_price_x64` as the forward output computation:
    // round-up iff !swap_zero_for_one — raydium-clmm
    // `TickState::match_limit_order_with_sqrt_price`, verified 2026-12-24).
    if zero_for_one {
        let price = clmm_tick_price_x64(sqrt_x64, false)?;
        if price == 0 {
            return None;
        }
        mul_div_ceil_u128(capacity_out, 1u128 << 64, price)
    } else {
        let price = clmm_tick_price_x64(sqrt_x64, true)?;
        mul_div_ceil_u128(capacity_out, price, 1u128 << 64)
    }
}

fn clmm_gross_from_net(net: u128, fee_1e6: u128) -> Option<u128> {
    if fee_1e6 >= CLMM_FEE_DENOMINATOR {
        return None;
    }
    // Exact ceiling: with zero fee the boundary gross equals net exactly.
    mul_div_ceil_u128(net, CLMM_FEE_DENOMINATOR, CLMM_FEE_DENOMINATOR - fee_1e6)
}

/// Raydium CLMM multi-tick exact-in route over fetched tick boundaries.
///
/// Walk semantics (LP curve + limit-order matching, mirroring the
/// official SDK swap simulator: LP step to the tick, maker fill at the
/// tick price, then the liquidity crossing):
/// - crossing a tick upward applies `L += liquidity_net`;
/// - crossing downward applies `L -= liquidity_net`;
/// - beyond the last fetched boundary the quote fails closed (`None`)
///   unless `complete == true` (caller fetched the full bitmap + arrays
///   and asserts no further initialized ticks exist in this direction).
pub struct RaydiumClmmMultiTickRoute {
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub trade_fee_rate_1e6: u32,
    pub tick_spacing: u16,
    pub zero_for_one: bool,
    /// Fetched boundaries, any order; sorted internally by sqrt price.
    pub ticks: Vec<ClmmTickBoundary>,
    pub dynamic_fee: Option<ClmmDynamicFeeParams>,
    /// `CollectFeeOn`: 0=FromInput, 1=Token0Only, 2=Token1Only.
    /// When the fee side is the swap output, the fee is deducted from the
    /// computed output instead of the input (DERIVED_FORMULA approximation:
    /// applied to total output incl. maker fills).
    pub fee_on: u8,
    pub complete: bool,
    /// Epoch-selected Token-2022 terms for the INPUT mint of this swap
    /// direction (caller resolves by direction).
    pub token_in_t22_fee_bps: u128,
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_fee_bps: u128,
    pub token_out_t22_max_fee_raw: Option<u128>,
    /// Pool `tick_current` at snapshot (dynamic-fee spacing index origin).
    pub tick_current: i32,
    /// Quote timestamp for dynamic-fee reference decay.
    pub now_ts: i64,
}

impl RaydiumClmmMultiTickRoute {
    fn fee_1e6(&self) -> Option<u128> {
        clmm_effective_fee_rate_1e6(
            u128::from(self.trade_fee_rate_1e6),
            u128::from(self.tick_spacing),
            self.dynamic_fee.as_ref(),
        )
    }

    /// Dynamic walk is used only when a dynamic fee is actually enabled;
    /// otherwise the legacy single-rate walk below is exact.
    fn dynamic_active(&self) -> Option<&ClmmDynamicFeeParams> {
        self.dynamic_fee
            .as_ref()
            .filter(|d| d.dynamic_fee_control > 0)
    }

    /// Surcharge-inclusive total rate at a given accumulator value
    /// (SDK `getTotalFeeRate`: min(base + surcharge, 100_000)).
    fn dynamic_rate_at(&self, d: &ClmmDynamicFeeParams, accum: u128) -> Option<u128> {
        let trade = u128::from(self.trade_fee_rate_1e6);
        if trade >= CLMM_FEE_DENOMINATOR {
            return None;
        }
        let spacing = u128::from(self.tick_spacing);
        let surcharge = if d.dynamic_fee_control > 0 && accum > 0 && spacing > 0 {
            let prod = accum.saturating_mul(spacing);
            let sq = prod.saturating_mul(prod);
            let den: u128 = 100_000u128.saturating_mul(10_000u128.saturating_mul(10_000u128));
            ceil_div_u128_checked(d.dynamic_fee_control.saturating_mul(sq), den)?
        } else {
            0
        };
        Some(trade.saturating_add(surcharge).min(100_000))
    }

    /// SDK `DynamicFeeInfo::updateReference` at swap start: returns
    /// (decayed volatility_reference, effective reference spacing index).
    fn dynamic_reference(&self, d: &ClmmDynamicFeeParams, idx0: i64) -> (u128, i64) {
        let elapsed = self.now_ts.saturating_sub(d.last_update_timestamp).max(0) as u64;
        if elapsed >= d.filter_period {
            let vref = if elapsed < d.decay_period {
                d.volatility_accumulator
                    .saturating_mul(u128::from(d.reduction_factor))
                    / 10_000
            } else {
                0
            };
            (vref, idx0)
        } else {
            (d.volatility_reference, d.tick_spacing_index_reference)
        }
    }

    fn dynamic_accum_at(d: &ClmmDynamicFeeParams, vol_ref: u128, ref_idx: i64, idx: i64) -> u128 {
        vol_ref
            .saturating_add((ref_idx.abs_diff(idx) as u128).saturating_mul(10_000))
            .min(d.max_volatility_accumulator)
    }

    /// One gross-consuming sub-step to `target` sqrt price at `rate`.
    /// Returns (gross consumed, net output credited).
    fn dynamic_consume_step(
        gross_rem: u128,
        net_needed: u128,
        rate: u128,
        fee_on_input: bool,
        sp: u128,
        l: u128,
        zero_for_one: bool,
    ) -> Option<(u128, u128)> {
        if fee_on_input {
            if rate >= CLMM_FEE_DENOMINATOR {
                return None;
            }
            let fee_rest = mul_div_ceil_u128(net_needed, rate, CLMM_FEE_DENOMINATOR - rate)?;
            let gross_needed = net_needed.checked_add(fee_rest)?;
            if gross_rem >= gross_needed {
                let (_, out) = clmm_step_out(net_needed, sp, l, zero_for_one)?;
                Some((gross_needed, out))
            } else {
                let fee =
                    ceil_div_u128_checked(gross_rem.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
                let net = gross_rem.checked_sub(fee)?;
                let (_, out) = clmm_step_out(net, sp, l, zero_for_one)?;
                Some((gross_rem, out))
            }
        } else if gross_rem >= net_needed {
            let (_, out) = clmm_step_out(net_needed, sp, l, zero_for_one)?;
            let fee = ceil_div_u128_checked(out.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
            Some((net_needed, out.checked_sub(fee)?))
        } else {
            let (_, out) = clmm_step_out(gross_rem, sp, l, zero_for_one)?;
            let fee = ceil_div_u128_checked(out.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
            Some((gross_rem, out.checked_sub(fee)?))
        }
    }

    /// Maker fill at a reached tick from GROSS remaining (SDK
    /// `matchLimitOrder` exact-in paths). Returns (gross consumed, net out).
    fn dynamic_maker_fill(
        gross_rem: u128,
        rate: u128,
        fee_on_input: bool,
        capacity: u128,
        tick_sp: u128,
        zero_for_one: bool,
    ) -> Option<(u128, u128)> {
        if capacity == 0 || gross_rem == 0 {
            return Some((0, 0));
        }
        if fee_on_input {
            if rate >= CLMM_FEE_DENOMINATOR {
                return None;
            }
            let fee_full =
                ceil_div_u128_checked(gross_rem.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
            let excl = gross_rem.checked_sub(fee_full)?;
            let mout = clmm_limit_order_out(excl, tick_sp, zero_for_one)?;
            if mout <= capacity {
                Some((gross_rem, mout))
            } else {
                let inv = clmm_limit_order_in_for_out(capacity, tick_sp, zero_for_one)?;
                let fee2 = mul_div_ceil_u128(inv, rate, CLMM_FEE_DENOMINATOR - rate)?;
                let need = inv.checked_add(fee2)?;
                if need <= gross_rem {
                    Some((need, capacity))
                } else {
                    let fwd = clmm_limit_order_out(excl, tick_sp, zero_for_one)?;
                    Some((gross_rem, fwd.min(capacity)))
                }
            }
        } else {
            let mout = clmm_limit_order_out(gross_rem, tick_sp, zero_for_one)?;
            if mout <= capacity {
                let fee = ceil_div_u128_checked(mout.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
                Some((gross_rem, mout.checked_sub(fee)?))
            } else {
                let inv = clmm_limit_order_in_for_out(capacity, tick_sp, zero_for_one)?;
                if inv <= gross_rem {
                    let fee =
                        ceil_div_u128_checked(capacity.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
                    Some((inv, capacity.checked_sub(fee)?))
                } else {
                    let fee = ceil_div_u128_checked(mout.checked_mul(rate)?, CLMM_FEE_DENOMINATOR)?;
                    Some((gross_rem, mout.checked_sub(fee)?))
                }
            }
        }
    }

    /// Full dynamic-fee walk mirroring the SDK swap simulator loop:
    /// accumulator refreshed per spacing-bounded sub-step
    /// (`updateVolatilityAccumulator` + `getSpacingBoundedPrice` +
    /// `updateDynamicFeeIndex`), maker fills at reached ticks with the
    /// sub-step's rate, liquidity crossing on cohort exhaustion.
    fn final_out_dynamic(&self, amount_in_raw: u128, fee_on_input: bool) -> Option<u128> {
        let d = self.dynamic_active()?;
        let spacing = i64::from(self.tick_spacing.max(1));
        let mut idx = i64::from(self.tick_current).div_euclid(spacing);
        let (vol_ref, ref_idx) = self.dynamic_reference(d, idx);
        let mut gross_rem = amount_in_raw;
        let mut sp = self.sqrt_price_x64;
        let mut l_i = i128::try_from(self.liquidity).ok()?;
        let ticks = self.ordered_ticks();
        let mut total_out: u128 = 0;
        let mut seg = 0usize;
        'segments: loop {
            if gross_rem == 0 {
                break;
            }
            if l_i <= 0 {
                return None;
            }
            let l = u128::try_from(l_i).ok()?;
            let Some(t) = ticks.get(seg) else {
                if !self.complete {
                    return None;
                }
                // Tail beyond the last fetched tick: spacing boundaries
                // still exist (the dynamic accumulator keeps moving), so
                // consume in spacing-bounded sub-steps at each sub-step's
                // rate instead of one constant rate for the whole rest.
                // Only when the accumulator is already saturated at its cap
                // is the rate provably constant, allowing a single step.
                loop {
                    if gross_rem == 0 {
                        break;
                    }
                    let accum = Self::dynamic_accum_at(d, vol_ref, ref_idx, idx);
                    let rate = self.dynamic_rate_at(d, accum)?;
                    let saturated =
                        d.max_volatility_accumulator > 0 && accum >= d.max_volatility_accumulator;
                    // At the protocol tick-price limit the spacing target
                    // stops moving; consume the rest in one step instead
                    // of advancing the index forever.
                    let btick_probe = if self.zero_for_one {
                        idx.saturating_mul(spacing)
                    } else {
                        idx.saturating_add(1).saturating_mul(spacing)
                    };
                    let pinned_at_limit = !(-443_636..=443_636).contains(&btick_probe);
                    if saturated || pinned_at_limit {
                        let net = if fee_on_input {
                            let fee = ceil_div_u128_checked(
                                gross_rem.checked_mul(rate)?,
                                CLMM_FEE_DENOMINATOR,
                            )?;
                            gross_rem.checked_sub(fee)?
                        } else {
                            gross_rem
                        };
                        let (_, out) = clmm_step_out(net, sp, l, self.zero_for_one)?;
                        let out_net = if fee_on_input {
                            out
                        } else {
                            let fee = ceil_div_u128_checked(
                                out.checked_mul(rate)?,
                                CLMM_FEE_DENOMINATOR,
                            )?;
                            out.checked_sub(fee)?
                        };
                        total_out = total_out.checked_add(out_net)?;
                        break;
                    }
                    let btick_raw = if self.zero_for_one {
                        idx.saturating_mul(spacing)
                    } else {
                        idx.saturating_add(1).saturating_mul(spacing)
                    };
                    let btick = btick_raw.clamp(-443_636, 443_636);
                    let bsp = dlmm_pro_sqrt_price_q64(btick as i32).ok()?;
                    // Nearest spacing boundary in the swap direction
                    // (mirrors the segment-loop target without a tick cap).
                    let target = bsp;
                    if target == sp {
                        idx += if self.zero_for_one { -1 } else { 1 };
                        continue;
                    }
                    let net_needed = clmm_net_to_sqrt(sp, l, target, self.zero_for_one)?;
                    let (used_gross, out_net) = Self::dynamic_consume_step(
                        gross_rem,
                        net_needed,
                        rate,
                        fee_on_input,
                        sp,
                        l,
                        self.zero_for_one,
                    )?;
                    gross_rem = gross_rem.checked_sub(used_gross)?;
                    total_out = total_out.checked_add(out_net)?;
                    sp = target;
                    if gross_rem == 0 {
                        break;
                    }
                    idx += if self.zero_for_one { -1 } else { 1 };
                }
                break;
            };
            let seg_target = t.sqrt_price_x64;
            // Sub-step loop within this segment.
            loop {
                let accum = Self::dynamic_accum_at(d, vol_ref, ref_idx, idx);
                let rate = self.dynamic_rate_at(d, accum)?;
                let skipped =
                    d.max_volatility_accumulator > 0 && accum >= d.max_volatility_accumulator;
                let target = if skipped {
                    seg_target
                } else {
                    let btick_raw = if self.zero_for_one {
                        idx.saturating_mul(spacing)
                    } else {
                        idx.saturating_add(1).saturating_mul(spacing)
                    };
                    let btick = btick_raw.clamp(-443_636, 443_636);
                    let bsp = dlmm_pro_sqrt_price_q64(btick as i32).ok()?;
                    if self.zero_for_one {
                        seg_target.max(bsp)
                    } else {
                        seg_target.min(bsp)
                    }
                };
                if target == sp {
                    // At the spacing boundary already: advance index and retry.
                    idx += if self.zero_for_one { -1 } else { 1 };
                    continue;
                }
                let net_needed = clmm_net_to_sqrt(sp, l, target, self.zero_for_one)?;
                let (used_gross, out_net) = Self::dynamic_consume_step(
                    gross_rem,
                    net_needed,
                    rate,
                    fee_on_input,
                    sp,
                    l,
                    self.zero_for_one,
                )?;
                gross_rem = gross_rem.checked_sub(used_gross)?;
                total_out = total_out.checked_add(out_net)?;
                sp = target;
                if sp == seg_target {
                    // Maker fill at this tick with the sub-step's rate.
                    if t.limit_orders_unfilled_raw > 0 && gross_rem > 0 {
                        let (used_m, out_m) = Self::dynamic_maker_fill(
                            gross_rem,
                            rate,
                            fee_on_input,
                            t.limit_orders_unfilled_raw,
                            seg_target,
                            self.zero_for_one,
                        )?;
                        gross_rem = gross_rem.checked_sub(used_m)?;
                        total_out = total_out.checked_add(out_m)?;
                    }
                    l_i = if self.zero_for_one {
                        l_i.checked_sub(t.liquidity_net)?
                    } else {
                        l_i.checked_add(t.liquidity_net)?
                    };
                    seg += 1;
                    if skipped {
                        let mut ni = i64::from(t.tick_index).div_euclid(spacing);
                        if !self.zero_for_one && i64::from(t.tick_index) % spacing == 0 {
                            ni -= 1;
                        }
                        idx = ni;
                    }
                    idx += if self.zero_for_one { -1 } else { 1 };
                    if gross_rem == 0 {
                        break 'segments;
                    }
                    break;
                }
                if gross_rem == 0 {
                    break 'segments;
                }
                // Bounded step reached (not segment end): advance index.
                idx += if self.zero_for_one { -1 } else { 1 };
            }
        }
        if total_out == 0 {
            None
        } else {
            Some(total_out)
        }
    }

    /// Boundary grosses under the dynamic walk (mirrors final_out_dynamic
    /// with unlimited input): LP-reach and maker-exhaustion grosses.
    fn boundary_grosses_dynamic(&self, fee_on_input: bool) -> Vec<u128> {
        let Some(d) = self.dynamic_active() else {
            return Vec::new();
        };
        let spacing = i64::from(self.tick_spacing.max(1));
        let mut idx = i64::from(self.tick_current).div_euclid(spacing);
        let (vol_ref, ref_idx) = self.dynamic_reference(d, idx);
        let mut out: Vec<u128> = Vec::new();
        let mut cum_gross: u128 = 0;
        let mut sp = self.sqrt_price_x64;
        let mut l_i = i128::try_from(self.liquidity).unwrap_or(i128::MAX);
        for t in self.ordered_ticks() {
            if l_i <= 0 {
                break;
            }
            let Ok(l) = u128::try_from(l_i) else { break };
            let seg_target = t.sqrt_price_x64;
            let mut seg_done = false;
            let mut guard = 0usize;
            while !seg_done {
                guard += 1;
                if guard > 100_000 {
                    return out;
                }
                let accum = Self::dynamic_accum_at(d, vol_ref, ref_idx, idx);
                let Some(rate) = self.dynamic_rate_at(d, accum) else {
                    return out;
                };
                let skipped =
                    d.max_volatility_accumulator > 0 && accum >= d.max_volatility_accumulator;
                let target = if skipped {
                    seg_target
                } else {
                    let btick_raw = if self.zero_for_one {
                        idx.saturating_mul(spacing)
                    } else {
                        idx.saturating_add(1).saturating_mul(spacing)
                    };
                    let btick = btick_raw.clamp(-443_636, 443_636);
                    let Ok(bsp) = dlmm_pro_sqrt_price_q64(btick as i32) else {
                        return out;
                    };
                    if self.zero_for_one {
                        seg_target.max(bsp)
                    } else {
                        seg_target.min(bsp)
                    }
                };
                if target == sp {
                    idx += if self.zero_for_one { -1 } else { 1 };
                    continue;
                }
                let Some(net_needed) = clmm_net_to_sqrt(sp, l, target, self.zero_for_one) else {
                    return out;
                };
                let used_gross = if fee_on_input {
                    let Some(fee_rest) =
                        mul_div_ceil_u128(net_needed, rate, CLMM_FEE_DENOMINATOR - rate)
                    else {
                        return out;
                    };
                    match net_needed.checked_add(fee_rest) {
                        Some(v) => v,
                        None => return out,
                    }
                } else {
                    net_needed
                };
                cum_gross = cum_gross.saturating_add(used_gross);
                sp = target;
                if sp == seg_target {
                    if out.last().copied() != Some(cum_gross) {
                        out.push(cum_gross);
                    }
                    if t.limit_orders_unfilled_raw > 0 {
                        let Some(inv) = clmm_limit_order_in_for_out(
                            t.limit_orders_unfilled_raw,
                            seg_target,
                            self.zero_for_one,
                        ) else {
                            return out;
                        };
                        let maker_gross = if fee_on_input {
                            let Some(fee2) =
                                mul_div_ceil_u128(inv, rate, CLMM_FEE_DENOMINATOR - rate)
                            else {
                                return out;
                            };
                            match inv.checked_add(fee2) {
                                Some(v) => v,
                                None => return out,
                            }
                        } else {
                            inv
                        };
                        cum_gross = cum_gross.saturating_add(maker_gross);
                        if out.last().copied() != Some(cum_gross) {
                            out.push(cum_gross);
                        }
                    }
                    l_i = if self.zero_for_one {
                        l_i.checked_sub(t.liquidity_net).unwrap_or(i128::MIN)
                    } else {
                        l_i.checked_add(t.liquidity_net).unwrap_or(i128::MAX)
                    };
                    if skipped {
                        let mut ni = i64::from(t.tick_index).div_euclid(spacing);
                        if !self.zero_for_one && i64::from(t.tick_index) % spacing == 0 {
                            ni -= 1;
                        }
                        idx = ni;
                    }
                    idx += if self.zero_for_one { -1 } else { 1 };
                    seg_done = true;
                } else {
                    // Spacing-boundary crossing: fee rate regime changes
                    // here — a profit-curve kink candidate.
                    if out.last().copied() != Some(cum_gross) {
                        out.push(cum_gross);
                    }
                    idx += if self.zero_for_one { -1 } else { 1 };
                }
            }
        }
        out
    }

    /// Whether the pool fee is deducted from swap input for this direction.
    /// `None` = invalid `fee_on` byte (fail closed).
    fn fee_on_input(&self) -> Option<bool> {
        match self.fee_on {
            0 => Some(true),
            1 => Some(self.zero_for_one),
            2 => Some(!self.zero_for_one),
            _ => None,
        }
    }

    /// Boundaries in walk order (nearest first) for this direction.
    fn ordered_ticks(&self) -> Vec<ClmmTickBoundary> {
        let mut v: Vec<ClmmTickBoundary> = self
            .ticks
            .iter()
            .copied()
            .filter(|t| t.sqrt_price_x64 > 0)
            .filter(|t| {
                if self.zero_for_one {
                    t.sqrt_price_x64 < self.sqrt_price_x64
                } else {
                    t.sqrt_price_x64 > self.sqrt_price_x64
                }
            })
            .collect();
        v.sort_by_key(|t| t.sqrt_price_x64);
        if self.zero_for_one {
            v.reverse();
        }
        v.dedup_by_key(|t| t.sqrt_price_x64);
        v
    }

    /// Cumulative gross inputs reaching each boundary in walk order.
    fn boundary_grosses(&self) -> Vec<u128> {
        if self.dynamic_active().is_some() {
            let Some(fee_on_input) = self.fee_on_input() else {
                return Vec::new();
            };
            // Dynamic walk accumulates in excluded-in units; convert to
            // user-side gross through the Token-2022 input gross-up.
            return self
                .boundary_grosses_dynamic(fee_on_input)
                .into_iter()
                .filter_map(|g| {
                    crate::math::t22_gross_up_amount(
                        g,
                        self.token_in_t22_fee_bps,
                        self.token_in_t22_max_fee_raw,
                    )
                })
                .collect();
        }
        let Some(fee) = self.fee_1e6() else {
            return Vec::new();
        };
        let Some(fee_on_input) = self.fee_on_input() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let (mut sp, mut l_i) = (
            self.sqrt_price_x64,
            i128::try_from(self.liquidity).unwrap_or(i128::MAX),
        );
        let mut cum_net: u128 = 0;
        for t in self.ordered_ticks() {
            if l_i <= 0 {
                break;
            }
            let Ok(l) = u128::try_from(l_i) else { break };
            let Some(net_step) = clmm_net_to_sqrt(sp, l, t.sqrt_price_x64, self.zero_for_one)
            else {
                break;
            };
            cum_net = cum_net.saturating_add(net_step);
            let gross_opt = if fee_on_input {
                clmm_gross_from_net(cum_net, fee)
            } else {
                Some(cum_net)
            };
            if let Some(g) = gross_opt.and_then(|g| {
                crate::math::t22_gross_up_amount(
                    g,
                    self.token_in_t22_fee_bps,
                    self.token_in_t22_max_fee_raw,
                )
            }) {
                if out.last().copied() != Some(g) {
                    out.push(g);
                }
            }
            // Limit-order makers resting at this tick consume additional
            // net input at the tick price before the LP crossing: the
            // gross that exactly exhausts them is a further regime
            // boundary (and, at the last tick, the liquidity ceiling).
            if t.limit_orders_unfilled_raw > 0 {
                let Some(maker_net) = clmm_limit_order_in_for_out(
                    t.limit_orders_unfilled_raw,
                    t.sqrt_price_x64,
                    self.zero_for_one,
                ) else {
                    break;
                };
                cum_net = cum_net.saturating_add(maker_net);
                let gross_opt = if fee_on_input {
                    clmm_gross_from_net(cum_net, fee)
                } else {
                    Some(cum_net)
                };
                if let Some(g) = gross_opt.and_then(|g| {
                    crate::math::t22_gross_up_amount(
                        g,
                        self.token_in_t22_fee_bps,
                        self.token_in_t22_max_fee_raw,
                    )
                }) {
                    if out.last().copied() != Some(g) {
                        out.push(g);
                    }
                }
            }
            // Cross the tick.
            l_i = if self.zero_for_one {
                l_i.checked_sub(t.liquidity_net).unwrap_or(i128::MIN)
            } else {
                l_i.checked_add(t.liquidity_net).unwrap_or(i128::MAX)
            };
            sp = t.sqrt_price_x64;
        }
        out
    }
}

impl ExactRoute for RaydiumClmmMultiTickRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if self.liquidity == 0 || self.sqrt_price_x64 == 0 {
            return None;
        }
        let fee_on_input = self.fee_on_input()?;
        let t22_in = capped_t22_fee(
            amount_in_raw,
            self.token_in_t22_fee_bps,
            self.token_in_t22_max_fee_raw,
        )?;
        let after_t22_in = amount_in_raw.checked_sub(t22_in)?;
        if self.dynamic_active().is_some() {
            let out = self.final_out_dynamic(after_t22_in, fee_on_input)?;
            let t22_out = capped_t22_fee(
                out,
                self.token_out_t22_fee_bps,
                self.token_out_t22_max_fee_raw,
            )?;
            return match out.checked_sub(t22_out) {
                Some(v) if v > 0 => Some(v),
                _ => None,
            };
        }
        let fee = self.fee_1e6()?;
        let mut remaining = if fee_on_input {
            let fee_in =
                ceil_div_u128_checked(after_t22_in.checked_mul(fee)?, CLMM_FEE_DENOMINATOR)?;
            after_t22_in.checked_sub(fee_in)?
        } else {
            after_t22_in
        };
        if remaining == 0 {
            return None;
        }
        let ticks = self.ordered_ticks();
        let (mut sp, mut l_i) = (self.sqrt_price_x64, i128::try_from(self.liquidity).ok()?);
        let mut total_out: u128 = 0;
        let mut idx = 0usize;
        loop {
            if l_i <= 0 {
                return None;
            }
            let l = u128::try_from(l_i).ok()?;
            match ticks.get(idx) {
                None => {
                    // No fetched boundary left in this direction.
                    if !self.complete {
                        return None;
                    }
                    let (_, out_raw) = clmm_step_out(remaining, sp, l, self.zero_for_one)?;
                    let out = if fee_on_input {
                        out_raw
                    } else {
                        let fee_out =
                            ceil_div_u128_checked(out_raw.checked_mul(fee)?, CLMM_FEE_DENOMINATOR)?;
                        out_raw.checked_sub(fee_out)?
                    };
                    total_out = total_out.checked_add(out)?;
                    break;
                }
                Some(t) => {
                    let net_needed = clmm_net_to_sqrt(sp, l, t.sqrt_price_x64, self.zero_for_one)?;
                    if remaining < net_needed {
                        let (_, out_raw) = clmm_step_out(remaining, sp, l, self.zero_for_one)?;
                        let out = if fee_on_input {
                            out_raw
                        } else {
                            let f = ceil_div_u128_checked(
                                out_raw.checked_mul(fee)?,
                                CLMM_FEE_DENOMINATOR,
                            )?;
                            out_raw.checked_sub(f)?
                        };
                        total_out = total_out.checked_add(out)?;
                        break;
                    }
                    // Consume exactly to the tick (LP curve), then fill any
                    // limit orders resting at this tick at its exact price,
                    // then apply the liquidity delta and continue — the
                    // same order as the official SDK swap simulator
                    // (SwapV2: LP step to tick -> matchLimitOrder ->
                    // liquidity crossing when the maker cohort exhausts).
                    let (_, out_raw) = clmm_step_out(net_needed, sp, l, self.zero_for_one)?;
                    let out_seg = if fee_on_input {
                        out_raw
                    } else {
                        let f =
                            ceil_div_u128_checked(out_raw.checked_mul(fee)?, CLMM_FEE_DENOMINATOR)?;
                        out_raw.checked_sub(f)?
                    };
                    total_out = total_out.checked_add(out_seg)?;
                    remaining = remaining.checked_sub(net_needed)?;
                    if t.limit_orders_unfilled_raw > 0 && remaining > 0 {
                        let capacity = t.limit_orders_unfilled_raw;
                        let maker_out =
                            clmm_limit_order_out(remaining, t.sqrt_price_x64, self.zero_for_one)?;
                        if maker_out <= capacity {
                            let credited = if fee_on_input {
                                maker_out
                            } else {
                                let f = ceil_div_u128_checked(
                                    maker_out.checked_mul(fee)?,
                                    CLMM_FEE_DENOMINATOR,
                                )?;
                                maker_out.checked_sub(f)?
                            };
                            total_out = total_out.checked_add(credited)?;
                            remaining = 0;
                        } else {
                            // Makers fully fill (SDK caps taker output at
                            // the remaining maker capacity and derives the
                            // net input by inverse pricing, ceiling).
                            let inverse = clmm_limit_order_in_for_out(
                                capacity,
                                t.sqrt_price_x64,
                                self.zero_for_one,
                            )?;
                            if inverse <= remaining {
                                let credited = if fee_on_input {
                                    capacity
                                } else {
                                    let f = ceil_div_u128_checked(
                                        capacity.checked_mul(fee)?,
                                        CLMM_FEE_DENOMINATOR,
                                    )?;
                                    capacity.checked_sub(f)?
                                };
                                total_out = total_out.checked_add(credited)?;
                                remaining = remaining.checked_sub(inverse)?;
                            } else {
                                // Ceiling edge: remaining net cannot quite
                                // fill the cohort; credit only its forward
                                // output at tick price.
                                let fwd = clmm_limit_order_out(
                                    remaining,
                                    t.sqrt_price_x64,
                                    self.zero_for_one,
                                )?;
                                let credited_raw = fwd.min(capacity);
                                let credited = if fee_on_input {
                                    credited_raw
                                } else {
                                    let f = ceil_div_u128_checked(
                                        credited_raw.checked_mul(fee)?,
                                        CLMM_FEE_DENOMINATOR,
                                    )?;
                                    credited_raw.checked_sub(f)?
                                };
                                total_out = total_out.checked_add(credited)?;
                                remaining = 0;
                            }
                        }
                    }
                    l_i = if self.zero_for_one {
                        l_i.checked_sub(t.liquidity_net)?
                    } else {
                        l_i.checked_add(t.liquidity_net)?
                    };
                    sp = t.sqrt_price_x64;
                    idx += 1;
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }
        // Pool fee on output was already deducted PER STEP above (SDK
        // computeSwapStep semantics); only Token-2022 remains here.
        let t22_out = capped_t22_fee(
            total_out,
            self.token_out_t22_fee_bps,
            self.token_out_t22_max_fee_raw,
        )?;
        total_out = total_out.checked_sub(t22_out)?;
        if total_out == 0 {
            None
        } else {
            Some(total_out)
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        self.boundary_grosses()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        if self.complete {
            None // probe against policy/reserve cap
        } else {
            self.boundary_grosses().last().copied()
        }
    }
}

// ---------------------------------------------------------------------------
// Raydium CPMM — net-vault swap_base_input route (directional state).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpmmNetState {
    pub raw_vault_in: u128,
    pub raw_vault_out: u128,
    pub pending_protocol_fee_in: u128,
    pub pending_fund_fee_in: u128,
    pub pending_creator_fee_in: u128,
    pub pending_protocol_fee_out: u128,
    pub pending_fund_fee_out: u128,
    pub pending_creator_fee_out: u128,
    /// Out of 1_000_000.
    pub trade_fee_rate: u128,
    pub protocol_fee_rate: u128,
    pub fund_fee_rate: u128,
    pub token_in_t22_fee_bps: u128,
    pub token_out_t22_fee_bps: u128,
    /// Token-2022 `maximum_fee` caps (raw units) for the CURRENT epoch,
    /// selected by the caller from the mint's `TransferFeeConfig`
    /// (older/newer period, see `transfer_fee_terms_for_epoch`).
    /// `None` = uncapped (legacy callers that never modelled the cap).
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_max_fee_raw: Option<u128>,
    /// Creator fee rate (out of 1_000_000), `0` when disabled on this pool.
    /// Directional: the caller sets it from `AmmConfig.creator_fee_rate`
    /// gated by `PoolState.enable_creator_fee`.
    pub creator_fee_rate: u128,
    /// Whether the creator fee is taken on the INPUT side for this swap
    /// direction (program `is_creator_fee_on_input`: creator_fee_on
    /// BothToken=>input, OnlyToken0=>input iff input is token0,
    /// OnlyToken1=>input iff input is token1). When false the creator fee
    /// is deducted from the curve OUTPUT instead — skipping it there
    /// would overstate net output.
    pub creator_on_input: bool,
}

/// One epoch period of a Token-2022 `TransferFeeConfig`
/// (`TransferFee { epoch, maximum_fee, transfer_fee_basis_points }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferFeePeriod {
    pub epoch: u64,
    pub fee_bps: u128,
    pub max_fee_raw: u128,
}

/// Select the fee period in force at `current_epoch`: the newer period
/// once its epoch is reached, otherwise the older one (SPL Token-2022
/// `TransferFeeConfig::get_epoch_fee` semantics). Returns
/// `(fee_bps, max_fee_raw)` for the selected period.
pub fn transfer_fee_terms_for_epoch(
    older: &TransferFeePeriod,
    newer: &TransferFeePeriod,
    current_epoch: u64,
) -> (u128, u128) {
    if current_epoch >= newer.epoch {
        (newer.fee_bps, newer.max_fee_raw)
    } else {
        (older.fee_bps, older.max_fee_raw)
    }
}

pub use crate::math::capped_t22_fee;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpmmQuote {
    pub transfer_fee_in: u128,
    pub trade_fee: u128,
    /// Creator fee charged (on input or on curve output per
    /// `creator_on_input`); independent bucket, never part of `trade_fee`.
    pub creator_fee: u128,
    pub protocol_fee: u128,
    pub fund_fee: u128,
    pub amount_out_before_t22: u128,
    pub transfer_fee_out: u128,
    pub net_amount_out: u128,
}

pub fn quote_cpmm_base_input(state: &CpmmNetState, amount_in: u128) -> Option<CpmmQuote> {
    if amount_in == 0 || state.trade_fee_rate >= CLMM_FEE_DENOMINATOR {
        return None;
    }
    let net_in_reserve = state
        .raw_vault_in
        .checked_sub(state.pending_protocol_fee_in)?
        .checked_sub(state.pending_fund_fee_in)?
        .checked_sub(state.pending_creator_fee_in)?;
    let net_out_reserve = state
        .raw_vault_out
        .checked_sub(state.pending_protocol_fee_out)?
        .checked_sub(state.pending_fund_fee_out)?
        .checked_sub(state.pending_creator_fee_out)?;
    if net_in_reserve == 0 || net_out_reserve == 0 {
        return None;
    }
    let transfer_fee_in = capped_t22_fee(
        amount_in,
        state.token_in_t22_fee_bps,
        state.token_in_t22_max_fee_raw,
    )?;
    let actual_in = amount_in.checked_sub(transfer_fee_in)?;
    // Fee-side direction (program `take_fees_on_input` /
    // `take_creator_fee_on_output`): trade fee always on input; creator
    // fee on input (combined rate, single ceil, proportional split) or
    // on the curve output (ceil on output), never both.
    let input_rate = state
        .trade_fee_rate
        .checked_add(if state.creator_on_input {
            state.creator_fee_rate
        } else {
            0
        })?;
    if input_rate >= CLMM_FEE_DENOMINATOR {
        return None;
    }
    let total_input_fee =
        ceil_div_u128_checked(actual_in.checked_mul(input_rate)?, CLMM_FEE_DENOMINATOR)?;
    let (trade_fee, creator_fee_in) = if state.creator_on_input && state.creator_fee_rate > 0 {
        let creator_part = total_input_fee.checked_mul(state.creator_fee_rate)? / input_rate;
        (total_input_fee.checked_sub(creator_part)?, creator_part)
    } else {
        (total_input_fee, 0)
    };
    // Sub-splits round DOWN (ported semantics; informational for the route).
    let protocol_fee = trade_fee.checked_mul(state.protocol_fee_rate)? / CLMM_FEE_DENOMINATOR;
    let fund_fee = trade_fee.checked_mul(state.fund_fee_rate)? / CLMM_FEE_DENOMINATOR;
    let net_in = actual_in.checked_sub(total_input_fee)?;
    let denom = net_in_reserve.checked_add(net_in)?;
    let amount_out_before_t22 = net_in.checked_mul(net_out_reserve)? / denom;
    let creator_fee_out = if state.creator_on_input || state.creator_fee_rate == 0 {
        0
    } else {
        ceil_div_u128_checked(
            amount_out_before_t22.checked_mul(state.creator_fee_rate)?,
            CLMM_FEE_DENOMINATOR,
        )?
    };
    let after_creator = amount_out_before_t22.checked_sub(creator_fee_out)?;
    // Token-2022 output fee applies to the amount actually transferred
    // (after any creator fee retained by the vault).
    let transfer_fee_out = capped_t22_fee(
        after_creator,
        state.token_out_t22_fee_bps,
        state.token_out_t22_max_fee_raw,
    )?;
    let net_amount_out = after_creator.checked_sub(transfer_fee_out)?;
    Some(CpmmQuote {
        transfer_fee_in,
        trade_fee,
        creator_fee: creator_fee_in.checked_add(creator_fee_out)?,
        protocol_fee,
        fund_fee,
        amount_out_before_t22,
        transfer_fee_out,
        net_amount_out,
    })
}

/// Two-leg Raydium CPMM cycle, with both states normalized to the
/// actual swap direction (A->B on leg 1, B->A on leg 2).
///
/// The caller is responsible for verifying mint continuity and a common
/// immutable snapshot before constructing this route. The analytical seed
/// is enabled only for uncapped proportional-fee states; exact integer
/// quotes remain authoritative.
pub struct RaydiumCpmmCycleRoute<'a> {
    pub first: &'a CpmmNetState,
    pub second: &'a CpmmNetState,
}

fn cpmm_closed_form_leg(state: &CpmmNetState) -> Option<ConstantProductLeg> {
    // Token-2022 fee caps and epoch transitions make the fee non-proportional.
    // Keep those routes on the generic exact optimizer instead.
    if state.token_in_t22_fee_bps != 0 || state.token_out_t22_fee_bps != 0 {
        return None;
    }
    let reserve_in = state
        .raw_vault_in
        .checked_sub(state.pending_protocol_fee_in)?
        .checked_sub(state.pending_fund_fee_in)?
        .checked_sub(state.pending_creator_fee_in)?;
    let reserve_out = state
        .raw_vault_out
        .checked_sub(state.pending_protocol_fee_out)?
        .checked_sub(state.pending_fund_fee_out)?
        .checked_sub(state.pending_creator_fee_out)?;
    let input_fee = state
        .trade_fee_rate
        .checked_add(if state.creator_on_input {
            state.creator_fee_rate
        } else {
            0
        })?;
    let output_fee = if state.creator_on_input {
        0
    } else {
        state.creator_fee_rate
    };
    Some(ConstantProductLeg {
        reserve_in,
        reserve_out,
        input_fee_numerator: input_fee,
        output_fee_numerator: output_fee,
        fee_denominator: CLMM_FEE_DENOMINATOR,
    })
}

impl ExactRoute for RaydiumCpmmCycleRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let first = quote_cpmm_base_input(self.first, amount_in_raw)?;
        if first.net_amount_out == 0 {
            return None;
        }
        let second = quote_cpmm_base_input(self.second, first.net_amount_out)?;
        (second.net_amount_out > 0).then_some(second.net_amount_out)
    }

    fn analytical_candidates(&self, flash_fee_sf: u64, lo_raw: u128, hi_raw: u128) -> Vec<u128> {
        let Some(first) = cpmm_closed_form_leg(self.first) else {
            return Vec::new();
        };
        let Some(second) = cpmm_closed_form_leg(self.second) else {
            return Vec::new();
        };
        two_leg_cpmm_candidate(first, second, flash_fee_sf, lo_raw, hi_raw)
            .into_iter()
            .collect()
    }
}

pub struct RaydiumCpmmRoute {
    pub state: CpmmNetState,
}

impl ExactRoute for RaydiumCpmmRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let q = quote_cpmm_base_input(&self.state, amount_in_raw)?;
        if q.net_amount_out == 0 {
            None
        } else {
            Some(q.net_amount_out)
        }
    }

    fn constant_product_leg(&self) -> Option<ConstantProductLeg> {
        cpmm_closed_form_leg(&self.state)
    }
    // Smooth constant-product curve: no regime boundaries; ceiling probed.
}

// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------
// Raydium AMM v4 — constant-product route on net vault reserves.
// Math (knowledge/raydium/products/amm-v4/math.md):
//   fee = ceil(amount_in * swap_fee_numerator / swap_fee_denominator)
//   amount_out = (amount_in - fee) * out_reserve / (in_reserve + amount_in - fee)
// Reserves are vault balances minus accrued PnL (caller subtracts
// need_take_pnl_* before constructing this state).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmmV4State {
    pub reserve_coin_net: u128,
    pub reserve_pc_net: u128,
    pub swap_fee_numerator: u64,
    pub swap_fee_denominator: u64,
}

pub struct RaydiumAmmV4Route {
    pub state: AmmV4State,
    /// `true`: coin in -> pc out.
    pub coin_to_pc: bool,
}

impl ExactRoute for RaydiumAmmV4Route {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if amount_in_raw == 0 || st.swap_fee_denominator == 0 {
            return None;
        }
        if st.swap_fee_numerator >= st.swap_fee_denominator {
            return None;
        }
        let (in_res, out_res) = if self.coin_to_pc {
            (st.reserve_coin_net, st.reserve_pc_net)
        } else {
            (st.reserve_pc_net, st.reserve_coin_net)
        };
        if in_res == 0 || out_res == 0 {
            return None;
        }
        let fee = ceil_div_u128_checked(
            amount_in_raw.checked_mul(u128::from(st.swap_fee_numerator))?,
            u128::from(st.swap_fee_denominator),
        )?;
        let after_fee = amount_in_raw.checked_sub(fee)?;
        if after_fee == 0 {
            return None;
        }
        let denom = in_res.checked_add(after_fee)?;
        let out = mul_div_u128(after_fee, out_res, denom)?;
        if out == 0 {
            None
        } else {
            Some(out)
        }
    }

    fn constant_product_leg(&self) -> Option<ConstantProductLeg> {
        let st = &self.state;
        if st.swap_fee_denominator == 0 || st.swap_fee_numerator >= st.swap_fee_denominator {
            return None;
        }
        let (reserve_in, reserve_out) = if self.coin_to_pc {
            (st.reserve_coin_net, st.reserve_pc_net)
        } else {
            (st.reserve_pc_net, st.reserve_coin_net)
        };
        Some(ConstantProductLeg {
            reserve_in,
            reserve_out,
            input_fee_numerator: u128::from(st.swap_fee_numerator),
            output_fee_numerator: 0,
            fee_denominator: u128::from(st.swap_fee_denominator),
        })
    }
    // Smooth constant-product curve: no regime boundaries; ceiling probed.
}

// ---------------------------------------------------------------------------
// PumpSwap (pump.fun AMM) — constant-product route on net vault reserves.
// Program `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` (IDL pump_amm.json,
// pump-fun/pump-public-docs). Exact-in semantics mirror the official SDK
// (@pump-fun/pump-swap-sdk buyQuoteInput/sellBaseInput, verified 2026-12-24):
//   sell (base -> quote): raw = floor(quote_res * in / (base_res + in));
//     fees = Σ ceil(raw * bps_i / 10000) deducted from raw output.
//   buy  (quote -> base): effective = floor(in * 10000 / (10000 + Σbps));
//     out = floor(base_res * effective / (quote_res + effective)).
// Fee bps are caller-resolved (GlobalConfig or FeeProgram tiers); creator
// bps must already be zeroed by the caller when coin_creator is the default
// pubkey (SDK rule). Token-2022 transfer fees are excluded on input and
// deducted on output like other adapters (DERIVED from per-mint token
// program accounts in buy/sell account lists).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PumpSwapState {
    pub reserve_base_raw: u128,
    pub reserve_quote_raw: u128,
    pub lp_fee_bps: u64,
    pub protocol_fee_bps: u64,
    pub creator_fee_bps: u64,
    pub token_in_t22_fee_bps: u128,
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_fee_bps: u128,
    pub token_out_t22_max_fee_raw: Option<u128>,
}

pub struct PumpSwapRoute {
    pub state: PumpSwapState,
    /// `true`: base token in -> quote out (program `sell`).
    /// `false`: quote token in -> base out (program `buy_exact_quote_in`).
    pub base_is_input: bool,
}

impl ExactRoute for PumpSwapRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if amount_in_raw == 0 || st.reserve_base_raw == 0 || st.reserve_quote_raw == 0 {
            return None;
        }
        let t22_in = capped_t22_fee(
            amount_in_raw,
            st.token_in_t22_fee_bps,
            st.token_in_t22_max_fee_raw,
        )?;
        let after_t22_in = amount_in_raw.checked_sub(t22_in)?;
        if after_t22_in == 0 {
            return None;
        }
        let net = if self.base_is_input {
            // sell: raw curve output, then per-component ceil fees on output.
            let raw = mul_div_u128(
                st.reserve_quote_raw,
                after_t22_in,
                st.reserve_base_raw.checked_add(after_t22_in)?,
            )?;
            if raw == 0 {
                return None;
            }
            let mut fees: u128 = 0;
            for bps in [st.lp_fee_bps, st.protocol_fee_bps, st.creator_fee_bps] {
                if bps > 0 {
                    fees = fees.checked_add(ceil_div_u128_checked(
                        raw.checked_mul(u128::from(bps))?,
                        10_000,
                    )?)?;
                }
            }
            raw.checked_sub(fees)?
        } else {
            // buy: aggregate-bps effective input, then curve output (floor).
            let total_bps = u128::from(st.lp_fee_bps)
                .checked_add(u128::from(st.protocol_fee_bps))?
                .checked_add(u128::from(st.creator_fee_bps))?;
            let effective = mul_div_u128(after_t22_in, 10_000, 10_000u128.checked_add(total_bps)?)?;
            if effective == 0 {
                return None;
            }
            mul_div_u128(
                st.reserve_base_raw,
                effective,
                st.reserve_quote_raw.checked_add(effective)?,
            )?
        };
        if net == 0 {
            return None;
        }
        let t22_out = capped_t22_fee(net, st.token_out_t22_fee_bps, st.token_out_t22_max_fee_raw)?;
        match net.checked_sub(t22_out) {
            Some(v) if v > 0 => Some(v),
            _ => None,
        }
    }
    // Smooth constant-product curve: no regime boundaries; ceiling probed.
}

// ---------------------------------------------------------------------------
// Orca Whirlpools — concentrated-liquidity route (PURE SLICE, Part 2).
// Program `whirlKpTjcdePnAnSSy1PFX5fhNPB9SypGWBYMqGs` (orca-so/whirlpools).
// Semantics mirror rust-sdk core `compute_swap` (specified_input=true):
// per-step fee = floor(remaining * (1_000_000 - fee_rate) / 1_000_000)
// withheld from input; amount deltas are the standard CLMM
// delta_a = L*Δsqrt*2^64/(lower*upper), delta_b = L*Δsqrt/2^64 with
// input-side ceilings (round-up) and output-side floors — the same step
// helpers (exact U256 deltas below). Crossing: a_to_b (price down)
// L -= liquidity_net; b_to_a (price up) L += liquidity_net.
// NOT wired into live eligibility: no live decode→graph→tx path yet
// (swap instruction + tick-array fetching remain unimplemented), and
// adaptive-fee whirlpools are unsupported (constant fee_rate only —
// `complete` asserts caller fetched all initialized ticks in direction).
// Rounding mirrors core single-division deltas; still labeled
// DERIVED_FORMULA pending a simulation differential.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrcaTickBoundary {
    pub tick_index: i32,
    pub liquidity_net: i128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrcaWhirlpoolState {
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub tick_current_index: i32,
    pub fee_rate_millionths: u32,
    pub ticks: Vec<OrcaTickBoundary>,
    pub complete: bool,
    pub token_in_t22_fee_bps: u128,
    pub token_in_t22_max_fee_raw: Option<u128>,
    pub token_out_t22_fee_bps: u128,
    pub token_out_t22_max_fee_raw: Option<u128>,
}

pub struct OrcaWhirlpoolRoute {
    pub state: OrcaWhirlpoolState,
    /// `true`: token A in -> token B out (price decreases).
    pub a_to_b: bool,
}

impl OrcaWhirlpoolRoute {
    fn ordered_ticks(&self) -> Vec<OrcaTickBoundary> {
        let mut ticks: Vec<OrcaTickBoundary> = self
            .state
            .ticks
            .iter()
            .copied()
            .filter(|t| {
                if self.a_to_b {
                    t.tick_index <= self.state.tick_current_index
                } else {
                    t.tick_index > self.state.tick_current_index
                }
            })
            .collect();
        ticks.sort_by_key(|t| t.tick_index);
        if self.a_to_b {
            ticks.reverse();
        }
        ticks
    }

    fn fee_gross_up(&self, net_needed: u128) -> Option<u128> {
        let fee = self.state.fee_rate_millionths;
        if fee == 0 {
            return Some(net_needed);
        }
        if fee >= 1_000_000 {
            return None;
        }
        // reverse_apply_swap_fee: ceil(net * 1e6 / (1e6 - fee))
        mul_div_ceil_u128(net_needed, 1_000_000, u128::from(1_000_000 - fee))
    }
}

fn u256_add(a: (u128, u128), b: (u128, u128)) -> Option<(u128, u128)> {
    let (lo, c1) = a.1.overflowing_add(b.1);
    let (hi, c2) = a.0.overflowing_add(b.0);
    let (hi, c3) = hi.overflowing_add(u128::from(c1));
    if c2 || c3 {
        None
    } else {
        Some((hi, lo))
    }
}

fn u256_sub(a: (u128, u128), b: (u128, u128)) -> (u128, u128) {
    let (lo, borrow) = a.1.overflowing_sub(b.1);
    (a.0.wrapping_sub(b.0).wrapping_sub(u128::from(borrow)), lo)
}

fn u256_shl64(v: (u128, u128)) -> Option<(u128, u128)> {
    if v.0 >> 64 != 0 {
        return None;
    }
    Some(((v.0 << 64) | (v.1 >> 64), v.1 << 64))
}

/// Exact U256/U256 division (quotient must fit u128), mirroring core
/// `try_get_amount_delta_a` single-division rounding.
fn div_u256_by_u256(num: (u128, u128), den: (u128, u128)) -> Option<(u128, (u128, u128))> {
    if den == (0, 0) {
        return None;
    }
    let mut rem: (u128, u128) = (0, 0);
    let mut q_hi: u128 = 0;
    let mut q_lo: u128 = 0;
    for i in (0..256u32).rev() {
        let bit = if i >= 128 {
            (num.0 >> (i - 128)) & 1
        } else {
            (num.1 >> i) & 1
        };
        rem = ((rem.0 << 1) | (rem.1 >> 127), (rem.1 << 1) | bit);
        if rem.0 > den.0 || (rem.0 == den.0 && rem.1 >= den.1) {
            rem = u256_sub(rem, den);
            if i >= 128 {
                q_hi |= 1u128 << (i - 128);
            } else {
                q_lo |= 1u128 << i;
            }
        }
    }
    if q_hi != 0 {
        return None;
    }
    Some((q_lo, rem))
}

fn orca_delta_a(sp1: u128, sp2: u128, l: u128, round_up: bool) -> Option<u128> {
    let (lower, upper) = if sp1 <= sp2 { (sp1, sp2) } else { (sp2, sp1) };
    let diff = upper.checked_sub(lower)?;
    let num = u256_shl64(mul_u128_to_u256(l, diff))?;
    let den = mul_u128_to_u256(lower, upper);
    let (q, rem) = div_u256_by_u256(num, den)?;
    if round_up && rem != (0, 0) {
        q.checked_add(1)
    } else {
        Some(q)
    }
}

fn orca_delta_b(sp1: u128, sp2: u128, l: u128, round_up: bool) -> Option<u128> {
    let (lower, upper) = if sp1 <= sp2 { (sp1, sp2) } else { (sp2, sp1) };
    let diff = upper.checked_sub(lower)?;
    let (hi, lo) = mul_u128_to_u256(l, diff);
    if hi >> 64 != 0 {
        return None;
    }
    let mut result = (hi << 64) | (lo >> 64);
    if round_up && (lo & u64::MAX as u128) != 0 {
        result = result.checked_add(1)?;
    }
    Some(result)
}

fn orca_next_sqrt_from_a(sp: u128, l: u128, amount_after_fee: u128) -> Option<u128> {
    if amount_after_fee == 0 {
        return Some(sp);
    }
    let numerator = u256_shl64(mul_u128_to_u256(l, sp))?;
    let liq_shifted = mul_u128_to_u256(l, 1u128 << 64);
    let p = mul_u128_to_u256(sp, amount_after_fee);
    let denominator = u256_add(liq_shifted, p)?;
    let (q, rem) = div_u256_by_u256(numerator, denominator)?;
    if rem != (0, 0) {
        q.checked_add(1)
    } else {
        Some(q)
    }
}

fn orca_next_sqrt_from_b(sp: u128, l: u128, amount_after_fee: u128) -> Option<u128> {
    if amount_after_fee == 0 {
        return Some(sp);
    }
    let (hi, lo) = mul_u128_to_u256(amount_after_fee, 1u128 << 64);
    let delta = div_u256_by_u128(hi, lo, l)?;
    sp.checked_add(delta)
}

impl ExactRoute for OrcaWhirlpoolRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if amount_in_raw == 0 || st.sqrt_price_x64 == 0 || st.fee_rate_millionths >= 1_000_000 {
            return None;
        }
        let t22_in = capped_t22_fee(
            amount_in_raw,
            st.token_in_t22_fee_bps,
            st.token_in_t22_max_fee_raw,
        )?;
        let mut remaining = amount_in_raw.checked_sub(t22_in)?;
        if remaining == 0 {
            return None;
        }
        let a_to_b = self.a_to_b;
        let mut sp = st.sqrt_price_x64;
        let mut l_i = i128::try_from(st.liquidity).ok()?;
        let mut total_out: u128 = 0;
        let ticks = self.ordered_ticks();
        let mut idx = 0usize;
        loop {
            if remaining == 0 {
                break;
            }
            if l_i <= 0 {
                return None;
            }
            let l = u128::try_from(l_i).ok()?;
            let target_sp = match ticks.get(idx) {
                Some(t) => Some(dlmm_pro_sqrt_price_q64(t.tick_index).ok()?),
                None => {
                    if !st.complete {
                        return None;
                    }
                    None
                }
            };
            // Exact-in step (core compute_swap_step, specified_input=true):
            // amount_calculated = apply_fee(remaining) with floor division.
            let eff = mul_div_u128(
                remaining,
                u128::from(1_000_000 - st.fee_rate_millionths),
                1_000_000,
            )?;
            let reach_target = match target_sp {
                Some(target) => {
                    let fixed_in = if a_to_b {
                        orca_delta_a(sp, target, l, true)?
                    } else {
                        orca_delta_b(sp, target, l, true)?
                    };
                    fixed_in <= eff
                }
                None => false,
            };
            if reach_target {
                let target = target_sp.expect("reach target");
                let fixed_in = if a_to_b {
                    orca_delta_a(sp, target, l, true)?
                } else {
                    orca_delta_b(sp, target, l, true)?
                };
                let gross_needed = self.fee_gross_up(fixed_in)?;
                let out = if a_to_b {
                    orca_delta_b(sp, target, l, false)?
                } else {
                    orca_delta_a(sp, target, l, false)?
                };
                total_out = total_out.checked_add(out)?;
                remaining = remaining.checked_sub(gross_needed)?;
                sp = target;
                let t = ticks[idx];
                l_i = if a_to_b {
                    l_i.checked_sub(t.liquidity_net)?
                } else {
                    l_i.checked_add(t.liquidity_net)?
                };
                idx += 1;
            } else {
                let next_sp = if a_to_b {
                    orca_next_sqrt_from_a(sp, l, eff)?
                } else {
                    orca_next_sqrt_from_b(sp, l, eff)?
                };
                if next_sp == sp {
                    return None;
                }
                let out = if a_to_b {
                    orca_delta_b(sp, next_sp, l, false)?
                } else {
                    orca_delta_a(sp, next_sp, l, false)?
                };
                total_out = total_out.checked_add(out)?;
                remaining = 0;
            }
        }
        if total_out == 0 {
            return None;
        }
        let t22_out = capped_t22_fee(
            total_out,
            st.token_out_t22_fee_bps,
            st.token_out_t22_max_fee_raw,
        )?;
        match total_out.checked_sub(t22_out) {
            Some(v) if v > 0 => Some(v),
            _ => None,
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        let st = &self.state;
        if st.liquidity == 0 || st.sqrt_price_x64 == 0 {
            return Vec::new();
        }
        let a_to_b = self.a_to_b;
        let mut sp = st.sqrt_price_x64;
        let Ok(mut l_i) = i128::try_from(st.liquidity) else {
            return Vec::new();
        };
        let mut cum_gross: u128 = 0;
        let mut out = Vec::new();
        for t in self.ordered_ticks() {
            if l_i <= 0 {
                break;
            }
            let Ok(l) = u128::try_from(l_i) else { break };
            let Ok(target_sp) = dlmm_pro_sqrt_price_q64(t.tick_index) else {
                break;
            };
            let fixed_in = if a_to_b {
                orca_delta_a(sp, target_sp, l, true)
            } else {
                orca_delta_b(sp, target_sp, l, true)
            };
            let Some(fixed_in) = fixed_in else { break };
            let Some(gross) = self.fee_gross_up(fixed_in) else {
                break;
            };
            cum_gross = match cum_gross.checked_add(gross) {
                Some(v) => v,
                None => break,
            };
            let user_gross = t22_gross_up_amount(
                cum_gross,
                st.token_in_t22_fee_bps,
                st.token_in_t22_max_fee_raw,
            )
            .unwrap_or(cum_gross);
            out.push(user_gross);
            sp = target_sp;
            l_i = if a_to_b {
                match l_i.checked_sub(t.liquidity_net) {
                    Some(v) => v,
                    None => break,
                }
            } else {
                match l_i.checked_add(t.liquidity_net) {
                    Some(v) => v,
                    None => break,
                }
            };
        }
        out
    }
}

// Generic multi-hop composition over trait-object legs.
// ---------------------------------------------------------------------------

/// Folds legs sequentially asserting each leg's output feeds the next.
///
/// Later-leg boundaries/ceilings live in intermediate-token units, so they
/// are mapped back to borrow units by **inverse quotes** over the prefix
/// fold (`invert_prefix_at_least` / `invert_prefix_at_most`): exponential
/// bracketing + binary search on the prefix `final_out`. This relies on
/// prefix output being non-decreasing in input over the feasible interval
/// (true for AMM quotes; small rounding steps are handled by emitting
/// `x-1/x/x+1` candidates). Boundaries are only *candidates* — the
/// optimizer always re-evaluates them with exact quotes, so an imperfect
/// inversion can waste budget but never fabricate profit. The liquidity
/// ceiling candidate is verified feasible by construction (it is the
/// largest probed input whose prefix output is `Some` and within the leg
/// ceiling), so it never overstates reachable liquidity.
pub struct MultiHopRoute<'a> {
    pub legs: Vec<&'a dyn ExactRoute>,
}

fn prefix_final_out(legs: &[&dyn ExactRoute], amount_in_raw: u128) -> Option<u128> {
    let mut cur = amount_in_raw;
    for leg in legs {
        cur = leg.final_out(cur)?;
        if cur == 0 {
            return None;
        }
    }
    Some(cur)
}

/// Smallest borrow input whose prefix output is `Some(out >= target)`
/// (assuming prefix output is non-decreasing over its feasible interval).
/// `None` only when no feasible prefix output was ever observed.
fn invert_prefix_at_least(legs: &[&dyn ExactRoute], target: u128) -> Option<u128> {
    if legs.is_empty() {
        return Some(target);
    }
    if target == 0 {
        return Some(1);
    }
    // Exponential bracketing: lo = largest probed input with output < target
    // (0 = none yet), hi = first input with output >= target or infeasible.
    let mut lo: u128 = 0;
    let mut hi: u128 = 1;
    let mut best: Option<u128> = None;
    for _ in 0..129 {
        match prefix_final_out(legs, hi) {
            Some(out) if out >= target => {
                best = Some(hi);
                break;
            }
            Some(_) => {
                lo = hi;
            }
            None => {
                // Infeasible at hi: beyond prefix liquidity (stop if we
                // already have a feasible below-target point), or dust
                // rounding at tiny inputs (keep doubling).
                if lo > 0 {
                    break;
                }
            }
        }
        if hi == u128::MAX {
            return best;
        }
        hi = hi.saturating_mul(2);
    }
    if lo == 0 && best.is_none() {
        // No feasible prefix output observed at any probed size.
        return None;
    }
    // Binary search (lo, hi]: Some(>=target) -> hi, Some(<target) -> lo,
    // None (beyond prefix liquidity) -> hi (regime change is at/below hi).
    while lo.saturating_add(1) < hi {
        let mid = lo + (hi - lo) / 2;
        match prefix_final_out(legs, mid) {
            Some(out) if out >= target => {
                hi = mid;
                best = Some(mid);
            }
            Some(_) => {
                lo = mid;
            }
            None => {
                hi = mid;
            }
        }
    }
    best.or(Some(hi))
}

/// Largest borrow input whose prefix output is `Some(out <= max_out)`.
/// The result is verified feasible by construction (binary search only
/// advances `lo` on probed-feasible points), never an overstatement.
fn invert_prefix_at_most(legs: &[&dyn ExactRoute], max_out: u128) -> Option<u128> {
    if legs.is_empty() {
        return Some(max_out);
    }
    let feasible =
        |x: u128| -> bool { prefix_final_out(legs, x).is_some_and(|out| out <= max_out) };
    let mut lo: u128 = 0; // largest verified-feasible input (0 = none yet)
    let mut hi: u128 = 1;
    for _ in 0..129 {
        if feasible(hi) {
            lo = hi;
        } else if lo > 0 || prefix_final_out(legs, hi).is_some() {
            // Output exceeded the ceiling, or infeasible beyond a known
            // feasible point: bracket found.
            break;
        }
        if hi == u128::MAX {
            return if lo > 0 { Some(lo) } else { None };
        }
        hi = hi.saturating_mul(2);
    }
    if lo == 0 {
        return None;
    }
    while lo.saturating_add(1) < hi {
        let mid = lo + (hi - lo) / 2;
        if feasible(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}

impl ExactRoute for MultiHopRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if self.legs.is_empty() || amount_in_raw == 0 {
            return None;
        }
        prefix_final_out(&self.legs, amount_in_raw)
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        let mut out: Vec<u128> = Vec::new();
        for (i, leg) in self.legs.iter().enumerate() {
            for b in leg.boundary_inputs() {
                if i == 0 {
                    out.push(b);
                } else if let Some(x) = invert_prefix_at_least(&self.legs[..i], b) {
                    out.push(x.saturating_sub(1));
                    out.push(x);
                    out.push(x.saturating_add(1));
                }
            }
        }
        out
    }

    fn analytical_candidates(&self, flash_fee_sf: u64, lo_raw: u128, hi_raw: u128) -> Vec<u128> {
        if self.legs.len() != 2 {
            return Vec::new();
        }
        let Some(first) = self.legs[0].constant_product_leg() else {
            return Vec::new();
        };
        let Some(second) = self.legs[1].constant_product_leg() else {
            return Vec::new();
        };
        two_leg_cpmm_candidate(first, second, flash_fee_sf, lo_raw, hi_raw)
            .into_iter()
            .collect()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        let mut cap: Option<u128> = None;
        for (i, leg) in self.legs.iter().enumerate() {
            let Some(leg_max) = leg.liquidity_max_in() else {
                continue;
            };
            let cand = if i == 0 {
                Some(leg_max)
            } else {
                invert_prefix_at_most(&self.legs[..i], leg_max)
            };
            if let Some(c) = cand {
                cap = Some(cap.map_or(c, |prev| prev.min(c)));
            }
        }
        cap
    }
}

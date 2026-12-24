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
use crate::dlmm::{BinState, LbPairParams};
use crate::math::{
    bin_price_q64, dlmm_fee_amount, dlmm_swap_in_bin, dlmm_total_fee_rate, DLMM_MAX_FEE_RATE,
    FEE_DENOMINATOR,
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
    let volatility = params.updated_volatility(now);
    let rate = match dlmm_total_fee_rate(
        base_fee,
        volatility,
        u128::from(params.bin_step_bps),
        params.variable_fee_control,
        DLMM_MAX_FEE_RATE,
    ) {
        Ok(v) => v,
        Err(_) => return out,
    };
    let step_out = |input: u128, price: u128| -> Option<u128> {
        if params.fee_on_input {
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
        if available_out > 0 {
            // Smallest input whose step output reaches available_out.
            let mut lo = 0u128;
            let mut hi = 1u128;
            let mut found = false;
            for _ in 0..128 {
                match step_out(hi, price) {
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
                    match step_out(mid, price) {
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
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DammV2State {
    pub liquidity: u128,
    pub sqrt_price: u128,
    pub sqrt_min_price: u128,
    pub sqrt_max_price: u128,
    pub cliff_fee_numerator: u64,
    pub dynamic_fee_initialized: bool,
    pub variable_fee_control: u32,
    pub bin_step: u16,
    pub volatility_accumulator: u128,
}

pub struct DammV2Route {
    pub state: DammV2State,
    /// `true`: token A in -> token B out.
    pub a_to_b: bool,
}

impl DammV2Route {
    fn total_rate(&self) -> Option<u128> {
        let base_rate = u128::from(self.state.cliff_fee_numerator).min(DLMM_MAX_FEE_RATE);
        if self.state.dynamic_fee_initialized {
            dlmm_total_fee_rate(
                base_rate,
                self.state.volatility_accumulator,
                u128::from(self.state.bin_step),
                u128::from(self.state.variable_fee_control),
                DLMM_MAX_FEE_RATE,
            )
            .ok()
        } else {
            Some(base_rate)
        }
    }

    /// Gross input that drives the sqrt price exactly to its clamp.
    fn boundary_gross(&self) -> Option<u128> {
        let rate = self.total_rate()?;
        let l = self.state.liquidity;
        let sp = self.state.sqrt_price;
        let net_needed = if self.a_to_b {
            let sp_min = self.state.sqrt_min_price.max(1);
            if sp <= sp_min {
                return None;
            }
            mul_div_u128(l, sp - sp_min, sp_min)?
        } else {
            let sp_max = self.state.sqrt_max_price.max(sp);
            if sp_max <= sp {
                return None;
            }
            // net = (sp_max - sp) * L / 2^128
            mul_shift_r128(sp_max - sp, l)?
        };
        gross_from_net_fee_on_input(net_needed, rate)
    }
}

impl ExactRoute for DammV2Route {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let st = &self.state;
        if st.liquidity == 0 || st.sqrt_price == 0 {
            return None;
        }
        let rate = self.total_rate()?;
        if rate >= FEE_DENOMINATOR {
            return None;
        }
        let fee_in = dlmm_fee_amount(amount_in_raw, rate, true).ok()?;
        let net_in = amount_in_raw.checked_sub(fee_in)?;
        if net_in == 0 {
            return None;
        }
        let l = st.liquidity;
        let sp = st.sqrt_price;
        let out = if self.a_to_b {
            let sp_min = st.sqrt_min_price.max(1);
            let next_sp = match net_in.checked_mul(sp) {
                Some(prod) => mul_div_u128(l, sp, l.checked_add(prod)?)?.max(sp_min),
                None => sp_min,
            };
            if next_sp >= sp {
                return None;
            }
            mul_shift_r128(l, sp - next_sp)?
        } else {
            let sp_max = st.sqrt_max_price.max(sp);
            let delta_sp = shift_l128_div(net_in, l)?;
            let next_sp = sp.saturating_add(delta_sp).min(sp_max);
            if next_sp <= sp {
                return None;
            }
            let step1 = mul_div_u128(l, next_sp - sp, sp)?;
            div_u256_by_u128(0, step1, next_sp)?
        };
        if out == 0 {
            None
        } else {
            Some(out)
        }
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        self.boundary_gross().into_iter().collect()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        self.boundary_gross()
    }
}

// ---------------------------------------------------------------------------
// Raydium CLMM — active-range-only exact-in route.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaydiumClmmState {
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub trade_fee_rate_1e6: u32,
    /// Sqrt price X64 of the next tick boundary in the swap direction.
    /// `None` = caller asserts the whole quote stays in the active range.
    pub next_tick_sqrt_price_x64: Option<u128>,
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
        // Ceiling within one raw unit via floored U256 division + 1.
        mul_div_u128(
            net_needed,
            CLMM_FEE_DENOMINATOR,
            CLMM_FEE_DENOMINATOR - fee_1e6,
        )
        .map(|q| q.saturating_add(1))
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
        let fee_in =
            ceil_div_u128_checked(amount_in_raw.checked_mul(fee_1e6)?, CLMM_FEE_DENOMINATOR)?;
        let net_in = amount_in_raw.checked_sub(fee_in)?;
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
        Some(out)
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
}

/// Parabolic dynamic-fee surcharge parameters (pool's snapshotted
/// `DynamicFeeInfo` calibration + runtime volatility accumulator).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClmmDynamicFeeParams {
    pub dynamic_fee_control: u128,
    pub volatility_accumulator: u128,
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

fn clmm_gross_from_net(net: u128, fee_1e6: u128) -> Option<u128> {
    if fee_1e6 >= CLMM_FEE_DENOMINATOR {
        return None;
    }
    // Exact ceiling: with zero fee the boundary gross equals net exactly.
    mul_div_ceil_u128(net, CLMM_FEE_DENOMINATOR, CLMM_FEE_DENOMINATOR - fee_1e6)
}

/// Raydium CLMM multi-tick exact-in route over fetched tick boundaries.
///
/// Walk semantics (LP curve only; limit-order matching inside `SwapV2` is
/// not modeled and is documented as a remaining gap):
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
    pub complete: bool,
}

impl RaydiumClmmMultiTickRoute {
    fn fee_1e6(&self) -> Option<u128> {
        clmm_effective_fee_rate_1e6(
            u128::from(self.trade_fee_rate_1e6),
            u128::from(self.tick_spacing),
            self.dynamic_fee.as_ref(),
        )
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
        let Some(fee) = self.fee_1e6() else {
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
            if let Some(g) = clmm_gross_from_net(cum_net, fee) {
                if out.last().copied() != Some(g) {
                    out.push(g);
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
        let fee = self.fee_1e6()?;
        let fee_in = ceil_div_u128_checked(amount_in_raw.checked_mul(fee)?, CLMM_FEE_DENOMINATOR)?;
        let mut remaining = amount_in_raw.checked_sub(fee_in)?;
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
                    let (_, out) = clmm_step_out(remaining, sp, l, self.zero_for_one)?;
                    total_out = total_out.checked_add(out)?;
                    break;
                }
                Some(t) => {
                    let net_needed = clmm_net_to_sqrt(sp, l, t.sqrt_price_x64, self.zero_for_one)?;
                    if remaining < net_needed {
                        let (_, out) = clmm_step_out(remaining, sp, l, self.zero_for_one)?;
                        total_out = total_out.checked_add(out)?;
                        break;
                    }
                    // Consume exactly to the tick, cross it, continue.
                    let (_, out) = clmm_step_out(net_needed, sp, l, self.zero_for_one)?;
                    total_out = total_out.checked_add(out)?;
                    remaining = remaining.checked_sub(net_needed)?;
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpmmQuote {
    pub transfer_fee_in: u128,
    pub trade_fee: u128,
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
    let transfer_fee_in = if state.token_in_t22_fee_bps > 0 {
        ceil_div_u128_checked(amount_in.checked_mul(state.token_in_t22_fee_bps)?, 10_000)?
    } else {
        0
    };
    let actual_in = amount_in.checked_sub(transfer_fee_in)?;
    let trade_fee = ceil_div_u128_checked(
        actual_in.checked_mul(state.trade_fee_rate)?,
        CLMM_FEE_DENOMINATOR,
    )?;
    // Sub-splits round DOWN (ported semantics; informational for the route).
    let protocol_fee = trade_fee.checked_mul(state.protocol_fee_rate)? / CLMM_FEE_DENOMINATOR;
    let fund_fee = trade_fee.checked_mul(state.fund_fee_rate)? / CLMM_FEE_DENOMINATOR;
    let net_in = actual_in.checked_sub(trade_fee)?;
    let denom = net_in_reserve.checked_add(net_in)?;
    let amount_out_before_t22 = net_in.checked_mul(net_out_reserve)? / denom;
    let transfer_fee_out = if state.token_out_t22_fee_bps > 0 {
        ceil_div_u128_checked(
            amount_out_before_t22.checked_mul(state.token_out_t22_fee_bps)?,
            10_000,
        )?
    } else {
        0
    };
    let net_amount_out = amount_out_before_t22.checked_sub(transfer_fee_out)?;
    Some(CpmmQuote {
        transfer_fee_in,
        trade_fee,
        protocol_fee,
        fund_fee,
        amount_out_before_t22,
        transfer_fee_out,
        net_amount_out,
    })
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
    // Smooth constant-product curve: no regime boundaries; ceiling probed.
}

// ---------------------------------------------------------------------------
// Generic multi-hop composition over trait-object legs.
// ---------------------------------------------------------------------------

/// Folds legs sequentially asserting each leg's output feeds the next.
/// Boundaries/liquidity ceiling are taken from the **first** leg only:
/// later-leg boundaries live in intermediate-token units and cannot be
/// mapped back to borrow units without inverse quotes.
pub struct MultiHopRoute<'a> {
    pub legs: Vec<&'a dyn ExactRoute>,
}

impl ExactRoute for MultiHopRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if self.legs.is_empty() || amount_in_raw == 0 {
            return None;
        }
        let mut cur = amount_in_raw;
        for leg in &self.legs {
            cur = leg.final_out(cur)?;
            if cur == 0 {
                return None;
            }
        }
        Some(cur)
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        self.legs
            .first()
            .map(|l| l.boundary_inputs())
            .unwrap_or_default()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        self.legs.first().and_then(|l| l.liquidity_max_in())
    }
}

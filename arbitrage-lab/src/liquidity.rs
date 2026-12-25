//! Directional liquidity-depth intelligence (exact integers, offline).
//!
//! Per-protocol depth views used by borrow sizing: which sizes exhaust the
//! active DLMM bin, cross into the next bins, hit the DAMM v2 sqrt clamp, or
//! cross CLMM tick boundaries — with the fee rate in force at each regime.
//!
//! Semantics per venue (never cross-applied):
//! - DLMM: walk consecutive bins from `active_id` in the swap direction
//!   (X->Y descending, Y->X ascending), stopping at the first missing bin
//!   (the pure quote fails closed there with `IncompleteState`, never treats
//!   it as zero liquidity). Per-bin output capacity = MM amount in the
//!   output token plus, in limit-order mode, direction-matching
//!   processed+open order amounts — exactly the layers `dlmm::quote_exact_in`
//!   consumes. Cumulative input to exhaust a bin is the same derived
//!   inverse used by `venues::dlmm_forward_boundaries` (per-bin fee rate at
//!   snapshot volatility, fee-on-input gross-up); the quote engine remains
//!   authoritative, this curve is for sizing candidates and reporting.
//! - DAMM v2: single concentrated range; depth ends at the sqrt clamp
//!   (`boundary_gross` incl. pool-fee and Token-2022 gross-ups).
//! - Raydium CLMM: tick-crossing inputs from the multi-tick route
//!   `boundary_inputs()`; active-range route depth ends at the next tick.
//! - Raydium CPMM / AMM v4 / PumpSwap: constant-product on NET reserves
//!   (vault minus pending protocol/fund/creator fees, mirroring
//!   `venues::quote_cpmm_base_input`); no regime boundaries, ceiling probed.
//!
//! Sources: `Solana-DeFi-Knowledge/02-METEORA/dlmm-formulas.md`,
//! Meteora DLMM formulas docs 2026-12-24 (base fee, variable fee cap 10%,
//! volatility recursion), cp-amm `state/pool.rs` clamp semantics.

use std::collections::BTreeMap;

use crate::borrow_optimizer::ExactRoute;
use crate::dlmm::{BinState, LbPairParams};
use crate::math::{
    bin_price_q64, dlmm_fee_amount, dlmm_swap_in_bin, dlmm_total_fee_rate, DLMM_MAX_FEE_RATE,
};
use crate::venues::{CpmmNetState, DammV2Route};

/// One bin of a directional DLMM depth curve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlmmDepthRow {
    pub bin_id: i32,
    pub price_q64: Option<u128>,
    /// MM (LP) output capacity in the swap output token (raw).
    pub mm_out_capacity_raw: u128,
    /// Direction-matching limit-order output capacity (processed+open, raw);
    /// 0 outside limit-order mode or on the wrong ask side.
    pub lo_out_capacity_raw: u128,
    /// Total fee rate in 1e9 precision in force at this bin (snapshot
    /// volatility recursion); `None` when the base fee cannot be derived.
    pub fee_rate_1e9_at_bin: Option<u128>,
    /// Derived smallest cumulative gross input exhausting this bin and all
    /// previous bins in the walk; `None` when the inverse fails (walk stops).
    pub cumulative_in_to_exhaust_raw: Option<u128>,
    /// Cumulative output capacity (MM+LO) up to and including this bin.
    pub cumulative_out_raw: u128,
}

/// Directional DLMM depth: entry-side capacity only (never TVL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlmmDepthCurve {
    pub swap_for_y: bool,
    pub active_id: i32,
    pub bin_step_bps: u32,
    pub rows: Vec<DlmmDepthRow>,
    /// Sum of MM output capacity over consecutively reachable bins.
    pub total_mm_out_raw: u128,
    /// Sum of direction-matching LO output capacity over the same bins.
    pub total_lo_out_raw: u128,
    /// True when the walk stopped because the next bin is absent from the
    /// snapshot (quote would fail closed beyond this depth).
    pub stopped_at_gap: bool,
    /// True when every emitted row has a derived cumulative-input inverse.
    pub inverse_complete: bool,
}

/// Smallest gross step input whose (fee-adjusted) output reaches `want_out`
/// at a fixed bin price — same derived inverse as
/// `venues::dlmm_forward_boundaries`.
fn step_in_for_out(
    want_out: u128,
    price: u128,
    rate: u128,
    swap_for_y: bool,
    fee_on_input: bool,
) -> Option<u128> {
    if want_out == 0 {
        return Some(0);
    }
    let step_out = |input: u128| -> Option<u128> {
        if fee_on_input {
            let fee = dlmm_fee_amount(input, rate, true).ok()?;
            dlmm_swap_in_bin(input.checked_sub(fee)?, price, swap_for_y).ok()
        } else {
            let gross = dlmm_swap_in_bin(input, price, swap_for_y).ok()?;
            let fee = dlmm_fee_amount(gross, rate, false).ok()?;
            gross.checked_sub(fee)
        }
    };
    let mut lo = 0u128;
    let mut hi = 1u128;
    let mut found = false;
    for _ in 0..128 {
        match step_out(hi) {
            Some(o) if o >= want_out => {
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
    if !found {
        return None;
    }
    let (mut l, mut r) = (lo, hi);
    while l < r {
        let mid = l + (r - l).div_ceil(2);
        match step_out(mid) {
            Some(o) if o >= want_out => r = mid,
            _ => l = mid,
        }
        if r.saturating_sub(l) <= 1 {
            break;
        }
    }
    Some(r.max(1))
}

/// Build the directional DLMM depth curve from one decoded snapshot.
/// The walk stops at the first missing bin; bins beyond a gap are never
/// reported as reachable liquidity.
pub fn dlmm_depth_curve(
    params: &LbPairParams,
    bins: &BTreeMap<i32, BinState>,
    swap_for_y: bool,
    now: i64,
) -> DlmmDepthCurve {
    let base_fee = params.base_fee_rate().ok();
    let fee_on_input = params.fee_on_input_for(swap_for_y);
    let direction: i32 = if swap_for_y { -1 } else { 1 };
    let mut rows: Vec<DlmmDepthRow> = Vec::new();
    let mut cumulative_in: u128 = 0;
    let mut cumulative_out: u128 = 0;
    let mut inverse_complete = true;
    let mut stopped_at_gap = false;
    let mut bin_id = params.active_id;
    for _ in 0..bins.len().saturating_add(1) {
        let Some(bin) = bins.get(&bin_id) else {
            stopped_at_gap = !rows.is_empty();
            break;
        };
        let price = bin_price_q64(bin_id, params.bin_step_bps)
            .ok()
            .filter(|p| *p > 0);
        let rate = base_fee.and_then(|bf| {
            dlmm_total_fee_rate(
                bf,
                params.volatility_at(now, bin_id),
                u128::from(params.bin_step_bps),
                params.variable_fee_control,
                DLMM_MAX_FEE_RATE,
            )
            .ok()
        });
        let (mm_cap, lo_cap) = if swap_for_y {
            (bin.amount_y, directional_lo(bin, params, true))
        } else {
            (bin.amount_x, directional_lo(bin, params, false))
        };
        let total_cap = mm_cap.saturating_add(lo_cap);
        cumulative_out = cumulative_out.saturating_add(total_cap);
        let cum_in = match (price, rate, inverse_complete) {
            (Some(p), Some(r), true) if total_cap > 0 => {
                match step_in_for_out(total_cap, p, r, swap_for_y, fee_on_input) {
                    Some(step) => {
                        cumulative_in = cumulative_in.saturating_add(step);
                        Some(cumulative_in)
                    }
                    None => {
                        inverse_complete = false;
                        None
                    }
                }
            }
            (Some(_), Some(_), true) => Some(cumulative_in),
            _ => {
                inverse_complete = false;
                None
            }
        };
        rows.push(DlmmDepthRow {
            bin_id,
            price_q64: price,
            mm_out_capacity_raw: mm_cap,
            lo_out_capacity_raw: lo_cap,
            fee_rate_1e9_at_bin: rate,
            cumulative_in_to_exhaust_raw: cum_in,
            cumulative_out_raw: cumulative_out,
        });
        if !inverse_complete {
            break;
        }
        bin_id = bin_id.saturating_add(direction);
    }
    DlmmDepthCurve {
        swap_for_y,
        active_id: params.active_id,
        bin_step_bps: params.bin_step_bps,
        total_mm_out_raw: rows.iter().map(|r| r.mm_out_capacity_raw).sum(),
        total_lo_out_raw: rows.iter().map(|r| r.lo_out_capacity_raw).sum(),
        rows,
        stopped_at_gap,
        inverse_complete,
    }
}

/// Direction-matching limit-order capacity (mirrors the layer gate in
/// `dlmm::quote_exact_in`).
fn directional_lo(bin: &BinState, params: &LbPairParams, swap_for_y: bool) -> u128 {
    if params.limit_order_mode
        && ((swap_for_y && !bin.limit_order_ask_side) || (!swap_for_y && bin.limit_order_ask_side))
    {
        bin.open_order_amount
            .saturating_add(bin.processed_order_remaining_amount)
    } else {
        0
    }
}

/// DAMM v2 directional depth: gross input that exactly reaches the sqrt
/// clamp, and the exact net output at that size when quotable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DammDepth {
    pub a_to_b: bool,
    pub max_in_gross_raw: Option<u128>,
    pub out_at_max_in_raw: Option<u128>,
}

pub fn damm_depth(route: &DammV2Route) -> DammDepth {
    let max_in = route.liquidity_max_in();
    let out = max_in.and_then(|m| route.final_out(m));
    DammDepth {
        a_to_b: route.a_to_b,
        max_in_gross_raw: max_in,
        out_at_max_in_raw: out,
    }
}

/// One CLMM tick-crossing depth point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClmmDepthPoint {
    pub boundary_in_raw: u128,
    pub final_out_raw: Option<u128>,
}

/// CLMM depth from any route exposing tick boundaries (multi-tick route:
/// cumulative gross inputs crossing each fetched tick; active-range route:
/// the single next-tick boundary).
pub fn clmm_depth_curve(route: &dyn ExactRoute) -> Vec<ClmmDepthPoint> {
    let mut bounds = route.boundary_inputs();
    bounds.sort_unstable();
    bounds.dedup();
    bounds
        .into_iter()
        .filter(|b| *b > 0)
        .map(|b| ClmmDepthPoint {
            boundary_in_raw: b,
            final_out_raw: route.final_out(b),
        })
        .collect()
}

/// Net vault reserves for a CPMM pool state/direction, mirroring
/// `venues::quote_cpmm_base_input` (raw vault minus pending protocol, fund
/// and creator fees on each side). `None` on underflow (fail closed).
pub fn cpmm_net_reserves(state: &CpmmNetState) -> Option<(u128, u128)> {
    let net_in = state
        .raw_vault_in
        .checked_sub(state.pending_protocol_fee_in)?
        .checked_sub(state.pending_fund_fee_in)?
        .checked_sub(state.pending_creator_fee_in)?;
    let net_out = state
        .raw_vault_out
        .checked_sub(state.pending_protocol_fee_out)?
        .checked_sub(state.pending_fund_fee_out)?
        .checked_sub(state.pending_creator_fee_out)?;
    Some((net_in, net_out))
}

/// Constant-product depth points at 1/4, 1/2 and 1x the net input reserve.
/// `final_out` is the exact route output (fees embedded); no regime
/// boundary exists on these curves.
pub fn constant_product_depth_points(
    route: &dyn ExactRoute,
    net_in_reserve: u128,
) -> Vec<(u128, Option<u128>)> {
    [4u128, 2, 1]
        .into_iter()
        .map(|d| net_in_reserve / d)
        .filter(|x| *x > 0)
        .map(|x| (x, route.final_out(x)))
        .collect()
}

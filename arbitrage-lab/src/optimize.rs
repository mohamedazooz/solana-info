//! Profit-maximizing cycle sizing over exact integer quotes.
//!
//! NOTE (2026-12-24): for net-of-all-costs borrow sizing with an evaluation
//! budget and liquidity-boundary candidates, prefer
//! `borrow_optimizer::optimize_borrow` (all venues via `venues.rs`). This
//! module remains the backward-compatible gross-profit DLMM cycle lab.
//!
//! Algorithm (from `03-ARBITRAGE-HFT/KAMINO-DLMM-FLASH-LOAN-EXECUTION-DESIGN.md`
//! and `ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`):
//! - The objective `net(x)` is piecewise-defined at bin/tick-array boundaries
//!   and fee-schedule transitions; it is NOT assumed globally concave.
//! - Bounded search: coarse linear grid, ternary refinement inside the best
//!   bracket, then an exhaustive ±4 integer neighbourhood scan.
//! - Every candidate is evaluated with protocol-accurate integer quote math
//!   on ONE immutable snapshot; no closed-form `x*y=k` shortcut is used for
//!   DLMM bins. Optimizers using `f32` (e.g. pirate-bootcamp demos) are
//!   explicitly rejected by design: all arithmetic here is `u128`/`i128`.

use std::collections::BTreeMap;

use crate::dlmm::{quote_exact_in, BinState, DlmmQuote, LbPairParams};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleResult {
    pub amount_in_raw: u128,
    pub mid_amount_raw: u128,
    pub final_amount_raw: u128,
    /// `final - amount_in` before flash-loan/network/tip costs (pool fees are
    /// already embedded in DLMM quote outputs and must not be subtracted again).
    pub gross_net_raw: i128,
    pub forward: DlmmQuote,
    pub backward: DlmmQuote,
}

fn grid_points(lo: u128, hi: u128, count: u128) -> Vec<u128> {
    if hi <= lo {
        return vec![lo];
    }
    let mut pts = Vec::new();
    let span = hi - lo;
    for i in 0..=count {
        pts.push(lo + span * i / count);
    }
    pts.dedup();
    pts
}

/// Generic bounded maximizer for integer objectives on `[lo, hi]`.
///
/// `score(x)` returns `Some(net)` when the quote can fully consume `x`,
/// `None` otherwise (treated as -inf). Returns the best `(x, score)` found,
/// but only when the best score is strictly positive.
pub fn maximize_integer<F: Fn(u128) -> Option<i128>>(
    score: F,
    lo: u128,
    hi: u128,
) -> Option<(u128, i128)> {
    if hi < lo || hi == 0 {
        return None;
    }
    let lo = lo.max(1);
    let grid = grid_points(lo, hi, 128);
    let mut best: Option<(u128, i128)> = None;
    let consider = |x: u128, best: &mut Option<(u128, i128)>| {
        if let Some(s) = score(x) {
            if best.is_none_or(|(_, bs)| s > bs) {
                *best = Some((x, s));
            }
        }
    };

    // Phase 1: coarse grid.
    let mut scored: Vec<(u128, i128)> = Vec::new();
    for &x in &grid {
        if let Some(s) = score(x) {
            scored.push((x, s));
            consider(x, &mut best);
        }
    }
    scored.sort_by_key(|&(_, s)| std::cmp::Reverse(s));

    // Phase 2: ternary refinement in the two best brackets.
    let mut brackets: Vec<(u128, u128)> = Vec::new();
    for &(x, _) in scored.iter().take(2) {
        let pos = grid.partition_point(|&g| g < x);
        let left = grid.get(pos.saturating_sub(1)).copied().unwrap_or(lo);
        let right = grid.get(pos).copied().unwrap_or(hi);
        brackets.push((left.max(lo), right.min(hi)));
    }
    for (mut l, mut r) in brackets {
        for _ in 0..48 {
            if r.saturating_sub(l) <= 4 {
                break;
            }
            let m1 = l + (r - l) / 3;
            let m2 = r - (r - l) / 3;
            match (score(m1), score(m2)) {
                (Some(s1), Some(s2)) if s1 < s2 => l = m1 + 1,
                (Some(_), Some(_)) => r = m2.saturating_sub(1),
                (Some(_), None) => r = m2.saturating_sub(1),
                (None, Some(_)) => l = m1 + 1,
                (None, None) => break,
            }
        }
        for x in l..=r.min(l.saturating_add(64)) {
            consider(x, &mut best);
        }
    }

    // Phase 3: exhaustive integer neighbourhood around the incumbent.
    if let Some((bx, _)) = best {
        for d in -4i128..=4 {
            let cand = bx as i128 + d;
            if cand >= 1 && (cand as u128) <= hi {
                consider(cand as u128, &mut best);
            }
        }
    }

    best.filter(|&(_, s)| s > 0)
}

/// Quote one full A -> B -> A flash-loan cycle at principal `x`.
#[allow(clippy::too_many_arguments)]
pub fn cycle_quote(
    fwd_params: &LbPairParams,
    fwd_bins: &BTreeMap<i32, BinState>,
    bwd_params: &LbPairParams,
    bwd_bins: &BTreeMap<i32, BinState>,
    amount_in_raw: u128,
    forward_is_x_to_y: bool,
    now: i64,
    max_bins: usize,
) -> Option<CycleResult> {
    let forward = quote_exact_in(
        fwd_params,
        fwd_bins,
        amount_in_raw,
        forward_is_x_to_y,
        now,
        max_bins,
        (0, None),
        (0, None),
    )
    .ok()?;
    if forward.amount_left_raw != 0 || forward.output_after_transfer_fee_raw == 0 {
        return None;
    }
    let backward = quote_exact_in(
        bwd_params,
        bwd_bins,
        forward.output_after_transfer_fee_raw,
        !forward_is_x_to_y,
        now,
        max_bins,
        (0, None),
        (0, None),
    )
    .ok()?;
    if backward.amount_left_raw != 0 {
        return None;
    }
    let gross_net_raw = backward.output_after_transfer_fee_raw as i128 - amount_in_raw as i128;
    Some(CycleResult {
        amount_in_raw,
        mid_amount_raw: forward.output_after_transfer_fee_raw,
        final_amount_raw: backward.output_after_transfer_fee_raw,
        gross_net_raw,
        forward,
        backward,
    })
}

/// Find the principal maximizing the two-pool cycle gross profit.
/// Returns `None` when no fully-consumed cycle is profitable before
/// flash-loan/network/tip costs (the admission engine applies those next).
#[allow(clippy::too_many_arguments)]
pub fn optimize_cycle(
    fwd_params: &LbPairParams,
    fwd_bins: &BTreeMap<i32, BinState>,
    bwd_params: &LbPairParams,
    bwd_bins: &BTreeMap<i32, BinState>,
    max_principal_raw: u128,
    forward_is_x_to_y: bool,
    now: i64,
    max_bins: usize,
) -> Option<CycleResult> {
    let eval = |x: u128| -> Option<i128> {
        cycle_quote(
            fwd_params,
            fwd_bins,
            bwd_params,
            bwd_bins,
            x,
            forward_is_x_to_y,
            now,
            max_bins,
        )
        .map(|c| c.gross_net_raw)
    };
    let (best_x, _) = maximize_integer(eval, 1, max_principal_raw)?;
    cycle_quote(
        fwd_params,
        fwd_bins,
        bwd_params,
        bwd_bins,
        best_x,
        forward_is_x_to_y,
        now,
        max_bins,
    )
}

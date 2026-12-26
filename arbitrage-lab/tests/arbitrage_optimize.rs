use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::optimize::{maximize_integer, optimize_cycle};

fn params(active_id: i32) -> LbPairParams {
    LbPairParams {
        active_id,
        bin_step_bps: 25,
        base_factor: 1_000,
        base_fee_power_factor: 0,
        filter_period: 10,
        decay_period: 120,
        reduction_factor: 5_000,
        variable_fee_control: 0,
        max_volatility_accumulator: 100_000,
        volatility_accumulator: 0,
        volatility_reference: 0,
        index_reference: active_id,
        last_update_timestamp: 0,
        protocol_share_bps: 1_000,
        has_referral: false,
        limit_order_mode: false,
        collect_fee_mode: 0,
    }
}

fn bins(amount_y_by_id: &[(i32, u128)]) -> BTreeMap<i32, BinState> {
    amount_y_by_id
        .iter()
        .map(|&(id, y)| {
            (
                id,
                BinState {
                    bin_id: id,
                    amount_x: 0,
                    amount_y: y,
                    liquidity_supply: y,
                    open_order_amount: 0,
                    processed_order_remaining_amount: 0,
                    limit_order_ask_side: false,
                },
            )
        })
        .collect()
}

#[test]
fn maximizer_finds_concave_vertex() {
    // net(x) = 100x - x^2/10, vertex at x=500 (checked with i128 only)
    let score = |x: u128| -> Option<i128> {
        let x = x as i128;
        Some(100 * x - x * x / 10)
    };
    let (best_x, best_s) = maximize_integer(score, 1, 2_000).expect("positive optimum");
    assert!((498..=502).contains(&best_x), "best_x={best_x}");
    assert!(best_s > 0);
}

#[test]
fn maximizer_returns_none_when_never_profitable() {
    let score = |x: u128| -> Option<i128> { Some(-(x as i128)) };
    assert_eq!(maximize_integer(score, 1, 1_000), None);
    let none_score = |_x: u128| -> Option<i128> { None };
    assert_eq!(maximize_integer(none_score, 1, 1_000), None);
}

#[test]
fn dlmm_cycle_finds_profitable_size_between_mispriced_pools() {
    // Forward X->Y on pool A at price ~1 (active 0): out_y ~= in_x.
    // Backward Y->X must sell on a pool whose price P_b is LOWER (active -200,
    // P_b ~= 1.0025^-200 ~= 0.61): out_x = in_y / P_b > in_y. Profit iff P_a > P_b.
    let fwd_bins = bins(&[(0, 5_000), (-1, 5_000)]);
    let fwd = params(0);
    let mut bwd_bins = BTreeMap::new();
    for id in -205..=-198 {
        bwd_bins.insert(
            id,
            BinState {
                bin_id: id,
                amount_x: 50_000,
                amount_y: 0,
                liquidity_supply: 50_000,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            },
        );
    }
    let best = optimize_cycle(
        &fwd,
        &fwd_bins,
        &params(-200),
        &bwd_bins,
        4_000,
        true,
        0,
        10,
    );
    assert!(
        best.is_some(),
        "mispriced grids should yield a profitable cycle"
    );
    let best = best.unwrap();
    assert!(best.gross_net_raw > 0);
    assert_eq!(best.forward.amount_left_raw, 0);
    assert_eq!(best.backward.amount_left_raw, 0);
}

#[test]
fn dlmm_cycle_returns_none_for_identical_pools() {
    let b = bins(&[(0, 5_000), (-1, 5_000)]);
    let p = params(0);
    assert_eq!(optimize_cycle(&p, &b, &p, &b, 2_000, true, 0, 10), None);
}

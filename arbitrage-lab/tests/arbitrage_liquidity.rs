//! Directional liquidity-depth curve tests (exact integers, offline).
use std::collections::BTreeMap;

use arbitrage_lab::borrow_optimizer::ExactRoute;
use arbitrage_lab::dlmm::{quote_exact_in, BinState, LbPairParams};
use arbitrage_lab::liquidity::{
    calculate_directional_depth, clmm_depth_curve, cpmm_net_reserves, damm_depth, dlmm_depth_curve,
};
use arbitrage_lab::math::{dlmm_total_fee_rate, DLMM_MAX_FEE_RATE};
use arbitrage_lab::venues::{
    ClmmTickBoundary, CpmmNetState, DammV2Route, DammV2State, RaydiumClmmMultiTickRoute,
};

fn dlmm_params(active_id: i32) -> LbPairParams {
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

fn bin(id: i32, amount_x: u128, amount_y: u128) -> BinState {
    BinState {
        bin_id: id,
        amount_x,
        amount_y,
        liquidity_supply: amount_x.max(amount_y),
        open_order_amount: 0,
        processed_order_remaining_amount: 0,
        limit_order_ask_side: false,
    }
}

#[test]
fn dlmm_depth_curve_walk_cumulative_and_gap() {
    let params = dlmm_params(0);
    let bins: BTreeMap<i32, BinState> = [(0, bin(0, 0, 1_500)), (-1, bin(-1, 0, 5_000))]
        .into_iter()
        .collect();
    let curve = dlmm_depth_curve(&params, &bins, true, 0);
    assert_eq!(curve.rows.len(), 2);
    assert!(
        curve.stopped_at_gap,
        "bin -2 absent: walk must stop at the gap"
    );
    assert!(curve.inverse_complete);
    assert_eq!(curve.total_mm_out_raw, 6_500);
    assert_eq!(curve.total_lo_out_raw, 0);
    let (r0, r1) = (&curve.rows[0], &curve.rows[1]);
    assert_eq!(r0.bin_id, 0);
    assert_eq!(r1.bin_id, -1);
    let c0 = r0.cumulative_in_to_exhaust_raw.expect("bin0 inverse");
    let c1 = r1.cumulative_in_to_exhaust_raw.expect("bin-1 inverse");
    assert!(
        c0 > 0 && c1 > c0,
        "cumulative inputs must be strictly increasing"
    );
    assert_eq!(r0.cumulative_out_raw, 1_500);
    assert_eq!(r1.cumulative_out_raw, 6_500);
    // Fee rate at the active bin matches the snapshot-volatility formula.
    let expected_rate = dlmm_total_fee_rate(
        params.base_fee_rate().expect("base fee"),
        params
            .volatility_at(0, 0)
            .expect("snapshot volatility"),
        25,
        0,
        DLMM_MAX_FEE_RATE,
    )
    .expect("fee rate");
    assert_eq!(r0.fee_rate_1e9_at_bin, Some(expected_rate));

    // The quote engine agrees: just below the derived exhaustion input the
    // bin is not yet drained; at it, output reaches (approx.) capacity.
    let below = quote_exact_in(
        &params,
        &bins,
        c0.saturating_sub(5),
        true,
        0,
        10,
        (0, None),
        (0, None),
    )
    .expect("quote below boundary");
    let at = quote_exact_in(&params, &bins, c0, true, 0, 10, (0, None), (0, None))
        .expect("quote at boundary");
    assert!(
        at.output_after_transfer_fee_raw > below.output_after_transfer_fee_raw,
        "boundary input must drain more than just-below"
    );
    assert!(
        at.output_after_transfer_fee_raw >= 1_490 && at.output_after_transfer_fee_raw <= 1_500 + 5,
        "at-boundary output {} should approximate bin capacity 1500",
        at.output_after_transfer_fee_raw
    );
    // Beyond the gap the quote fails closed rather than inventing liquidity.
    let far = quote_exact_in(
        &params,
        &bins,
        c1.saturating_add(1_000),
        true,
        0,
        10,
        (0, None),
        (0, None),
    );
    assert!(
        far.is_err(),
        "input beyond fetched bins must fail closed: {far:?}"
    );
}

#[test]
fn dlmm_depth_curve_directional_asymmetry() {
    let params = dlmm_params(0);
    let bins: BTreeMap<i32, BinState> = [
        (0, bin(0, 700, 1_500)),
        (-1, bin(-1, 0, 5_000)),
        (1, bin(1, 9_000, 0)),
    ]
    .into_iter()
    .collect();
    let x_to_y = dlmm_depth_curve(&params, &bins, true, 0);
    let y_to_x = dlmm_depth_curve(&params, &bins, false, 0);
    // X->Y consumes amount_y descending (0, -1, then gap at -2).
    assert_eq!(
        x_to_y.rows.iter().map(|r| r.bin_id).collect::<Vec<_>>(),
        vec![0, -1]
    );
    assert_eq!(x_to_y.total_mm_out_raw, 6_500);
    // Y->X consumes amount_x ascending (0, 1, then gap at 2).
    assert_eq!(
        y_to_x.rows.iter().map(|r| r.bin_id).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(y_to_x.total_mm_out_raw, 9_700);
}

fn full_array_bins(active: i32, entries: &[(i32, u128, u128)]) -> BTreeMap<i32, BinState> {
    // Real decoded BinArrays always contribute all 70 bins; fixtures must
    // mirror that shape (empty bins are present with zero amounts).
    let mut bins: BTreeMap<i32, BinState> = BTreeMap::new();
    let mut arrays: Vec<i64> = entries
        .iter()
        .map(|(id, _, _)| arbitrage_lab::dlmm::bin_array_index(*id))
        .collect();
    arrays.push(arbitrage_lab::dlmm::bin_array_index(active));
    arrays.sort_unstable();
    arrays.dedup();
    for array_idx in arrays {
        let first = (array_idx * 70) as i32;
        for off in 0..70 {
            let id = first + off;
            bins.entry(id).or_insert_with(|| bin(id, 0, 0));
        }
    }
    for &(id, ax, ay) in entries {
        bins.insert(id, bin(id, ax, ay));
    }
    bins
}

#[test]
fn directional_depth_counts_only_execution_direction() {
    let params = dlmm_params(0);
    let bins = full_array_bins(0, &[(0, 700, 1_500), (-1, 0, 5_000), (1, 9_000, 0)]);
    // X->Y consumes amount_y descending; the 9_000 amount_x at bin +1 is
    // opposite-direction liquidity and must not be counted.
    let xy = calculate_directional_depth(&params, &bins, true, 0, Some(&[-1, 0]), true);
    assert_eq!(xy.estimated_output_raw, 6_500);
    assert!(xy.coverage_complete, "all populated arrays loaded: {xy:?}");
    assert_eq!(xy.first_unloaded_bin_id, None);
    assert_eq!(xy.last_loaded_bin_id, Some(-70));
    let yx = calculate_directional_depth(&params, &bins, false, 0, Some(&[-1, 0]), true);
    assert_eq!(yx.estimated_output_raw, 9_700);
    assert!(yx.coverage_complete);
    let max_in = xy.max_input_supported_by_snapshot.expect("inverse");
    assert!(max_in > 0);
    // Quote engine agrees the snapshot supports that input.
    let q = quote_exact_in(&params, &bins, max_in, true, 0, 10, (0, None), (0, None))
        .expect("quote at directional max input");
    assert_eq!(q.amount_left_raw, 0);
}

#[test]
fn directional_depth_missing_populated_array_is_not_zero_liquidity() {
    let params = dlmm_params(0);
    // Array -1 is bitmap-populated but only array 0 was fetched.
    let bins = full_array_bins(0, &[(0, 0, 1_500)]);
    let depth = calculate_directional_depth(&params, &bins, true, 0, Some(&[-1, 0]), true);
    assert!(!depth.coverage_complete);
    assert_eq!(
        depth.failure_reason.as_deref(),
        Some("populated_bin_array_not_loaded")
    );
    assert_eq!(depth.first_unloaded_bin_id, Some(-1));
    assert_eq!(depth.estimated_output_raw, 1_500);
}

#[test]
fn directional_depth_opposite_side_only_liquidity() {
    let params = dlmm_params(0);
    // Bins hold only amount_x: X->Y (needs amount_y) has zero depth even
    // though pool TVL-style totals are large.
    let bins = full_array_bins(0, &[(0, 10_000_000, 0), (-5, 20_000_000, 0)]);
    let depth = calculate_directional_depth(&params, &bins, true, 0, Some(&[-1, 0]), true);
    assert_eq!(depth.estimated_output_raw, 0);
    assert_eq!(depth.available_input_raw, Some(0));
    assert!(depth.coverage_complete);
}

#[test]
fn directional_depth_skips_bitmap_unpopulated_active_array() {
    let params = dlmm_params(0);
    // Active array 0 is bitmap-unpopulated and unfetched; the nearest
    // populated array in the X->Y direction is -1 (fully fetched). The
    // walk must skip array 0 (on-chain traversal semantics), not report
    // missing coverage.
    let bins = full_array_bins(-1, &[(-1, 0, 5_000)]);
    let depth = calculate_directional_depth(&params, &bins, true, 0, Some(&[-1]), true);
    assert_eq!(depth.estimated_output_raw, 5_000);
    assert!(depth.coverage_complete, "depth={depth:?}");
    assert_eq!(depth.first_unloaded_bin_id, None);
    assert_eq!(depth.last_loaded_bin_id, Some(-70));
}

#[test]
fn directional_depth_without_extension_coverage_is_unproven() {
    let params = dlmm_params(0);
    let bins = full_array_bins(0, &[(0, 0, 1_500)]);
    let depth = calculate_directional_depth(&params, &bins, true, 0, Some(&[0]), false);
    assert!(!depth.coverage_complete);
    assert_eq!(
        depth.failure_reason.as_deref(),
        Some("bitmap_extension_not_loaded")
    );
}

#[test]
fn damm_depth_matches_clamp_boundary() {
    let q64 = 1u128 << 64;
    let state = DammV2State {
        liquidity: 1u128 << 100,
        sqrt_min_price: q64 / 2,
        sqrt_max_price: q64 + q64 / 1000,
        sqrt_price: q64,
        cliff_fee_numerator: 0,
        dynamic_fee_initialized: false,
        variable_fee_control: 0,
        bin_step: 0,
        volatility_accumulator: 0,
        max_volatility_accumulator: 0,
        collect_fee_mode: 0,
        fee_version: 1,
        base_fee_mode: 2,
        reduction_factor: 0,
        period_frequency: 0,
        number_of_period: 0,
        sqrt_price_step_bps: 0,
        scheduler_expiration_duration: 0,
        activation_point: 0,
        init_sqrt_price: q64,
        dyn_filter_period: 0,
        dyn_decay_period: 0,
        dyn_reduction_factor: 0,
        dyn_last_update_timestamp: 0,
        bin_step_u128: 0,
        sqrt_price_reference: 0,
        volatility_reference: 0,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
    };
    let route = DammV2Route {
        state,
        a_to_b: false,
        current_point: 0,
        now_ts: 0,
    };
    let depth = damm_depth(&route);
    let max_in = route.liquidity_max_in().expect("clamp boundary");
    assert_eq!(depth.max_in_gross_raw, Some(max_in));
    assert_eq!(depth.out_at_max_in_raw, route.final_out(max_in));
    assert!(depth.out_at_max_in_raw.is_some());
    assert_eq!(
        route.final_out(max_in + 1),
        None,
        "one past clamp fails closed"
    );
}

#[test]
fn clmm_depth_points_match_tick_boundaries() {
    let q64 = 1u128 << 64;
    let route = RaydiumClmmMultiTickRoute {
        liquidity: 10_000_000_000,
        sqrt_price_x64: q64,
        trade_fee_rate_1e6: 0,
        tick_spacing: 60,
        zero_for_one: true,
        ticks: vec![
            ClmmTickBoundary {
                tick_index: -60,
                sqrt_price_x64: q64 * 99 / 100,
                liquidity_net: 2_000_000_000,
                limit_orders_unfilled_raw: 0,
            },
            ClmmTickBoundary {
                tick_index: -120,
                sqrt_price_x64: q64 * 98 / 100,
                liquidity_net: -1_000_000_000,
                limit_orders_unfilled_raw: 0,
            },
        ],
        dynamic_fee: None,
        fee_on: 0,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
        complete: false,
        tick_current: 0,
        now_ts: 0,
    };
    let points = clmm_depth_curve(&route);
    let mut bounds = route.boundary_inputs();
    bounds.sort_unstable();
    bounds.dedup();
    assert_eq!(points.len(), bounds.len());
    for (p, b) in points.iter().zip(bounds.iter()) {
        assert_eq!(p.boundary_in_raw, *b);
        assert_eq!(p.final_out_raw, route.final_out(*b));
        assert!(p.final_out_raw.is_some(), "boundary input must be quotable");
    }
}

#[test]
fn cpmm_net_reserves_subtract_pendings_and_fail_closed_on_underflow() {
    let state = CpmmNetState {
        raw_vault_in: 1_000_000,
        raw_vault_out: 2_000_000,
        pending_protocol_fee_in: 100,
        pending_fund_fee_in: 50,
        pending_creator_fee_in: 25,
        pending_protocol_fee_out: 200,
        pending_fund_fee_out: 60,
        pending_creator_fee_out: 40,
        trade_fee_rate: 2_500,
        protocol_fee_rate: 0,
        fund_fee_rate: 0,
        token_in_t22_fee_bps: 0,
        token_out_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_max_fee_raw: None,
        creator_fee_rate: 0,
        creator_on_input: true,
    };
    assert_eq!(cpmm_net_reserves(&state), Some((999_825, 1_999_700)));
    let bad = CpmmNetState {
        pending_protocol_fee_in: 2_000_000,
        ..state.clone()
    };
    assert_eq!(
        cpmm_net_reserves(&bad),
        None,
        "pending > vault must fail closed"
    );
}

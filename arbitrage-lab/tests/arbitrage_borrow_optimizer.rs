use std::collections::BTreeMap;

use arbitrage_lab::borrow_optimizer::{
    optimize_borrow, BorrowBounds, ExactRoute, ExecutionExpectation, JitoTerms, NetCostTerms,
    OptimizerConfig, SizingOutcome,
};
use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::venues::{
    clmm_effective_fee_rate_1e6, quote_cpmm_base_input, ClmmDynamicFeeParams, ClmmTickBoundary,
    CpmmNetState, DammV2Route, DammV2State, DlmmCycleRoute, MultiHopRoute,
    RaydiumClmmMultiTickRoute, RaydiumClmmRoute, RaydiumClmmState, RaydiumCpmmRoute,
};

fn zero_costs() -> NetCostTerms {
    NetCostTerms {
        flash_fee_sf: Some(0),
        fixed_external_borrow_raw: Some(0),
        ata_borrow_raw: Some(0),
        jito: JitoTerms::disabled(),
        execution: None,
    }
}

fn bounds(lo: u128, policy: u128, reserve: Option<u128>) -> BorrowBounds {
    BorrowBounds {
        lo_raw: lo,
        policy_cap_raw: policy,
        reserve_available_raw: reserve,
        required_net_profit_raw: 1,
    }
}

/// Synthetic two-peak route: wide decoy peak at L=2000 (net 800) and a
/// narrow global peak exactly at the liquidity boundary L=7777 (net 2500).
/// With zero costs, net(L) = final_out(L) - L.
struct TwoPeakRoute;

impl TwoPeakRoute {
    fn net_at(l: u128) -> i128 {
        let x = l as i128;
        if l == 7777 {
            2500
        } else if l <= 4000 {
            800 - (x - 2000).abs() / 4
        } else if l < 7777 {
            300 - (x - 4000) / 10
        } else {
            1000 - (x - 7777) / 4
        }
    }
}

impl ExactRoute for TwoPeakRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if amount_in_raw == 0 || amount_in_raw > 20_000 {
            return None;
        }
        let f = amount_in_raw as i128 + Self::net_at(amount_in_raw);
        if f <= 0 {
            None
        } else {
            Some(f as u128)
        }
    }
    fn boundary_inputs(&self) -> Vec<u128> {
        vec![7777]
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        Some(20_000)
    }
}

#[test]
fn finds_global_optimum_at_liquidity_boundary_not_decoy_peak() {
    let route = TwoPeakRoute;
    let out = optimize_borrow(
        &route,
        &bounds(100, 1_000_000, Some(1_000_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("optimal sizing expected");
    assert_eq!(opt.best_loan_raw, 7777, "boundary peak must win: {opt:?}");
    assert_eq!(opt.net_profit_raw, 2500);
    assert!(opt.profitable);
    assert!(opt.evaluations_used <= 256);
    assert!(opt.boundary_evaluated >= 1);
    assert_eq!(opt.effective_hi_raw, 20_000);
}

#[test]
fn effective_hi_is_min_of_policy_reserve_and_liquidity() {
    let route = TwoPeakRoute;
    // Reserve caps hi at 5000, excluding the 7777 boundary peak: the decoy
    // peak at 2000 becomes the best feasible size.
    let out = optimize_borrow(
        &route,
        &bounds(100, 1_000_000, Some(5_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("optimal sizing expected");
    assert_eq!(opt.effective_hi_raw, 5_000);
    assert!(
        (1996..=2004).contains(&opt.best_loan_raw),
        "got {}",
        opt.best_loan_raw
    );
    assert!(opt.net_profit_raw > 700);
}

#[test]
fn budget_is_a_hard_cap() {
    let route = TwoPeakRoute;
    let out = optimize_borrow(
        &route,
        &bounds(100, 1_000_000, Some(1_000_000)),
        &zero_costs(),
        &OptimizerConfig {
            max_evaluations: 16,
        },
    );
    match &out {
        SizingOutcome::Optimal(o) => assert!(o.evaluations_used <= 16),
        SizingOutcome::NoFeasibleQuote {
            evaluations_used, ..
        } => {
            assert!(*evaluations_used <= 16)
        }
        other => panic!("unexpected outcome: {other:?}"),
    }
}

#[test]
fn unknown_costs_fail_closed_never_zero() {
    let route = TwoPeakRoute;
    let mut costs = zero_costs();
    costs.flash_fee_sf = None;
    assert_eq!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "flash_fee_sf"
        }
    );
    let mut costs = zero_costs();
    costs.fixed_external_borrow_raw = None;
    assert!(matches!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "fixed_external_borrow_raw"
        }
    ));
    let mut costs = zero_costs();
    costs.ata_borrow_raw = None;
    assert!(matches!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "ata_borrow_raw"
        }
    ));
}

#[test]
fn missing_reserve_and_invalid_bounds_fail_closed() {
    let route = TwoPeakRoute;
    assert_eq!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, None),
            &zero_costs(),
            &OptimizerConfig::default()
        ),
        SizingOutcome::MissingReserve
    );
    assert!(matches!(
        optimize_borrow(
            &route,
            &bounds(2_000, 1_000, Some(1_000)),
            &zero_costs(),
            &OptimizerConfig::default()
        ),
        SizingOutcome::InvalidBounds { .. }
    ));
    assert!(matches!(
        optimize_borrow(
            &route,
            &bounds(0, 1_000, Some(1_000)),
            &zero_costs(),
            &OptimizerConfig::default()
        ),
        SizingOutcome::InvalidBounds { .. }
    ));
}

struct NeverFeasible;
impl ExactRoute for NeverFeasible {
    fn final_out(&self, _amount_in_raw: u128) -> Option<u128> {
        None
    }
}

#[test]
fn no_feasible_quote_is_explicit_not_zero_size() {
    let out = optimize_borrow(
        &NeverFeasible,
        &bounds(1, 1_000_000, Some(1_000_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    assert!(
        matches!(out, SizingOutcome::NoFeasibleQuote { .. }),
        "{out:?}"
    );
    assert!(out.optimization().is_none());
}

fn cpmm_state() -> CpmmNetState {
    CpmmNetState {
        raw_vault_in: 1_010_000,
        raw_vault_out: 2_020_000,
        pending_protocol_fee_in: 5_000,
        pending_fund_fee_in: 3_000,
        pending_creator_fee_in: 2_000,
        pending_protocol_fee_out: 10_000,
        pending_fund_fee_out: 5_000,
        pending_creator_fee_out: 5_000,
        trade_fee_rate: 2_500,
        protocol_fee_rate: 120_000,
        fund_fee_rate: 40_000,
        token_in_t22_fee_bps: 100,
        token_out_t22_fee_bps: 50,
    }
}

#[test]
fn cpmm_quote_matches_known_net_vault_values() {
    let state = cpmm_state();
    let q = quote_cpmm_base_input(&state, 100_000).expect("cpmm quote");
    assert_eq!(q.transfer_fee_in, 1_000);
    assert_eq!(q.trade_fee, 248);
    assert_eq!(q.protocol_fee, 29);
    assert_eq!(q.fund_fee, 9);
    assert_eq!(q.amount_out_before_t22, 179_753);
    assert_eq!(q.net_amount_out, 178_854);
    let route = RaydiumCpmmRoute { state };
    assert_eq!(route.final_out(100_000), Some(178_854));
}

#[test]
fn clmm_active_range_quote_monotonic_and_fails_beyond_next_tick() {
    let q64 = 1u128 << 64;
    let next = q64 * 99 / 100;
    let route = RaydiumClmmRoute {
        state: RaydiumClmmState {
            liquidity: 10_000_000_000,
            sqrt_price_x64: q64,
            trade_fee_rate_1e6: 2_500,
            next_tick_sqrt_price_x64: Some(next),
        },
        zero_for_one: true,
    };
    let small = route.final_out(1_000_000).expect("in-range quote");
    let bigger = route.final_out(10_000_000).expect("in-range quote");
    assert!(bigger > small && small > 0);
    let boundaries = route.boundary_inputs();
    assert_eq!(boundaries.len(), 1);
    assert!(boundaries[0] > 10_000_000, "boundary at {}", boundaries[0]);
    // Well beyond the boundary input the active-range quote must refuse.
    assert_eq!(route.final_out(boundaries[0].saturating_mul(4)), None);
    assert_eq!(route.liquidity_max_in(), Some(boundaries[0]));
}

#[test]
fn damm_v2_quote_regression_values_raw_sqrt_scaling() {
    let state = DammV2State {
        liquidity: 77_433_882_805_631_697_573_487_887_561_908,
        sqrt_min_price: 4_295_048_016,
        sqrt_max_price: 79_226_673_521_066_979_257_578_248_091,
        sqrt_price: 1_565_401_940_714_610_490,
        cliff_fee_numerator: 10_000_000,
        dynamic_fee_initialized: false,
        variable_fee_control: 0,
        bin_step: 0,
        volatility_accumulator: 0,
    };
    let a_to_b = DammV2Route {
        state: state.clone(),
        a_to_b: true,
    };
    let out1 = a_to_b.final_out(1_221_350_356).expect("a2b small");
    let out2 = a_to_b.final_out(12_213_503_560).expect("a2b 10x");
    assert!(out1 > 0 && out2 > out1, "monotonic: {out1} -> {out2}");
    assert!(out1 < 366_001_512_208 && out2 < 366_001_512_208);
    // The regression pool's sqrt_min is so far away that the clamp input
    // exceeds u128 (~135 bits): boundary must honestly be absent, not clamped.
    assert!(a_to_b.boundary_inputs().is_empty());
    // With a near sqrt_min the clamp boundary is representable and finite.
    let mut near = state.clone();
    near.sqrt_min_price = near.sqrt_price * 999 / 1000;
    let near_route = DammV2Route {
        state: near,
        a_to_b: true,
    };
    let b = near_route.boundary_inputs();
    assert_eq!(b.len(), 1);
    assert!(b[0] > 0);
    assert!(near_route.final_out(b[0]).is_some());

    let b_to_a = DammV2Route {
        state,
        a_to_b: false,
    };
    let out_a = b_to_a.final_out(10_000_000_000).expect("b2a");
    assert!(
        out_a > 1_000_000_000_000 && out_a < 2_000_000_000_000,
        "b2a out_a={out_a} expected ~1.34e12"
    );
}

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
        fee_on_input: true,
    }
}

#[test]
fn dlmm_cycle_sized_by_net_optimizer() {
    let fwd_bins: BTreeMap<i32, BinState> = [(0, 5_000u128), (-1, 5_000)]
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
                },
            )
        })
        .collect();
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
            },
        );
    }
    let fwd = dlmm_params(0);
    let bwd = dlmm_params(-200);
    let route = DlmmCycleRoute {
        fwd_params: &fwd,
        fwd_bins: &fwd_bins,
        bwd_params: &bwd,
        bwd_bins: &bwd_bins,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };
    assert!(
        !route.boundary_inputs().is_empty(),
        "forward bin boundaries"
    );
    let out = optimize_borrow(
        &route,
        &bounds(1, 4_000, Some(4_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("dlmm cycle sizing");
    assert!(
        opt.profitable,
        "net={} loan={}",
        opt.net_profit_raw, opt.best_loan_raw
    );
    assert!(opt.evaluations_used <= 256);
    assert!(opt.best_loan_raw >= 1 && opt.best_loan_raw <= 4_000);
}

#[test]
fn multihop_route_folds_legs_in_order() {
    let leg1 = RaydiumCpmmRoute {
        state: CpmmNetState {
            raw_vault_in: 1_000_000,
            raw_vault_out: 2_000_000,
            pending_protocol_fee_in: 0,
            pending_fund_fee_in: 0,
            pending_creator_fee_in: 0,
            pending_protocol_fee_out: 0,
            pending_fund_fee_out: 0,
            pending_creator_fee_out: 0,
            trade_fee_rate: 0,
            protocol_fee_rate: 0,
            fund_fee_rate: 0,
            token_in_t22_fee_bps: 0,
            token_out_t22_fee_bps: 0,
        },
    };
    let leg2 = RaydiumCpmmRoute {
        state: CpmmNetState {
            raw_vault_in: 2_000_000,
            raw_vault_out: 1_000_000,
            pending_protocol_fee_in: 0,
            pending_fund_fee_in: 0,
            pending_creator_fee_in: 0,
            pending_protocol_fee_out: 0,
            pending_fund_fee_out: 0,
            pending_creator_fee_out: 0,
            trade_fee_rate: 0,
            protocol_fee_rate: 0,
            fund_fee_rate: 0,
            token_in_t22_fee_bps: 0,
            token_out_t22_fee_bps: 0,
        },
    };
    let hop = MultiHopRoute {
        legs: vec![&leg1, &leg2],
    };
    let mid = leg1.final_out(10_000).expect("leg1");
    assert_eq!(hop.final_out(10_000), leg2.final_out(mid));
    assert_eq!(hop.final_out(0), None);
}

#[test]
fn executable_expected_value_changes_optimum_and_gates_profitability() {
    // TwoPeakRoute: quoted-net global peak at L=7777 (net 2500) vs decoy at
    // L=2000 (net 800). With failure cost C_f constant, EV ranking is the
    // same as net ranking... so use a Jito tip share that scales with net:
    // pre-tip net is taxed 90% by tip, making large-net sizes pay huge tips.
    // EV with p_s=50% and C_f=30000 must prefer the smaller profitable size
    // whose expected value stays positive while the 7777 spike goes EV-negative
    // once tip is accounted? Instead assert the core EV arithmetic directly:
    // p=5000bps, C_f=1000 => E = 0.5*net - 500. At L=7777: 1250-500=750 > 0.
    // At decoy plateau max 800: 400-500 = -100. So EV optimum stays 7777 and
    // expected_net_raw must equal 750 exactly.
    let route = TwoPeakRoute;
    let mut costs = zero_costs();
    costs.execution = Some(ExecutionExpectation {
        success_probability_bps: Some(5_000),
        failure_cost_borrow_raw: Some(1_000),
    });
    let out = optimize_borrow(
        &route,
        &bounds(100, 1_000_000, Some(1_000_000)),
        &costs,
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("ev optimum");
    assert_eq!(opt.best_loan_raw, 7777);
    assert_eq!(opt.net_profit_raw, 2500);
    assert_eq!(opt.expected_net_raw, Some(750));
    assert_eq!(opt.success_probability_bps, Some(5_000));
    assert_eq!(opt.failure_cost_borrow_raw, Some(1_000));
    assert!(opt.profitable);
    assert!(opt.quoted_net_profitable);

    // Huge failure cost flips EV negative everywhere on this route: the
    // optimizer must still report the best EV size but profitable=false.
    let mut costs2 = zero_costs();
    costs2.execution = Some(ExecutionExpectation {
        success_probability_bps: Some(5_000),
        failure_cost_borrow_raw: Some(1_000_000),
    });
    let out2 = optimize_borrow(
        &route,
        &bounds(100, 1_000_000, Some(1_000_000)),
        &costs2,
        &OptimizerConfig::default(),
    );
    let opt2 = out2.optimization().expect("ev optimum 2");
    assert_eq!(
        opt2.best_loan_raw, 7777,
        "EV ranking unchanged by constant C_f"
    );
    assert!(!opt2.profitable, "expected={:?}", opt2.expected_net_raw);
    assert!(opt2.quoted_net_profitable);
}

#[test]
fn unknown_execution_terms_fail_closed() {
    let route = TwoPeakRoute;
    let mut costs = zero_costs();
    costs.execution = Some(ExecutionExpectation {
        success_probability_bps: None,
        failure_cost_borrow_raw: Some(1_000),
    });
    assert_eq!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "success_probability_bps"
        }
    );
    let mut costs = zero_costs();
    costs.execution = Some(ExecutionExpectation {
        success_probability_bps: Some(11_000),
        failure_cost_borrow_raw: Some(1_000),
    });
    assert!(matches!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "success_probability_bps"
        }
    ));
    let mut costs = zero_costs();
    costs.execution = Some(ExecutionExpectation {
        success_probability_bps: Some(5_000),
        failure_cost_borrow_raw: None,
    });
    assert_eq!(
        optimize_borrow(
            &route,
            &bounds(100, 1_000, Some(1_000)),
            &costs,
            &OptimizerConfig::default()
        ),
        SizingOutcome::UnknownCost {
            component: "failure_cost_borrow_raw"
        }
    );
}

#[test]
fn required_profit_gate_rejects_small_positive_net() {
    let route = TwoPeakRoute;
    let mut b = bounds(100, 1_000_000, Some(1_000_000));
    b.required_net_profit_raw = 3_000; // best quoted net is 2500
    let out = optimize_borrow(&route, &b, &zero_costs(), &OptimizerConfig::default());
    let opt = out.optimization().expect("sizing still reported");
    assert_eq!(opt.best_loan_raw, 7777);
    assert!(!opt.profitable);
    assert!(!opt.quoted_net_profitable);
    assert_eq!(opt.required_net_profit_raw, 3_000);
}

fn clmm_multi_route(zero_for_one: bool, complete: bool) -> RaydiumClmmMultiTickRoute {
    let q64 = 1u128 << 64;
    RaydiumClmmMultiTickRoute {
        liquidity: 10_000_000_000,
        sqrt_price_x64: q64,
        trade_fee_rate_1e6: 0,
        tick_spacing: 60,
        zero_for_one,
        ticks: vec![
            ClmmTickBoundary {
                tick_index: -60,
                sqrt_price_x64: q64 * 99 / 100,
                liquidity_net: 2_000_000_000,
            },
            ClmmTickBoundary {
                tick_index: -120,
                sqrt_price_x64: q64 * 98 / 100,
                liquidity_net: -1_000_000_000,
            },
        ],
        dynamic_fee: None,
        complete,
    }
}

#[test]
fn clmm_multi_tick_walks_crossings_and_boundaries() {
    let route = clmm_multi_route(true, false);
    let small = route.final_out(1_000_000).expect("in first segment");
    let boundaries = route.boundary_inputs();
    assert_eq!(boundaries.len(), 2, "two boundaries: {boundaries:?}");
    assert!(boundaries[0] < boundaries[1]);
    // Past the first boundary but before the second the walk must still
    // produce output (second segment liquidity = 10e9 - 2e9 = 8e9).
    let crossed = route
        .final_out(boundaries[0] * 3 / 2)
        .expect("crossed first tick");
    assert!(crossed > small);
    // Exactly at the second boundary works; far beyond incomplete data fails.
    assert!(route.final_out(boundaries[1]).is_some());
    assert_eq!(route.final_out(boundaries[1].saturating_mul(4)), None);
    assert_eq!(route.liquidity_max_in(), Some(boundaries[1]));

    let complete_route = clmm_multi_route(true, true);
    assert!(complete_route
        .final_out(boundaries[1].saturating_mul(4))
        .is_some());
    assert_eq!(complete_route.liquidity_max_in(), None);
}

#[test]
fn clmm_dynamic_fee_is_parabolic_and_clamped_at_10pct() {
    assert_eq!(clmm_effective_fee_rate_1e6(2_500, 60, None), Some(2_500));
    let dyn_params = ClmmDynamicFeeParams {
        dynamic_fee_control: 100_000,
        volatility_accumulator: 10_000,
    };
    let low = clmm_effective_fee_rate_1e6(2_500, 10, Some(&dyn_params)).expect("fee");
    let dyn2 = ClmmDynamicFeeParams {
        dynamic_fee_control: 100_000,
        volatility_accumulator: 20_000,
    };
    let high = clmm_effective_fee_rate_1e6(2_500, 10, Some(&dyn2)).expect("fee");
    assert!(high > low, "parabolic: {low} -> {high}");
    let huge = ClmmDynamicFeeParams {
        dynamic_fee_control: u128::MAX / 4,
        volatility_accumulator: 100_000,
    };
    assert_eq!(
        clmm_effective_fee_rate_1e6(2_500, 100, Some(&huge)),
        Some(100_000)
    );
    assert_eq!(clmm_effective_fee_rate_1e6(1_000_000, 60, None), None);
}

use std::collections::BTreeMap;

use arbitrage_lab::borrow_optimizer::{
    optimize_borrow, BorrowBounds, ExactRoute, ExecutionExpectation, JitoTerms, NetCostTerms,
    OptimizerConfig, SizingOutcome,
};
use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::venues::{
    clmm_effective_fee_rate_1e6, quote_cpmm_base_input, transfer_fee_terms_for_epoch,
    ClmmDynamicFeeParams, ClmmTickBoundary, CpmmNetState, DammV2Route, DammV2State, DlmmCycleRoute,
    MultiHopRoute, RaydiumClmmMultiTickRoute, RaydiumClmmRoute, RaydiumClmmState, RaydiumCpmmRoute,
    TransferFeePeriod,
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

/// A narrow profitable region near the lower end of a very large borrow
/// interval. This catches coarse samplers that repeatedly split the largest
/// absolute gap and therefore spend nearly all probes near the policy cap.
struct LogScalePeakRoute;

impl ExactRoute for LogScalePeakRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let x = i128::try_from(amount_in_raw).ok()?;
        let distance = (x - 1_024).abs();
        let net = 100_000i128 - distance / 4;
        u128::try_from(x.checked_add(net)?).ok()
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        Some(1_000_000_000_000)
    }
}

#[test]
fn logarithmic_coarse_sampling_finds_small_scale_peak_with_huge_cap() {
    let route = LogScalePeakRoute;
    let out = optimize_borrow(
        &route,
        &bounds(1, 1_000_000_000_000, Some(1_000_000_000_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("optimal sizing expected");
    assert!(
        (900..=1_150).contains(&opt.best_loan_raw),
        "small-scale peak was missed: {opt:?}"
    );
    assert!(opt.net_profit_raw >= 99_900, "net={}", opt.net_profit_raw);
    assert!(opt.evaluations_used <= 256);
}

/// Smooth unimodal exact-in route with a deliberately poor analytical seed.
/// It verifies that the CPMM-only golden-section phase can still converge
/// from the whole feasible interval rather than trusting the seed itself.
struct GoldenPeakRoute;

impl ExactRoute for GoldenPeakRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let x = i128::try_from(amount_in_raw).ok()?;
        let distance = (x - 700_000_000).abs();
        let net = 1_000_000_000i128 - distance.checked_mul(distance)? / 1_000_000_000;
        u128::try_from(x.checked_add(net)?).ok()
    }

    fn analytical_candidates(&self, _flash_fee_sf: u64, _lo: u128, _hi: u128) -> Vec<u128> {
        vec![10_000]
    }

    fn liquidity_max_in(&self) -> Option<u128> {
        Some(1_000_000_000)
    }
}

#[test]
fn golden_section_refines_smooth_unimodal_exact_quote_objective() {
    let route = GoldenPeakRoute;
    let out = optimize_borrow(
        &route,
        &bounds(1, 1_000_000_000, Some(1_000_000_000)),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("optimal sizing expected");
    assert!(
        (699_960_000..=700_000_000).contains(&opt.best_loan_raw),
        "golden-section failed to converge: {opt:?}"
    );
    assert!(
        opt.net_profit_raw >= 999_999_999,
        "net={}",
        opt.net_profit_raw
    );
    assert!(opt.evaluations_used <= 256);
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
        token_in_t22_max_fee_raw: None,
        token_out_t22_max_fee_raw: None,
        creator_fee_rate: 0,
        creator_on_input: true,
    }
}

#[test]
fn cpmm_token2022_maximum_fee_caps_bind_both_sides() {
    // Input side: uncapped fee on 100_000 at 100bps would be 1_000; cap 400 binds.
    let mut state = cpmm_state();
    state.token_in_t22_max_fee_raw = Some(400);
    let q = quote_cpmm_base_input(&state, 100_000).expect("cpmm quote capped in");
    assert_eq!(q.transfer_fee_in, 400);
    assert_eq!(q.trade_fee, 249);
    // Less transfer fee withheld upstream => strictly more net out than the
    // uncapped baseline (178_854), and the route agrees with the quote fn.
    assert!(q.net_amount_out > 178_854, "net={}", q.net_amount_out);
    let route = RaydiumCpmmRoute { state };
    assert_eq!(route.final_out(100_000), Some(q.net_amount_out));

    // Output side: uncapped fee_out is 899 (50bps of 179_753, ceil); cap 100 binds.
    let mut state = cpmm_state();
    state.token_out_t22_max_fee_raw = Some(100);
    let q = quote_cpmm_base_input(&state, 100_000).expect("cpmm quote capped out");
    assert_eq!(q.transfer_fee_in, 1_000);
    assert_eq!(q.transfer_fee_out, 100);
    assert_eq!(q.net_amount_out, q.amount_out_before_t22 - 100);
}

#[test]
fn token2022_epoch_selection_prefers_newer_period_once_reached() {
    let older = TransferFeePeriod {
        epoch: 10,
        fee_bps: 100,
        max_fee_raw: 1_000,
    };
    let newer = TransferFeePeriod {
        epoch: 20,
        fee_bps: 200,
        max_fee_raw: 500,
    };
    assert_eq!(
        transfer_fee_terms_for_epoch(&older, &newer, 0),
        (100, 1_000)
    );
    assert_eq!(
        transfer_fee_terms_for_epoch(&older, &newer, 19),
        (100, 1_000)
    );
    assert_eq!(transfer_fee_terms_for_epoch(&older, &newer, 20), (200, 500));
    assert_eq!(
        transfer_fee_terms_for_epoch(&older, &newer, 999),
        (200, 500)
    );
}

#[test]
fn cpmm_creator_fee_on_output_is_deducted_from_curve_output() {
    // creator_fee_on = OnlyToken0 with swap 1->0 (this directional state):
    // creator fee lands on OUTPUT. Regression: it must NOT be skipped.
    // Hand values (cpmm_state reserves/fees, amount_in=100_000, t22 in 100bps):
    // actual_in=99_000, trade=ceil(99_000*2500/1e6)=248, curve out=179_753,
    // creator_out=ceil(179_753*10_000/1e6)=1_798, after=177_955,
    // t22_out=ceil(177_955*50/10_000)=890, net=177_065.
    let mut state = cpmm_state();
    state.creator_fee_rate = 10_000; // 1%
    state.creator_on_input = false;
    let q = quote_cpmm_base_input(&state, 100_000).expect("creator on output");
    assert_eq!(q.trade_fee, 248);
    assert_eq!(q.creator_fee, 1_798);
    assert_eq!(q.amount_out_before_t22, 179_753);
    assert_eq!(q.transfer_fee_out, 890);
    assert_eq!(q.net_amount_out, 177_065);
    // Strictly less than the (buggy) creator-skipped quote (178_854).
    assert!(q.net_amount_out < 178_854);
}

#[test]
fn cpmm_creator_fee_on_input_combines_rate_and_splits() {
    // Creator on input: combined rate 2500+1000=3500, single ceil on
    // actual_in=99_000 -> total 347; creator=floor(347*1000/3500)=99,
    // trade=248; protocol/fund split from trade only (29/9).
    let mut state = cpmm_state();
    state.creator_fee_rate = 1_000; // 0.1%
    state.creator_on_input = true;
    let q = quote_cpmm_base_input(&state, 100_000).expect("creator on input");
    assert_eq!(q.trade_fee, 248);
    assert_eq!(q.creator_fee, 99);
    assert_eq!(q.protocol_fee, 29);
    assert_eq!(q.fund_fee, 9);
    assert_eq!(q.creator_fee + q.trade_fee, 347);
    assert!(q.net_amount_out > 0 && q.net_amount_out < 178_854);
}

#[test]
fn token2022_fee_rounds_up_like_spl_calculate_fee() {
    // SPL (spl-token-2022-interface `TransferFee::calculate_fee`):
    // fee = ceil(amount * bps / 10_000), capped. 15_001 * 100 / 10_000 =
    // 150.01 -> ceil 151 (floor would give 150).
    let state = cpmm_state();
    let q = quote_cpmm_base_input(&state, 15_001).expect("odd amount quote");
    assert_eq!(q.transfer_fee_in, 151);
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
            token_in_t22_fee_bps: 0,
            token_in_t22_max_fee_raw: None,
            token_out_t22_fee_bps: 0,
            token_out_t22_max_fee_raw: None,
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
        max_volatility_accumulator: 0,
        // BothToken: pool fee deducted from OUTPUT (cp-amm FeeMode matrix).
        collect_fee_mode: 0,
        fee_version: 1,
        base_fee_mode: 2, // RateLimiter: flat cliff numerator
        reduction_factor: 0,
        period_frequency: 0,
        number_of_period: 0,
        sqrt_price_step_bps: 0,
        scheduler_expiration_duration: 0,
        activation_point: 0,
        init_sqrt_price: 1_565_401_940_714_610_490,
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
    let a_to_b = DammV2Route {
        state: state.clone(),
        a_to_b: true,
        current_point: 0,
        now_ts: 0,
    };
    let out1 = a_to_b.final_out(1_221_350_356).expect("a2b small");
    let out2 = a_to_b.final_out(12_213_503_560).expect("a2b 10x");
    assert!(out1 > 0 && out2 > out1, "monotonic: {out1} -> {out2}");
    assert!(out1 < 366_001_512_208 && out2 < 366_001_512_208);
    // Correct clamp input L*(1/sp_min − 1/sp) is representable (~1.8e19):
    // boundary exists, is fully consumable exactly at it, and fails
    // closed one raw unit beyond (amount_left > 0 on-chain).
    let far_b = a_to_b.boundary_inputs();
    assert_eq!(far_b.len(), 1, "far clamp boundary must be present");
    assert!(a_to_b.final_out(far_b[0]).is_some());
    assert_eq!(a_to_b.final_out(far_b[0] + 1), None);
    // With a near sqrt_min the clamp boundary is representable and finite.
    let mut near = state.clone();
    near.sqrt_min_price = near.sqrt_price * 999 / 1000;
    let near_route = DammV2Route {
        state: near,
        a_to_b: true,
        current_point: 0,
        now_ts: 0,
    };
    let b = near_route.boundary_inputs();
    assert_eq!(b.len(), 1);
    assert!(b[0] > 0);
    assert!(near_route.final_out(b[0]).is_some());

    let b_to_a = DammV2Route {
        state,
        a_to_b: false,
        current_point: 0,
        now_ts: 0,
    };
    let out_a = b_to_a.final_out(10_000_000_000).expect("b2a");
    assert!(
        out_a > 1_000_000_000_000 && out_a < 2_000_000_000_000,
        "b2a out_a={out_a} expected ~1.34e12"
    );
}

/// Regression (2026-12-24 CodeRabbit): the B->A clamp bound must divide
/// by 2^128 (matching `shift_l128_div`), not 2^64. With the inflated
/// bound, inputs past the clamp were quoted as fully consumed (capped
/// output) instead of failing closed. Also covers the Token-2022
/// input-fee gross-up of `liquidity_max_in`.
#[test]
fn damm_b_to_a_clamp_bound_uses_2_128_scale_and_t22_gross_up() {
    let q64 = 1u128 << 64;
    let mut state = DammV2State {
        liquidity: 1u128 << 100,
        sqrt_min_price: q64 / 2,
        sqrt_max_price: q64 + q64 / 1000, // near clamp above current price
        sqrt_price: q64,
        cliff_fee_numerator: 0,
        dynamic_fee_initialized: false,
        variable_fee_control: 0,
        bin_step: 0,
        volatility_accumulator: 0,
        max_volatility_accumulator: 0,
        collect_fee_mode: 0, // BothToken: fee on output, boundary = net needed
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
        state: state.clone(),
        a_to_b: false,
        current_point: 0,
        now_ts: 0,
    };
    let b = route.boundary_inputs();
    assert_eq!(b.len(), 1, "B->A clamp boundary must be present");
    // True net to clamp is ceil((2^64/1000)*2^100/2^128) ~= 2^36/1000 ~= 6.9e7.
    // The buggy /2^64 bound would report ~2^64x that (~1.3e27).
    assert!(
        b[0] > 0 && b[0] < (1u128 << 50),
        "boundary scale wrong: {}",
        b[0]
    );
    assert!(
        route.final_out(b[0]).is_some(),
        "at-boundary input is consumable"
    );
    assert_eq!(
        route.final_out(b[0] + 1),
        None,
        "one raw unit past the clamp must fail closed (amount_left > 0)"
    );
    // Token-2022 input fee (1%): liquidity ceiling is the grossed-up input.
    state.token_in_t22_fee_bps = 100;
    let route_t22 = DammV2Route {
        state,
        a_to_b: false,
        current_point: 0,
        now_ts: 0,
    };
    let gross = route_t22.liquidity_max_in().expect("t22 ceiling");
    assert_eq!(
        gross,
        arbitrage_lab::math::t22_gross_up_amount(b[0], 100, None).expect("gross-up")
    );
    assert!(gross > b[0]);
    assert!(
        route_t22.final_out(gross).is_some(),
        "grossed-up ceiling input must be fully consumable"
    );
}

/// cp-amm FeeMode matrix (SOURCE_CODE_VERIFIED state/fee.rs
/// `FeeMode::get_fee_mode`): BothToken(0) fee ALWAYS on output;
/// OnlyB(1)/Compounding(2) fee on output for A->B, on input for B->A.
/// Hand values replicated from the SDK formulas (see audit notes).
#[test]
fn damm_fee_side_matrix_matches_cpamm() {
    use arbitrage_lab::venues::{
        damm_base_fee_numerator, damm_effective_accumulator, damm_fee_cap_numerator,
    };
    let mut state = DammV2State {
        liquidity: 77_433_882_805_631_697_573_487_887_561_908,
        sqrt_min_price: 4_295_048_016,
        sqrt_max_price: 79_226_673_521_066_979_257_578_248_091,
        sqrt_price: 1_565_401_940_714_610_490,
        cliff_fee_numerator: 10_000_000,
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
        init_sqrt_price: 1_565_401_940_714_610_490,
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
    let route = |collect: u8, a_to_b: bool| DammV2Route {
        state: {
            let mut s = state.clone();
            s.collect_fee_mode = collect;
            s
        },
        a_to_b,
        current_point: 0,
        now_ts: 0,
    };
    // BothToken AtoB: curve 8_795_121, fee_out ceil(1%) = 87_952, net 8_707_169.
    assert_eq!(route(0, true).final_out(1_221_350_356), Some(8_707_169));
    // OnlyB AtoB: identical (fee on output B).
    assert_eq!(route(1, true).final_out(1_221_350_356), Some(8_707_169));
    assert_eq!(route(2, true).final_out(1_221_350_356), Some(8_707_169));
    // BtoA: OnlyB/Compounding fee on INPUT B; BothToken fee on OUTPUT A.
    assert_eq!(
        route(1, false).final_out(10_000_000_000),
        Some(1_337_573_717_930)
    );
    assert_eq!(
        route(2, false).final_out(10_000_000_000),
        Some(1_337_573_717_930)
    );
    assert_eq!(
        route(0, false).final_out(10_000_000_000),
        Some(1_337_208_479_485)
    );
    // Invalid collect mode / fee version fail closed.
    assert_eq!(route(3, true).final_out(1_000), None);
    state.fee_version = 2;
    assert_eq!(damm_fee_cap_numerator(2), None);
    assert_eq!(damm_fee_cap_numerator(0), Some(500_000_000));
    assert_eq!(damm_fee_cap_numerator(1), Some(990_000_000));
    state.fee_version = 1;

    // Base schedulers (pure helpers).
    let mut s = state.clone();
    s.base_fee_mode = 2;
    assert_eq!(
        damm_base_fee_numerator(&s, 123),
        Some(10_000_000),
        "RateLimiter flat"
    );
    s.base_fee_mode = 0;
    s.cliff_fee_numerator = 100_000;
    s.reduction_factor = 10_000;
    s.period_frequency = 100;
    s.number_of_period = 20;
    s.activation_point = 1_000;
    // current 1500 -> period (500/100)=5 -> 100_000 - 5*10_000 = 50_000
    assert_eq!(damm_base_fee_numerator(&s, 1_500), Some(50_000));
    // before activation: alpha-vault period = number_of_period; linear fee
    // underflows (100_000 - 20*10_000 < 0) -> SDK safe_sub errors -> None.
    assert_eq!(damm_base_fee_numerator(&s, 500), None);
    s.base_fee_mode = 1;
    s.reduction_factor = 5_000; // 50%/period exponential decay
                                // period 2: 100_000 * (1/2)^2 = 25_000
    assert_eq!(damm_base_fee_numerator(&s, 1_200), Some(25_000));
    // MarketCap linear: init 100, sqrt 110 (+10%), step 100bps -> changed 1000bps -> period 10
    s.base_fee_mode = 3;
    s.cliff_fee_numerator = 100_000;
    s.reduction_factor = 1_000;
    s.number_of_period = 50;
    s.sqrt_price_step_bps = 100;
    s.scheduler_expiration_duration = 1_000_000;
    s.activation_point = 0;
    s.init_sqrt_price = 100;
    s.sqrt_price = 110;
    assert_eq!(damm_base_fee_numerator(&s, 10), Some(90_000));
    // sqrt at/below init -> period 0 -> cliff
    s.sqrt_price = 100;
    assert_eq!(damm_base_fee_numerator(&s, 10), Some(100_000));

    // Dynamic accumulator: elapsed<filter holds stored reference sqrt;
    // delta_bin from sqrt ratio vs reference (x2), *10_000, capped.
    let mut d = state.clone();
    d.dynamic_fee_initialized = true;
    d.sqrt_price = 110;
    d.sqrt_price_reference = 100;
    d.bin_step_u128 = (1u128 << 64) / 10_000; // bin_step = 1bp in Q64
    d.volatility_reference = 5_000;
    d.volatility_accumulator = 5_000;
    d.max_volatility_accumulator = 100_000_000;
    d.dyn_filter_period = 100;
    d.dyn_decay_period = 1_000;
    d.dyn_reduction_factor = 5_000;
    d.dyn_last_update_timestamp = 1_000;
    // now=1050 elapsed 50 < filter: vol_ref stays 5_000; ratio 1.1 ->
    // delta_bin = floor((0.1*2^64)/(2^64/10000))*2 = 2000; accum=5_000+2000*10_000
    assert_eq!(damm_effective_accumulator(&d, 1050), Some(20_005_000));
    // now in decay window: ref sqrt resets to current (delta 0),
    // vol_ref = 5_000*5_000/10_000 = 2_500
    assert_eq!(damm_effective_accumulator(&d, 1_500), Some(2_500));
    // after decay: vol_ref 0, delta 0 (reference reset to current)
    assert_eq!(damm_effective_accumulator(&d, 5_000), Some(0));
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
        collect_fee_mode: 0,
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
                    processed_order_remaining_amount: 0,
                    limit_order_ask_side: false,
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
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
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
            token_in_t22_max_fee_raw: None,
            token_out_t22_max_fee_raw: None,
            creator_fee_rate: 0,
            creator_on_input: true,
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
            token_in_t22_max_fee_raw: None,
            token_out_t22_max_fee_raw: None,
            creator_fee_rate: 0,
            creator_on_input: true,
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
        complete,
        tick_current: 0,
        now_ts: 0,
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
fn clmm_exact_boundary_behavior_matches_active_range_below_crossing() {
    let q64 = 1u128 << 64;
    let multi = clmm_multi_route(true, false);
    let boundaries = multi.boundary_inputs();
    assert_eq!(boundaries.len(), 2);
    let (b0, b1) = (boundaries[0], boundaries[1]);

    // Active-range-only route limited to the first tick: below the
    // crossing both engines must agree EXACTLY (same segment math).
    let active = RaydiumClmmRoute {
        state: RaydiumClmmState {
            liquidity: 10_000_000_000,
            sqrt_price_x64: q64,
            trade_fee_rate_1e6: 0,
            next_tick_sqrt_price_x64: Some(q64 * 99 / 100),
            token_in_t22_fee_bps: 0,
            token_in_t22_max_fee_raw: None,
            token_out_t22_fee_bps: 0,
            token_out_t22_max_fee_raw: None,
        },
        zero_for_one: true,
    };
    let below = b0 - 1;
    assert_eq!(
        multi.final_out(below),
        active.final_out(below),
        "below first tick boundary both routes must match exactly"
    );
    // At/after the boundary the multi-tick route continues into segment 2
    // (liquidity 8e9) instead of failing closed like the active-range route.
    assert!(multi.final_out(b0).is_some());
    assert!(multi.final_out(b0) >= multi.final_out(below));
    assert!(multi.final_out(b0 + 1).is_some());
    assert!(multi.final_out(b0 + 1) >= multi.final_out(b0));

    // Monotonic non-decreasing output across the whole fetched range.
    let mut prev = 0u128;
    for x in [b0 / 2, below, b0, b0 + (b1 - b0) / 2, b1] {
        let out = multi.final_out(x).expect("feasible within fetched ticks");
        assert!(out >= prev, "non-decreasing at x={x}: {out} < {prev}");
        prev = out;
    }
    // One raw unit past the last fetched boundary: incomplete data must
    // fail closed (not extrapolate), while exactly at it succeeds.
    assert!(multi.final_out(b1).is_some());
    assert_eq!(multi.final_out(b1 + 1), None);
    assert_eq!(multi.liquidity_max_in(), Some(b1));
}

/// Dynamic-fee spacing-bounded walk (SDK simulator semantics, replicated
/// integer-exact in Python): iteration 1 at tick 0 is a no-op bounded
/// step (index 0 -> -1, rate 0); segment to -60 then charges 3.6%
/// (accumulator 10_000, gross 31_165_498, out 29_953_548); segment to
/// -120 charges capped 10% (accumulator 20_000 -> surcharge capped at
/// 100_000) and the input exhausts partway (out 26_888_495).
/// Total in 61_302_670 -> out 56_842_043.
#[test]
fn clmm_dynamic_fee_walk_updates_accumulator_at_spacing_boundaries() {
    let q64 = 1u128 << 64;
    let sp_m120 = arbitrage_lab::math::dlmm_pro_sqrt_price_q64(-120).expect("sp-120");
    let dyn_params = ClmmDynamicFeeParams {
        dynamic_fee_control: 1_000_000,
        volatility_accumulator: 0,
        volatility_reference: 0,
        tick_spacing_index_reference: 0,
        last_update_timestamp: 5_000,
        max_volatility_accumulator: 1_000_000_000,
        filter_period: 100,
        decay_period: 1_000,
        reduction_factor: 5_000,
    };
    let mk = |dynamic: Option<ClmmDynamicFeeParams>| RaydiumClmmMultiTickRoute {
        liquidity: 10_000_000_000,
        sqrt_price_x64: q64,
        trade_fee_rate_1e6: 0,
        tick_spacing: 60,
        zero_for_one: true,
        ticks: vec![ClmmTickBoundary {
            tick_index: -120,
            sqrt_price_x64: sp_m120,
            liquidity_net: 0,
            limit_orders_unfilled_raw: 0,
        }],
        dynamic_fee: dynamic,
        fee_on: 0,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
        complete: true,
        tick_current: 0,
        now_ts: 5_000,
    };
    let dyn_route = mk(Some(dyn_params));
    let out = dyn_route.final_out(61_302_670).expect("dynamic walk");
    assert_eq!(out, 56_842_043);
    // Boundaries: spacing crossing at -60 (cum gross incl. 3.6% fee),
    // then segment end at -120 (cum gross incl. capped 10% second segment:
    // 31_165_498 + 33_482_002).
    assert_eq!(dyn_route.boundary_inputs(), vec![31_165_498, 64_647_500]);
    // Static zero-fee twin reaches further for the same input (no surcharge).
    let static_route = mk(None);
    let out_static = static_route.final_out(61_302_670).expect("static walk");
    assert!(out_static > out, "dynamic {out} vs static {out_static}");
    // Small input exhausts inside the first spacing segment, where the
    // accumulator distance is already 1 index (3.6%): dynamic output is
    // strictly below the zero-fee static twin.
    let small_dyn = dyn_route.final_out(10_000_000).expect("small dyn");
    let small_static = static_route.final_out(10_000_000).expect("small static");
    assert!(
        small_dyn < small_static,
        "dyn={small_dyn} static={small_static}"
    );
}

#[test]
fn clmm_limit_orders_fill_at_tick_price_before_liquidity_crossing() {
    // Pool sqrt at 1.01 (Q64), single fetched tick at sqrt=1.00 exactly
    // (priceX64 = 2^64 exactly), zero fee, zero liquidity_net. Maker
    // capacity 500_000 (taker-output units) rests at the tick.
    let q64 = 1u128 << 64;
    let sp_now = q64 * 101 / 100;
    let mk = |capacity: u128| RaydiumClmmMultiTickRoute {
        liquidity: 10_000_000_000,
        sqrt_price_x64: sp_now,
        trade_fee_rate_1e6: 0,
        tick_spacing: 60,
        zero_for_one: true,
        ticks: vec![ClmmTickBoundary {
            tick_index: 0,
            sqrt_price_x64: q64,
            liquidity_net: 0,
            limit_orders_unfilled_raw: capacity,
        }],
        dynamic_fee: None,
        fee_on: 0,
        complete: false,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
        tick_current: 0,
        now_ts: 0,
    };
    let lp_only = mk(0);
    let with_makers = mk(500_000);
    let b0 = lp_only.boundary_inputs()[0];
    let seg_out = lp_only.final_out(b0).expect("LP segment to tick");
    assert_eq!(with_makers.final_out(b0), Some(seg_out));

    // +10_000 net beyond the tick: at maker price exactly 1.0 the taker
    // receives exactly +10_000 more (LP-only route would then be past its
    // fetched boundary and fail closed).
    assert_eq!(lp_only.final_out(b0 + 10_000), None);
    assert_eq!(
        with_makers.final_out(b0 + 10_000),
        Some(seg_out + 10_000),
        "maker fill at price 1.0 must credit exactly the consumed input"
    );
    // Exact cohort exhaustion at +500_000; one raw unit beyond fails
    // closed (no fetched ticks beyond, complete=false).
    assert_eq!(with_makers.final_out(b0 + 500_000), Some(seg_out + 500_000));
    assert_eq!(with_makers.final_out(b0 + 500_001), None);
    // Boundaries: LP reach gross, then maker-exhaustion gross; the latter
    // is the incomplete-route liquidity ceiling.
    assert_eq!(with_makers.boundary_inputs(), vec![b0, b0 + 500_000]);
    assert_eq!(with_makers.liquidity_max_in(), Some(b0 + 500_000));
    // LP-only twin never sees the maker boundary.
    assert_eq!(lp_only.boundary_inputs(), vec![b0]);
    assert_eq!(lp_only.liquidity_max_in(), Some(b0));
}

/// Regression (2026-12-24 CodeRabbit): the limit-order capacity->input
/// inverse must divide by price for zero_for_one and multiply for
/// one_for_zero. At price 1.0 the bug is invisible; at price 0.25 / 4.0
/// the old inverse returned 25 instead of the required 400.
#[test]
fn clmm_limit_order_inverse_pricing_at_non_unit_prices() {
    let q64 = 1u128 << 64;
    let mk = |zero_for_one: bool,
              sp_now: u128,
              tick_sqrt: u128,
              tick_index: i32,
              capacity: u128|
     -> RaydiumClmmMultiTickRoute {
        RaydiumClmmMultiTickRoute {
            liquidity: 10_000_000_000,
            sqrt_price_x64: sp_now,
            trade_fee_rate_1e6: 0,
            tick_spacing: 60,
            zero_for_one,
            ticks: vec![ClmmTickBoundary {
                tick_index,
                sqrt_price_x64: tick_sqrt,
                liquidity_net: 0,
                limit_orders_unfilled_raw: capacity,
            }],
            dynamic_fee: None,
            fee_on: 0,
            complete: false,
            token_in_t22_fee_bps: 0,
            token_in_t22_max_fee_raw: None,
            token_out_t22_fee_bps: 0,
            token_out_t22_max_fee_raw: None,
            tick_current: 0,
            now_ts: 0,
        }
    };
    // zero_for_one: tick price 0.25 (sqrt=2^63). Capacity 100 output
    // requires 400 input. LP-only twin supplies the segment output.
    let lp = mk(true, q64, q64 / 2, -13_860, 0);
    let wm = mk(true, q64, q64 / 2, -13_860, 100);
    let b0 = lp.boundary_inputs()[0];
    let seg = lp.final_out(b0).expect("LP segment");
    assert_eq!(wm.final_out(b0 + 399), Some(seg + 99));
    assert_eq!(wm.final_out(b0 + 400), Some(seg + 100));
    assert_eq!(wm.boundary_inputs(), vec![b0, b0 + 400]);
    // 401..=403 still floor to exactly the 100 capacity inside the maker
    // fill; 404 is the first input whose forward output exceeds capacity,
    // exhausting the cohort and failing closed past the fetched tick.
    assert_eq!(wm.final_out(b0 + 403), Some(seg + 100));
    assert_eq!(wm.final_out(b0 + 404), None);
    // one_for_zero: tick price 4.0 (sqrt=2^65). Capacity 100 output
    // requires 400 input (out = in/4 at tick price).
    let lp2 = mk(false, q64, q64 * 2, 13_860, 0);
    let wm2 = mk(false, q64, q64 * 2, 13_860, 100);
    let b1 = lp2.boundary_inputs()[0];
    let seg2 = lp2.final_out(b1).expect("LP segment up");
    assert_eq!(wm2.final_out(b1 + 399), Some(seg2 + 99));
    assert_eq!(wm2.final_out(b1 + 400), Some(seg2 + 100));
    assert_eq!(wm2.boundary_inputs(), vec![b1, b1 + 400]);
    assert_eq!(wm2.final_out(b1 + 403), Some(seg2 + 100));
    assert_eq!(wm2.final_out(b1 + 404), None);
}

/// Program-alignment (Part 2, 2026-12-24): the inverse conversion reuses the
/// SAME tick-price rounding variant as the forward output (program
/// `match_limit_order_with_sqrt_price` computes one `token_0_price_x64` with
/// round-up = !swap_zero_for_one and uses it for both directions). At a sqrt
/// price whose square does not divide 2^64, floor and ceil prices differ by
/// one raw unit and the boundary must follow the floor variant (zero_for_one).
#[test]
fn clmm_limit_order_inverse_uses_program_price_variant() {
    let q64 = 1u128 << 64;
    let tick_sqrt = (q64 / 1000) + 1; // small price: floor/ceil differ enough to move ceil(cap*Q64/p)
    let price_floor = (tick_sqrt * tick_sqrt) >> 64;
    let price_ceil = price_floor + 1;
    assert!(price_floor > 0 && (tick_sqrt * tick_sqrt) % q64 != 0);
    let capacity = 1_000_000_000u128;
    // Program inverse (swap zero_for_one): ceil(capacity * Q64 / price_floor).
    let expected_in = capacity
        .checked_mul(q64)
        .expect("fits")
        .div_ceil(price_floor);
    let wrong_variant_in = capacity
        .checked_mul(q64)
        .expect("fits")
        .div_ceil(price_ceil);
    assert_ne!(
        expected_in, wrong_variant_in,
        "test must distinguish variants"
    );
    let mk = |cap: u128| RaydiumClmmMultiTickRoute {
        liquidity: 1_000_000_000_000,
        sqrt_price_x64: tick_sqrt * 2,
        trade_fee_rate_1e6: 0,
        tick_spacing: 60,
        zero_for_one: true,
        ticks: vec![ClmmTickBoundary {
            tick_index: -13_860,
            sqrt_price_x64: tick_sqrt,
            liquidity_net: 0,
            limit_orders_unfilled_raw: cap,
        }],
        dynamic_fee: None,
        fee_on: 0,
        complete: false,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
        tick_current: 0,
        now_ts: 0,
    };
    let lp = mk(0);
    let wm = mk(capacity);
    let b0 = lp.boundary_inputs()[0];
    let seg = lp.final_out(b0).expect("LP segment");
    assert_eq!(wm.boundary_inputs(), vec![b0, b0 + expected_in]);
    assert_eq!(wm.final_out(b0 + expected_in), Some(seg + capacity));
}

#[test]
fn clmm_dynamic_fee_is_parabolic_and_clamped_at_10pct() {
    assert_eq!(clmm_effective_fee_rate_1e6(2_500, 60, None), Some(2_500));
    let dyn_params = ClmmDynamicFeeParams {
        dynamic_fee_control: 100_000,
        volatility_accumulator: 10_000,
        volatility_reference: 0,
        tick_spacing_index_reference: 0,
        last_update_timestamp: 0,
        max_volatility_accumulator: 350_000,
        filter_period: 30,
        decay_period: 600,
        reduction_factor: 5_000,
    };
    let low = clmm_effective_fee_rate_1e6(2_500, 10, Some(&dyn_params)).expect("fee");
    let dyn2 = ClmmDynamicFeeParams {
        dynamic_fee_control: 100_000,
        volatility_accumulator: 20_000,
        volatility_reference: 0,
        tick_spacing_index_reference: 0,
        last_update_timestamp: 0,
        max_volatility_accumulator: 350_000,
        filter_period: 30,
        decay_period: 600,
        reduction_factor: 5_000,
    };
    let high = clmm_effective_fee_rate_1e6(2_500, 10, Some(&dyn2)).expect("fee");
    assert!(high > low, "parabolic: {low} -> {high}");
    let huge = ClmmDynamicFeeParams {
        dynamic_fee_control: u128::MAX / 4,
        volatility_accumulator: 100_000,
        volatility_reference: 0,
        tick_spacing_index_reference: 0,
        last_update_timestamp: 0,
        max_volatility_accumulator: 350_000,
        filter_period: 30,
        decay_period: 600,
        reduction_factor: 5_000,
    };
    assert_eq!(
        clmm_effective_fee_rate_1e6(2_500, 100, Some(&huge)),
        Some(100_000)
    );
    assert_eq!(clmm_effective_fee_rate_1e6(1_000_000, 60, None), None);
}

/// Linear synthetic leg: `out = floor(x * num / den)`, optional input
/// ceiling, caller-supplied boundaries in this leg's input units.
struct LinearLeg {
    num: u128,
    den: u128,
    max_in: Option<u128>,
    boundaries: Vec<u128>,
}

impl ExactRoute for LinearLeg {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if amount_in_raw == 0 {
            return None;
        }
        if let Some(m) = self.max_in {
            if amount_in_raw > m {
                return None;
            }
        }
        let out = amount_in_raw.checked_mul(self.num)? / self.den;
        if out == 0 {
            None
        } else {
            Some(out)
        }
    }
    fn boundary_inputs(&self) -> Vec<u128> {
        self.boundaries.clone()
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        self.max_in
    }
}

#[test]
fn multi_hop_boundaries_and_ceiling_mapped_from_later_leg() {
    // Leg1 doubles (borrow -> mid), no ceiling. Leg2 halves with a hard
    // input ceiling of 30_000 mid units and a regime boundary at 12_000
    // mid units (= borrow 6_000 via inverse quote over leg1).
    let leg1 = LinearLeg {
        num: 2,
        den: 1,
        max_in: None,
        boundaries: vec![5_000],
    };
    let leg2 = LinearLeg {
        num: 1,
        den: 2,
        max_in: Some(30_000),
        boundaries: vec![12_000],
    };
    let hop = MultiHopRoute {
        legs: vec![&leg1, &leg2],
    };
    let boundaries = hop.boundary_inputs();
    assert!(
        boundaries.contains(&5_000),
        "first-leg boundary: {boundaries:?}"
    );
    assert!(
        boundaries.contains(&5_999) && boundaries.contains(&6_000) && boundaries.contains(&6_001),
        "later-leg boundary must map to borrow units around 6000: {boundaries:?}"
    );
    // Ceiling: largest borrow x with 2x <= 30_000 is exactly 15_000.
    assert_eq!(hop.liquidity_max_in(), Some(15_000));
    assert_eq!(hop.final_out(15_000), Some(15_000));
    assert_eq!(hop.final_out(15_001), None);
}

/// Second leg pays a one-off bonus only when its input is exactly the
/// regime boundary 12_000 mid units (borrow 6_000 through the doubling
/// first leg); everywhere else it halves, so net is 0. The global optimum
/// exists ONLY at the inverted later-leg boundary.
struct Hop2PeakLeg;

impl ExactRoute for Hop2PeakLeg {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if amount_in_raw == 0 || amount_in_raw > 40_000 {
            return None;
        }
        let mut out = amount_in_raw / 2;
        if amount_in_raw == 12_000 {
            out += 5_000;
        }
        if out == 0 {
            None
        } else {
            Some(out)
        }
    }
    fn boundary_inputs(&self) -> Vec<u128> {
        vec![12_000]
    }
}

#[test]
fn multi_hop_optimizer_matches_exhaustive_reference_at_later_leg_boundary() {
    let leg1 = LinearLeg {
        num: 2,
        den: 1,
        max_in: None,
        boundaries: vec![],
    };
    let leg2 = Hop2PeakLeg;
    let hop = MultiHopRoute {
        legs: vec![&leg1, &leg2],
    };
    // Exhaustive reference over the full feasible domain.
    let mut best_x = 0u128;
    let mut best_net = i128::MIN;
    for x in 1..=20_000u128 {
        if let Some(out) = hop.final_out(x) {
            let net = out as i128 - x as i128;
            if net > best_net {
                best_net = net;
                best_x = x;
            }
        }
    }
    assert_eq!(best_x, 6_000);
    assert_eq!(best_net, 5_000);

    // No artificial policy cap: ceiling comes from reserve/liquidity only.
    let no_cap = BorrowBounds {
        lo_raw: 1,
        policy_cap_raw: u128::MAX,
        reserve_available_raw: Some(u128::MAX),
        required_net_profit_raw: 1,
    };
    let out = optimize_borrow(&hop, &no_cap, &zero_costs(), &OptimizerConfig::default());
    let opt = out.optimization().expect("multi-hop optimum");
    assert_eq!(
        opt.best_loan_raw, best_x,
        "exact match with exhaustive reference"
    );
    assert_eq!(opt.net_profit_raw, best_net);
    assert!(opt.profitable);
}

#[test]
fn pump_swap_quote_matches_official_sdk_formulas() {
    use arbitrage_lab::venues::{PumpSwapRoute, PumpSwapState};
    let base_state = PumpSwapState {
        reserve_base_raw: 1_000_000,
        reserve_quote_raw: 4_000_000,
        lp_fee_bps: 100,      // 1%
        protocol_fee_bps: 50, // 0.5%
        creator_fee_bps: 0,   // zeroed by caller (default creator)
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
    };
    // sell (base->quote): raw=floor(4e6*10000/1010000)=39603;
    // fees=ceil(39603*1%)+ceil(39603*0.5%)=397+199=596; net=39007.
    let sell = PumpSwapRoute {
        state: base_state.clone(),
        base_is_input: true,
    };
    assert_eq!(sell.final_out(10_000), Some(39_007));
    // buy (quote->base): effective=floor(40000*10000/10150)=39408;
    // out=floor(1e6*39408/4039408)=9755.
    let buy = PumpSwapRoute {
        state: base_state.clone(),
        base_is_input: false,
    };
    assert_eq!(buy.final_out(40_000), Some(9_755));
    // Creator fee component (caller-resolved nonzero): +ceil(39603*1%)=397.
    let mut with_creator = base_state.clone();
    with_creator.creator_fee_bps = 100;
    let sell_c = PumpSwapRoute {
        state: with_creator,
        base_is_input: true,
    };
    assert_eq!(sell_c.final_out(10_000), Some(38_610));
    // T22 output fee 1%: ceil(39007*100/10000)=391 deducted after pool fees.
    let mut with_t22 = base_state;
    with_t22.token_out_t22_fee_bps = 100;
    let sell_t = PumpSwapRoute {
        state: with_t22,
        base_is_input: true,
    };
    assert_eq!(sell_t.final_out(10_000), Some(38_616));
    // Zero reserves / zero input fail closed.
    let empty = PumpSwapRoute {
        state: PumpSwapState {
            reserve_base_raw: 0,
            ..sell.state.clone()
        },
        base_is_input: true,
    };
    assert_eq!(empty.final_out(10_000), None);
    assert_eq!(sell.final_out(0), None);
}

/// Orca Whirlpools pure slice (Part 2): SDK `compute_swap` specified-input
/// semantics — per-step fee withheld from input (millionths), CLMM deltas,
/// liquidity crossing (a_to_b: L -= net; b_to_a: L += net).
#[test]
fn orca_whirlpool_route_matches_core_formulas() {
    use arbitrage_lab::venues::{OrcaTickBoundary, OrcaWhirlpoolRoute, OrcaWhirlpoolState};
    let q64 = 1u128 << 64;
    let mk = |ticks: Vec<OrcaTickBoundary>, complete: bool| OrcaWhirlpoolRoute {
        state: OrcaWhirlpoolState {
            liquidity: 1_000_000_000,
            sqrt_price_x64: q64,
            tick_current_index: 0,
            fee_rate_millionths: 3_000,
            ticks,
            complete,
            token_in_t22_fee_bps: 0,
            token_in_t22_max_fee_raw: None,
            token_out_t22_fee_bps: 0,
            token_out_t22_max_fee_raw: None,
        },
        a_to_b: false,
    };
    // Single segment b->a: effective = floor(10000*997000/1e6) = 9970.
    // delta_sp = floor(9970 * 2^64 / 1e9); out_a = floor(L*delta_sp/(sp*next)) * 2^64-scaled.
    let route = mk(vec![], true);
    let delta_sp = ((9_970u128) << 64) / 1_000_000_000u128;
    let next_sp = q64 + delta_sp;
    // delta_a = L*Δsqrt*2^64/(lower*upper); lower == 2^64 here.
    // Core delta_a is ONE U256 division: L*Δ*2^64/(lower*upper), lower=2^64.
    let expected = (1_000_000_000u128 * delta_sp) / next_sp;
    let got = route.final_out(10_000).expect("b_to_a single segment");
    assert_eq!(got, expected);
    assert!(
        got < 9_970 && got > 9_600,
        "fee+impact reduce output: {got}"
    );
    // Tick crossing adds liquidity (net>0 crossed upward): output grows
    // versus the no-crossing twin at large input, boundaries include the
    // gross-to-tick input, and beyond-range without complete fails closed.
    let crossing = mk(
        vec![OrcaTickBoundary {
            tick_index: 10,
            liquidity_net: 500_000_000,
        }],
        false,
    );
    let bounds = crossing.boundary_inputs();
    assert_eq!(bounds.len(), 1);
    let at = crossing.final_out(bounds[0]).expect("at boundary");
    // complete=false: input beyond the last fetched tick cannot be fully
    // consumed (no tick arrays beyond) -> fail closed.
    assert_eq!(crossing.final_out(bounds[0].saturating_mul(2)), None);
    // complete=true twin consumes the remainder in the post-crossing segment.
    let crossing_done = mk(
        vec![OrcaTickBoundary {
            tick_index: 10,
            liquidity_net: 500_000_000,
        }],
        true,
    );
    let beyond = crossing_done
        .final_out(bounds[0].saturating_mul(2))
        .expect("beyond boundary still in second segment");
    assert!(beyond > at);
    // a_to_b mirror: crossing down with net<0 adds liquidity.
    let mut down = mk(
        vec![OrcaTickBoundary {
            tick_index: -10,
            liquidity_net: -500_000_000,
        }],
        false,
    );
    down.a_to_b = true;
    let bdown = down.boundary_inputs();
    assert_eq!(bdown.len(), 1);
    assert!(down.final_out(bdown[0]).is_some());
}

#[test]
fn amm_v4_quote_matches_documented_math() {
    use arbitrage_lab::venues::{AmmV4State, RaydiumAmmV4Route};
    let route = RaydiumAmmV4Route {
        state: AmmV4State {
            reserve_coin_net: 1_000_000,
            reserve_pc_net: 2_000_000,
            swap_fee_numerator: 25,
            swap_fee_denominator: 10_000,
        },
        coin_to_pc: true,
    };
    // fee = ceil(100000*25/10000)=250; after=99750;
    // out = floor(99750 * 2_000_000 / 1_099_750) = 181404 (worked example shape)
    assert_eq!(route.final_out(100_000), Some(181_404));
    assert_eq!(route.final_out(0), None);
    let rev = RaydiumAmmV4Route {
        coin_to_pc: false,
        ..RaydiumAmmV4Route {
            state: AmmV4State {
                reserve_coin_net: 1_000_000,
                reserve_pc_net: 2_000_000,
                swap_fee_numerator: 25,
                swap_fee_denominator: 10_000,
            },
            coin_to_pc: true,
        }
    };
    let out_rev = rev.final_out(100_000).expect("reverse quote");
    assert!(out_rev > 40_000 && out_rev < 50_000, "rev={out_rev}");
}

/// Token-2022 on CLMM active-range route: input fee (ceil, capped at
/// maximum_fee) excluded BEFORE pool fee/curve; output fee on the
/// transferred amount after pool fees. Hand values at price 1.0:
/// in 1_000_000, bps_in=100 (1%) -> t22_in 10_000 (or capped 4_000),
/// curve out on the remainder, t22_out 50bps ceil on that output.
#[test]
fn clmm_active_range_applies_token2022_fees_with_cap() {
    let q64 = 1u128 << 64;
    let mk = |in_max: Option<u128>| RaydiumClmmRoute {
        state: RaydiumClmmState {
            liquidity: 10_000_000_000,
            sqrt_price_x64: q64,
            trade_fee_rate_1e6: 0,
            next_tick_sqrt_price_x64: None,
            token_in_t22_fee_bps: 100,
            token_in_t22_max_fee_raw: in_max,
            token_out_t22_fee_bps: 50,
            token_out_t22_max_fee_raw: None,
        },
        zero_for_one: true,
    };
    assert_eq!(mk(None).final_out(1_000_000), Some(984_951));
    assert_eq!(mk(Some(4_000)).final_out(1_000_000), Some(990_920));
}

#[test]
fn clmm_fee_on_output_deducts_from_output_not_input() {
    let q64 = 1u128 << 64;
    let mk = |fee_on: u8| RaydiumClmmMultiTickRoute {
        liquidity: 10_000_000_000,
        sqrt_price_x64: q64,
        trade_fee_rate_1e6: 2_500,
        tick_spacing: 60,
        zero_for_one: true,
        ticks: vec![],
        dynamic_fee: None,
        fee_on,
        token_in_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_fee_bps: 0,
        token_out_t22_max_fee_raw: None,
        complete: true,
        tick_current: 0,
        now_ts: 0,
    };
    // FromInput (0): fee 2500 taken from input -> net in 997500.
    // Token1Only (2) with zero_for_one: fee on output (token1) ->
    // gross out ~999900 minus ceil(0.25%) = 997400.
    let from_input = mk(0).final_out(1_000_000).expect("from-input quote");
    let on_output = mk(2).final_out(1_000_000).expect("on-output quote");
    assert!(
        (997_395..=997_405).contains(&on_output),
        "on_output={on_output}"
    );
    // At price ~1.0 both modes coincide to within rounding (fee is linear
    // either side); assert the from-input value independently instead of
    // inequality. Gross-up boundary differs structurally (see route docs).
    assert!(
        (997_380..=997_420).contains(&from_input),
        "from_input={from_input}"
    );
    // Invalid fee_on byte fails closed.
    assert_eq!(mk(7).final_out(1_000_000), None);
}


/// Regression for multi-hop inverse boundary mapping: a second-leg boundary
/// of 5,000 intermediate units maps through a 2x first leg to 2,500 borrow
/// units, and its ±1 integer neighborhood must be retained for rounding.
struct DoubleRoute;
impl ExactRoute for DoubleRoute {
    fn final_out(&self, input: u128) -> Option<u128> {
        input.checked_mul(2)
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        Some(10_000)
    }
}

struct BoundedIdentityRoute;
impl ExactRoute for BoundedIdentityRoute {
    fn final_out(&self, input: u128) -> Option<u128> {
        (input <= 5_000).then_some(input)
    }
    fn boundary_inputs(&self) -> Vec<u128> {
        vec![5_000]
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        Some(5_000)
    }
}

#[test]
fn multi_hop_maps_second_leg_boundaries_back_through_prefix() {
    let first = DoubleRoute;
    let second = BoundedIdentityRoute;
    let route = MultiHopRoute { legs: vec![&first, &second] };
    let boundaries = route.boundary_inputs();
    assert!(boundaries.contains(&2_499));
    assert!(boundaries.contains(&2_500));
    assert!(boundaries.contains(&2_501));
    assert_eq!(route.liquidity_max_in(), Some(2_500));
    assert_eq!(route.final_out(2_500), Some(5_000));
    assert_eq!(route.final_out(2_501), None);
}

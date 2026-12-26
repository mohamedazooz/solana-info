//! Search-quality regression tests: adaptive optimizer vs the legacy
//! fixed-grid maximizer vs step-1 exhaustive ground truth. These assert
//! PROPERTIES (adaptive == exhaustive best; adaptive >= fixed grid), never
//! hardcoded live profits.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use arbitrage_lab::borrow_optimizer::{
    optimize_borrow, BorrowBounds, ExactRoute, JitoTerms, NetCostTerms, OptimizerConfig,
    SizingOutcome,
};
use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::math::{kamino_flash_loan_fee, KAMINO_FLASH_FEE_SCALE};
use arbitrage_lab::optimize::maximize_integer;
use arbitrage_lab::venues::{CpmmNetState, DlmmCycleRoute, MultiHopRoute, RaydiumCpmmRoute};

const EXAMPLE_FLASH_SF: u64 = ((KAMINO_FLASH_FEE_SCALE * 10) / 10_000) as u64;

fn zero_costs() -> NetCostTerms {
    NetCostTerms {
        flash_fee_sf: Some(0),
        fixed_external_borrow_raw: Some(0),
        ata_borrow_raw: Some(0),
        jito: JitoTerms::disabled(),
        execution: None,
    }
}

fn flash_costs() -> NetCostTerms {
    NetCostTerms {
        flash_fee_sf: Some(EXAMPLE_FLASH_SF),
        ..zero_costs()
    }
}

fn bounds(lo: u128, hi: u128) -> BorrowBounds {
    BorrowBounds {
        lo_raw: lo,
        policy_cap_raw: hi,
        reserve_available_raw: Some(hi),
        required_net_profit_raw: 1,
    }
}

fn net_zero(route: &dyn ExactRoute, loan: u128) -> Option<i128> {
    let out = route.final_out(loan)?;
    if out == 0 {
        return None;
    }
    i128::try_from(out)
        .ok()?
        .checked_sub(i128::try_from(loan).ok()?)
}

fn exhaustive_best<F: Fn(u128) -> Option<i128>>(f: F, lo: u128, hi: u128) -> Option<(u128, i128)> {
    let mut best: Option<(u128, i128)> = None;
    for x in lo..=hi {
        if let Some(n) = f(x) {
            if best.is_none_or(|(_, bn)| n > bn) {
                best = Some((x, n));
            }
        }
    }
    best
}

struct TwoPeakRoute;
impl ExactRoute for TwoPeakRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if amount_in_raw == 0 || amount_in_raw > 20_000 {
            return None;
        }
        let x = amount_in_raw as i128;
        let net = if amount_in_raw == 7777 {
            2500
        } else if amount_in_raw <= 4000 {
            800 - (x - 2000).abs() / 4
        } else if amount_in_raw < 7777 {
            300 - (x - 4000) / 10
        } else {
            1000 - (x - 7777) / 4
        };
        let f = x + net;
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
fn adaptive_matches_exhaustive_and_beats_fixed_grid_on_multimodal() {
    let route = TwoPeakRoute;
    let exhaustive = exhaustive_best(|x| net_zero(&route, x), 1, 20_000).expect("exhaustive best");
    assert_eq!(exhaustive, (7777, 2500));

    let out = optimize_borrow(
        &route,
        &bounds(1, 20_000),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("adaptive optimum");
    assert_eq!(opt.best_loan_raw, exhaustive.0);
    assert_eq!(opt.net_profit_raw, exhaustive.1);
    assert!(opt.evaluations_used <= 256);

    let fixed = maximize_integer(|x| net_zero(&route, x), 1, 20_000);
    let fixed_net = fixed.map(|(_, n)| n).unwrap_or(i128::MIN);
    assert!(
        fixed_net < opt.net_profit_raw,
        "fixed grid (ternary) must miss the narrow boundary peak: fixed={fixed_net} adaptive={}",
        opt.net_profit_raw
    );
}

/// Flat-profit route: every feasible size earns exactly the same net.
/// The tie must resolve to the SMALLEST loan (least capital at risk).
struct FlatRoute;
impl ExactRoute for FlatRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        if amount_in_raw == 0 || amount_in_raw > 5_000 {
            return None;
        }
        Some(amount_in_raw + 100)
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        Some(5_000)
    }
}

struct AnalyticalSeedTrackingRoute {
    evaluated: Rc<RefCell<BTreeSet<u128>>>,
}

impl ExactRoute for AnalyticalSeedTrackingRoute {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        self.evaluated.borrow_mut().insert(amount_in_raw);
        Some(amount_in_raw + 100)
    }

    fn analytical_candidates(&self, _flash_fee_sf: u64, _lo_raw: u128, _hi_raw: u128) -> Vec<u128> {
        vec![5_000, 9_999]
    }
}

#[test]
fn every_analytical_seed_is_evaluated_before_its_stencil() {
    let evaluated = Rc::new(RefCell::new(BTreeSet::new()));
    let route = AnalyticalSeedTrackingRoute {
        evaluated: Rc::clone(&evaluated),
    };

    let out = optimize_borrow(
        &route,
        &bounds(1, 20_000),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    assert!(out.optimization().is_some());
    assert!(
        evaluated.borrow().contains(&9_999),
        "the second analytical seed must not be starved by stencil points from the first seed"
    );
}

#[test]
fn equal_profit_tie_prefers_smaller_loan() {
    let route = FlatRoute;
    let out = optimize_borrow(
        &route,
        &bounds(10, 5_000),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("flat optimum");
    assert_eq!(opt.net_profit_raw, 100);
    assert_eq!(
        opt.best_loan_raw, 10,
        "equal net must pick the smallest evaluated loan"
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

fn dlmm_cycle_fixture(
    gap: bool,
) -> (
    LbPairParams,
    BTreeMap<i32, BinState>,
    LbPairParams,
    BTreeMap<i32, BinState>,
) {
    let mut fwd: BTreeMap<i32, BinState> = [(0, bin(0, 0, 1_500))].into_iter().collect();
    if !gap {
        fwd.insert(-1, bin(-1, 0, 5_000));
    }
    let mut bwd = BTreeMap::new();
    for id in -205..=-198 {
        bwd.insert(id, bin(id, 50_000, 0));
    }
    (dlmm_params(0), fwd, dlmm_params(-200), bwd)
}

#[test]
fn adaptive_matches_exhaustive_on_dlmm_cycle() {
    let (fp, fb, bp, bb) = dlmm_cycle_fixture(false);
    let route = DlmmCycleRoute {
        fwd_params: &fp,
        fwd_bins: &fb,
        bwd_params: &bp,
        bwd_bins: &bb,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };
    let exhaustive = exhaustive_best(|x| net_zero(&route, x), 1, 4_000).expect("exhaustive");
    let out = optimize_borrow(
        &route,
        &bounds(1, 4_000),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("adaptive");
    assert_eq!(
        opt.net_profit_raw, exhaustive.1,
        "adaptive must match exhaustive DLMM net"
    );
    assert_eq!(opt.best_loan_raw, exhaustive.0);
}

#[test]
fn missing_bin_caps_dlmm_cycle_at_active_bin_exhaustion() {
    let (fp, fb, bp, bb) = dlmm_cycle_fixture(true);
    let route = DlmmCycleRoute {
        fwd_params: &fp,
        fwd_bins: &fb,
        bwd_params: &bp,
        bwd_bins: &bb,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };
    // Fee-exact exhaustion: at loan 1501 the 0.025% input fee (1 raw)
    // leaves exactly 1500 excl., draining bin 0 without touching bin -1.
    // Loan 1502 leaves 1 raw unconsumed in the missing bin: fail closed.
    assert!(route.final_out(1_500).is_some());
    assert!(route.final_out(1_501).is_some());
    assert_eq!(route.final_out(1_502), None);
    let exhaustive = exhaustive_best(|x| net_zero(&route, x), 1, 4_000).expect("exhaustive");
    let out = optimize_borrow(
        &route,
        &bounds(1, 4_000),
        &zero_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("adaptive with gap");
    assert_eq!(opt.best_loan_raw, exhaustive.0);
    assert_eq!(opt.net_profit_raw, exhaustive.1);
    assert!(opt.best_loan_raw <= 1_501);
}

fn cpmm_state(raw_in: u128, raw_out: u128) -> CpmmNetState {
    CpmmNetState {
        raw_vault_in: raw_in,
        raw_vault_out: raw_out,
        pending_protocol_fee_in: 0,
        pending_fund_fee_in: 0,
        pending_creator_fee_in: 0,
        pending_protocol_fee_out: 0,
        pending_fund_fee_out: 0,
        pending_creator_fee_out: 0,
        trade_fee_rate: 2_500,
        protocol_fee_rate: 200_000,
        fund_fee_rate: 0,
        token_in_t22_fee_bps: 0,
        token_out_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_max_fee_raw: None,
        creator_fee_rate: 0,
        creator_on_input: true,
    }
}

#[test]
fn adaptive_with_kamino_fee_matches_exhaustive_cpmm_cycle() {
    let leg1 = RaydiumCpmmRoute {
        state: cpmm_state(1_000_000, 2_000_000),
    };
    let leg2 = RaydiumCpmmRoute {
        state: cpmm_state(2_000_000, 1_150_000),
    };
    let route = MultiHopRoute {
        legs: vec![&leg1 as &dyn ExactRoute, &leg2 as &dyn ExactRoute],
    };
    let net_flash = |x: u128| -> Option<i128> {
        let out = route.final_out(x)?;
        if out == 0 {
            return None;
        }
        let fee = kamino_flash_loan_fee(x, EXAMPLE_FLASH_SF).ok()?;
        i128::try_from(out)
            .ok()?
            .checked_sub(i128::try_from(x).ok()?)?
            .checked_sub(i128::try_from(fee).ok()?)
    };
    let exhaustive = exhaustive_best(net_flash, 1_000, 200_000).expect("exhaustive cpmm");
    assert!(
        exhaustive.1 > 0,
        "fixture must be profitable after flash fee: {exhaustive:?}"
    );
    let out = optimize_borrow(
        &route,
        &bounds(1_000, 200_000),
        &flash_costs(),
        &OptimizerConfig::default(),
    );
    let opt = out.optimization().expect("adaptive cpmm");
    // Flat peak: allow at most 2 raw units below the step-1 exhaustive best.
    assert!(
        exhaustive.1 - opt.net_profit_raw <= 2,
        "adaptive {} vs exhaustive {}",
        opt.net_profit_raw,
        exhaustive.1
    );
    assert!(opt.profitable);
    let fixed = maximize_integer(net_flash, 1_000, 200_000);
    assert!(fixed.map(|(_, n)| n).unwrap_or(i128::MIN) <= opt.net_profit_raw);
}

#[test]
fn disabled_kamino_flash_fee_fails_closed() {
    let route = FlatRoute;
    let costs = NetCostTerms {
        flash_fee_sf: Some(u64::MAX),
        ..zero_costs()
    };
    let out = optimize_borrow(
        &route,
        &bounds(10, 5_000),
        &costs,
        &OptimizerConfig::default(),
    );
    assert!(
        matches!(out, SizingOutcome::NoFeasibleQuote { .. }),
        "disabled flash loan (sf=u64::MAX) must yield no feasible quote, got {out:?}"
    );
    assert!(!out.is_profitable());
}

#[test]
fn overflow_loan_is_infeasible_not_wrapped() {
    let route = FlatRoute;
    assert_eq!(route.final_out(u128::MAX), None);
    let (fp, fb, bp, bb) = dlmm_cycle_fixture(false);
    let dlmm = DlmmCycleRoute {
        fwd_params: &fp,
        fwd_bins: &fb,
        bwd_params: &bp,
        bwd_bins: &bb,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };
    assert_eq!(dlmm.final_out(u128::MAX), None);
}

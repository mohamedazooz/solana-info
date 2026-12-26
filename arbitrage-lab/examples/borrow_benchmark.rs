//! Reproducible borrow-size search benchmark (offline, exact integers).
//!
//! Strategies compared on identical routes/snapshots:
//! - `fixed_grid`: legacy `optimize::maximize_integer` (128-point linear
//!   grid + ternary refinement in the two best brackets; assumes local
//!   unimodality inside a bracket).
//! - `adaptive`: `borrow_optimizer::optimize_borrow` (geometric coarse
//!   subdivision + liquidity-boundary candidates + multi-peak subdivision
//!   + exhaustive ±4 neighborhood, budget-capped).
//! - `exhaustive`: step-1 scan on small ranges (ground truth) or a dense
//!   grid scan on large ranges (labelled `grid_exhaustive` in output).
//!
//! Objective for all strategies: net(L) = final_out(L) - L - flash(L)
//! with a 0.001% benchmark Kamino fee assumption in U68F60. This is a
//! benchmark scenario only; live sizing always reads the reserve's own
//! `flashLoanFeeSf` and must not assume this rate.
//! Fixed external/ATA costs are explicit zero here to isolate SEARCH
//! quality; Jito/EV terms are exercised by the integration tests.
//!
//! Usage: cargo run --example borrow_benchmark -- [output_dir]
//! Writes `<output_dir>/borrow-optimization-2026-12-25.json` and `.csv`.
//! f64 appears ONLY for human-readable timing/ratio display in this
//! example binary, never in any quote/sizing computation.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use arbitrage_lab::borrow_optimizer::{
    optimize_borrow, BorrowBounds, ExactRoute, JitoTerms, NetCostTerms, OptimizerConfig,
    SizingOutcome,
};
use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::math::{kamino_flash_loan_fee, KAMINO_FLASH_FEE_SCALE};
use arbitrage_lab::optimize::maximize_integer;
use arbitrage_lab::venues::{
    ClmmTickBoundary, CpmmNetState, DammV2Route, DammV2State, DlmmCycleRoute, MultiHopRoute,
    RaydiumClmmMultiTickRoute, RaydiumCpmmRoute,
};

/// 0.001% in U68F60 (scenario agreed for this benchmark, not a live rate).
const EXAMPLE_FLASH_SF: u64 = (KAMINO_FLASH_FEE_SCALE / 100_000) as u64;

struct CountingRoute<'a> {
    inner: &'a dyn ExactRoute,
    evals: AtomicUsize,
}

impl<'a> CountingRoute<'a> {
    fn new(inner: &'a dyn ExactRoute) -> Self {
        Self {
            inner,
            evals: AtomicUsize::new(0),
        }
    }
    fn reset(&self) {
        self.evals.store(0, Ordering::Relaxed);
    }
    fn evals(&self) -> usize {
        self.evals.load(Ordering::Relaxed)
    }
}

impl ExactRoute for CountingRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        self.evals.fetch_add(1, Ordering::Relaxed);
        self.inner.final_out(amount_in_raw)
    }
    fn boundary_inputs(&self) -> Vec<u128> {
        self.inner.boundary_inputs()
    }
    fn analytical_candidates(&self, flash_fee_sf: u64, lo_raw: u128, hi_raw: u128) -> Vec<u128> {
        self.inner
            .analytical_candidates(flash_fee_sf, lo_raw, hi_raw)
    }
    fn constant_product_leg(&self) -> Option<arbitrage_lab::closed_form::ConstantProductLeg> {
        self.inner.constant_product_leg()
    }
    fn liquidity_max_in(&self) -> Option<u128> {
        self.inner.liquidity_max_in()
    }
}

fn net_at(route: &dyn ExactRoute, loan: u128) -> Option<i128> {
    let out = route.final_out(loan)?;
    if out == 0 {
        return None;
    }
    let flash = kamino_flash_loan_fee(loan, EXAMPLE_FLASH_SF).ok()?;
    i128::try_from(out)
        .ok()?
        .checked_sub(i128::try_from(loan).ok()?)?
        .checked_sub(i128::try_from(flash).ok()?)
}

#[derive(Debug, Clone)]
struct StrategyResult {
    strategy: &'static str,
    best_loan_raw: Option<u128>,
    net_raw: Option<i128>,
    evaluations: usize,
    elapsed_ms: f64,
    profitable: bool,
}

fn run_fixed_grid(route: &CountingRoute, lo: u128, hi: u128) -> StrategyResult {
    route.reset();
    let t = Instant::now();
    let best = maximize_integer(|x| net_at(route, x), lo, hi);
    StrategyResult {
        strategy: "fixed_grid",
        best_loan_raw: best.map(|(x, _)| x),
        net_raw: best.map(|(_, n)| n),
        evaluations: route.evals(),
        elapsed_ms: t.elapsed().as_secs_f64() * 1000.0,
        profitable: best.is_some_and(|(_, n)| n > 0),
    }
}

fn run_adaptive(route: &CountingRoute, lo: u128, hi: u128, costs: &NetCostTerms) -> StrategyResult {
    route.reset();
    let t = Instant::now();
    let bounds = BorrowBounds {
        lo_raw: lo,
        policy_cap_raw: hi,
        reserve_available_raw: Some(hi),
        required_net_profit_raw: 1,
    };
    let out = optimize_borrow(route, &bounds, costs, &OptimizerConfig::default());
    let elapsed = t.elapsed().as_secs_f64() * 1000.0;
    match out {
        SizingOutcome::Optimal(o) => StrategyResult {
            strategy: "adaptive",
            best_loan_raw: Some(o.best_loan_raw),
            net_raw: Some(o.net_profit_raw),
            evaluations: route.evals(),
            elapsed_ms: elapsed,
            profitable: o.profitable,
        },
        _other => StrategyResult {
            strategy: "adaptive",
            best_loan_raw: None,
            net_raw: None,
            evaluations: route.evals(),
            elapsed_ms: elapsed,
            profitable: false,
        },
    }
}

/// Exhaustive step-1 scan when range fits, else dense grid (labelled).
fn run_exhaustive(route: &CountingRoute, lo: u128, hi: u128) -> (StrategyResult, &'static str) {
    route.reset();
    let t = Instant::now();
    let range = hi.saturating_sub(lo);
    let (step, kind) = if range <= 200_000 {
        (1u128, "exhaustive_step1")
    } else {
        (range / 5_000, "grid_exhaustive_5000")
    };
    let mut best: Option<(u128, i128)> = None;
    let mut x = lo.max(1);
    loop {
        if let Some(n) = net_at(route, x) {
            if best.is_none_or(|(_, bn)| n > bn) {
                best = Some((x, n));
            }
        }
        if x >= hi {
            break;
        }
        x = x.saturating_add(step).min(hi);
        if step == 0 {
            break;
        }
    }
    (
        StrategyResult {
            strategy: "exhaustive",
            best_loan_raw: best.map(|(x, _)| x),
            net_raw: best.map(|(_, n)| n),
            evaluations: route.evals(),
            elapsed_ms: t.elapsed().as_secs_f64() * 1000.0,
            profitable: best.is_some_and(|(_, n)| n > 0),
        },
        kind,
    )
}

// ---------------------------------------------------------------------------
// Fixtures (mirrors of integration-test fixtures; one snapshot each)
// ---------------------------------------------------------------------------

struct TwoPeakRoute;
impl TwoPeakRoute {
    fn net_gross_at(l: u128) -> i128 {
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
        let f = amount_in_raw as i128 + Self::net_gross_at(amount_in_raw);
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

fn damm_state() -> DammV2State {
    let q64 = 1u128 << 64;
    DammV2State {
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
    }
}

fn clmm_route() -> RaydiumClmmMultiTickRoute {
    let q64 = 1u128 << 64;
    RaydiumClmmMultiTickRoute {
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
    }
}

fn pct_of(part: Option<i128>, whole: Option<i128>) -> Option<f64> {
    // Ratio-to-exhaustive is only meaningful for a positive exhaustive net;
    // for negative-net control legs it is suppressed (see benchmark docs).
    match (part, whole) {
        (Some(p), Some(w)) if w > 0 => Some(p as f64 / w as f64 * 100.0),
        _ => None,
    }
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "benchmarks".to_string());
    let costs = NetCostTerms {
        flash_fee_sf: Some(EXAMPLE_FLASH_SF),
        fixed_external_borrow_raw: Some(0),
        ata_borrow_raw: Some(0),
        jito: JitoTerms::disabled(),
        execution: None,
    };

    // Route fixtures (each built once; all strategies share the snapshot).
    let two_peak = TwoPeakRoute;

    // Active bin holds only 1500 Y so loans above ~1500 must cross into
    // bin -1 (the gap variant below removes it, capping reachable depth).
    let fwd_bins: BTreeMap<i32, BinState> = [(0, 1_500u128), (-1, 5_000)]
        .iter()
        .map(|&(id, y)| (id, bin(id, 0, y)))
        .collect();
    let mut bwd_bins = BTreeMap::new();
    for id in -205..=-198 {
        bwd_bins.insert(id, bin(id, 50_000, 0));
    }
    let fwd_p = dlmm_params(0);
    let bwd_p = dlmm_params(-200);
    let dlmm_cycle = DlmmCycleRoute {
        fwd_params: &fwd_p,
        fwd_bins: &fwd_bins,
        bwd_params: &bwd_p,
        bwd_bins: &bwd_bins,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };
    // Gap variant: bin -1 missing -> forward walk stops after active bin.
    let fwd_gap: BTreeMap<i32, BinState> = [(0, 1_500u128)]
        .iter()
        .map(|&(id, y)| (id, bin(id, 0, y)))
        .collect();
    let dlmm_gap = DlmmCycleRoute {
        fwd_params: &fwd_p,
        fwd_bins: &fwd_gap,
        bwd_params: &bwd_p,
        bwd_bins: &bwd_bins,
        forward_is_x_to_y: true,
        now: 0,
        max_bins: 10,
    };

    let cpmm_leg1 = RaydiumCpmmRoute {
        state: cpmm_state(1_000_000, 2_000_000),
    };
    let cpmm_leg2 = RaydiumCpmmRoute {
        state: cpmm_state(2_000_000, 1_150_000),
    };
    let cpmm_cycle = MultiHopRoute {
        legs: vec![&cpmm_leg1 as &dyn ExactRoute, &cpmm_leg2 as &dyn ExactRoute],
    };

    let damm = DammV2Route {
        state: damm_state(),
        a_to_b: false,
        current_point: 0,
        now_ts: 0,
    };
    let damm_max = damm.liquidity_max_in().unwrap_or(0);

    let clmm = clmm_route();
    let clmm_max = clmm.liquidity_max_in().unwrap_or(0);

    let cases: Vec<(&'static str, &dyn ExactRoute, u128, u128, &'static str)> = vec![
        (
            "synthetic_two_peak",
            &two_peak as &dyn ExactRoute,
            1,
            20_000,
            "multimodal: decoy wide peak + narrow boundary spike at 7777",
        ),
        (
            "dlmm_to_dlmm_cycle",
            &dlmm_cycle as &dyn ExactRoute,
            1,
            4_000,
            "mispriced bins fixture (integration test)",
        ),
        (
            "dlmm_cycle_gap_missing_bin",
            &dlmm_gap as &dyn ExactRoute,
            1,
            4_000,
            "forward bin -1 missing: walk must stop, never invent liquidity",
        ),
        (
            "cpmm_to_cpmm_cycle",
            &cpmm_cycle as &dyn ExactRoute,
            1_000,
            200_000,
            "two CPMM legs, second pool skewed 15%",
        ),
        (
            "damm_v2_b_to_a_near_clamp",
            &damm as &dyn ExactRoute,
            1,
            damm_max,
            "single DAMM v2 leg to sqrt clamp (net<=0; search argmax benchmark)",
        ),
        (
            "raydium_clmm_multi_tick",
            &clmm as &dyn ExactRoute,
            1,
            clmm_max,
            "single CLMM leg across two tick boundaries (net<=0)",
        ),
    ];

    let mut json_cases: Vec<String> = Vec::new();
    let mut csv_rows: Vec<String> = vec![
        "route,strategy,best_loan_raw,net_raw,evaluations,elapsed_ms,profitable,pct_of_exhaustive_net,exhaustive_kind".to_string(),
    ];

    println!("borrow-size benchmark (example Kamino sf=0.001% U68F60; fixed=0, ata=0)");
    for (name, route, lo, hi, note) in &cases {
        if *hi == 0 || *hi < *lo {
            println!("{name}: SKIPPED (empty range lo={lo} hi={hi})");
            continue;
        }
        let counting = CountingRoute::new(*route);
        let fixed = run_fixed_grid(&counting, *lo, *hi);
        let adaptive = run_adaptive(&counting, *lo, *hi, &costs);
        let (exhaustive, kind) = run_exhaustive(&counting, *lo, *hi);
        for r in [&fixed, &adaptive, &exhaustive] {
            csv_rows.push(
                [
                    name.to_string(),
                    r.strategy.to_string(),
                    r.best_loan_raw.map(|v| v.to_string()).unwrap_or_default(),
                    r.net_raw.map(|v| v.to_string()).unwrap_or_default(),
                    r.evaluations.to_string(),
                    format!("{:.3}", r.elapsed_ms),
                    (r.profitable as u8).to_string(),
                    pct_of(r.net_raw, exhaustive.net_raw)
                        .map(|v| format!("{v:.2}"))
                        .unwrap_or_default(),
                    kind.to_string(),
                ]
                .join(","),
            );
        }
        println!(
            "{name} [{kind}] fixed: loan={:?} net={:?} evals={} {:.2}ms | adaptive: loan={:?} net={:?} evals={} {:.2}ms | exhaustive: loan={:?} net={:?} evals={}",
            fixed.best_loan_raw,
            fixed.net_raw,
            fixed.evaluations,
            fixed.elapsed_ms,
            adaptive.best_loan_raw,
            adaptive.net_raw,
            adaptive.evaluations,
            adaptive.elapsed_ms,
            exhaustive.best_loan_raw,
            exhaustive.net_raw,
            exhaustive.evaluations,
        );
        let fmt_r = |r: &StrategyResult| {
            format!(
                "{{\"strategy\":\"{}\",\"best_loan_raw\":{},\"net_raw\":{},\"evaluations\":{},\"elapsed_ms\":{:.3},\"profitable\":{}}}",
                r.strategy,
                r.best_loan_raw.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                r.net_raw.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                r.evaluations,
                r.elapsed_ms,
                r.profitable,
            )
        };
        json_cases.push(format!(
            "{{\"route\":\"{name}\",\"note\":\"{note}\",\"lo_raw\":{lo},\"hi_raw\":{hi},\"exhaustive_kind\":\"{kind}\",\"fixed_grid\":{},\"adaptive\":{},\"exhaustive\":{}}}",
            fmt_r(&fixed),
            fmt_r(&adaptive),
            fmt_r(&exhaustive),
        ));
    }

    // Failure-mode probes (reported, not strategies).
    let kamino_disabled = NetCostTerms {
        flash_fee_sf: Some(u64::MAX),
        ..costs.clone()
    };
    let bounds = BorrowBounds {
        lo_raw: 1,
        policy_cap_raw: 4_000,
        reserve_available_raw: Some(4_000),
        required_net_profit_raw: 1,
    };
    let disabled_outcome = optimize_borrow(
        &dlmm_cycle,
        &bounds,
        &kamino_disabled,
        &OptimizerConfig::default(),
    );
    let overflow_none = dlmm_cycle.final_out(u128::MAX).is_none()
        && two_peak.final_out(u128::MAX).is_none()
        && damm.final_out(u128::MAX).is_none();
    println!(
        "failure modes: kamino_disabled={disabled_outcome:?} | overflow_loan_none={overflow_none}"
    );

    let dir = std::path::Path::new(&out_dir);
    if std::fs::create_dir_all(dir).is_ok() {
        let json = format!(
            "{{\"generated_by\":\"examples/borrow_benchmark.rs\",\"flash_sf_example\":\"0.001% U68F60 (benchmark assumption only; not a live reserve rate)\",\"cases\":[{}],\"failure_modes\":{{\"kamino_disabled_outcome\":\"{}\",\"overflow_loan_final_out_none\":{}}}}}",
            json_cases.join(","),
            match &disabled_outcome {
                SizingOutcome::Optimal(_) => "optimal",
                SizingOutcome::NoFeasibleQuote { .. } => "no_feasible_quote",
                SizingOutcome::UnknownCost { .. } => "unknown_cost",
                SizingOutcome::InvalidBounds { .. } => "invalid_bounds",
                SizingOutcome::MissingReserve => "missing_reserve",
            },
            overflow_none,
        );
        let _ = std::fs::write(dir.join("borrow-optimization-2026-12-25.json"), json);
        let _ = std::fs::write(
            dir.join("borrow-optimization-2026-12-25.csv"),
            format!("{}\n", csv_rows.join("\n")),
        );
        println!("wrote {out_dir}/borrow-optimization-2026-12-25.{{json,csv}}");
    }
}

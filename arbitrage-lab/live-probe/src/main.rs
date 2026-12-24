mod decode;
mod dep_index;
mod discovery;
mod env_loader;
mod graph;
mod lazy_decay_sniper;
mod optimizer;
mod raydium;
mod rpc;
mod snapshot;
mod tx_builder;
mod ws_stream;

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use arbitrage_lab::dlmm::bin_array_index;
use arbitrage_lab::policy::{METEORA_DAMM_V2_PROGRAM, METEORA_DLMM_PROGRAM};
use serde::Serialize;

use crate::decode::{
    decode_bin_array, decode_damm_v2_pool, decode_kamino_reserve, decode_lb_pair, derive_ata,
    derive_bin_array_pda, is_token_2022, DecodedKaminoReserve, KAMINO_SOL_RESERVE_MAIN, WSOL_MINT,
    SOL_MINT, USDC_MINT,
};
use crate::discovery::{
    dedup_pairs, discover_all_meteora_damm_v2_pools, discover_all_raydium_top_pools,
    discover_damm_v2_pools_for_pair, discover_dlmm_pools_for_pair, discover_raydium_pools_for_pair,
    discover_trending_pairs, discover_volatile_multi_pool_pairs, normalize_venue,
    pair_key_of_mints, DiscoveredPool, PresentPairPools, TokenPair, TrendingPairReport,
};
use crate::env_loader::EnvConfig;
use crate::optimizer::{
    analyze_fee_decay, compute_backrun_trigger, evaluate_split_routing, find_decay_breakeven,
    optimize_route, verify_multi_hop_cycle, BackrunTrigger, DecayBreakeven,
    DynamicFeeDecayInfo, FeeInputs, LivePool, MultiHopVerification, RouteEvaluation,
    SplitRoutingResult,
};
use crate::rpc::{
    fetch_jito_tip_floor_lamports, get_latest_blockhash, get_multiple_accounts_batched_single_rpc,
    get_multiple_accounts_with_failover, get_priority_fee_microlamports, probe_all_rpcs,
    probe_birdeye_price, probe_jupiter_quote, ApiProbeResult, RpcProbeResult, SnapshotMeta,
};
use crate::tx_builder::{
    benchmark_tx_v1_build, estimate_landing_aware_jito_tip, AccountMetaSpec, FlashArbTxParams,
    JitoBidDecision, TxV1BuildBenchmark,
};
use crate::ws_stream::{
    probe_all_ws_endpoints, stream_account_updates, stream_account_updates_batched,
    WsProbeResult, WsStreamSummary,
};
use crate::snapshot::{MarketSnapshot, RouteSnapshotCheck};

const SPL_TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const DEFAULT_JITO_TIP_ACCOUNT: &str = "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5";
const DEFAULT_JITO_BLOCK_ENGINE: &str = "https://mainnet.block-engine.jito.wtf/api/v1/bundles";
const DEFAULT_CU_LIMIT: u32 = 450_000;

#[derive(Debug, Serialize)]
struct StageTimingsMs {
    env_load_ms: f64,
    rpc_probe_ms: f64,
    ws_probe_ms: f64,
    ws_stream_ms: f64,
    pool_discovery_ms: f64,
    snapshot_fetch_ms: f64,
    decode_ms: f64,
    optimize_ms: f64,
    tx_v1_build_us: f64,
    total_pipeline_ms: f64,
}

#[derive(Debug, Serialize)]
struct KaminoSummary {
    reserve_address: String,
    mint: String,
    available_raw: u64,
    available_human: f64,
    flash_loan_fee_sf: u64,
    flash_loan_fee_bps: f64,
}

#[derive(Debug, Serialize)]
struct VolatilePairOpportunity {
    pair_key: String,
    name: String,
    pool_count: usize,
    pool_a: String,
    pool_b: String,
    price_a: Option<f64>,
    price_b: Option<f64>,
    raw_spread_bps: f64,
    combined_base_fee_bps: f64,
    estimated_net_spread_bps: f64,
}

#[derive(Debug, Serialize)]
struct CrossDexBenchmark {
    direction: String,
    input_amount_raw: u64,
    meteora_out_raw: u128,
    jupiter_out_raw: Option<u64>,
    spread_raw: Option<i128>,
    spread_bps: Option<f64>,
}

#[derive(Debug, Serialize)]
struct StrategyCoverageRow {
    strategy_name: String,
    connected_to_runtime: bool,
    pools_considered: usize,
    candidates_evaluated: usize,
    quotes_completed: usize,
    best_net_bps_or_lamports: f64,
    status_note: String,
}

#[derive(Debug, Serialize)]
struct FullReport {
    mode: String,
    tx_standard: String,
    selected_rpc_label: String,
    selected_ws_label: Option<String>,
    snapshot_slot_pools: u64,
    snapshot_slot_bin_arrays: u64,
    slot_spread: u64,
    snapshot_meta: SnapshotMeta,
    ws_probes: Vec<WsProbeResult>,
    ws_stream_summary: Option<WsStreamSummary>,
    /// DW-B phase-2 continuous watch summary (processed commitment).
    ws_stream_summary_phase2: Option<WsStreamSummary>,
    /// Every fresh single-source requote performed during phase 2
    /// (decay triggers + immediate profitable detections), for audit.
    stream_requotes: Vec<MultiHopVerification>,
    loaded_env_keys: Vec<String>,
    skipped_secret_keys: Vec<String>,
    rpc_probes: Vec<RpcProbeResult>,
    external_api_probes: Vec<ApiProbeResult>,
    discovery_pairs: Vec<String>,
    trending_discovery: Vec<TrendingPairReport>,
    discovered_dlmm: Vec<DiscoveredPool>,
    discovered_damm_v2: Vec<DiscoveredPool>,
    discovered_raydium_standard: Vec<DiscoveredPool>,
    discovered_raydium_clmm: Vec<DiscoveredPool>,
    strategy_1_volatile_pairs: Vec<VolatilePairOpportunity>,
    strategy_2_split_routing: Vec<SplitRoutingResult>,
    strategy_3_fee_decay: Vec<DynamicFeeDecayInfo>,
    strategy_4_backrun_triggers: Vec<BackrunTrigger>,
    strategy_5_dynamic_jito_tip_lamports: u64,
    strategy_5_jito_bid_decision: JitoBidDecision,
    strategy_6_cross_dex_jupiter: Vec<CrossDexBenchmark>,
    six_strategy_coverage: Vec<StrategyCoverageRow>,
    spfa_negative_cycles: Vec<graph::ArbCycle>,
    unique_tokens_in_graph: usize,
    total_directed_edges_in_graph: usize,
    candidate_registry: graph::CandidateRegistry,
    spfa_onchain_verification: Vec<MultiHopVerification>,
    route_snapshot_checks: Vec<RouteSnapshotCheck>,
    spfa_solve_us: f64,
    market_snapshot_accounts: usize,
    market_snapshot_slot_spread: u64,
    lazy_decay_detected: usize,
    lazy_decay_evicted: usize,
    lazy_decay_triggered: usize,
    lazy_decay_events: Vec<lazy_decay_sniper::LazyDecayTriggerEvent>,
    kamino_reserves: Vec<KaminoSummary>,
    reference_sol_price_usd: f64,
    priority_fee_microlamports_per_cu: u64,
    priority_fee_total_lamports: u64,
    jito_tip_floor_lamports: u64,
    routes_evaluated: Vec<RouteEvaluation>,
    best_route: Option<RouteEvaluation>,
    tx_v1_build_benchmark: Option<TxV1BuildBenchmark>,
    timings: StageTimingsMs,
}

/// Append pools not already present (dedup by pool address), preserving order.
fn push_unique_pools(dst: &mut Vec<DiscoveredPool>, src: Vec<DiscoveredPool>) {
    for pool in src {
        if !dst.iter().any(|existing| existing.address == pool.address) {
            dst.push(pool);
        }
    }
}

fn find_env_path() -> PathBuf {
    for c in [
        PathBuf::from(".env"),
        PathBuf::from("../.env"),
        PathBuf::from("../../.env"),
    ] {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from(".env")
}

fn parse_custom_pools(args: &[String]) -> Option<(String, String)> {
    let mut i = 0;
    while i + 2 < args.len() {
        if args[i] == "--pools" {
            return Some((args[i + 1].clone(), args[i + 2].clone()));
        }
        i += 1;
    }
    None
}

#[derive(Debug, Clone)]
struct CliOptions {
    custom_pools: Option<(String, String)>,
    /// Repeatable `--pair <mintA> <mintB>` targeted discovery pairs.
    /// Empty means "fall back to env DISCOVERY_PAIRS" (no default pair).
    discovery_pairs: Vec<TokenPair>,
    /// `--trending-limit N` for automatic any-token pair discovery.
    /// `None` falls back to env `DISCOVERY_TRENDING_LIMIT`, then 20; `0` disables.
    trending_limit: Option<usize>,
    watch_secs: u64,
    max_hops: usize,
    simulate_positive: bool,
    jsonl_out: Option<String>,
    min_loan_lamports: u128,
    wallet_wsol_lamports: u64,
    strict_atomic: bool,
    execution_mode: optimizer::ExecutionMode,
    tip_share_bps: u64,
    min_jito_tip_lamports: u64,
    /// `--success-prob-bps N` (0..=10000): landing success probability for EV mode.
    success_probability_bps: Option<u128>,
    /// `--failure-cost-lamports N`: cost paid when landing fails (EV mode).
    failure_cost_lamports: Option<u64>,
    /// `--simulate-anyway`: also simulate the best-effort route when no
    /// profitable route exists (diagnostics only; labeled unprofitable).
    simulate_anyway: bool,
}

fn parse_cli_options(args: &[String]) -> CliOptions {
    let custom_pools = parse_custom_pools(args);
    let mut watch_secs = 5u64;
    let mut max_hops = 4usize;
    let mut simulate_positive = false;
    let mut jsonl_out: Option<String> = None;
    let mut min_loan_lamports = 10_000_000u128; // 0.01 WSOL default prevents dust collapse
    let mut wallet_wsol_lamports = 0u64;
    let mut strict_atomic = false;
    let mut execution_mode = optimizer::ExecutionMode::Jito;
    let mut tip_share_bps = 6_500u64;
    let mut min_jito_tip_lamports = 10_000u64;
    let mut discovery_pairs: Vec<TokenPair> = Vec::new();
    let mut trending_limit: Option<usize> = None;
    let mut success_probability_bps: Option<u128> = None;
    let mut failure_cost_lamports: Option<u64> = None;
    let mut simulate_anyway = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--pair" => {
                if let (Some(a), Some(b)) = (args.get(i + 1), args.get(i + 2)) {
                    if let Some(pair) = TokenPair::new(a, b) {
                        discovery_pairs.push(pair);
                    }
                    i += 2;
                }
            }
            "--trending-limit" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
                    trending_limit = Some(v.min(100));
                    i += 1;
                }
            }
            "--watch" => {
                if watch_secs <= 5 {
                    watch_secs = 60;
                }
            }
            "--watch-secs" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    watch_secs = v.clamp(1, 86_400);
                    i += 1;
                }
            }
            "--max-hops" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
                    max_hops = v.clamp(2, 6);
                    i += 1;
                }
            }
            "--simulate-positive" => {
                simulate_positive = true;
            }
            "--strict-atomic" => {
                strict_atomic = true;
            }
            "--min-loan-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u128>().ok()) {
                    min_loan_lamports = v.max(10_000);
                    i += 1;
                }
            }
            "--wallet-wsol-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    wallet_wsol_lamports = v;
                    i += 1;
                }
            }
            "--execution-mode" => {
                if let Some(v) = args.get(i + 1) {
                    execution_mode = if v.eq_ignore_ascii_case("rpc") {
                        optimizer::ExecutionMode::Rpc
                    } else {
                        optimizer::ExecutionMode::Jito
                    };
                    i += 1;
                }
            }
            "--tip-share-bps" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    tip_share_bps = v.min(9_500);
                    i += 1;
                }
            }
            "--min-jito-tip-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    min_jito_tip_lamports = v;
                    i += 1;
                }
            }
            "--success-prob-bps" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u128>().ok()) {
                    success_probability_bps = Some(v);
                    i += 1;
                }
            }
            "--failure-cost-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    failure_cost_lamports = Some(v);
                    i += 1;
                }
            }
            "--simulate-anyway" => {
                simulate_anyway = true;
            }
            "--jsonl-out" => {
                if let Some(v) = args.get(i + 1) {
                    jsonl_out = Some(v.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    CliOptions {
        custom_pools,
        discovery_pairs: dedup_pairs(discovery_pairs),
        trending_limit,
        watch_secs,
        max_hops,
        simulate_positive,
        jsonl_out,
        min_loan_lamports,
        wallet_wsol_lamports,
        strict_atomic,
        execution_mode,
        tip_share_bps,
        min_jito_tip_lamports,
        success_probability_bps,
        failure_cost_lamports,
        simulate_anyway,
    }
}

/// Signed bin-array indexes marked populated in the inline LbPair bitmap
/// (bit `idx + 512` for indexes `-512..=511`; bitmap at LbPair offset 584).
fn inline_populated_indices(bitmap: &[u64; 16]) -> Vec<i64> {
    let mut out = Vec::new();
    for (wi, word) in bitmap.iter().enumerate() {
        let mut w = *word;
        while w != 0 {
            let bit = w.trailing_zeros() as usize;
            out.push((wi * 64 + bit) as i64 - 512);
            w &= w - 1;
        }
    }
    out
}

fn count_inline_populated(bitmap: &[u64; 16]) -> usize {
    bitmap.iter().map(|w| w.count_ones() as usize).sum()
}

/// Directional BinArray selection for fetching: always the contiguous window
/// around the active array, PLUS up to `per_dir_cap` populated arrays in each
/// needed swap direction (`-1` = descending bins, `+1` = ascending), nearest
/// first. This replaces "16 closest by absolute distance", which could spend
/// the whole budget on the opposite direction and starve the actual swap.
fn directional_bin_array_indices(
    center: i64,
    populated: &[i64],
    needed_dirs: &[i32],
    window: i64,
    per_dir_cap: usize,
) -> Vec<i64> {
    let mut out: std::collections::BTreeSet<i64> = std::collections::BTreeSet::new();
    for off in -window..=window {
        out.insert(center + off);
    }
    for &dir in needed_dirs {
        if dir == 0 {
            continue;
        }
        let mut in_dir: Vec<i64> = populated
            .iter()
            .copied()
            .filter(|idx| (idx - center) * i64::from(dir) > 0)
            .collect();
        in_dir.sort_by_key(|idx| idx.abs_diff(center));
        for idx in in_dir.into_iter().take(per_dir_cap) {
            out.insert(idx);
        }
    }
    out.into_iter().collect()
}

/// A WSOL-anchored cycle after rotation to canonical WSOL start, retained for
/// DW-B phase-2 repricing / decay scheduling / fresh requotes.
#[derive(Debug, Clone)]
struct RotatedCycle {
    canonical_key: String,
    tokens: Vec<String>,
    pools: Vec<String>,
    api_spread_bps: f64,
    pool_names: Vec<String>,
}

/// Mirror of the initial verification loop's registry accounting for one
/// verification result (profitable bucket counts as evaluated; others exclude).
fn registry_add_verification(
    reg: &mut graph::CandidateRegistry,
    ver: &MultiHopVerification,
) {
    if ver.profitable {
        reg.profitable_count += 1;
        reg.evaluated_count += 1;
    } else {
        match ver.rejection_bucket {
            optimizer::RejectionBucket::NegativeSpotSpread => {
                reg.record_exclusion("negative_spot_spread")
            }
            optimizer::RejectionBucket::SubCostSpread => {
                reg.record_exclusion("sub_cost_spread")
            }
            optimizer::RejectionBucket::InsufficientLiquidity => {
                reg.record_exclusion("insufficient_bin_liquidity")
            }
            optimizer::RejectionBucket::InvalidRoute => {
                reg.record_exclusion("invalid_route")
            }
            optimizer::RejectionBucket::IncompleteLedger => {
                reg.record_exclusion("incomplete_ledger")
            }
            optimizer::RejectionBucket::Profitable => {
                reg.evaluated_count += 1;
            }
        }
    }
}

fn registry_dec_exclusion(reg: &mut graph::CandidateRegistry, reason: &str) {
    let remove = match reg.exclusion_reasons.get_mut(reason) {
        Some(c) => {
            *c = c.saturating_sub(1);
            *c == 0
        }
        None => false,
    };
    if remove {
        reg.exclusion_reasons.remove(reason);
    }
    match reason {
        "non_atomic" | "route_snapshot_not_atomic_slot0" => {
            reg.rejected_non_atomic = reg.rejected_non_atomic.saturating_sub(1)
        }
        "unsupported_program_owner" | "pool_unavailable_or_unsupported" => {
            reg.rejected_unsupported = reg.rejected_unsupported.saturating_sub(1)
        }
        "invalid_route" => reg.rejected_invalid_route = reg.rejected_invalid_route.saturating_sub(1),
        "stale_snapshot" => reg.rejected_stale = reg.rejected_stale.saturating_sub(1),
        "negative_spot_spread" => {
            reg.rejected_negative_spot_spread = reg.rejected_negative_spot_spread.saturating_sub(1)
        }
        "sub_cost_spread" => {
            reg.rejected_sub_cost_spread = reg.rejected_sub_cost_spread.saturating_sub(1)
        }
        _ => reg.rejected_quote_failure = reg.rejected_quote_failure.saturating_sub(1),
    }
}

/// Inverse of `registry_add_verification` (for replacing a recorded result).
fn registry_remove_verification(
    reg: &mut graph::CandidateRegistry,
    ver: &MultiHopVerification,
) {
    if ver.profitable {
        reg.profitable_count = reg.profitable_count.saturating_sub(1);
        reg.evaluated_count = reg.evaluated_count.saturating_sub(1);
    } else {
        match ver.rejection_bucket {
            optimizer::RejectionBucket::NegativeSpotSpread => {
                registry_dec_exclusion(reg, "negative_spot_spread")
            }
            optimizer::RejectionBucket::SubCostSpread => {
                registry_dec_exclusion(reg, "sub_cost_spread")
            }
            optimizer::RejectionBucket::InsufficientLiquidity => {
                registry_dec_exclusion(reg, "insufficient_bin_liquidity")
            }
            optimizer::RejectionBucket::InvalidRoute => {
                registry_dec_exclusion(reg, "invalid_route")
            }
            optimizer::RejectionBucket::IncompleteLedger => {
                registry_dec_exclusion(reg, "incomplete_ledger")
            }
            optimizer::RejectionBucket::Profitable => {
                reg.evaluated_count = reg.evaluated_count.saturating_sub(1)
            }
        }
    }
}

/// Replace the recorded verification for the same cycle (matched by tokens +
/// pools) with a fresher requote, adjusting registry counters so the
/// candidate reconciliation invariant is preserved. Pushes when absent.
fn replace_verification(
    reg: &mut graph::CandidateRegistry,
    vers: &mut Vec<MultiHopVerification>,
    new_ver: MultiHopVerification,
) {
    if let Some(pos) = vers
        .iter()
        .position(|v| v.cycle_tokens == new_ver.cycle_tokens && v.cycle_pools == new_ver.cycle_pools)
    {
        let old_non_atomic = vers[pos].note.contains("non-atomic route snapshot");
        registry_remove_verification(reg, &vers[pos]);
        if old_non_atomic {
            reg.non_atomic_evaluated_warnings =
                reg.non_atomic_evaluated_warnings.saturating_sub(1);
        }
        vers[pos] = new_ver.clone();
        registry_add_verification(reg, &new_ver);
        if new_ver.note.contains("non-atomic route snapshot") {
            reg.non_atomic_evaluated_warnings += 1;
        }
    } else {
        vers.push(new_ver.clone());
        registry_add_verification(reg, &new_ver);
    }
}

fn build_decay_candidate(
    rc: &RotatedCycle,
    db: &DecayBreakeven,
    now_ts: i64,
) -> lazy_decay_sniper::DecayWatchCandidate {
    lazy_decay_sniper::DecayWatchCandidate {
        cycle_id: rc.canonical_key.clone(),
        cycle_path: rc.pool_names.join("->"),
        dlmm_pool: db.dlmm_pool.clone(),
        leg_pools: rc.pools.clone(),
        t_detected: now_ts,
        t_trigger: db.t_trigger,
        t_fire_ms: db.t_trigger.saturating_mul(1_000).saturating_sub(300),
        stage: db.stage,
        fee_bps_now_milli: (db.fee_now_1e9 / 100) as u64,
        fee_bps_at_trigger_milli: (db.fee_trigger_1e9 / 100) as u64,
        projected_loan_lamports: db.loan_raw,
        projected_gross_lamports: db.gross_profit_raw,
        projected_net_lamports: db.net_profit_raw,
        generation: 0,
    }
}

/// Batch-fetch accounts from the first responsive candidate RPC.
fn fetch_accounts_by_rpc(
    candidate_rpcs: &[(String, String)],
    keys: &[String],
) -> Vec<Option<(String, Vec<u8>)>> {
    if keys.is_empty() {
        return Vec::new();
    }
    for (_lbl, url) in candidate_rpcs {
        if let Ok((accs, _, _)) =
            get_multiple_accounts_batched_single_rpc(url, keys, "confirmed", 100)
        {
            return accs;
        }
    }
    vec![None; keys.len()]
}

/// Fetch + decode neighboring CLMM tick arrays (current array +/- 2) for each
/// pool and convert initialized ticks into pure-crate boundaries (sqrt price
/// via `dlmm_pro_sqrt_price_q64`). Missing arrays/ticks are skipped;
/// `complete=false` is always reported by callers (conservative).
fn fetch_clmm_tick_boundaries(
    candidate_rpcs: &[(String, String)],
    pools: &[raydium::DecodedRaydiumClmmPool],
) -> BTreeMap<String, Vec<arbitrage_lab::venues::ClmmTickBoundary>> {
    let mut out: BTreeMap<String, Vec<arbitrage_lab::venues::ClmmTickBoundary>> =
        BTreeMap::new();
    let mut keys: Vec<String> = Vec::new();
    let mut spans: Vec<(usize, i32, u16)> = Vec::new(); // (pool idx, start, spacing)
    for (i, pool) in pools.iter().enumerate() {
        let span = 60i32.saturating_mul(i32::from(pool.tick_spacing.max(1)));
        let start0 = raydium::tick_array_start_index(pool.tick_current, pool.tick_spacing);
        for off in -2i32..=2 {
            let start = start0.saturating_add(off.saturating_mul(span));
            if let Ok(pda) = raydium::derive_tick_array_pda(&pool.address, start) {
                keys.push(pda);
                spans.push((i, start, pool.tick_spacing));
            }
        }
    }
    let accs = fetch_accounts_by_rpc(candidate_rpcs, &keys);
    for (acc_opt, (pidx, _start, _spacing)) in accs.iter().zip(spans.iter()) {
        let Some((_owner, data)) = acc_opt else {
            continue;
        };
        let Ok(decoded) = raydium::decode_tick_array_boundaries(data) else {
            continue;
        };
        let entry = out.entry(pools[*pidx].address.clone()).or_default();
        for t in decoded {
            if let Ok(sp) = arbitrage_lab::math::dlmm_pro_sqrt_price_q64(t.tick_index) {
                if sp > 0 {
                    entry.push(arbitrage_lab::venues::ClmmTickBoundary {
                        tick_index: t.tick_index,
                        sqrt_price_x64: sp,
                        liquidity_net: t.liquidity_net,
                    });
                }
            }
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|t| t.tick_index);
        v.dedup_by_key(|t| t.tick_index);
    }
    out
}

/// Build live Raydium CLMM pools: AmmConfig trade fee + fetched tick arrays.
fn build_clmm_live_pools(
    candidate_rpcs: &[(String, String)],
    decoded_clmm: Vec<raydium::DecodedRaydiumClmmPool>,
) -> Vec<LivePool> {
    if decoded_clmm.is_empty() {
        return Vec::new();
    }
    let mut cfg_keys: Vec<String> = decoded_clmm.iter().map(|p| p.amm_config.clone()).collect();
    cfg_keys.sort();
    cfg_keys.dedup();
    let cfg_accs = fetch_accounts_by_rpc(candidate_rpcs, &cfg_keys);
    let mut cfg_fees: BTreeMap<String, u32> = BTreeMap::new();
    for (k, acc_opt) in cfg_keys.iter().zip(cfg_accs.iter()) {
        if let Some((_, cdata)) = acc_opt {
            if let Ok(fr) = raydium::decode_raydium_clmm_trade_fee_rate(cdata) {
                cfg_fees.insert(k.clone(), fr);
            }
        }
    }
    let ticks_by_pool = fetch_clmm_tick_boundaries(candidate_rpcs, &decoded_clmm);
    let mut out = Vec::new();
    for pool in decoded_clmm {
        if let Some(&trade_fee_rate_1e6) = cfg_fees.get(&pool.amm_config) {
            out.push(LivePool::RaydiumClmm {
                ticks: ticks_by_pool.get(&pool.address).cloned().unwrap_or_default(),
                ticks_complete: false,
                pool,
                trade_fee_rate_1e6,
            });
        }
    }
    out
}

/// Build live Raydium CPMM pools: AmmConfig rates + net vault balances.
/// Pools missing config or either vault balance are skipped (fail-closed).
fn build_cpmm_live_pools(
    candidate_rpcs: &[(String, String)],
    decoded_cpmm: Vec<raydium::DecodedRaydiumCpmmPool>,
) -> Vec<LivePool> {
    if decoded_cpmm.is_empty() {
        return Vec::new();
    }
    let mut cfg_keys: Vec<String> = decoded_cpmm.iter().map(|p| p.amm_config.clone()).collect();
    cfg_keys.sort();
    cfg_keys.dedup();
    let cfg_accs = fetch_accounts_by_rpc(candidate_rpcs, &cfg_keys);
    let mut configs: BTreeMap<String, raydium::DecodedCpmmAmmConfig> = BTreeMap::new();
    for (k, acc_opt) in cfg_keys.iter().zip(cfg_accs.iter()) {
        if let Some((_, cdata)) = acc_opt {
            if let Ok(cfg) = raydium::decode_cpmm_amm_config(cdata) {
                configs.insert(k.clone(), cfg);
            }
        }
    }
    let mut vault_keys: Vec<String> = Vec::new();
    for p in &decoded_cpmm {
        vault_keys.push(p.token_0_vault.clone());
        vault_keys.push(p.token_1_vault.clone());
    }
    vault_keys.sort();
    vault_keys.dedup();
    let vault_accs = fetch_accounts_by_rpc(candidate_rpcs, &vault_keys);
    let mut amounts: BTreeMap<String, u128> = BTreeMap::new();
    for (k, acc_opt) in vault_keys.iter().zip(vault_accs.iter()) {
        if let Some((_, vdata)) = acc_opt {
            if let Ok(amt) = raydium::decode_token_account_amount(vdata) {
                amounts.insert(k.clone(), amt);
            }
        }
    }
    let mut out = Vec::new();
    for pool in decoded_cpmm {
        if let (Some(cfg), Some(v0), Some(v1)) = (
            configs.get(&pool.amm_config),
            amounts.get(&pool.token_0_vault),
            amounts.get(&pool.token_1_vault),
        ) {
            out.push(LivePool::RaydiumCpmm {
                vault_0_raw: *v0,
                vault_1_raw: *v1,
                config: cfg.clone(),
                pool,
            });
        }
    }
    out
}

/// Fresh single-source batch fetch of live pools (+ directional BinArrays for
/// DLMM, trade-fee config for Raydium CLMM), recording accounts into the
/// snapshot tracker when the batch shares one slot. Used for DW-B trigger /
/// detection requotes so a positive result always rests on a slot-consistent
/// snapshot. Returns decoded pools keyed by address (failures absent).
fn fetch_live_pools_fresh(
    candidate_rpcs: &[(String, String)],
    pool_addrs: &[String],
    usage_inputs: &BTreeMap<String, Vec<String>>,
    market_snapshot: &mut MarketSnapshot,
) -> BTreeMap<String, LivePool> {
    let mut out: BTreeMap<String, LivePool> = BTreeMap::new();
    if pool_addrs.is_empty() {
        return out;
    }
    let mut fetched: Option<(Vec<Option<(String, Vec<u8>)>>, u64, u64, String)> = None;
    for (lbl, url) in candidate_rpcs {
        if let Ok((accs, min_s, max_s)) =
            get_multiple_accounts_batched_single_rpc(url, pool_addrs, "confirmed", 100)
        {
            fetched = Some((accs, min_s, max_s, lbl.clone()));
            break;
        }
    }
    let Some((pool_accs, pools_min_slot, pools_slot, pools_lbl)) = fetched else {
        return out;
    };
    let mut decoded_dlmm: Vec<decode::DecodedLbPair> = Vec::new();
    let mut decoded_clmm: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
    let mut decoded_cpmm: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
    let mut batch_ba_keys: Vec<String> = Vec::new();
    let mut batch_ba_map: Vec<usize> = Vec::new();
    for (addr, acc_opt) in pool_addrs.iter().zip(pool_accs.iter()) {
        if let Some((owner, data)) = acc_opt {
            if pools_min_slot == pools_slot {
                market_snapshot.record_account(
                    addr,
                    pools_slot,
                    owner.as_str(),
                    data.len(),
                    &format!("http:{pools_lbl}"),
                );
            }
            if owner == METEORA_DLMM_PROGRAM {
                if let Ok(pair) = decode_lb_pair(addr, data) {
                    let pidx = decoded_dlmm.len();
                    let center = bin_array_index(pair.params.active_id);
                    let mut populated = inline_populated_indices(&pair.bin_array_bitmap);
                    if let Ok(ext_pda) = decode::derive_bitmap_extension_pda(&pair.address) {
                        for (_lbl, url) in candidate_rpcs {
                            if let Ok((ext_accs, _, _)) =
                                get_multiple_accounts_batched_single_rpc(
                                    url,
                                    &[ext_pda.clone()],
                                    "confirmed",
                                    1,
                                )
                            {
                                if let Some(Some((_, ext_data))) = ext_accs.first() {
                                    if let Ok(ext_idxs) =
                                        decode::decode_bitmap_extension_indices(ext_data)
                                    {
                                        populated.extend(ext_idxs);
                                    }
                                }
                                break;
                            }
                        }
                    }
                    let mut dirs: Vec<i32> = Vec::new();
                    for inp in usage_inputs.get(&pair.address).cloned().unwrap_or_default() {
                        if inp == pair.token_x_mint {
                            if !dirs.contains(&-1) {
                                dirs.push(-1);
                            }
                        } else if inp == pair.token_y_mint {
                            if !dirs.contains(&1) {
                                dirs.push(1);
                            }
                        } else {
                            for d in [-1, 1] {
                                if !dirs.contains(&d) {
                                    dirs.push(d);
                                }
                            }
                        }
                    }
                    if dirs.is_empty() {
                        dirs = vec![-1, 1];
                    }
                    for idx in directional_bin_array_indices(center, &populated, &dirs, 5, 12) {
                        if let Ok(pda) = derive_bin_array_pda(&pair.address, idx) {
                            batch_ba_keys.push(pda);
                            batch_ba_map.push(pidx);
                        }
                    }
                    decoded_dlmm.push(pair);
                }
            } else if owner == METEORA_DAMM_V2_PROGRAM {
                if let Ok(pool) = decode_damm_v2_pool(addr, data) {
                    out.insert(addr.clone(), LivePool::DammV2 { pool });
                }
            } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_clmm_pool(addr, data) {
                    decoded_clmm.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_cpmm_pool(addr, data) {
                    decoded_cpmm.push(pool);
                }
            }
        }
    }
    if !decoded_clmm.is_empty() {
        let mut cfg_keys: Vec<String> =
            decoded_clmm.iter().map(|p| p.amm_config.clone()).collect();
        cfg_keys.sort();
        cfg_keys.dedup();
        let mut cfg_fees: BTreeMap<String, u32> = BTreeMap::new();
        for (_lbl, url) in candidate_rpcs {
            if let Ok((cfg_accs, cfg_min_slot, cfg_max_slot)) =
                get_multiple_accounts_batched_single_rpc(url, &cfg_keys, "confirmed", 100)
            {
                for (k, acc_opt) in cfg_keys.iter().zip(cfg_accs) {
                    if let Some((owner, cdata)) = acc_opt {
                        if cfg_min_slot == cfg_max_slot {
                            market_snapshot.record_account(
                                k,
                                cfg_max_slot,
                                owner.as_str(),
                                cdata.len(),
                                &format!("http:{_lbl}"),
                            );
                        }
                        if let Ok(fr) = raydium::decode_raydium_clmm_trade_fee_rate(&cdata) {
                            cfg_fees.insert(k.clone(), fr);
                        }
                    }
                }
                break;
            }
        }
        let ticks_by_pool = fetch_clmm_tick_boundaries(candidate_rpcs, &decoded_clmm);
        for pool in decoded_clmm {
            if let Some(&trade_fee_rate_1e6) = cfg_fees.get(&pool.amm_config) {
                out.insert(
                    pool.address.clone(),
                    LivePool::RaydiumClmm {
                        ticks: ticks_by_pool.get(&pool.address).cloned().unwrap_or_default(),
                        ticks_complete: false,
                        pool,
                        trade_fee_rate_1e6,
                    },
                );
            }
        }
    }
    for lp in build_cpmm_live_pools(candidate_rpcs, decoded_cpmm) {
        out.insert(lp.address().to_string(), lp);
    }
    let mut bins_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
    let mut prices_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
    if !batch_ba_keys.is_empty() {
        for (_lbl, url) in candidate_rpcs {
            if let Ok((ba_accs, ba_min_slot, ba_max_slot)) =
                get_multiple_accounts_batched_single_rpc(url, &batch_ba_keys, "confirmed", 100)
            {
                for (idx, acc_opt) in ba_accs.into_iter().enumerate() {
                    if let Some((owner, data)) = acc_opt {
                        if ba_min_slot == ba_max_slot {
                            market_snapshot.record_account(
                                &batch_ba_keys[idx],
                                ba_max_slot,
                                owner.as_str(),
                                data.len(),
                                &format!("http:{_lbl}"),
                            );
                        }
                        let pidx = batch_ba_map[idx];
                        let _ = decode_bin_array(&data, &mut bins_vec[pidx], &mut prices_vec[pidx]);
                    }
                }
                break;
            }
        }
    }
    for (i, pair) in decoded_dlmm.into_iter().enumerate() {
        let addr = pair.address.clone();
        let bin_array_addresses = batch_ba_keys
            .iter()
            .zip(&batch_ba_map)
            .filter(|(_, pool_index)| **pool_index == i)
            .map(|(address, _)| address.clone())
            .collect();
        out.insert(
            addr,
            LivePool::Dlmm {
                pair,
                bins: bins_vec[i].clone(),
                bin_prices_q64: prices_vec[i].clone(),
                bin_array_addresses,
            },
        );
    }
    out
}

/// Fresh requote of one rotated cycle on a just-fetched slot-consistent
/// snapshot; non-atomic snapshots lose profit eligibility (same rule as the
/// initial verification loop). `None` when any leg pool fails to fetch/decode.
fn fresh_requote_cycle(
    rc: &RotatedCycle,
    usage_inputs: &BTreeMap<String, Vec<String>>,
    candidate_rpcs: &[(String, String)],
    market_snapshot: &mut MarketSnapshot,
    fees: &FeeInputs,
    ts: i64,
) -> Option<MultiHopVerification> {
    let fetched = fetch_live_pools_fresh(candidate_rpcs, &rc.pools, usage_inputs, market_snapshot);
    let mut pools: Vec<LivePool> = Vec::with_capacity(rc.pools.len());
    for a in &rc.pools {
        pools.push(fetched.get(a)?.clone());
    }
    let mut ver =
        verify_multi_hop_cycle(&rc.tokens, &pools, rc.api_spread_bps, 9, fees, ts);
    let snap_check = market_snapshot.check_route_consistency(&rc.pools, 0, true);
    if !snap_check.complete {
        ver.profitable = false;
        ver.note = format!(
            "exact quote completed but rejected for profit eligibility: non-atomic route snapshot ({})",
            snap_check.reason.as_deref().unwrap_or("unknown snapshot inconsistency")
        );
    }
    Some(ver)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cli = parse_cli_options(&args);
    let custom_pools = cli.custom_pools.clone();
    let _max_hops = cli.max_hops;
    let total_start = Instant::now();

    // 1. Load .env (read-only keys only; signing keys explicitly excluded)
    let t0 = Instant::now();
    let cfg = EnvConfig::load_from_path(&find_env_path()).unwrap_or_else(|e| {
        eprintln!("Warning: {e}");
        EnvConfig::default()
    });
    let env_load_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Concurrent RPC probe across all .env providers
    let t1 = Instant::now();
    let (rpc_probes, best_rpc) = probe_all_rpcs(&cfg.rpc_endpoints);
    let rpc_probe_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let (selected_rpc_label, selected_rpc_url) = best_rpc.unwrap_or_else(|| {
        (
            "SOLANA_PUBLIC_MAINNET".to_string(),
            "https://api.mainnet-beta.solana.com".to_string(),
        )
    });

    // 2b. Concurrent WebSocket probe across all .env Solana WS providers (pick ONLY the fastest!)
    let t_wsp = Instant::now();
    let (ws_probes, best_ws) = probe_all_ws_endpoints(&cfg.ws_endpoints);
    let ws_probe_ms = t_wsp.elapsed().as_secs_f64() * 1000.0;
    let selected_ws_label = best_ws.as_ref().map(|(l, _)| l.clone());

    // 3. Discovery: targeted configured pairs (CLI --pair wins over env
    // DISCOVERY_PAIRS; no default pair) across all four venue types, plus the
    // broad all-token inventory (unchanged) and volatile DLMM pairs.
    let t2 = Instant::now();
    let configured_pairs: Vec<TokenPair> = if !cli.discovery_pairs.is_empty() {
        cli.discovery_pairs.clone()
    } else {
        cfg.discovery_pairs.clone()
    };
    let mut discovered_dlmm: Vec<DiscoveredPool> = Vec::new();
    let mut discovered_damm_v2: Vec<DiscoveredPool> = Vec::new();
    let mut discovered_raydium_standard: Vec<DiscoveredPool> = Vec::new();
    let mut discovered_raydium_clmm: Vec<DiscoveredPool> = Vec::new();
    for pair in &configured_pairs {
        let (dlmm, _, _) = discover_dlmm_pools_for_pair(pair, 3);
        push_unique_pools(&mut discovered_dlmm, dlmm);
        let (damm, _, _) = discover_damm_v2_pools_for_pair(pair, 2);
        push_unique_pools(&mut discovered_damm_v2, damm);
        let (rs, _) = discover_raydium_pools_for_pair(&pair.mint_a, &pair.mint_b, "standard", "RAYDIUM_STD", 3);
        push_unique_pools(&mut discovered_raydium_standard, rs);
        let (rc, _) = discover_raydium_pools_for_pair(&pair.mint_a, &pair.mint_b, "concentrated", "RAYDIUM_CLMM", 3);
        push_unique_pools(&mut discovered_raydium_clmm, rc);
    }
    let (all_damm_v2_pools, _) = discover_all_meteora_damm_v2_pools(5_000);
    push_unique_pools(&mut discovered_damm_v2, all_damm_v2_pools);
    // Unrestricted ALL-token discovery across Raydium top active pools (both directions in graph!)
    let (all_raydium_pools, _) = discover_all_raydium_top_pools(5_000);
    for p in all_raydium_pools {
        if p.pool_type == "RAYDIUM_CLMM" {
            push_unique_pools(&mut discovered_raydium_clmm, vec![p]);
        } else {
            push_unique_pools(&mut discovered_raydium_standard, vec![p]);
        }
    }
    let (volatile_raw, _) = discover_volatile_multi_pool_pairs(5_000);
    // Expand Cross-DEX Raydium discovery to the top 6 volatile mint pairs from Meteora
    for (_, pools) in volatile_raw.iter().take(6) {
        if let Some(p) = pools.first() {
            if let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) {
                let (rs, _) = discover_raydium_pools_for_pair(mx, my, "standard", "RAYDIUM_STD", 2);
                push_unique_pools(&mut discovered_raydium_standard, rs);
                let (rc, _) = discover_raydium_pools_for_pair(mx, my, "concentrated", "RAYDIUM_CLMM", 2);
                push_unique_pools(&mut discovered_raydium_clmm, rc);
            }
        }
    }
    // Automatic any-token discovery (Meteora Discover style): seed pairs are
    // taken from the venues' top-volume pools, bucketed new/trending/top
    // performer by pool age, then expanded to venues where the pair was not
    // already discovered in this run. CLI --trending-limit wins over env
    // DISCOVERY_TRENDING_LIMIT; default 20, 0 disables.
    let trending_limit = cli
        .trending_limit
        .or(cfg.discovery_trending_limit)
        .unwrap_or(20);
    let mut trending_discovery: Vec<TrendingPairReport> = Vec::new();
    if trending_limit > 0 {
        let mut present_pair_pools: PresentPairPools = BTreeMap::new();
        for pool in discovered_dlmm
            .iter()
            .chain(discovered_damm_v2.iter())
            .chain(discovered_raydium_standard.iter())
            .chain(discovered_raydium_clmm.iter())
        {
            if let (Some(mx), Some(my)) = (pool.token_x.as_deref(), pool.token_y.as_deref()) {
                present_pair_pools
                    .entry(pair_key_of_mints(mx, my))
                    .or_default()
                    .entry(normalize_venue(&pool.pool_type).to_string())
                    .or_default()
                    .insert(pool.address.clone());
            }
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let (reports, trend_pools) =
            discover_trending_pairs(trending_limit, &present_pair_pools, now_ms);
        trending_discovery = reports;
        for pool in trend_pools {
            match pool.pool_type.as_str() {
                "DLMM" => push_unique_pools(&mut discovered_dlmm, vec![pool]),
                "DAMM_V2" => push_unique_pools(&mut discovered_damm_v2, vec![pool]),
                "RAYDIUM_CLMM" => push_unique_pools(&mut discovered_raydium_clmm, vec![pool]),
                _ => push_unique_pools(&mut discovered_raydium_standard, vec![pool]),
            }
        }
    }
    let pool_discovery_ms = t2.elapsed().as_secs_f64() * 1000.0;

    // SPFA Negative-Cycle Graph Solver (2-hop & multi-hop triangular across ALL discovered pools!)
    let t_spfa = Instant::now();
    let mut mint_to_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut token_mints: Vec<String> = Vec::new();
    let mut intern_mint = |m: &str| -> usize {
        if let Some(&id) = mint_to_id.get(m) {
            return id;
        }
        let id = token_mints.len();
        mint_to_id.insert(m.to_string(), id);
        token_mints.push(m.to_string());
        id
    };
    let mut graph_edges: Vec<graph::GraphEdge> = Vec::new();
    let mut push_pool_edges = |p: &DiscoveredPool| {
        let (Some(mx), Some(my), Some(price)) = (p.token_x.as_deref(), p.token_y.as_deref(), p.current_price) else {
            return;
        };
        if price <= 0.0 || !price.is_finite() {
            return;
        }
        let fee_bps = p.fee_bps.unwrap_or(10.0);
        let fee_mult = (1.0 - fee_bps / 10_000.0).max(0.0);
        let id_x = intern_mint(mx);
        let id_y = intern_mint(my);
        let r_xy = price * fee_mult;
        let r_yx = (1.0 / price) * fee_mult;
        if r_xy > 0.0 && r_yx > 0.0 {
            graph_edges.push(graph::GraphEdge {
                src: id_x,
                dst: id_y,
                weight: -r_xy.ln(),
                pool_address: p.address.clone(),
                pool_name: p.name.clone(),
                effective_rate: r_xy,
                fee_bps,
            });
            graph_edges.push(graph::GraphEdge {
                src: id_y,
                dst: id_x,
                weight: -r_yx.ln(),
                pool_address: p.address.clone(),
                pool_name: p.name.clone(),
                effective_rate: r_yx,
                fee_bps,
            });
        }
    };
    // Clean up unused variable warning
    // Also filter to the **Elite Graph**:
    // 1) ONLY supported protocols with on-chain decoders (DLMM, DAMM_V2, RAYDIUM_CLMM).
    // 2) Only non-WSOL intermediate tokens present in >= 2 distinct supported pools.
    // 3) Ranked by turnover ratio (volume_24h_usd / liquidity_usd) capped at 40 elite pools.
    let is_supported = |p: &DiscoveredPool| -> bool {
        matches!(p.pool_type.as_str(), "DLMM" | "DAMM_V2" | "RAYDIUM_CLMM")
            && p.current_price.unwrap_or(0.0) > 0.0
    };
    let mut candidate_pool_list: Vec<&DiscoveredPool> = Vec::new();
    for p in &discovered_dlmm {
        if is_supported(p) {
            candidate_pool_list.push(p);
        }
    }
    for p in &discovered_damm_v2 {
        if is_supported(p) {
            candidate_pool_list.push(p);
        }
    }
    for p in &discovered_raydium_clmm {
        if is_supported(p) {
            candidate_pool_list.push(p);
        }
    }
    for (_, pools) in &volatile_raw {
        for p in pools {
            if is_supported(p) && !candidate_pool_list.iter().any(|x| x.address == p.address) {
                candidate_pool_list.push(p);
            }
        }
    }
    // Count distinct pools per mint to prune single-venue / dead-end tokens
    let mut mint_pool_counts: BTreeMap<String, usize> = BTreeMap::new();
    for p in &candidate_pool_list {
        if let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) {
            *mint_pool_counts.entry(mx.to_string()).or_insert(0) += 1;
            *mint_pool_counts.entry(my.to_string()).or_insert(0) += 1;
        }
    }
    let mut elite_pools: Vec<&DiscoveredPool> = candidate_pool_list
        .into_iter()
        .filter(|p| {
            let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) else {
                return false;
            };
            mint_pool_counts.get(mx).copied().unwrap_or(0) >= 2
                && mint_pool_counts.get(my).copied().unwrap_or(0) >= 2
        })
        .collect();
    elite_pools.sort_by(|a, b| {
        let ta = a.volume_24h_usd / a.liquidity_usd.max(1.0);
        let tb = b.volume_24h_usd / b.liquidity_usd.max(1.0);
        // Always prioritize DLMM pools alongside highest-turnover RAYDIUM_CLMM pools
        let a_dlmm = a.pool_type == "DLMM";
        let b_dlmm = b.pool_type == "DLMM";
        b_dlmm
            .cmp(&a_dlmm)
            .then_with(|| tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal))
    });
    elite_pools.truncate(40);
    // Liveness gate (2026-12-24): drop elite DLMM pools with ZERO populated bin
    // arrays (inline bitmap AND bitmap extension) before building graph edges.
    // REST-discovered dead pools otherwise create phantom SPFA cycles from
    // stale prices. Fail-open on RPC/decode errors (later stages still verify).
    let mut liveness_dropped_pools = 0usize;
    {
        let dlmm_addrs: Vec<String> = elite_pools
            .iter()
            .filter(|p| p.pool_type == "DLMM")
            .map(|p| p.address.clone())
            .collect();
        if !dlmm_addrs.is_empty() {
            // Failover across healthy probed endpoints: a single-endpoint 429
            // must not silently disable the gate back to phantom cycles.
            let mut gate_urls: Vec<String> = vec![selected_rpc_url.clone()];
            for pr in &rpc_probes {
                if pr.ok {
                    if let Some((_, u)) = cfg.rpc_endpoints.iter().find(|(l, _)| l == &pr.label) {
                        if !gate_urls.contains(u) {
                            gate_urls.push(u.clone());
                        }
                    }
                }
            }
            let mut gate_pools = None;
            for u in &gate_urls {
                if let Ok(x) =
                    get_multiple_accounts_batched_single_rpc(u, &dlmm_addrs, "confirmed", 100)
                {
                    gate_pools = Some(x);
                    break;
                }
            }
            if let Some((accs, _, _)) = gate_pools {
                let mut zero_inline: Vec<String> = Vec::new();
                for (addr, acc) in dlmm_addrs.iter().zip(accs.iter()) {
                    if let Some((owner, data)) = acc {
                        if owner == METEORA_DLMM_PROGRAM {
                            if let Ok(pair) = decode_lb_pair(addr, data) {
                                if count_inline_populated(&pair.bin_array_bitmap) == 0 {
                                    zero_inline.push(addr.clone());
                                }
                            }
                        }
                    }
                }
                if !zero_inline.is_empty() {
                    let ext_pdas: Vec<String> = zero_inline
                        .iter()
                        .filter_map(|a| decode::derive_bitmap_extension_pda(a).ok())
                        .collect();
                    let mut gate_ext = None;
                    for u in &gate_urls {
                        if let Ok(x) =
                            get_multiple_accounts_batched_single_rpc(u, &ext_pdas, "confirmed", 100)
                        {
                            gate_ext = Some(x);
                            break;
                        }
                    }
                    let ext_live: std::collections::BTreeSet<String> = match gate_ext {
                        Some((eaccs, _, _)) => {
                                let mut s = std::collections::BTreeSet::new();
                                for (addr, acc) in zero_inline.iter().zip(eaccs.iter()) {
                                    if let Some((_, data)) = acc {
                                        if let Ok(idxs) =
                                            decode::decode_bitmap_extension_indices(data)
                                        {
                                            if !idxs.is_empty() {
                                                s.insert(addr.clone());
                                            }
                                        }
                                    }
                                }
                                s
                            }
                            // Fail-open: keep pools when the extension check itself fails.
                            None => zero_inline.iter().cloned().collect(),
                        };
                    let dead: std::collections::BTreeSet<String> = zero_inline
                        .into_iter()
                        .filter(|a| !ext_live.contains(a))
                        .collect();
                    if !dead.is_empty() {
                        liveness_dropped_pools = dead.len();
                        elite_pools.retain(|p| !dead.contains(&p.address));
                        eprintln!(
                            "liveness gate: dropped {} empty DLMM pools (zero populated bin arrays) before SPFA",
                            dead.len()
                        );
                    }
                }
            }
        }
    }
    for p in elite_pools {
        push_pool_edges(p);
    }
    let unique_tokens_in_graph = token_mints.len();
    let total_directed_edges_in_graph = graph_edges.len();
    let spfa_negative_cycles = graph::detect_negative_cycles_with_depth(&token_mints, &graph_edges, 40, cli.max_hops);
    let scc_mask = graph::compute_cyclic_scc_mask(token_mints.len(), &graph_edges);
    let nodes_in_cyclic = scc_mask.iter().filter(|&&b| b).count();
    let mut candidate_registry = graph::CandidateRegistry {
        total_nodes: token_mints.len(),
        nodes_in_cyclic_scc: nodes_in_cyclic,
        scc_pruned_nodes: token_mints.len().saturating_sub(nodes_in_cyclic),
        total_discovered: spfa_negative_cycles.len(),
        liveness_dropped_pools,
        ..Default::default()
    };
    let spfa_solve_us = t_spfa.elapsed().as_nanos() as f64 / 1_000.0;

    let strategy_1_volatile_pairs: Vec<VolatilePairOpportunity> = volatile_raw
        .iter()
        .filter_map(|(key, pools)| {
            let a = pools.first()?;
            let b = pools.get(1)?;
            let pa = a.current_price.unwrap_or(0.0);
            let pb = b.current_price.unwrap_or(0.0);
            let raw_spread_bps = if pa > 0.0 && pb > 0.0 {
                ((pa.max(pb) - pa.min(pb)) / pa.min(pb)) * 10_000.0
            } else {
                0.0
            };
            let fee_sum = a.fee_bps.unwrap_or(0.0) + b.fee_bps.unwrap_or(0.0);
            Some(VolatilePairOpportunity {
                pair_key: key.clone(),
                name: a.name.clone(),
                pool_count: pools.len(),
                pool_a: a.address.clone(),
                pool_b: b.address.clone(),
                price_a: a.current_price,
                price_b: b.current_price,
                raw_spread_bps,
                combined_base_fee_bps: fee_sum,
                estimated_net_spread_bps: raw_spread_bps - fee_sum - 0.10,
            })
        })
        .collect();

    let mut target_addrs: Vec<String> = Vec::new();
    if let Some((p1, p2)) = custom_pools {
        target_addrs.push(p1);
        target_addrs.push(p2);
    } else {
        for p in discovered_dlmm.iter().take(2) {
            target_addrs.push(p.address.clone());
        }
        for p in discovered_damm_v2.iter().take(1) {
            target_addrs.push(p.address.clone());
        }
    }

    let mut fetch_list = target_addrs.clone();
    fetch_list.push(KAMINO_SOL_RESERVE_MAIN.to_string());
    fetch_list.push(SOL_MINT.to_string());
    fetch_list.push(USDC_MINT.to_string());

    // 4. Fetch pools + Kamino reserves + mints (automatic failover across healthy .env RPCs!)
    let t3 = Instant::now();
    let mut candidate_rpcs: Vec<(String, String)> = vec![(selected_rpc_label.clone(), selected_rpc_url.clone())];
    for pr in &rpc_probes {
        if pr.ok && pr.label != selected_rpc_label {
            if let Some(ep) = cfg.rpc_endpoints.iter().find(|(l, _)| l == &pr.label) {
                candidate_rpcs.push(ep.clone());
            }
        }
    }
    let (snap1, selected_rpc_label, selected_rpc_url) =
        get_multiple_accounts_with_failover(&candidate_rpcs, &fetch_list, "confirmed")
            .unwrap_or_else(|e| {
                eprintln!("Fatal: {e}");
                std::process::exit(1);
            });

    let t_dec = Instant::now();
    let mut dlmm_pairs = Vec::new();
    let mut damm_pools = Vec::new();
    let mut decoded_clmm_init: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
    let mut decoded_cpmm_init: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
    let n_pools = target_addrs.len();

    // Decode the initial Meteora pools fetched with the Kamino WSOL reserve.
    for i in 0..n_pools {
        if let Some((owner, data)) = &snap1.accounts[i] {
            if owner == METEORA_DLMM_PROGRAM {
                if let Ok(pair) = decode_lb_pair(&target_addrs[i], data) {
                    dlmm_pairs.push(pair);
                }
            } else if owner == METEORA_DAMM_V2_PROGRAM {
                if let Ok(pool) = decode_damm_v2_pool(&target_addrs[i], data) {
                    damm_pools.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_clmm_pool(&target_addrs[i], data) {
                    decoded_clmm_init.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_cpmm_pool(&target_addrs[i], data) {
                    decoded_cpmm_init.push(pool);
                }
            }
        }
    }
    let mut raydium_initial_pools: Vec<LivePool> =
        build_clmm_live_pools(&candidate_rpcs, decoded_clmm_init);
    raydium_initial_pools.extend(build_cpmm_live_pools(&candidate_rpcs, decoded_cpmm_init));
    let sol_reserve: Option<DecodedKaminoReserve> = snap1.accounts[n_pools]
        .as_ref()
        .and_then(|(_, data)| decode_kamino_reserve(KAMINO_SOL_RESERVE_MAIN, data).ok());
    let _sol_is_t22 = snap1.accounts.get(n_pools + 1)
        .and_then(Option::as_ref)
        .map(|(owner, _)| is_token_2022(owner))
        .unwrap_or(false);
    let _usdc_is_t22 = snap1.accounts.get(n_pools + 2)
        .and_then(Option::as_ref)
        .map(|(owner, _)| is_token_2022(owner))
        .unwrap_or(false);

    // Build the initial BinArray set around each active bin. Every candidate route
    // fetches its own additional BinArrays later; this set is only for warm-up pools.
    let mut bin_array_keys: Vec<String> = Vec::new();
    let mut bin_array_map: Vec<(usize, i64)> = Vec::new();
    let mut seen_bin_arrays = std::collections::BTreeSet::new();
    for (pool_index, pair) in dlmm_pairs.iter().enumerate() {
        let center = bin_array_index(pair.params.active_id);
        // Directional: contiguous window PLUS populated arrays in BOTH swap
        // directions (warmup routes may traverse either way).
        let populated = inline_populated_indices(&pair.bin_array_bitmap);
        for index in directional_bin_array_indices(center, &populated, &[1, -1], 5, 8) {
            if let Ok(address) = derive_bin_array_pda(&pair.address, index) {
                if seen_bin_arrays.insert(address.clone()) {
                    bin_array_keys.push(address);
                    bin_array_map.push((pool_index, index));
                }
            }
        }
    }
    let decode_part1_ms = t_dec.elapsed().as_secs_f64() * 1000.0;

    // Fetch BinArrays from one selected RPC endpoint; preserve its slot range.
    let mut bin_arrays_rpc_label = selected_rpc_label.clone();
    let mut all_ba_accounts: Vec<Option<(String, Vec<u8>)>> = vec![None; bin_array_keys.len()];
    let mut _ba_min_slot = 0u64;
    let mut snap2_slot = 0u64;
    for (label, url) in &candidate_rpcs {
        if let Ok((accounts, min_slot, max_slot)) =
            get_multiple_accounts_batched_single_rpc(url, &bin_array_keys, "confirmed", 100)
        {
            all_ba_accounts = accounts;
            _ba_min_slot = min_slot;
            snap2_slot = max_slot;
            bin_arrays_rpc_label = label.clone();
            break;
        }
    }
    let snapshot_meta = SnapshotMeta::evaluate(
        snap1.slot,
        snap2_slot,
        selected_rpc_label.clone(),
        bin_arrays_rpc_label.clone(),
        0,
        t3,
    );
    let snapshot_fetch_ms = t3.elapsed().as_secs_f64() * 1000.0;

    // External references are diagnostics only; they never decide final profitability.
    let (jup_sol_to_usdc, jup_sol_probe) =
        probe_jupiter_quote(cfg.jupiter_api_key.as_deref(), SOL_MINT, USDC_MINT, 10_000_000_000);
    let (jup_usdc_to_sol, jup_usdc_probe) =
        probe_jupiter_quote(cfg.jupiter_api_key.as_deref(), USDC_MINT, SOL_MINT, 1_000_000_000);
    let (birdeye_sol_price, birdeye_probe) =
        probe_birdeye_price(cfg.birdeye_api_key.as_deref(), SOL_MINT);
    let (jito_tip_floor_lamports, jito_probe) = fetch_jito_tip_floor_lamports();
    let external_api_probes = vec![jup_sol_probe, jup_usdc_probe, birdeye_probe, jito_probe];

    let base_network_fee_lamports = 5_000u64;
    let priority_fee_microlamports_per_cu =
        get_priority_fee_microlamports(&selected_rpc_url, &target_addrs).unwrap_or(0);
    let priority_fee_total_lamports = ((u128::from(priority_fee_microlamports_per_cu)
        * u128::from(DEFAULT_CU_LIMIT))
        / 1_000_000u128)
        .min(u128::from(u64::MAX)) as u64;

    let priority_fee_micro = priority_fee_microlamports_per_cu;
    let (blockhash, _blockhash_fetch_ms) = get_latest_blockhash(&selected_rpc_url).unwrap_or_else(|_| (String::new(), 0));

    // Decode all fetched BinArrays into per-pool quote maps.
    let t_dec2 = Instant::now();
    let mut bins_per_dlmm = vec![BTreeMap::new(); dlmm_pairs.len()];
    let mut prices_per_dlmm = vec![BTreeMap::new(); dlmm_pairs.len()];
    for (index, account) in all_ba_accounts.iter().enumerate() {
        if let Some((_, data)) = account {
            let pool_index = bin_array_map[index].0;
            let _ = decode_bin_array(data, &mut bins_per_dlmm[pool_index], &mut prices_per_dlmm[pool_index]);
        }
    }

    let http_src = format!("http:{selected_rpc_label}");
    let ba_http_src = format!("http:{bin_arrays_rpc_label}");
    let mut market_snapshot = MarketSnapshot::new(1);
    for i in 0..n_pools {
        if let Some((owner, data)) = &snap1.accounts[i] {
            market_snapshot.record_account(&target_addrs[i], snap1.slot, owner, data.len(), &http_src);
        }
    }
    if let Some((owner, data)) = &snap1.accounts[n_pools] {
        market_snapshot.record_account(KAMINO_SOL_RESERVE_MAIN, snap1.slot, owner, data.len(), &http_src);
    }
    if let Some((owner, data)) = snap1.accounts.get(n_pools + 1).and_then(Option::as_ref) {
        market_snapshot.record_account(SOL_MINT, snap1.slot, owner, data.len(), &http_src);
    }
    if let Some((owner, data)) = snap1.accounts.get(n_pools + 2).and_then(Option::as_ref) {
        market_snapshot.record_account(USDC_MINT, snap1.slot, owner, data.len(), &http_src);
    }
    if _ba_min_slot == snap2_slot {
        for (i, account) in all_ba_accounts.iter().enumerate() {
            if let Some((owner, data)) = account {
                market_snapshot.record_account(&bin_array_keys[i], snap2_slot, owner, data.len(), &ba_http_src);
            }
        }
    }

    // DW-B timing split: phase 1 (short, confirmed) seeds the overlay state;
    // phase 2 (the remainder of --watch-secs, processed, batched) runs the
    // continuous decay-scheduling/repricing loop after initial verification.
    let phase1_watch_secs = cli.watch_secs.min(3).max(1);
    let phase2_watch_secs = cli.watch_secs.saturating_sub(phase1_watch_secs);

    // Live WebSocket state update overlay using ONLY the single fastest WS endpoint
    let mut ws_stream_summary: Option<WsStreamSummary> = None;
    let t_wss = Instant::now();
    if let Some((ref ws_lbl, ref ws_url)) = best_ws {
        let mut sub_keys: Vec<String> = target_addrs.clone();
        // Also subscribe to closest BinArrays around active_id (capped at 24 total subs)
        let ba_key_to_pidx: BTreeMap<String, usize> = bin_array_keys
            .iter()
            .zip(bin_array_map.iter())
            .map(|(k, &(pidx, _))| (k.clone(), pidx))
            .collect();
        for k in bin_array_keys.iter().take(24usize.saturating_sub(sub_keys.len())) {
            sub_keys.push(k.clone());
        }
        let (ws_updates, summary) = stream_account_updates(
            ws_lbl,
            ws_url,
            &sub_keys,
            "confirmed",
            std::time::Duration::from_secs(phase1_watch_secs),
        );
        // Track affected pools via DependencyIndex for incremental repricing telemetry
        let mut dep_idx = dep_index::DependencyIndex::new();
        for (pk, &pidx) in &ba_key_to_pidx {
            if let Some(pair) = dlmm_pairs.get(pidx) {
                dep_idx.register_account(pk, &pair.address);
            }
        }
        for (cidx, cyc) in spfa_negative_cycles.iter().enumerate() {
            dep_idx.register_cycle(cidx, &cyc.pools);
        }
        let mut affected_total = 0usize;
        let ws_src = format!("ws:{ws_lbl}");
        for (pk, upd) in &ws_updates {
            affected_total += dep_idx.affected_cycles(pk).len();
            market_snapshot.record_account(pk, upd.slot, &upd.owner, upd.data.len(), &ws_src);
            if let Some(pos) = dlmm_pairs.iter().position(|p| &p.address == pk) {
                if upd.slot >= snap1.slot && upd.owner == METEORA_DLMM_PROGRAM {
                    if let Ok(fresh) = decode_lb_pair(pk, &upd.data) {
                        dlmm_pairs[pos] = fresh;
                    }
                }
            } else if let Some(pos) = damm_pools.iter().position(|p| &p.address == pk) {
                if upd.slot >= snap1.slot && upd.owner == METEORA_DAMM_V2_PROGRAM {
                    if let Ok(fresh) = decode_damm_v2_pool(pk, &upd.data) {
                        damm_pools[pos] = fresh;
                    }
                }
            } else if let Some(&pidx) = ba_key_to_pidx.get(pk) {
                if upd.slot >= snap2_slot && upd.owner == METEORA_DLMM_PROGRAM {
                    let _ = decode_bin_array(&upd.data, &mut bins_per_dlmm[pidx], &mut prices_per_dlmm[pidx]);
                }
            }
        }
        let _ = affected_total;
        ws_stream_summary = Some(summary);
    }
    let mut ws_stream_ms = t_wss.elapsed().as_secs_f64() * 1000.0;

    let mut live_pools: Vec<LivePool> = Vec::new();
    for (i, pair) in dlmm_pairs.into_iter().enumerate() {
        let bin_array_addresses = bin_array_keys
            .iter()
            .zip(&bin_array_map)
            .filter(|(_, (pool_index, _))| *pool_index == i)
            .map(|(address, _)| address.clone())
            .collect();
        live_pools.push(LivePool::Dlmm {
            pair,
            bins: bins_per_dlmm[i].clone(),
            bin_prices_q64: prices_per_dlmm[i].clone(),
            bin_array_addresses,
        });
    }
    for pool in damm_pools {
        live_pools.push(LivePool::DammV2 { pool });
    }
    live_pools.extend(raydium_initial_pools);
    let decode_ms = decode_part1_ms + t_dec2.elapsed().as_secs_f64() * 1000.0;

    let ref_sol_price = birdeye_sol_price
        .or_else(|| discovered_dlmm.first().and_then(|p| p.current_price))
        .unwrap_or(58.7);

    let mut kamino_reserves = Vec::new();
    if let Some(ref r) = sol_reserve {
        kamino_reserves.push(KaminoSummary {
            reserve_address: r.address.clone(),
            mint: r.mint_pubkey.clone(),
            available_raw: r.available_amount,
            available_human: r.available_amount as f64 / 1e9,
            flash_loan_fee_sf: r.flash_loan_fee_sf,
            flash_loan_fee_bps: (r.flash_loan_fee_sf as f64 / (1u128 << 60) as f64) * 10_000.0,
        });
    }

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    // Strategy 3: Dynamic Fee Decay analysis per DLMM pool
    let strategy_3_fee_decay: Vec<DynamicFeeDecayInfo> = live_pools
        .iter()
        .filter_map(|p| analyze_fee_decay(p, now_ts))
        .collect();

    // Strategy 2: Split Routing (Angeris–Chitra) across first 2 pools
    let mut strategy_2_split_routing = Vec::new();
    if live_pools.len() >= 2 {
        if let Some(sr) = evaluate_split_routing(&live_pools[0], &live_pools[1], SOL_MINT, 100_000_000_000, now_ts) {
            strategy_2_split_routing.push(sr);
        }
        if let Some(sr) = evaluate_split_routing(&live_pools[0], &live_pools[1], USDC_MINT, 5_000_000_000, now_ts) {
            strategy_2_split_routing.push(sr);
        }
    }

    // Strategy 6: Cross-DEX benchmark (Meteora best quote vs Jupiter Pro Cross-DEX quote)
    let mut strategy_6_cross_dex_jupiter = Vec::new();
    if let Some(p) = live_pools.first() {
        if let Ok((m_out, _, _, _)) = p.quote(SOL_MINT, 10_000_000_000, now_ts) {
            let spread = jup_sol_to_usdc.map(|j| j as i128 - m_out as i128);
            let spread_bps = spread.map(|s| (s as f64 / m_out.max(1) as f64) * 10_000.0);
            strategy_6_cross_dex_jupiter.push(CrossDexBenchmark {
                direction: "10 SOL -> USDC (Meteora vs Jupiter)".to_string(),
                input_amount_raw: 10_000_000_000,
                meteora_out_raw: m_out,
                jupiter_out_raw: jup_sol_to_usdc,
                spread_raw: spread,
                spread_bps,
            });
        }
        if let Ok((m_out, _, _, _)) = p.quote(USDC_MINT, 1_000_000_000, now_ts) {
            let spread = jup_usdc_to_sol.map(|j| j as i128 - m_out as i128);
            let spread_bps = spread.map(|s| (s as f64 / m_out.max(1) as f64) * 10_000.0);
            strategy_6_cross_dex_jupiter.push(CrossDexBenchmark {
                direction: "1000 USDC -> SOL (Meteora vs Jupiter)".to_string(),
                input_amount_raw: 1_000_000_000,
                meteora_out_raw: m_out,
                jupiter_out_raw: jup_usdc_to_sol,
                spread_raw: spread,
                spread_bps,
            });
        }
    }

    // 5. Optimize two-pool WSOL round trips for every shared intermediate mint.
    // WSOL is the only flash-loan denomination; the intermediate mint is unrestricted.
    let t_opt = Instant::now();
    let mut routes_evaluated = Vec::new();
    if let Some(ref reserve) = sol_reserve {
        if reserve.mint_pubkey == WSOL_MINT && reserve.available_amount > 0
            && reserve.flash_loan_fee_sf != u64::MAX
        {
            let fees = FeeInputs {
                kamino_flash_fee_sf: reserve.flash_loan_fee_sf,
                kamino_available_raw: u128::from(reserve.available_amount),
                base_network_fee_lamports,
                priority_fee_lamports: priority_fee_total_lamports,

                min_loan_lamports: cli.min_loan_lamports,
                wallet_wsol_lamports: cli.wallet_wsol_lamports,
                execution_mode: cli.execution_mode,
                min_cu_fee_lamports: 1_000,
                tip_share_bps: cli.tip_share_bps,
                min_jito_tip_lamports: cli.min_jito_tip_lamports,
                ata_creation_lamports: 0,
                extra_token_2022_fee_bps: 0,
                success_probability_bps: cli.success_probability_bps,
                failure_cost_lamports: cli.failure_cost_lamports,
                required_net_profit_raw: arbitrage_lab::policy::policy_v1().required_net_profit_raw(),
            };
            for i in 0..live_pools.len() {
                let (a0, a1) = live_pools[i].token_pair();
                let mid_mint = if a0 == WSOL_MINT {
                    a1
                } else if a1 == WSOL_MINT {
                    a0
                } else {
                    continue;
                };
                for j in 0..live_pools.len() {
                    if i == j {
                        continue;
                    }
                    let (b0, b1) = live_pools[j].token_pair();
                    let closes_in_wsol = (b0 == mid_mint && b1 == WSOL_MINT)
                        || (b1 == mid_mint && b0 == WSOL_MINT);
                    if !closes_in_wsol {
                        continue;
                    }
                    routes_evaluated.push(optimize_route(
                        &live_pools[i],
                        &live_pools[j],
                        WSOL_MINT,
                        mid_mint,
                        9,
                        &fees,
                        now_ts,
                    ));
                }
            }
        }
    }
    let optimize_ms = t_opt.elapsed().as_secs_f64() * 1000.0;

    // On-chain BinArray verification of ALL discovered candidate cycles (no hardcoded `.take(2)`!)
    // Batch-fetch all unique uncached pools & their BinArrays in 2 batched RPC calls to minimize
    // latency, rate limits (429), and cross-slot spread.
    let mut pool_cache: BTreeMap<String, LivePool> = BTreeMap::new();
    for lp in &live_pools {
        pool_cache.insert(lp.address().to_string(), lp.clone());
    }
    let mut uncached_addrs: Vec<String> = Vec::new();
    let mut seen_uncached = std::collections::BTreeSet::new();
    for cyc in &spfa_negative_cycles {
        for addr in &cyc.pools {
            if !pool_cache.contains_key(addr) && seen_uncached.insert(addr.clone()) {
                uncached_addrs.push(addr.clone());
            }
        }
    }
    if !uncached_addrs.is_empty() {
        type FetchedPoolsBatch = (Vec<Option<(String, Vec<u8>)>>, u64, u64, String);
        let mut fetched_pools: Option<FetchedPoolsBatch> = None;
        for (lbl, url) in &candidate_rpcs {
            if let Ok((accs, min_s, max_s)) =
                get_multiple_accounts_batched_single_rpc(url, &uncached_addrs, "confirmed", 100)
            {
                fetched_pools = Some((accs, min_s, max_s, lbl.clone()));
                break;
            }
        }
        if let Some((pool_accs, pools_min_slot, pools_slot, pools_lbl)) = fetched_pools {
            // Directional usage per pool: input mint(s) this pool is consumed
            // with across all SPFA cycles (rotation preserves per-pool direction).
            let mut usage_inputs: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for cyc in &spfa_negative_cycles {
                for (i, paddr) in cyc.pools.iter().enumerate() {
                    if let Some(inp) = cyc.tokens.get(i) {
                        usage_inputs.entry(paddr.clone()).or_default().push(inp.clone());
                    }
                }
            }
            let mut decoded_dlmm: Vec<decode::DecodedLbPair> = Vec::new();
            let mut decoded_clmm: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
            let mut decoded_cpmm: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
            let mut batch_ba_keys: Vec<String> = Vec::new();
            let mut batch_ba_map: Vec<usize> = Vec::new();
            for (addr, acc_opt) in uncached_addrs.iter().zip(pool_accs) {
                if let Some((owner, data)) = acc_opt {
if pools_min_slot == pools_slot {
                        market_snapshot.record_account(addr, pools_slot, &owner, data.len(), &format!("http:{pools_lbl}"));
                    }
                    if owner == METEORA_DLMM_PROGRAM {
                        if let Ok(pair) = decode_lb_pair(addr, &data) {
                            let pidx = decoded_dlmm.len();
                            let center = bin_array_index(pair.params.active_id);
                            // 1. Populated arrays from the inline bitmap (-512..=511).
                            let mut populated = inline_populated_indices(&pair.bin_array_bitmap);
                            // 2. Always probe the BinArrayBitmapExtension account
                            // (not only when the center is outside the inline range):
                            // populated liquidity can sit in the extension range.
                            if let Ok(ext_pda) = decode::derive_bitmap_extension_pda(&pair.address) {
                                for (_lbl, url) in &candidate_rpcs {
                                    if let Ok((ext_accs, _, _)) = get_multiple_accounts_batched_single_rpc(
                                        url,
                                        &[ext_pda.clone()],
                                        "confirmed",
                                        1,
                                    ) {
                                        if let Some(Some((_, ext_data))) = ext_accs.first() {
                                            if let Ok(ext_idxs) = decode::decode_bitmap_extension_indices(ext_data) {
                                                populated.extend(ext_idxs);
                                            }
                                        }
                                        break;
                                    }
                                }
                            }
                            // 3. Directional selection: nearest populated arrays in
                            // each swap direction this pool is used in (+ window).
                            let mut dirs: Vec<i32> = Vec::new();
                            for inp in usage_inputs.get(&pair.address).cloned().unwrap_or_default() {
                                if inp == pair.token_x_mint {
                                    if !dirs.contains(&-1) {
                                        dirs.push(-1);
                                    }
                                } else if inp == pair.token_y_mint {
                                    if !dirs.contains(&1) {
                                        dirs.push(1);
                                    }
                                } else {
                                    for d in [-1, 1] {
                                        if !dirs.contains(&d) {
                                            dirs.push(d);
                                        }
                                    }
                                }
                            }
                            if dirs.is_empty() {
                                dirs = vec![-1, 1];
                            }
                            let indices =
                                directional_bin_array_indices(center, &populated, &dirs, 5, 12);
                            for idx in indices {
                                if let Ok(pda) = derive_bin_array_pda(&pair.address, idx) {
                                    batch_ba_keys.push(pda);
                                    batch_ba_map.push(pidx);
                                }
                            }
                            decoded_dlmm.push(pair);
                        }
                    } else if owner == METEORA_DAMM_V2_PROGRAM {
                        if let Ok(pool) = decode_damm_v2_pool(addr, &data) {
                            pool_cache.insert(addr.clone(), LivePool::DammV2 { pool });
                        }
                    } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                        if let Ok(pool) = raydium::decode_raydium_clmm_pool(addr, &data) {
                            decoded_clmm.push(pool);
                        }
                    } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                        if let Ok(pool) = raydium::decode_raydium_cpmm_pool(addr, &data) {
                            decoded_cpmm.push(pool);
                        }
                    }
                }
            }
            if !decoded_clmm.is_empty() {
                let mut cfg_keys: Vec<String> = decoded_clmm.iter().map(|p| p.amm_config.clone()).collect();
                cfg_keys.sort();
                cfg_keys.dedup();
                let mut cfg_fees: BTreeMap<String, u32> = BTreeMap::new();
                for (_lbl, url) in &candidate_rpcs {
                    if let Ok((cfg_accs, cfg_min_slot, cfg_max_slot)) =
                        get_multiple_accounts_batched_single_rpc(url, &cfg_keys, "confirmed", 100)
                    {
                        for (k, acc_opt) in cfg_keys.iter().zip(cfg_accs) {
                            if let Some((owner, cdata)) = acc_opt {
                                if cfg_min_slot == cfg_max_slot {
                                    market_snapshot.record_account(k, cfg_max_slot, &owner, cdata.len(), &format!("http:{_lbl}"));
                                }
                                if let Ok(fr) = raydium::decode_raydium_clmm_trade_fee_rate(&cdata) {
                                    cfg_fees.insert(k.clone(), fr);
                                }
                            }
                        }
                        break;
                    }
                }
                let ticks_by_pool = fetch_clmm_tick_boundaries(&candidate_rpcs, &decoded_clmm);
                for pool in decoded_clmm {
                            if let Some(&trade_fee_rate_1e6) = cfg_fees.get(&pool.amm_config) {
                                pool_cache.insert(
                                    pool.address.clone(),
                                    LivePool::RaydiumClmm {
                                        ticks: ticks_by_pool.get(&pool.address).cloned().unwrap_or_default(),
                                        ticks_complete: false,
                                        pool,
                                        trade_fee_rate_1e6,
                                    },
                                );
                            }
                        }
                    }
                    for lp in build_cpmm_live_pools(&candidate_rpcs, decoded_cpmm) {
                        pool_cache.insert(lp.address().to_string(), lp);
                    }
            let mut bins_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
            let mut prices_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
            if !batch_ba_keys.is_empty() {
                for (_lbl, url) in &candidate_rpcs {
                    if let Ok((ba_accs, ba_min_slot, ba_max_slot)) =
                        get_multiple_accounts_batched_single_rpc(url, &batch_ba_keys, "confirmed", 100)
                    {
                        for (idx, acc_opt) in ba_accs.into_iter().enumerate() {
                            if let Some((owner, data)) = acc_opt {
                                if ba_min_slot == ba_max_slot {
                                    market_snapshot.record_account(&batch_ba_keys[idx], ba_max_slot, &owner, data.len(), &format!("http:{_lbl}"));
                                }
                                let pidx = batch_ba_map[idx];
                                let _ = decode_bin_array(&data, &mut bins_vec[pidx], &mut prices_vec[pidx]);
                            }
                        }
                        break;
                    }
                }
            }
            for (i, pair) in decoded_dlmm.into_iter().enumerate() {
                let addr = pair.address.clone();
                let bin_array_addresses = batch_ba_keys
                    .iter()
                    .zip(&batch_ba_map)
                    .filter(|(_, pool_index)| **pool_index == i)
                    .map(|(address, _)| address.clone())
                    .collect();
                pool_cache.insert(
                    addr,
                    LivePool::Dlmm {
                        pair,
                        bins: bins_vec[i].clone(),
                        bin_prices_q64: prices_vec[i].clone(),
                        bin_array_addresses,
                    },
                );
            }
        }
    }

    let mut spfa_onchain_verification = Vec::new();
    let mut route_snapshot_checks = Vec::new();
    let mut lazy_watchlist = lazy_decay_sniper::ShadowWatchlist::new();
    // DW-B: reusable fee inputs (identical values to the per-cycle build below)
    // and the rotated cycles that passed initial verification, for phase 2.
    let cycle_fees: Option<FeeInputs> = sol_reserve
        .as_ref()
        .filter(|r| {
            r.mint_pubkey == WSOL_MINT && r.available_amount > 0 && r.flash_loan_fee_sf != u64::MAX
        })
        .map(|reserve| FeeInputs {
            kamino_flash_fee_sf: reserve.flash_loan_fee_sf,
            kamino_available_raw: u128::from(reserve.available_amount),
            base_network_fee_lamports,
            priority_fee_lamports: priority_fee_total_lamports,
            min_loan_lamports: cli.min_loan_lamports,
            wallet_wsol_lamports: cli.wallet_wsol_lamports,
            execution_mode: cli.execution_mode,
            min_cu_fee_lamports: 1_000,
            tip_share_bps: cli.tip_share_bps,
            min_jito_tip_lamports: cli.min_jito_tip_lamports,
            ata_creation_lamports: 0,
            extra_token_2022_fee_bps: 0,
            success_probability_bps: cli.success_probability_bps,
            failure_cost_lamports: cli.failure_cost_lamports,
            required_net_profit_raw: arbitrage_lab::policy::policy_v1().required_net_profit_raw(),
        });
    let mut rotated_cycles: Vec<RotatedCycle> = Vec::new();
    for cyc in &spfa_negative_cycles {
        // A valid flash-loan cycle must start and finish in the exact WSOL SPL mint.
        let (tokens, pools) = graph::rotate_cycle_to_preferred_mint(
            &cyc.tokens,
            &cyc.pools,
            &[WSOL_MINT],
        );
        if tokens.first().map(String::as_str) != Some(WSOL_MINT)
            || tokens.last().map(String::as_str) != Some(WSOL_MINT)
        {
            candidate_registry.record_exclusion("invalid_route");
            continue;
        }
        let mut cyc_live_pools: Vec<LivePool> = Vec::with_capacity(pools.len());
        let mut all_ok = true;
        for addr in &pools {
            if let Some(cached) = pool_cache.get(addr) {
                cyc_live_pools.push(cached.clone());
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok && cyc_live_pools.len() == pools.len() {
            let Some(reserve) = sol_reserve.as_ref().filter(|r| {
                r.mint_pubkey == WSOL_MINT
                    && r.available_amount > 0
                    && r.flash_loan_fee_sf != u64::MAX
            }) else {
                candidate_registry.record_exclusion("unsupported_program_owner");
                continue;
            };
            let dec = 9u8;
            let fees = FeeInputs {
                kamino_flash_fee_sf: reserve.flash_loan_fee_sf,
                kamino_available_raw: u128::from(reserve.available_amount),
                base_network_fee_lamports,
                priority_fee_lamports: priority_fee_total_lamports,

                min_loan_lamports: cli.min_loan_lamports,
                wallet_wsol_lamports: cli.wallet_wsol_lamports,
                execution_mode: cli.execution_mode,
                min_cu_fee_lamports: 1_000,
                tip_share_bps: cli.tip_share_bps,
                min_jito_tip_lamports: cli.min_jito_tip_lamports,
                ata_creation_lamports: 0,
                extra_token_2022_fee_bps: 0,
                success_probability_bps: cli.success_probability_bps,
                failure_cost_lamports: cli.failure_cost_lamports,
                required_net_profit_raw: arbitrage_lab::policy::policy_v1().required_net_profit_raw(),
            };
            let snap_check = market_snapshot.check_route_consistency(&pools, 0, true);
            if cli.strict_atomic && !snap_check.complete {
                candidate_registry.record_exclusion("non_atomic");
                route_snapshot_checks.push(snap_check);
                continue;
            }
            let rc = RotatedCycle {
                canonical_key: cyc.canonical_key.clone(),
                tokens: tokens.clone(),
                pools: pools.clone(),
                api_spread_bps: cyc.net_spread_bps,
                pool_names: cyc.pool_names.clone(),
            };
            rotated_cycles.push(rc.clone());
            let mut ver = verify_multi_hop_cycle(
                &tokens,
                &cyc_live_pools,
                cyc.net_spread_bps,
                dec,
                &fees,
                now_ts,
            );
            // A positive quote is not an executable opportunity unless every route account
            // came from one source and one slot. Keep quote verification separate from profit eligibility.
            if !snap_check.complete {
                ver.profitable = false;
                ver.note = format!(
                    "exact quote completed but rejected for profit eligibility: non-atomic route snapshot ({})",
                    snap_check.reason.as_deref().unwrap_or("unknown snapshot inconsistency")
                );
                candidate_registry.non_atomic_evaluated_warnings += 1;
            }
            if ver.profitable {
                candidate_registry.profitable_count += 1;
                candidate_registry.evaluated_count += 1;
            } else {
                match ver.rejection_bucket {
                    optimizer::RejectionBucket::NegativeSpotSpread => {
                        candidate_registry.record_exclusion("negative_spot_spread");
                    }
                    optimizer::RejectionBucket::SubCostSpread => {
                        candidate_registry.record_exclusion("sub_cost_spread");
                    }
                    optimizer::RejectionBucket::InsufficientLiquidity => {
                        candidate_registry.record_exclusion("insufficient_bin_liquidity");
                    }
                    optimizer::RejectionBucket::InvalidRoute => {
                        candidate_registry.record_exclusion("invalid_route");
                    }
                    optimizer::RejectionBucket::IncompleteLedger => {
                        candidate_registry.record_exclusion("incomplete_ledger");
                    }
                    optimizer::RejectionBucket::Profitable => {
                        candidate_registry.evaluated_count += 1;
                    }
                }
            }
            // DW-B scheduling: only quoted cycles whose sole blocker is the
            // decaying DLMM variable fee get a future trigger candidate, with
            // the projected loan/gross/net AT the trigger (not current zeroes).
            if !ver.profitable {
                if let Some(db) = find_decay_breakeven(
                    &tokens,
                    &cyc_live_pools,
                    cyc.net_spread_bps,
                    dec,
                    &fees,
                    now_ts,
                    &ver,
                ) {
                    lazy_watchlist.enqueue(build_decay_candidate(&rc, &db, now_ts));
                }
            }
            route_snapshot_checks.push(snap_check);
            spfa_onchain_verification.push(ver);
        } else {
            candidate_registry.record_exclusion("pool_unavailable_or_unsupported");
        }
    }

    // DW-B phase 2: continuous batched WS watch (`processed`) for the rest of
    // --watch-secs. Any leg update evicts scheduled decay candidates; affected
    // cycles reprice incrementally via the dependency index; decay triggers
    // and immediate in-memory profits alike get a FRESH single-source requote
    // (slot-consistent) that replaces the recorded verification.
    let mut stream_requotes: Vec<MultiHopVerification> = Vec::new();
    let mut ws_stream_summary_phase2: Option<WsStreamSummary> = None;
    let mut dwb_ran = false;
    if phase2_watch_secs > 0 {
        if let (Some((ws_lbl2, ws_url2)), Some(fees2)) = (best_ws.clone(), cycle_fees.clone()) {
            dwb_ran = true;
            let t_phase2 = Instant::now();
            let mut usage_inputs: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for rc in &rotated_cycles {
                for (i, p) in rc.pools.iter().enumerate() {
                    if let Some(inp) = rc.tokens.get(i) {
                        usage_inputs.entry(p.clone()).or_default().push(inp.clone());
                    }
                }
            }
            let mut dep_idx2 = dep_index::DependencyIndex::new();
            let mut ba_to_pool: BTreeMap<String, String> = BTreeMap::new();
            for (addr, lp) in &pool_cache {
                if let LivePool::Dlmm {
                    bin_array_addresses,
                    ..
                } = lp
                {
                    for ba in bin_array_addresses {
                        dep_idx2.register_account(ba, addr);
                        ba_to_pool.insert(ba.clone(), addr.clone());
                    }
                }
            }
            for (idx, rc) in rotated_cycles.iter().enumerate() {
                dep_idx2.register_cycle(idx, &rc.pools);
            }
            // Subscriptions: cycle/pool accounts first, then their BinArrays.
            let mut subs: Vec<String> = Vec::new();
            let mut seen_sub: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for rc in &rotated_cycles {
                for p in &rc.pools {
                    if seen_sub.insert(p.clone()) {
                        subs.push(p.clone());
                    }
                }
            }
            for p in pool_cache.keys() {
                if seen_sub.insert(p.clone()) {
                    subs.push(p.clone());
                }
            }
            for ba in ba_to_pool.keys() {
                if seen_sub.insert(ba.clone()) {
                    subs.push(ba.clone());
                }
            }
            subs.truncate(256);
            let ws_src2 = format!("ws:{ws_lbl2}");
            let mut on_batch = |batch: &[(String, crate::ws_stream::WsAccountUpdate)]| {
                let batch_ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(now_ts);
                let mut updated_pools: std::collections::BTreeSet<String> =
                    std::collections::BTreeSet::new();
                let mut updated_addrs: Vec<String> = Vec::with_capacity(batch.len());
                for (addr, upd) in batch {
                    updated_addrs.push(addr.clone());
                    market_snapshot.record_account(
                        addr,
                        upd.slot,
                        &upd.owner,
                        upd.data.len(),
                        &ws_src2,
                    );
                    if let Some(pool_addr) = ba_to_pool.get(addr).cloned() {
                        if let Some(LivePool::Dlmm {
                            bins,
                            bin_prices_q64,
                            ..
                        }) = pool_cache.get_mut(&pool_addr)
                        {
                            let _ = decode_bin_array(&upd.data, bins, bin_prices_q64);
                        }
                        updated_pools.insert(pool_addr);
                    } else if pool_cache.contains_key(addr) {
                        let replaced = match pool_cache.get(addr).cloned() {
                            Some(LivePool::Dlmm {
                                bins,
                                bin_prices_q64,
                                bin_array_addresses,
                                ..
                            }) => decode_lb_pair(addr, &upd.data).ok().map(|pair| {
                                LivePool::Dlmm {
                                    pair,
                                    bins,
                                    bin_prices_q64,
                                    bin_array_addresses,
                                }
                            }),
                            Some(LivePool::DammV2 { .. }) => decode_damm_v2_pool(addr, &upd.data)
                                .ok()
                                .map(|pool| LivePool::DammV2 { pool }),
                            Some(LivePool::RaydiumClmm {
                                trade_fee_rate_1e6,
                                ticks,
                                ticks_complete,
                                ..
                            }) => raydium::decode_raydium_clmm_pool(addr, &upd.data)
                                .ok()
                                .map(|pool| LivePool::RaydiumClmm {
                                    pool,
                                    trade_fee_rate_1e6,
                                    ticks,
                                    ticks_complete,
                                }),
                            Some(LivePool::RaydiumCpmm { .. }) => None,
                            None => None,
                        };
                        if let Some(new_pool) = replaced {
                            pool_cache.insert(addr.clone(), new_pool);
                        }
                        updated_pools.insert(addr.clone());
                    }
                }
                // Any touched leg invalidates scheduled decay candidates.
                let upd_vec: Vec<String> = updated_pools.iter().cloned().collect();
                lazy_watchlist.evict_pools(&upd_vec);
                // Incremental repricing of affected cycles only.
                let mut affected: std::collections::BTreeSet<usize> =
                    std::collections::BTreeSet::new();
                for a in &updated_addrs {
                    for idx in dep_idx2.affected_cycles(a) {
                        affected.insert(idx);
                    }
                }
                for idx in affected {
                    let Some(rc) = rotated_cycles.get(idx) else { continue };
                    let Some(pools_now) = rc
                        .pools
                        .iter()
                        .map(|a| pool_cache.get(a).cloned())
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    let ver_m = verify_multi_hop_cycle(
                        &rc.tokens,
                        &pools_now,
                        rc.api_spread_bps,
                        9,
                        &fees2,
                        batch_ts,
                    );
                    if ver_m.onchain_verified && ver_m.profitable {
                        if let Some(fresh) = fresh_requote_cycle(
                            rc,
                            &usage_inputs,
                            &candidate_rpcs,
                            &mut market_snapshot,
                            &fees2,
                            batch_ts,
                        ) {
                            replace_verification(
                                &mut candidate_registry,
                                &mut spfa_onchain_verification,
                                fresh.clone(),
                            );
                            stream_requotes.push(fresh);
                        }
                    } else if ver_m.onchain_verified
                        && ver_m.gross_profit_raw > 0
                        && ver_m.net_profit_raw <= 0
                    {
                        if let Some(db) = find_decay_breakeven(
                            &rc.tokens,
                            &pools_now,
                            rc.api_spread_bps,
                            9,
                            &fees2,
                            batch_ts,
                            &ver_m,
                        ) {
                            lazy_watchlist.enqueue(build_decay_candidate(rc, &db, batch_ts));
                        }
                    }
                }
                // Decay triggers due by now: fresh requote, then record outcome.
                let due = lazy_watchlist.pop_due(batch_ts.saturating_mul(1_000));
                for cand in &due {
                    let fresh_opt = rotated_cycles
                        .iter()
                        .find(|r| r.canonical_key == cand.cycle_id)
                        .and_then(|rc| {
                            fresh_requote_cycle(
                                rc,
                                &usage_inputs,
                                &candidate_rpcs,
                                &mut market_snapshot,
                                &fees2,
                                batch_ts,
                            )
                        });
                    let survived = fresh_opt.as_ref().map(|v| v.profitable).unwrap_or(false);
                    if let Some(fresh) = fresh_opt {
                        replace_verification(
                            &mut candidate_registry,
                            &mut spfa_onchain_verification,
                            fresh.clone(),
                        );
                        stream_requotes.push(fresh);
                    }
                    lazy_watchlist.record_trigger(cand, survived);
                }
            };
            ws_stream_summary_phase2 = Some(stream_account_updates_batched(
                &ws_lbl2,
                &ws_url2,
                &subs,
                "processed",
                std::time::Duration::from_secs(phase2_watch_secs),
                std::time::Duration::from_millis(500),
                &mut on_batch,
            ));
            ws_stream_ms += t_phase2.elapsed().as_secs_f64() * 1000.0;
        }
    }
    if !dwb_ran {
        // No phase-2 window: still surface any already-due triggers as telemetry.
        let due_lazy = lazy_watchlist.pop_due(now_ts.saturating_mul(1_000));
        for cand in &due_lazy {
            lazy_watchlist.record_trigger(cand, cand.projected_net_lamports > 0);
        }
    }

    // Rank final verified candidates strictly by executable on-chain net profit — NEVER REST API spread!
    optimizer::sort_verifications_by_exact_net_profit(&mut spfa_onchain_verification);
    debug_assert!(candidate_registry.is_reconciled());

    // Strategy 4: Backrun triggers
    let strategy_4_backrun_triggers: Vec<BackrunTrigger> = routes_evaluated
        .iter()
        .take(4)
        .map(compute_backrun_trigger)
        .collect();

    let best_route = routes_evaluated
        .iter()
        .filter(|r| {
            if !r.profitable || r.optimal_loan_raw == 0 { return false; }
            let mut required = vec![KAMINO_SOL_RESERVE_MAIN.to_string()];
            for address in [&r.leg1_pool, &r.leg2_pool] {
                let Some(pool) = live_pools.iter().find(|pool| pool.address() == *address) else { return false; };
                required.extend(pool.required_accounts());
            }
            required.sort();
            required.dedup();
            market_snapshot.check_route_consistency(&required, 0, true).complete
        })
        .max_by(|a, b| {
            let a_usd = if a.borrow_symbol == "SOL" {
                a.net_profit_human * ref_sol_price
            } else {
                a.net_profit_human
            };
            let b_usd = if b.borrow_symbol == "SOL" {
                b.net_profit_human * ref_sol_price
            } else {
                b.net_profit_human
            };
            a_usd
                .partial_cmp(&b_usd)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned();

    // Strategy 5: Landing-aware Jito Tip Bidding: EV = P(landing|tip)*profit_before_tip - tip - other_costs
    let jito_max_tip_share_bps = cfg.jito_max_tip_share_bps.unwrap_or(2_500);
    let min_net_profit_lamports = cfg.min_net_profit_lamports.unwrap_or(1_000);
    let best_verified_multi_hop = spfa_onchain_verification
        .iter()
        .filter(|verification| verification.profitable)
        .max_by_key(|verification| verification.net_profit_raw);
    let expected_profit_before_tip_lamports = best_route
        .as_ref()
        .map(|br| {
            let net_lamports = br.net_profit_raw;
            net_lamports.saturating_add(i128::from(jito_tip_floor_lamports))
        })
        .or_else(|| {
            best_verified_multi_hop.map(|verification| {
                verification.net_profit_raw.saturating_add(i128::from(jito_tip_floor_lamports))
            })
        })
        .unwrap_or(0);
    let other_costs_lamports = base_network_fee_lamports.saturating_add(priority_fee_total_lamports);
    let jito_bid_decision = estimate_landing_aware_jito_tip(
        expected_profit_before_tip_lamports,
        other_costs_lamports,
        jito_tip_floor_lamports,
        jito_max_tip_share_bps,
        min_net_profit_lamports,
    );
    let dynamic_jito_tip_lamports = jito_bid_decision.tip_lamports;

    let six_strategy_coverage = vec![
        StrategyCoverageRow {
            strategy_name: "1_volatile_discovery".to_string(),
            connected_to_runtime: true,
            pools_considered: strategy_1_volatile_pairs.iter().map(|p| p.pool_count).sum(),
            candidates_evaluated: strategy_1_volatile_pairs.len(),
            quotes_completed: spfa_onchain_verification.iter().filter(|v| v.onchain_verified).count(),
            best_net_bps_or_lamports: strategy_1_volatile_pairs
                .iter()
                .map(|p| p.estimated_net_spread_bps)
                .fold(f64::NEG_INFINITY, f64::max),
            status_note: "API-discovered multi-pool pairs feed SPFA multigraph; verified via on-chain BinArray quotes".to_string(),
        },
        StrategyCoverageRow {
            strategy_name: "2_split_routing_angeris_chitra".to_string(),
            connected_to_runtime: true,
            pools_considered: live_pools.len(),
            candidates_evaluated: strategy_2_split_routing.len(),
            quotes_completed: strategy_2_split_routing.len(),
            best_net_bps_or_lamports: strategy_2_split_routing
                .iter()
                .map(|s| s.improvement_bps)
                .fold(0.0, f64::max),
            status_note: "5% coarse grid + 16-step integer ternary refinement across top 2 pools".to_string(),
        },
        StrategyCoverageRow {
            strategy_name: "3_dynamic_fee_decay".to_string(),
            connected_to_runtime: true,
            pools_considered: strategy_3_fee_decay.len(),
            candidates_evaluated: strategy_3_fee_decay.len(),
            quotes_completed: strategy_3_fee_decay.len(),
            best_net_bps_or_lamports: strategy_3_fee_decay
                .iter()
                .map(|d| d.fee_decay_bps_saved)
                .fold(0.0, f64::max),
            status_note: "Reads live volatility_accumulator, filter_period, decay_period, reduction_factor".to_string(),
        },
        StrategyCoverageRow {
            strategy_name: "4_backrun_trigger".to_string(),
            connected_to_runtime: true,
            pools_considered: live_pools.len(),
            candidates_evaluated: strategy_4_backrun_triggers.len(),
            quotes_completed: strategy_4_backrun_triggers.len(),
            best_net_bps_or_lamports: strategy_4_backrun_triggers
                .iter()
                .map(|b| b.min_spread_bps_to_breakeven)
                .fold(f64::INFINITY, f64::min),
            status_note: "Minimum post-trade dislocation bps needed for positive net profit".to_string(),
        },
        StrategyCoverageRow {
            strategy_name: "5_dynamic_jito_tip_bidding".to_string(),
            connected_to_runtime: true,
            pools_considered: live_pools.len(),
            candidates_evaluated: 21,
            quotes_completed: 1,
            best_net_bps_or_lamports: jito_bid_decision.tip_lamports as f64,
            status_note: jito_bid_decision.reason.clone(),
        },
        StrategyCoverageRow {
            strategy_name: "6_cross_dex_jupiter".to_string(),
            connected_to_runtime: true,
            pools_considered: live_pools.len(),
            candidates_evaluated: strategy_6_cross_dex_jupiter.len(),
            quotes_completed: strategy_6_cross_dex_jupiter.iter().filter(|x| x.jupiter_out_raw.is_some()).count(),
            best_net_bps_or_lamports: strategy_6_cross_dex_jupiter
                .iter()
                .filter_map(|x| x.spread_bps)
                .fold(f64::NEG_INFINITY, f64::max),
            status_note: "Independent read-only Jupiter quote benchmark vs exact Meteora quote".to_string(),
        },
    ];

    // 6. Build Solana Transaction V1 (SIMD-0385, 0x81, 4096B, NO ALT, Jito Bundle, NO broadcast!)
    let mut payer = cfg
        .operator_pubkey
        .clone()
        .or(cfg.profit_receiver.clone())
        .unwrap_or_else(|| "11111111111111111111111111111111".to_string());
    if bs58::decode(&payer)
        .into_vec()
        .map(|v| v.len() != 32)
        .unwrap_or(true)
    {
        payer = "11111111111111111111111111111111".to_string();
    }
    let mut tip_acc = cfg
        .jito_tip_accounts
        .first()
        .cloned()
        .unwrap_or_else(|| DEFAULT_JITO_TIP_ACCOUNT.to_string());
    if bs58::decode(&tip_acc)
        .into_vec()
        .map(|v| v.len() != 32)
        .unwrap_or(true)
    {
        tip_acc = DEFAULT_JITO_TIP_ACCOUNT.to_string();
    }
    let jito_be_url = cfg
        .jito_block_engine_url
        .clone()
        .unwrap_or_else(|| DEFAULT_JITO_BLOCK_ENGINE.to_string());

    // Retained unsigned wire for `--simulate-positive` (built below only
    // when the best route is profitable); never signed or broadcast.
    let mut simulation_wire_b64: Option<String> = None;
    // Best-effort fallback for `--simulate-anyway` diagnostics: the least-bad
    // evaluated route (still labeled unprofitable everywhere it is reported).
    let benchmark_route: Option<RouteEvaluation> = best_route.clone().or_else(|| {
        if cli.simulate_anyway {
            routes_evaluated
                .iter()
                .max_by_key(|r| r.net_profit_raw)
                .cloned()
        } else {
            None
        }
    });
    let tx_v1_build_benchmark = benchmark_route.as_ref().and_then(|br| {
        let res = sol_reserve.as_ref()?;
        let mid_mint = {
            let pool = live_pools.iter().find(|p| p.address() == br.leg1_pool)?;
            let (a, b) = pool.token_pair();
            if a == WSOL_MINT { b } else if b == WSOL_MINT { a } else { return None; }
        };
        let user_borrow_ata = derive_ata(&payer, &res.token_program, &res.mint_pubkey).ok()?;
        // Per-mint token-program owners (SPL vs Token-2022) fetched once so
        // ATA derivation and swap metas use the correct program per mint.
        let mut mint_program: BTreeMap<String, String> = BTreeMap::new();
        {
            let mut mints = vec![WSOL_MINT.to_string(), mid_mint.to_string()];
            for p in live_pools
                .iter()
                .filter(|p| p.address() == br.leg1_pool || p.address() == br.leg2_pool)
            {
                let (a, b) = p.token_pair();
                mints.push(a.to_string());
                mints.push(b.to_string());
            }
            mints.sort();
            mints.dedup();
            let accs = fetch_accounts_by_rpc(&candidate_rpcs, &mints);
            for (m, acc) in mints.iter().zip(accs.iter()) {
                if let Some((owner, _)) = acc {
                    mint_program.insert(m.clone(), owner.clone());
                }
            }
        }
        let token_program_for = |mint: &str| -> String {
            mint_program
                .get(mint)
                .cloned()
                .unwrap_or_else(|| SPL_TOKEN_PROGRAM.to_string())
        };
        let user_mid_ata = derive_ata(&payer, &token_program_for(mid_mint), mid_mint).ok()?;

        // ANCHOR_SPL_MEMO_PROGRAM: anchor_spl::memo::Memo checker program id
        // (SOURCE_CODE_VERIFIED gh-anchor ts/packages/spl-memo program.ts).
        const ANCHOR_SPL_MEMO_PROGRAM: &str = "Memo1UhkJRfHyvLMcVucJwxXeuD728EqVDDwQDxFMNo";
        const DAMM_V2_POOL_AUTHORITY: &str = "HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC";

        let event_authority_pda = |program: &str| -> String {
            let prog_bytes = bs58::decode(program).into_vec().unwrap_or_default();
            if prog_bytes.len() != 32 {
                return program.to_string();
            }
            let mut prog = [0u8; 32];
            prog.copy_from_slice(&prog_bytes);
            match crate::decode::find_program_address(
                &[b"__event_authority", &prog_bytes],
                &prog,
            ) {
                Ok((pda, _)) => bs58::encode(pda).into_string(),
                Err(_) => program.to_string(),
            }
        };
        let pda_under = |program: &str, seeds: &[&[u8]]| -> Option<String> {
            let prog_bytes = bs58::decode(program).into_vec().ok()?;
            if prog_bytes.len() != 32 {
                return None;
            }
            let mut prog = [0u8; 32];
            prog.copy_from_slice(&prog_bytes);
            let (pda, _) = crate::decode::find_program_address(seeds, &prog).ok()?;
            Some(bs58::encode(pda).into_string())
        };

        // Direction-aware per-venue metas. Account orders verified against
        // local IDLs (Solana-DeFi-Knowledge/04-REFERENCES/*-idl.json):
        // DLMM legacy `swap`, DAMM v2 legacy `swap` (same account order as
        // swap2 minus nothing; swap2 args differ only), Raydium CLMM
        // `SwapV2`, Raydium CPMM `SwapBaseInput`.
        let make_pool_metas = |pool_addr: &str,
                               input_mint: &str,
                               _output_mint: &str,
                               input_ata: &str,
                               output_ata: &str|
         -> (String, Vec<AccountMetaSpec>) {
            let meta = |pk: &str, w: bool| AccountMetaSpec {
                pubkey: pk.to_string(),
                is_signer: false,
                is_writable: w,
            };
            let signer = |pk: &str| AccountMetaSpec {
                pubkey: pk.to_string(),
                is_signer: true,
                is_writable: false,
            };
            if let Some(lp) = live_pools.iter().find(|p| p.address() == pool_addr) {
                match lp {
                    LivePool::Dlmm {
                        pair,
                        bin_array_addresses,
                        ..
                    } => {
                        let center = bin_array_index(pair.params.active_id);
                        let bitmap_ext = if arbitrage_lab::dlmm::requires_bitmap_extension(
                            center,
                        ) {
                            decode::derive_bitmap_extension_pda(&pair.address)
                                .unwrap_or_else(|_| METEORA_DLMM_PROGRAM.to_string())
                        } else {
                            METEORA_DLMM_PROGRAM.to_string()
                        };
                        let mut metas = vec![
                            meta(&pair.address, true),
                            meta(&bitmap_ext, true),
                            meta(&pair.reserve_x, true),
                            meta(&pair.reserve_y, true),
                            meta(input_ata, true),
                            meta(output_ata, true),
                            meta(&pair.token_x_mint, false),
                            meta(&pair.token_y_mint, false),
                            meta(&pair.oracle, true),
                            meta(METEORA_DLMM_PROGRAM, false),
                            signer(&payer),
                            meta(&token_program_for(&pair.token_x_mint), false),
                            meta(&token_program_for(&pair.token_y_mint), false),
                            meta(&event_authority_pda(METEORA_DLMM_PROGRAM), false),
                            meta(METEORA_DLMM_PROGRAM, false),
                        ];
                        if bin_array_addresses.is_empty() {
                            for off in -2i64..=2i64 {
                                if let Ok(pda) =
                                    derive_bin_array_pda(&pair.address, center + off)
                                {
                                    metas.push(meta(&pda, true));
                                }
                            }
                        } else {
                            for ba in bin_array_addresses {
                                metas.push(meta(ba, true));
                            }
                        }
                        (METEORA_DLMM_PROGRAM.to_string(), metas)
                    }
                    LivePool::DammV2 { pool } => {
                        let metas = vec![
                            meta(DAMM_V2_POOL_AUTHORITY, false),
                            meta(&pool.address, true),
                            meta(input_ata, true),
                            meta(output_ata, true),
                            meta(&pool.token_a_vault, true),
                            meta(&pool.token_b_vault, true),
                            meta(&pool.token_a_mint, false),
                            meta(&pool.token_b_mint, false),
                            signer(&payer),
                            meta(&token_program_for(&pool.token_a_mint), false),
                            meta(&token_program_for(&pool.token_b_mint), false),
                            meta(METEORA_DAMM_V2_PROGRAM, false),
                            meta(&event_authority_pda(METEORA_DAMM_V2_PROGRAM), false),
                            meta(METEORA_DAMM_V2_PROGRAM, false),
                        ];
                        (METEORA_DAMM_V2_PROGRAM.to_string(), metas)
                    }
                    LivePool::RaydiumClmm { pool, .. } => {
                        let zero_for_one = input_mint == pool.token_mint_0;
                        let (in_vault, out_vault, in_mint, out_mint) = if zero_for_one {
                            (
                                pool.token_vault_0.clone(),
                                pool.token_vault_1.clone(),
                                pool.token_mint_0.clone(),
                                pool.token_mint_1.clone(),
                            )
                        } else {
                            (
                                pool.token_vault_1.clone(),
                                pool.token_vault_0.clone(),
                                pool.token_mint_1.clone(),
                                pool.token_mint_0.clone(),
                            )
                        };
                        let mut metas = vec![
                            signer(&payer),
                            meta(&pool.amm_config, false),
                            meta(&pool.address, true),
                            meta(input_ata, true),
                            meta(output_ata, true),
                            meta(&in_vault, true),
                            meta(&out_vault, true),
                            meta(&pool.observation_key, true),
                            meta(SPL_TOKEN_PROGRAM, false),
                            meta(decode::TOKEN_2022_PROGRAM, false),
                            meta(ANCHOR_SPL_MEMO_PROGRAM, false),
                            meta(&in_mint, false),
                            meta(&out_mint, false),
                        ];
                        // Tick arrays in walk direction (+ bitmap extension
                        // first when an array index leaves the inline bitmap).
                        let span = 60i32.saturating_mul(i32::from(pool.tick_spacing.max(1)));
                        let start0 = raydium::tick_array_start_index(
                            pool.tick_current,
                            pool.tick_spacing,
                        );
                        let dir: i32 = if zero_for_one { -1 } else { 1 };
                        let starts = [
                            start0,
                            start0.saturating_add(dir.saturating_mul(span)),
                        ];
                        let needs_ext = starts.iter().any(|s| {
                            let idx = s.div_euclid(span.max(1));
                            !(-512..=511).contains(&idx)
                        });
                        let pool_bytes = bs58::decode(&pool.address)
                            .into_vec()
                            .unwrap_or_default();
                        if needs_ext && pool_bytes.len() == 32 {
                            if let Some(ext) = pda_under(
                                raydium::RAYDIUM_CLMM_PROGRAM,
                                &[b"pool_tick_array_bitmap_extension", &pool_bytes],
                            ) {
                                metas.push(meta(&ext, true));
                            }
                        }
                        for s in starts {
                            if let Ok(pda) =
                                raydium::derive_tick_array_pda(&pool.address, s)
                            {
                                metas.push(meta(&pda, true));
                            }
                        }
                        (raydium::RAYDIUM_CLMM_PROGRAM.to_string(), metas)
                    }
                    LivePool::RaydiumCpmm { pool, .. } => {
                        let input_is_0 = input_mint == pool.token_0_mint;
                        let (in_vault, out_vault, in_prog, out_prog, in_mint, out_mint) =
                            if input_is_0 {
                                (
                                    pool.token_0_vault.clone(),
                                    pool.token_1_vault.clone(),
                                    pool.token_0_program.clone(),
                                    pool.token_1_program.clone(),
                                    pool.token_0_mint.clone(),
                                    pool.token_1_mint.clone(),
                                )
                            } else {
                                (
                                    pool.token_1_vault.clone(),
                                    pool.token_0_vault.clone(),
                                    pool.token_1_program.clone(),
                                    pool.token_0_program.clone(),
                                    pool.token_1_mint.clone(),
                                    pool.token_0_mint.clone(),
                                )
                            };
                        let authority = pda_under(
                            raydium::RAYDIUM_CPMM_PROGRAM,
                            &[b"vault_and_lp_mint_auth_seed"],
                        )
                        .unwrap_or_else(|| raydium::RAYDIUM_CPMM_PROGRAM.to_string());
                        let metas = vec![
                            signer(&payer),
                            meta(&authority, false),
                            meta(&pool.amm_config, false),
                            meta(&pool.address, true),
                            meta(input_ata, true),
                            meta(output_ata, true),
                            meta(&in_vault, true),
                            meta(&out_vault, true),
                            meta(&in_prog, false),
                            meta(&out_prog, false),
                            meta(&in_mint, false),
                            meta(&out_mint, false),
                            meta(&pool.observation_key, true),
                        ];
                        (raydium::RAYDIUM_CPMM_PROGRAM.to_string(), metas)
                    }
                }
            } else {
                (METEORA_DLMM_PROGRAM.to_string(), vec![])
            }
        };

        let (leg1_program, leg1_accounts) = make_pool_metas(
            &br.leg1_pool,
            WSOL_MINT,
            mid_mint,
            &user_borrow_ata,
            &user_mid_ata,
        );
        let (leg2_program, leg2_accounts) = make_pool_metas(
            &br.leg2_pool,
            mid_mint,
            WSOL_MINT,
            &user_mid_ata,
            &user_borrow_ata,
        );
        let params = FlashArbTxParams {
            payer: payer.clone(),
            blockhash: blockhash.clone(),
            cu_limit: DEFAULT_CU_LIMIT,
            priority_fee_total_lamports,
            loan_amount: br.optimal_loan_raw.min(u64::MAX as u128) as u64,
            min_out_leg1: br.leg1_out_raw.min(u64::MAX as u128) as u64,
            min_out_leg2: br.leg2_out_raw.min(u64::MAX as u128) as u64,
            dynamic_jito_tip_lamports,
            jito_tip_floor_lamports,
            jito_max_tip_share_bps,
            jito_block_engine_url: jito_be_url,
            jito_tip_account: tip_acc,
            kamino_lending_market: res.lending_market.clone(),
            kamino_reserve: res.address.clone(),
            kamino_mint: res.mint_pubkey.clone(),
            kamino_supply_vault: res.supply_vault.clone(),
            kamino_fee_vault: res.fee_vault.clone(),
            kamino_token_program: res.token_program.clone(),
            user_borrow_ata,
            leg1_program,
            leg1_accounts,
            leg2_program,
            leg2_accounts,
        };
        match benchmark_tx_v1_build(&params) {
            Ok(b) => {
                if (cli.simulate_positive && br.profitable) || cli.simulate_anyway {
                    let sim_cfg = crate::tx_builder::TxV1Config {
                        compute_unit_limit: params.cu_limit,
                        loaded_accounts_data_size_limit:
                            crate::tx_builder::DEFAULT_LOADED_ACCOUNTS_DATA_SIZE,
                        priority_fee_total_lamports: params.priority_fee_total_lamports,
                        heap_size_bytes: 65_536,
                    };
                    let sim_ixs =
                        crate::tx_builder::build_atomic_flash_arb_v1_instructions(&params);
                    if let Ok((wire, _, _)) = crate::tx_builder::compile_v1_transaction_unsigned(
                        &params.payer,
                        &params.blockhash,
                        &sim_cfg,
                        &sim_ixs,
                    ) {
                        use base64::Engine as _;
                        simulation_wire_b64 = Some(
                            base64::engine::general_purpose::STANDARD.encode(&wire),
                        );
                    }
                }
                Some(b)
            }
            Err(e) => {
                eprintln!("tx_v1_build_benchmark error: {e}");
                None
            }
        }
    });

    let tx_v1_build_us = tx_v1_build_benchmark
        .as_ref()
        .map(|b| b.single_build_us)
        .unwrap_or(0.0);

    let report = FullReport {
        mode: "READ_ONLY_LIVE_PROBE_NO_BROADCAST".to_string(),
        tx_standard: "Solana Transaction V1 (SIMD-0385, 0x81, 4096B, Jito Bundle)".to_string(),
        selected_rpc_label,
        selected_ws_label,
        snapshot_slot_pools: snap1.slot,
        snapshot_slot_bin_arrays: snap2_slot,
        slot_spread: snap2_slot.abs_diff(snap1.slot),
        snapshot_meta,
        ws_probes,
        ws_stream_summary,
        ws_stream_summary_phase2,
        stream_requotes,
        loaded_env_keys: cfg.loaded_key_names,
        skipped_secret_keys: cfg.skipped_secret_key_names,
        rpc_probes,
        external_api_probes,
        discovery_pairs: configured_pairs.iter().map(|p| p.pair_key()).collect(),
        trending_discovery,
        discovered_dlmm,
        discovered_damm_v2,
        discovered_raydium_standard,
        discovered_raydium_clmm,
        strategy_1_volatile_pairs,
        strategy_2_split_routing,
        strategy_3_fee_decay,
        strategy_4_backrun_triggers,
        strategy_5_dynamic_jito_tip_lamports: dynamic_jito_tip_lamports,
        strategy_5_jito_bid_decision: jito_bid_decision,
        strategy_6_cross_dex_jupiter,
        six_strategy_coverage,
        spfa_negative_cycles,
        unique_tokens_in_graph,
        total_directed_edges_in_graph,
        candidate_registry,
        spfa_onchain_verification,
        route_snapshot_checks,
        spfa_solve_us,
        market_snapshot_accounts: market_snapshot.accounts_count,
        market_snapshot_slot_spread: market_snapshot.slot_spread,
        lazy_decay_detected: lazy_watchlist.telemetry.detected_count,
        lazy_decay_evicted: lazy_watchlist.telemetry.evicted_before_trigger_count,
        lazy_decay_triggered: lazy_watchlist.telemetry.survived_and_triggered_count,
        lazy_decay_events: lazy_watchlist.telemetry.events,
        kamino_reserves,
        reference_sol_price_usd: ref_sol_price,
        priority_fee_microlamports_per_cu: priority_fee_micro,
        priority_fee_total_lamports,
        jito_tip_floor_lamports,
        routes_evaluated,
        best_route,
        tx_v1_build_benchmark,
        timings: StageTimingsMs {
            env_load_ms,
            rpc_probe_ms,
            ws_probe_ms,
            ws_stream_ms,
            pool_discovery_ms,
            snapshot_fetch_ms,
            decode_ms,
            optimize_ms,
            tx_v1_build_us,
            total_pipeline_ms: total_start.elapsed().as_secs_f64() * 1000.0,
        },
    };

    if let Some(ref out_path) = cli.jsonl_out {
        if let Ok(line) = serde_json::to_string(&report) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(out_path)
            {
                let _ = writeln!(f, "{line}");
            }
        }
    }
    if cli.simulate_positive {
        // Real read-only simulateTransaction on the selected RPC cluster
        // (sigVerify=false, replaceRecentBlockhash=true inside rpc.rs).
        // NEVER signs or broadcasts; any failure is reported verbatim and
        // fail-closed (the route is NOT verified profitable).
        match (&benchmark_route, &simulation_wire_b64) {
            (Some(br), Some(wire)) if br.profitable || cli.simulate_anyway => {
                eprintln!(
                    "simulate-positive: simulating unsigned V1 tx for {} {} profitable={} (read-only, no broadcast) ...",
                    br.net_profit_human, br.borrow_symbol, br.profitable
                );
                match crate::rpc::simulate_v1_transaction(&selected_rpc_url, wire) {
                    Ok(res) if res.ok => eprintln!(
                        "simulate-positive: SIMULATION_OK units_consumed={:?} latency_ms={} (still unsigned/unbroadcast)",
                        res.units_consumed, res.latency_ms
                    ),
                    Ok(res) => eprintln!(
                        "simulate-positive: SIMULATION_FAILED fail-closed err={:?} units_consumed={:?} logs_tail={:?}",
                        res.err, res.units_consumed, res.logs_tail
                    ),
                    Err(e) => eprintln!(
                        "simulate-positive: SIMULATION_FAILED fail-closed rpc_error={e}"
                    ),
                }
            }
            (Some(br), None) if br.profitable || cli.simulate_anyway => eprintln!(
                "simulate-positive: SIMULATION_NOT_ATTEMPTED (no unsigned wire could be built; fail-closed)"
            ),
            _ => eprintln!(
                "simulate-positive: no profitable route with a built wire; simulation gate inactive"
            ),
        }
    }
    match serde_json::to_string_pretty(&report) {
        Ok(json_out) => println!("{json_out}"),
        Err(e) => {
            eprintln!("Fatal: failed to serialize report JSON: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::find_program_address;
    use crate::tx_builder::{
        compile_v1_transaction_unsigned, compute_dynamic_jito_tip, TxV1Config, TX_V1_VERSION_BYTE,
    };

    #[test]
    fn env_loader_skips_private_keys() {
        let raw = "HELIUS_RPC_URL=https://mainnet.helius-rpc.com/?api-key=REDACTED\nSOLANA_PRIVATE_KEY=secret\nOPERATOR_PUBLIC_KEY=11111111111111111111111111111111\n";
        let cfg = EnvConfig::parse(raw);
        assert!(cfg.skipped_secret_key_names.contains(&"SOLANA_PRIVATE_KEY".to_string()));
        assert!(!cfg.loaded_key_names.contains(&"SOLANA_PRIVATE_KEY".to_string()));
    }

    #[test]
    fn pda_derivation_is_off_curve() {
        let prog = [1u8; 32];
        let (pda, _) = find_program_address(&[b"bin_array", &[2u8; 32], &0i64.to_le_bytes()], &prog)
            .expect("valid off-curve PDA");
        assert!(curve25519_dalek::edwards::CompressedEdwardsY(pda).decompress().is_none());
    }

    #[test]
    fn landing_aware_jito_tip_model_respects_ev_and_rejects_unprofitable() {
        let neg = estimate_landing_aware_jito_tip(-5_000, 6_000, 10_000, 2_500, 1_000);
        assert!(!neg.approved);
        assert_eq!(neg.tip_lamports, 0);

        let small = estimate_landing_aware_jito_tip(20_000, 6_000, 10_000, 2_500, 1_000);
        assert!(!small.approved);
        assert_eq!(small.tip_lamports, 0);

        let good = estimate_landing_aware_jito_tip(500_000, 6_000, 10_000, 2_500, 1_000);
        assert!(good.approved);
        assert!(good.tip_lamports >= 10_000);
        assert!(good.expected_net_value_lamports > 1_000.0);
    }

    #[test]
    fn safe_u256_dlmm_swap_and_mul_div_ceil_never_overflow() {
        let q64 = 1u128 << 64;
        // 100 billion raw units (exceeds u64::MAX when shifted << 64 in naive u128!)
        let big_in = 100_000_000_000_000_000_000u128;
        let out_y = crate::decode::dlmm_swap_in_bin_safe(big_in, q64, true).expect("no overflow X->Y");
        assert_eq!(out_y, big_in);
        let out_x = crate::decode::dlmm_swap_in_bin_safe(big_in, q64, false).expect("no overflow Y->X");
        assert_eq!(out_x, big_in);

        // ceil(7 * 3 / 4) = ceil(5.25) = 6
        assert_eq!(crate::decode::mul_div_ceil_u128(7, 3, 4).expect("ok"), 6);
        // exact division: ceil(8 * 3 / 4) = 6
        assert_eq!(crate::decode::mul_div_ceil_u128(8, 3, 4).expect("ok"), 6);
    }

    #[test]
    fn graph_detects_5_hop_and_6_hop_cycles() {
        let mints: Vec<String> = (0..6).map(|i| format!("T{i}")).collect();
        let edges: Vec<graph::GraphEdge> = (0..6)
            .map(|i| graph::GraphEdge {
                src: i,
                dst: (i + 1) % 6,
                weight: -(1.01f64).ln(),
                pool_address: format!("p{i}"),
                pool_name: format!("T{i}-T{}", (i + 1) % 6),
                effective_rate: 1.01,
                fee_bps: 1.0,
            })
            .collect();
        let cycles = graph::detect_negative_cycles_with_depth(&mints, &edges, 5, 6);
        assert!(cycles.iter().any(|c| c.hop_count == 6));
    }

    #[test]
    fn rpc_error_classifier_handles_403() {
        assert_eq!(
            crate::rpc::classify_rpc_error("getMultipleAccounts HTTP 403"),
            crate::rpc::RpcErrorKind::Forbidden403
        );
    }

    #[test]
    fn v1_transaction_uses_0x81_prefix_and_tail_signature() {
        let payer = "11111111111111111111111111111111";
        let bh = "11111111111111111111111111111111";
        let cfg = TxV1Config {
            compute_unit_limit: 450_000,
            loaded_accounts_data_size_limit: 16 * 1024 * 1024,
            priority_fee_total_lamports: 10_000,
            heap_size_bytes: 65_536,
        };
        let ixs = vec![tx_builder::IxSpec {
            program_id: "11111111111111111111111111111111".to_string(),
            accounts: vec![AccountMetaSpec {
                pubkey: payer.to_string(),
                is_signer: true,
                is_writable: true,
            }],
            data: vec![1, 2, 3, 4],
        }];
        let (wire, count, msg_len) =
            compile_v1_transaction_unsigned(payer, bh, &cfg, &ixs).expect("compile v1");
        assert_eq!(wire[0], TX_V1_VERSION_BYTE);
        assert_eq!(wire.len(), msg_len + 64); // 1 tail signature
        assert!(count >= 1);
    }

    #[test]
    fn dynamic_jito_tip_is_zero_when_unprofitable() {
        assert_eq!(compute_dynamic_jito_tip(-5_000, 10_000, 2_500), 0);
        assert_eq!(compute_dynamic_jito_tip(100_000, 10_000, 2_500), 25_000);
        assert_eq!(compute_dynamic_jito_tip(15_000, 10_000, 2_500), 10_000);
    }

    #[test]
    fn v1_builder_omits_tip_ix_when_dynamic_tip_is_zero_and_passes_wire_verifier() {
        let payer = "11111111111111111111111111111111";
        let params_zero = FlashArbTxParams {
            payer: payer.to_string(),
            blockhash: payer.to_string(),
            cu_limit: 450_000,
            priority_fee_total_lamports: 10_000,
            loan_amount: 1_000_000,
            min_out_leg1: 1_000_000,
            min_out_leg2: 1_000_000,
            dynamic_jito_tip_lamports: 0,
            jito_tip_floor_lamports: 10_000,
            jito_max_tip_share_bps: 2_500,
            jito_block_engine_url: "https://example.invalid".to_string(),
            jito_tip_account: payer.to_string(),
            kamino_lending_market: payer.to_string(),
            kamino_reserve: payer.to_string(),
            kamino_mint: payer.to_string(),
            kamino_supply_vault: payer.to_string(),
            kamino_fee_vault: payer.to_string(),
            kamino_token_program: payer.to_string(),
            user_borrow_ata: payer.to_string(),
            leg1_program: payer.to_string(),
            leg1_accounts: vec![],
            leg2_program: payer.to_string(),
            leg2_accounts: vec![],
        };
        let ixs_zero = tx_builder::build_atomic_flash_arb_v1_instructions(&params_zero);
        assert_eq!(ixs_zero.len(), 4); // borrow, swap1, swap2, repay (NO tip!)

        let mut params_tip = params_zero;
        params_tip.dynamic_jito_tip_lamports = 25_000;
        let ixs_tip = tx_builder::build_atomic_flash_arb_v1_instructions(&params_tip);
        assert_eq!(ixs_tip.len(), 5); // includes tip

        let cfg = TxV1Config {
            compute_unit_limit: 450_000,
            loaded_accounts_data_size_limit: 16 * 1024 * 1024,
            priority_fee_total_lamports: 10_000,
            heap_size_bytes: 65_536,
        };
        let (wire, count, _) =
            compile_v1_transaction_unsigned(payer, payer, &cfg, &ixs_tip).expect("compile v1");
        tx_builder::verify_v1_wire_payload(&wire, count).expect("wire verifier passes");
    }

    #[test]
    fn ev_jito_tip_and_simulation_cu_budget_behave_conservatively() {
        assert_eq!(tx_builder::compute_ev_jito_tip(10_000, 5_000, 1_000, 5_000, 2_500, 1_000), 0);
        assert_eq!(tx_builder::compute_ev_jito_tip(100_000, 5_000, 1_000, 8_000, 2_500, 1_000), 25_000);
        assert_eq!(tx_builder::simulation_cu_budget(100_000, 15), 115_000);
        assert_eq!(tx_builder::simulation_cu_budget(1_500_000, 15), 1_400_000);
        assert_eq!(tx_builder::simulation_cu_budget(23_000, 15), 50_000);
    }

    #[test]
    fn multihop_v1_builder_supports_3_and_4_hops_and_passes_wire_verifier() {
        let payer = "11111111111111111111111111111111";
        let params = FlashArbTxParams {
            payer: payer.to_string(),
            blockhash: payer.to_string(),
            cu_limit: 600_000,
            priority_fee_total_lamports: 10_000,
            loan_amount: 1_000_000_000,
            min_out_leg1: 1,
            min_out_leg2: 1,
            dynamic_jito_tip_lamports: 5_000,
            jito_tip_floor_lamports: 1_000,
            jito_max_tip_share_bps: 2_500,
            jito_block_engine_url: "https://example.invalid".to_string(),
            jito_tip_account: payer.to_string(),
            kamino_lending_market: payer.to_string(),
            kamino_reserve: payer.to_string(),
            kamino_mint: payer.to_string(),
            kamino_supply_vault: payer.to_string(),
            kamino_fee_vault: payer.to_string(),
            kamino_token_program: payer.to_string(),
            user_borrow_ata: payer.to_string(),
            leg1_program: payer.to_string(),
            leg1_accounts: vec![],
            leg2_program: payer.to_string(),
            leg2_accounts: vec![],
        };
        let legs_3 = vec![
            tx_builder::SwapLegSpec { program_id: payer.into(), accounts: vec![], amount_in: 100, min_amount_out: 90 },
            tx_builder::SwapLegSpec { program_id: payer.into(), accounts: vec![], amount_in: 90, min_amount_out: 80 },
            tx_builder::SwapLegSpec { program_id: payer.into(), accounts: vec![], amount_in: 80, min_amount_out: 105 },
        ];
        let ixs = tx_builder::build_atomic_flash_arb_v1_multihop_instructions(&params, &legs_3);
        assert_eq!(ixs.len(), 6); // borrow + 3 swaps + repay + tip
        assert_eq!(ixs[4].data[16], 0); // borrow_ix_index == 0
        let cfg = TxV1Config {
            compute_unit_limit: 600_000,
            loaded_accounts_data_size_limit: 16 * 1024 * 1024,
            priority_fee_total_lamports: 10_000,
            heap_size_bytes: 65_536,
        };
        let (wire, count, _) =
            compile_v1_transaction_unsigned(payer, payer, &cfg, &ixs).expect("compile 3-hop v1");
        tx_builder::verify_v1_wire_payload(&wire, count).expect("3-hop wire verifier passes");
    }

    #[test]
    fn cli_options_parse_watch_max_hops_simulate_and_jsonl() {
        let args = vec![
            "live-probe".into(),
            "--watch-secs".into(),
            "30".into(),
            "--max-hops".into(),
            "6".into(),
            "--simulate-positive".into(),
            "--jsonl-out".into(),
            "out.jsonl".into(),
        ];
        let opts = parse_cli_options(&args);
        assert_eq!(opts.watch_secs, 30);
        assert_eq!(opts.max_hops, 6);
        assert!(opts.simulate_positive);
        assert_eq!(opts.jsonl_out.as_deref(), Some("out.jsonl"));
        assert!(opts.discovery_pairs.is_empty());
        assert_eq!(opts.trending_limit, None);
    }

    #[test]
    fn cli_options_parse_repeatable_pair_and_dedup() {
        let args = vec![
            "live-probe".into(),
            "--pair".into(),
            SOL_MINT.into(),
            USDC_MINT.into(),
            "--pair".into(),
            USDC_MINT.into(),
            SOL_MINT.into(),
            "--pair".into(),
            SOL_MINT.into(),
            "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB".into(),
            "--pair".into(),
            SOL_MINT.into(),
            SOL_MINT.into(),
            "--trending-limit".into(),
            "5".into(),
        ];
        let opts = parse_cli_options(&args);
        assert_eq!(opts.trending_limit, Some(5));
        assert_eq!(opts.discovery_pairs.len(), 2);
        assert!(opts.discovery_pairs[0].is_sol_usdc());
        assert_eq!(opts.discovery_pairs[1].mint_b, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB");
    }

    #[test]
    fn inline_bitmap_index_decoding_matches_512_range() {
        let mut bitmap = [0u64; 16];
        bitmap[0] = 1; // index -512
        bitmap[7] = 1u64 << 48; // word 7, bit 48 -> 7*64+48-512 = -16
        bitmap[15] = 1u64 << 63; // index 511
        assert_eq!(count_inline_populated(&bitmap), 3);
        assert_eq!(inline_populated_indices(&bitmap), vec![-512, -16, 511]);
        assert_eq!(count_inline_populated(&[0u64; 16]), 0);
        assert!(inline_populated_indices(&[0u64; 16]).is_empty());
    }

    #[test]
    fn directional_fetch_spends_budget_in_needed_direction_only() {
        // Center -13 (like a dead SPFA leg): populated above and below.
        let populated = vec![-40, -25, -20, -12, -11, 0, 7, 30];
        // Descending swaps only: nearest BELOW populated are -20, -25 — the
        // above-center arrays (0, 7, 30) must NOT be selected beyond window.
        let down = directional_bin_array_indices(-13, &populated, &[-1], 5, 2);
        assert!(down.contains(&-20) && down.contains(&-25));
        assert!(!down.contains(&30) && !down.contains(&7));
        assert!(down.contains(&-18) && down.contains(&-8), "window -5..=5 always present");
        // Ascending only: nearest above = -12, -11 (in window anyway), then 0 at cap 3.
        let up = directional_bin_array_indices(-13, &populated, &[1], 5, 3);
        assert!(up.contains(&0));
        assert!(!up.contains(&-40) && !up.contains(&-25) && !up.contains(&-20));
        // Both directions with cap 1: nearest below (-20) and above (-12).
        let both = directional_bin_array_indices(-13, &populated, &[-1, 1], 5, 1);
        assert!(both.contains(&-20) && both.contains(&-12));
        assert!(!both.contains(&-25) && !both.contains(&0));
        // Window-only when nothing is populated (dead pool): still ±5 arrays,
        // accounts may be absent on-chain — quote reports incomplete liquidity.
        let dead = directional_bin_array_indices(-13, &[], &[-1, 1], 5, 12);
        assert_eq!(dead, (-18..=-8).collect::<Vec<i64>>());
    }

    #[test]
    fn swap_leg_encoding_is_per_venue() {
        use crate::tx_builder::encode_swap_leg_data;
        // DLMM/DAMM legacy swap: 24B, disc = sha256("global:swap")
        let dlmm = encode_swap_leg_data(arbitrage_lab::policy::METEORA_DLMM_PROGRAM, 7, 9);
        assert_eq!(dlmm.len(), 24);
        assert_eq!(&dlmm[..8], &[248, 198, 158, 145, 225, 117, 135, 200]);
        assert_eq!(u64::from_le_bytes(dlmm[8..16].try_into().unwrap()), 7);
        let damm = encode_swap_leg_data(arbitrage_lab::policy::METEORA_DAMM_V2_PROGRAM, 7, 9);
        assert_eq!(damm, dlmm);
        // CPMM swap_base_input: 24B distinct disc
        let cpmm = encode_swap_leg_data(crate::raydium::RAYDIUM_CPMM_PROGRAM, 7, 9);
        assert_eq!(cpmm.len(), 24);
        assert_eq!(&cpmm[..8], &[143, 190, 90, 218, 196, 30, 51, 222]);
        // CLMM swap_v2: 41B disc + amount + threshold + sqrt_limit(0) + is_base_input(1)
        let clmm = encode_swap_leg_data(crate::raydium::RAYDIUM_CLMM_PROGRAM, 7, 9);
        assert_eq!(clmm.len(), 41);
        assert_eq!(&clmm[..8], &[43, 4, 237, 11, 26, 201, 30, 98]);
        assert_eq!(u64::from_le_bytes(clmm[8..16].try_into().unwrap()), 7);
        assert_eq!(u64::from_le_bytes(clmm[16..24].try_into().unwrap()), 9);
        assert_eq!(clmm[24..40], [0u8; 16]);
        assert_eq!(clmm[40], 1);
    }
}

mod decode;
mod dep_index;
mod devnet_probe;
mod discovery;
mod env_loader;
mod graph;
mod helius_api;
mod lazy_decay_sniper;
mod liquidation_monitor;
mod liquidation_snapshot;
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
    decode_damm_v2_pool, decode_kamino_reserve, decode_lb_pair, derive_ata, derive_bin_array_pda,
    is_token_2022, DecodedKaminoReserve, KAMINO_SOL_RESERVE_MAIN, SOL_MINT, USDC_MINT, WSOL_MINT,
};
use crate::discovery::{
    dedup_pairs, discover_all_meteora_damm_v2_pools, discover_all_raydium_top_pools,
    discover_damm_v2_pools_for_pair, discover_dlmm_pools_for_pair, discover_raydium_pools_for_pair,
    discover_trending_pairs, discover_volatile_multi_pool_pairs, discover_wsol_dlmm_pools,
    normalize_venue, pair_key_of_mints, DiscoveredPool, PresentPairPools, TokenPair,
    TrendingPairReport, WsolDlmmDiscoveryStats,
};
use crate::env_loader::EnvConfig;
use crate::optimizer::{
    analyze_fee_decay, compute_backrun_trigger, evaluate_split_routing, find_decay_breakeven,
    optimize_route, verify_multi_hop_cycle, BackrunTrigger, DecayBreakeven, DynamicFeeDecayInfo,
    FeeInputs, LivePool, MultiHopVerification, RouteEvaluation, SplitRoutingResult,
};
use crate::rpc::{
    fetch_jito_tip_floor_lamports, get_latest_blockhash, get_multiple_accounts,
    get_multiple_accounts_batched_single_rpc, get_multiple_accounts_batched_with_slots_single_rpc,
    get_priority_fee_microlamports, probe_all_rpcs, probe_all_rpcs_by_account_batch,
    probe_birdeye_price, probe_jupiter_quote, AccountFetch, ApiProbeResult, RpcProbeResult,
    SnapshotMeta,
};
use crate::snapshot::{MarketSnapshot, RouteSnapshotCheck};
use crate::tx_builder::{
    benchmark_tx_v1_build_with_legs, estimate_landing_aware_jito_tip, AccountMetaSpec,
    FlashArbTxParams, JitoBidDecision, SwapLegSpec, TxV1BuildBenchmark,
};
use crate::ws_stream::{
    probe_all_ws_endpoints, stream_account_updates, stream_account_updates_batched_dynamic,
    subscription_diff, SubscriptionRequests, WsProbeResult, WsStreamSummary,
};

const SPL_TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const DEFAULT_JITO_TIP_ACCOUNT: &str = "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5";
const DEFAULT_JITO_BLOCK_ENGINE: &str = "https://mainnet.block-engine.jito.wtf/api/v1/bundles";
const DEFAULT_CU_LIMIT: u32 = 450_000;

type AccountResponse = Option<(String, Vec<u8>)>;

struct FreshPoolSnapshot {
    pool_accounts: Vec<AccountResponse>,
    extension_accounts_by_pool: Vec<AccountResponse>,
    min_slot: u64,
    max_slot: u64,
    rpc_label: String,
}

/// Build a de-duplicated account list for ONE route's final atomic RPC response.
/// The Solana getMultipleAccounts limit is 100; never split this final snapshot.
fn build_route_snapshot_keys(
    pools: &[String],
    extensions: &[String],
    bin_arrays: &[String],
    mints: &[String],
    auxiliary: &[String],
) -> Result<Vec<String>, String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut keys = Vec::new();
    for key in pools
        .iter()
        .chain(extensions)
        .chain(bin_arrays)
        .chain(mints)
        .chain(auxiliary)
    {
        if seen.insert(key.as_str()) {
            keys.push(key.clone());
        }
    }
    if keys.len() > 100 {
        return Err(format!(
            "route requires {} unique accounts; getMultipleAccounts limit is 100",
            keys.len()
        ));
    }
    Ok(keys)
}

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

type RpcAccountRows = Vec<Option<(String, Vec<u8>)>>;
type RpcAccountCoverage = (RpcAccountRows, usize, String);

#[derive(Debug, Serialize)]
struct FullReport {
    mode: String,
    tx_standard: String,
    selected_rpc_label: String,
    selected_ws_label: Option<String>,
    snapshot_slot_pools: u64,
    snapshot_slot_bin_arrays: u64,
    bin_array_batch_min_slot: u64,
    bin_array_batch_consistent: bool,
    dlmm_pair_refresh_complete: bool,
    dlmm_bitmap_coverage_complete_count: usize,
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
    wsol_dlmm_discovery: WsolDlmmDiscoveryStats,
    trending_discovery: Vec<TrendingPairReport>,
    discovered_dlmm: Vec<DiscoveredPool>,
    /// On-chain DLMM liquidity map: BinArray account -> non-empty bin inventory.
    dlmm_liquidity_profiles: Vec<optimizer::DlmmLiquidityProfile>,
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
    /// Observed local priority-fee estimate. This is telemetry only in Jito
    /// mode, where the transaction instead uses `priority_fee_total_lamports`.
    priority_fee_microlamports_per_cu: u64,
    observed_priority_fee_total_lamports: u64,
    /// Actual total CU fee encoded in the unsigned message and used by the
    /// profit ledger (Jito minimum CU fee or RPC market-priority estimate).
    priority_fee_total_lamports: u64,
    jito_tip_floor_lamports: u64,
    /// Helius-specific measurements (2026-12-24): mainnet/Z2/devnet health,
    /// DAS mint enrichment, and venue-scoped priority-fee levels. All
    /// read-only; the API key never appears in any field.
    helius_health_checks: Vec<helius_api::HeliusHealthCheck>,
    helius_das_mints: helius_api::DasBatchResult,
    helius_priority_fee: helius_api::PriorityFeeEstimate,
    routes_evaluated: Vec<RouteEvaluation>,
    best_route: Option<RouteEvaluation>,
    /// Best fully verified SPFA route (may be multi-hop); kept separate from legacy 2-leg route ranking.
    best_multi_hop_route: Option<RouteEvaluation>,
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
    /// Restrict a diagnostic run to explicitly configured pairs. This avoids
    /// the 5,000-pool broad inventory and makes a short benchmark bounded.
    targeted_only: bool,
    watch_secs: u64,
    max_hops: usize,
    simulate_positive: bool,
    /// Query the WSOL-anchored DLMM Data API inventory only; no RPC or tx path.
    wsol_dlmm_discovery_only: bool,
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
    /// `--simulate-fixed <pool1> <pool2>`: deterministic targeted simulation
    /// of one fixed 2-leg WSOL route (diagnostics; still unsigned/unbroadcast).
    simulate_fixed: Option<(String, String)>,
    /// `--persist-db <jsonl_path>`: append evaluation/simulation events as
    /// JSONL for `db/persist_events.py` (no DB driver dependency in Rust).
    persist_db: Option<String>,
    /// `--min-cu-fee-lamports N`: Jito-mode CU fee input (default 1000).
    min_cu_fee_lamports: u64,
}

fn parse_cli_options(args: &[String]) -> CliOptions {
    let custom_pools = parse_custom_pools(args);
    let mut watch_secs = 5u64;
    let mut max_hops = 4usize;
    let mut simulate_positive = false;
    let mut wsol_dlmm_discovery_only = false;
    let mut jsonl_out: Option<String> = None;
    let mut min_loan_lamports = 1u128; // 1 lamport: full 9-decimal search granularity
    let mut wallet_wsol_lamports = 0u64;
    let mut strict_atomic = false;
    let mut execution_mode = optimizer::ExecutionMode::Jito;
    let mut tip_share_bps = 6_500u64;
    let mut min_jito_tip_lamports = 10_000u64;
    let mut discovery_pairs: Vec<TokenPair> = Vec::new();
    let mut trending_limit: Option<usize> = None;
    let mut targeted_only = false;
    let mut success_probability_bps: Option<u128> = None;
    let mut failure_cost_lamports: Option<u64> = None;
    let mut simulate_anyway = false;
    let mut simulate_fixed: Option<(String, String)> = None;
    let mut persist_db: Option<String> = None;
    let mut min_cu_fee_lamports = 1_000u64;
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
            "--targeted-only" => {
                targeted_only = true;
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
            "--wsol-dlmm-discovery-only" => {
                wsol_dlmm_discovery_only = true;
            }
            "--strict-atomic" => {
                strict_atomic = true;
            }
            "--min-loan-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u128>().ok()) {
                    // Full 9-decimal precision: the smallest searchable loan is
                    // 1 lamport (1e-9 SOL). No artificial 0.01 SOL floor.
                    min_loan_lamports = v.max(1);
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
            "--simulate-fixed" => {
                if let (Some(a), Some(b)) = (args.get(i + 1), args.get(i + 2)) {
                    simulate_fixed = Some((a.clone(), b.clone()));
                    i += 2;
                }
            }
            "--min-cu-fee-lamports" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    min_cu_fee_lamports = v;
                    i += 1;
                }
            }
            "--persist-db" => {
                if let Some(v) = args.get(i + 1) {
                    persist_db = Some(v.clone());
                    i += 1;
                }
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
        targeted_only,
        watch_secs,
        max_hops,
        simulate_positive,
        wsol_dlmm_discovery_only,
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
        simulate_fixed,
        persist_db,
        min_cu_fee_lamports,
    }
}

fn execution_cu_fee_lamports(
    mode: optimizer::ExecutionMode,
    observed_priority_fee_total_lamports: u64,
    jito_min_cu_fee_lamports: u64,
) -> u64 {
    match mode {
        optimizer::ExecutionMode::Jito => jito_min_cu_fee_lamports,
        optimizer::ExecutionMode::Rpc => observed_priority_fee_total_lamports,
    }
}

/// Signed bin-array indexes marked populated in the inline LbPair bitmap
/// (bit `idx + 512` for indexes `-512..=511`; bitmap at LbPair offset 584).
#[cfg(test)]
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

#[cfg(test)]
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
fn registry_add_verification(reg: &mut graph::CandidateRegistry, ver: &MultiHopVerification) {
    if ver.profitable {
        reg.profitable_count += 1;
        reg.evaluated_count += 1;
    } else {
        match ver.rejection_bucket {
            optimizer::RejectionBucket::NegativeSpotSpread => {
                reg.record_exclusion("negative_spot_spread")
            }
            optimizer::RejectionBucket::SubCostSpread => reg.record_exclusion("sub_cost_spread"),
            optimizer::RejectionBucket::InsufficientLiquidity => {
                reg.record_exclusion("insufficient_bin_liquidity")
            }
            optimizer::RejectionBucket::InvalidRoute => reg.record_exclusion("invalid_route"),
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
        "invalid_route" => {
            reg.rejected_invalid_route = reg.rejected_invalid_route.saturating_sub(1)
        }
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
fn registry_remove_verification(reg: &mut graph::CandidateRegistry, ver: &MultiHopVerification) {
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
    if let Some(pos) = vers.iter().position(|v| {
        v.cycle_tokens == new_ver.cycle_tokens && v.cycle_pools == new_ver.cycle_pools
    }) {
        let old_non_atomic = vers[pos].note.contains("non-atomic route snapshot");
        registry_remove_verification(reg, &vers[pos]);
        if old_non_atomic {
            reg.non_atomic_evaluated_warnings = reg.non_atomic_evaluated_warnings.saturating_sub(1);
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

/// Fetch accounts from the provider with the best actual account coverage.
/// A syntactically successful getMultipleAccounts response containing only nulls
/// is not a successful mint/vault fetch; continue through bounded fallbacks.
fn fetch_accounts_by_rpc(
    candidate_rpcs: &[(String, String)],
    keys: &[String],
) -> Vec<Option<(String, Vec<u8>)>> {
    if keys.is_empty() {
        return Vec::new();
    }
    let mut best: Option<RpcAccountCoverage> = None;
    for (label, url) in candidate_rpcs {
        match get_multiple_accounts_batched_single_rpc(url, keys, "confirmed", 100) {
            Ok((accounts, min_slot, max_slot)) if accounts.len() == keys.len() => {
                let present = accounts.iter().filter(|account| account.is_some()).count();
                eprintln!(
                    "account coverage fetch: provider={label} present={present}/{} slots={min_slot}..{max_slot}",
                    keys.len()
                );
                if best
                    .as_ref()
                    .is_none_or(|(_, best_present, _)| present > *best_present)
                {
                    best = Some((accounts, present, label.clone()));
                }
                if present == keys.len() {
                    break;
                }
            }
            Ok((accounts, min_slot, max_slot)) => {
                eprintln!(
                    "account coverage fetch: provider={label} incomplete_response={}/{} slots={min_slot}..{max_slot}",
                    accounts.len(),
                    keys.len()
                );
            }
            Err(error) => {
                eprintln!("account coverage fetch: provider={label} failed: {error}");
            }
        }
    }
    match best {
        Some((accounts, present, label)) => {
            eprintln!(
                "account coverage fetch: selected provider={label} present={present}/{}",
                keys.len()
            );
            accounts
        }
        None => vec![None; keys.len()],
    }
}

/// Fetch + decode neighboring CLMM tick arrays (current array +/- 2) for each
/// pool and convert initialized ticks into pure-crate boundaries (sqrt price
/// via `dlmm_pro_sqrt_price_q64`). Missing arrays/ticks are skipped;
/// `complete=false` is always reported by callers (conservative).
fn fetch_clmm_tick_boundaries(
    candidate_rpcs: &[(String, String)],
    pools: &[raydium::DecodedRaydiumClmmPool],
) -> BTreeMap<String, Vec<arbitrage_lab::venues::ClmmTickBoundary>> {
    let mut out: BTreeMap<String, Vec<arbitrage_lab::venues::ClmmTickBoundary>> = BTreeMap::new();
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
            if let Ok(sp) = raydium::sqrt_price_x64_at_tick(t.tick_index) {
                if sp > 0 {
                    entry.push(arbitrage_lab::venues::ClmmTickBoundary {
                        tick_index: t.tick_index,
                        sqrt_price_x64: sp,
                        liquidity_net: t.liquidity_net,
                        // Side rule PROVEN from primary sources (2026-12-24,
                        // Part 2): program `TickState::match_limit_order_with_sqrt_price`
                        // (raydium-clmm master) has no maker-side parameter — it
                        // consumes the aggregate (orders_amount +
                        // part_filled_orders_remaining) as taker-output capacity
                        // for whichever swap direction reaches the tick, priced
                        // by swap direction. Open-side validity
                        // (`check_tick_index`: sell-token0 orders only above
                        // current tick, sell-token1 only below) bounds which
                        // cohorts can exist; the SDK simulator
                        // (`TickUtil.matchLimitOrder`, raydium-sdk-V2 master)
                        // mirrors the program exactly. Capacity units are
                        // maker-input = taker-output tokens. Re-enabled with
                        // program-aligned inverse pricing; see
                        // ONLINE-RESEARCH-SOURCES.md Part 2 entries.
                        limit_orders_unfilled_raw: u128::from(t.orders_amount)
                            .saturating_add(u128::from(t.part_filled_orders_remaining)),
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
/// Epoch-selected Token-2022 transfer-fee terms for CLMM pool mints.
/// Fetches both mints (owner + data); SPL mints resolve to `(0, MAX)`
/// without epoch. Pools whose T2022 mint terms are unavailable are
/// skipped by callers (fail-closed, never zero-quoted).
fn resolve_clmm_t22_terms(
    candidate_rpcs: &[(String, String)],
    decoded_clmm: &[raydium::DecodedRaydiumClmmPool],
) -> BTreeMap<String, (u128, u128)> {
    let mut mint_keys: Vec<String> = Vec::new();
    for p in decoded_clmm {
        mint_keys.push(p.token_mint_0.clone());
        mint_keys.push(p.token_mint_1.clone());
    }
    mint_keys.sort();
    mint_keys.dedup();
    let accs = fetch_accounts_by_rpc(candidate_rpcs, &mint_keys);
    let has_t22 = accs.iter().any(|a| {
        a.as_ref()
            .is_some_and(|(o, _)| crate::decode::is_token_2022(o))
    });
    let epoch: Option<u64> = if has_t22 {
        candidate_rpcs
            .iter()
            .find_map(|(_, url)| crate::rpc::get_current_epoch(url).ok())
    } else {
        None
    };
    let mut terms: BTreeMap<String, (u128, u128)> = BTreeMap::new();
    for (k, acc_opt) in mint_keys.iter().zip(accs.iter()) {
        let Some((owner, data)) = acc_opt else {
            continue;
        };
        let t = if crate::decode::is_token_2022(owner) {
            epoch.and_then(|ep| crate::decode::mint_transfer_fee_terms(owner, data, ep).ok())
        } else {
            Some((0, u128::MAX))
        };
        if let Some(t) = t {
            terms.insert(k.clone(), t);
        }
    }
    terms
}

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
    let t22_terms = resolve_clmm_t22_terms(candidate_rpcs, &decoded_clmm);
    let mut out = Vec::new();
    for pool in decoded_clmm {
        if let Some(&trade_fee_rate_1e6) = cfg_fees.get(&pool.amm_config) {
            let (Some(&t0), Some(&t1)) = (
                t22_terms.get(&pool.token_mint_0),
                t22_terms.get(&pool.token_mint_1),
            ) else {
                eprintln!(
                    "build_clmm_live_pools: skipping pool {} (Token-2022 fee terms unavailable)",
                    pool.address
                );
                continue;
            };
            out.push(LivePool::RaydiumClmm {
                ticks: ticks_by_pool
                    .get(&pool.address)
                    .cloned()
                    .unwrap_or_default(),
                ticks_complete: false,
                pool,
                trade_fee_rate_1e6,
                token_0_t22: t0,
                token_1_t22: t1,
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
    // Token-2022 transfer-fee terms per mint, epoch-selected. Legacy-token
    // mints (per pool-state token programs) need no fetch; Token-2022
    // mints are fetched and decoded. Any failure (missing account,
    // unknown epoch, malformed TLV) skips the pool below — fail-closed:
    // CPMM is never quoted with unknown transfer fees.
    let mut mint_keys: Vec<String> = Vec::new();
    for p in &decoded_cpmm {
        if crate::decode::is_token_2022(&p.token_0_program) {
            mint_keys.push(p.token_0_mint.clone());
        }
        if crate::decode::is_token_2022(&p.token_1_program) {
            mint_keys.push(p.token_1_mint.clone());
        }
    }
    mint_keys.sort();
    mint_keys.dedup();
    let epoch: Option<u64> = if mint_keys.is_empty() {
        None
    } else {
        candidate_rpcs
            .iter()
            .find_map(|(_, url)| crate::rpc::get_current_epoch(url).ok())
    };
    let mut t22_terms: BTreeMap<String, (u128, u128)> = BTreeMap::new();
    if !mint_keys.is_empty() {
        let mint_accs = fetch_accounts_by_rpc(candidate_rpcs, &mint_keys);
        for (k, acc_opt) in mint_keys.iter().zip(mint_accs.iter()) {
            let terms = acc_opt.as_ref().and_then(|(owner, data)| {
                let ep = epoch?;
                crate::decode::mint_transfer_fee_terms(owner, data, ep).ok()
            });
            match terms {
                Some(t) => {
                    t22_terms.insert(k.clone(), t);
                }
                None => {
                    eprintln!(
                        "build_cpmm_live_pools: Token-2022 fee terms unavailable for mint {k} \
                         (epoch={epoch:?}); dependent CPMM pools will be skipped"
                    );
                }
            }
        }
    }
    let resolve_t22 = |mint: &str, program: &str| -> Option<(u128, u128)> {
        if !crate::decode::is_token_2022(program) {
            return Some((0, u128::MAX));
        }
        t22_terms.get(mint).copied()
    };
    let mut out = Vec::new();
    for pool in decoded_cpmm {
        if let (Some(cfg), Some(v0), Some(v1)) = (
            configs.get(&pool.amm_config),
            amounts.get(&pool.token_0_vault),
            amounts.get(&pool.token_1_vault),
        ) {
            let (Some(t0), Some(t1)) = (
                resolve_t22(&pool.token_0_mint, &pool.token_0_program),
                resolve_t22(&pool.token_1_mint, &pool.token_1_program),
            ) else {
                eprintln!(
                    "build_cpmm_live_pools: skipping pool {} (Token-2022 fee terms unavailable)",
                    pool.address
                );
                continue;
            };
            out.push(LivePool::RaydiumCpmm {
                vault_0_raw: *v0,
                vault_1_raw: *v1,
                config: cfg.clone(),
                pool,
                token_0_t22: t0,
                token_1_t22: t1,
            });
        }
    }
    out
}

/// Epoch-selected Token-2022 transfer-fee terms for DLMM pool mints.
/// SPL-token mints resolve to `(0, u128::MAX)` without epoch; Token-2022
/// mints are decoded (fail-closed: absent from the map on any failure,
/// and callers skip pools with missing terms — never zero-quoted).
fn resolve_dlmm_t22_terms(
    candidate_rpcs: &[(String, String)],
    decoded_dlmm: &[decode::DecodedLbPair],
) -> BTreeMap<String, (u128, u128)> {
    let mut mint_keys: Vec<String> = Vec::new();
    for pair in decoded_dlmm {
        mint_keys.push(pair.token_x_mint.clone());
        mint_keys.push(pair.token_y_mint.clone());
    }
    mint_keys.sort();
    mint_keys.dedup();
    if mint_keys.is_empty() {
        return BTreeMap::new();
    }
    let accs = fetch_accounts_by_rpc(candidate_rpcs, &mint_keys);
    let has_t22 = accs.iter().any(|a| {
        a.as_ref()
            .is_some_and(|(o, _)| crate::decode::is_token_2022(o))
    });
    let epoch: Option<u64> = if has_t22 {
        candidate_rpcs
            .iter()
            .find_map(|(_, url)| crate::rpc::get_current_epoch(url).ok())
    } else {
        None
    };
    let mut terms: BTreeMap<String, (u128, u128)> = BTreeMap::new();
    for (k, acc_opt) in mint_keys.iter().zip(accs.iter()) {
        let Some((owner, data)) = acc_opt else {
            eprintln!("resolve_dlmm_t22_terms: mint {k} account unavailable; dependent DLMM pools will be skipped");
            continue;
        };
        let resolved = if owner == SPL_TOKEN_PROGRAM {
            Some((0, u128::MAX))
        } else if crate::decode::is_token_2022(owner) {
            epoch.and_then(|ep| crate::decode::mint_transfer_fee_terms(owner, data, ep).ok())
        } else {
            None
        };
        match resolved {
            Some(terms_tuple) => {
                terms.insert(k.clone(), terms_tuple);
            }
            None => {
                eprintln!("resolve_dlmm_t22_terms: fee terms unavailable for mint {k} (epoch={epoch:?}); dependent DLMM pools will be skipped");
            }
        }
    }
    terms
}

/// Build live Meteora DAMM v2 pools with epoch-selected Token-2022 fee
/// terms. Unknown mint owners, unavailable epochs, or malformed extensions
/// exclude the pool; using zero transfer fees would create false quotes.
fn build_damm_live_pools(
    candidate_rpcs: &[(String, String)],
    mut decoded_damm: Vec<decode::DecodedDammV2Pool>,
) -> Vec<LivePool> {
    if decoded_damm.is_empty() {
        return Vec::new();
    }
    let mut mint_keys: Vec<String> = decoded_damm
        .iter()
        .flat_map(|pool| [pool.token_a_mint.clone(), pool.token_b_mint.clone()])
        .collect();
    mint_keys.sort();
    mint_keys.dedup();

    let mint_accounts = fetch_accounts_by_rpc(candidate_rpcs, &mint_keys);
    let has_token_2022 = mint_accounts
        .iter()
        .flatten()
        .any(|(owner, _)| crate::decode::is_token_2022(owner));
    let epoch = if has_token_2022 {
        candidate_rpcs
            .iter()
            .find_map(|(_, url)| crate::rpc::get_current_epoch(url).ok())
    } else {
        None
    };

    let mut terms_by_mint: BTreeMap<String, (u128, u128)> = BTreeMap::new();
    for (mint, account) in mint_keys.iter().zip(mint_accounts.iter()) {
        let Some((owner, data)) = account else {
            continue;
        };
        let terms = if owner == SPL_TOKEN_PROGRAM {
            Some((0, u128::MAX))
        } else if crate::decode::is_token_2022(owner) {
            epoch.and_then(|current_epoch| {
                crate::decode::mint_transfer_fee_terms(owner, data, current_epoch).ok()
            })
        } else {
            None
        };
        if let Some(terms) = terms {
            terms_by_mint.insert(mint.clone(), terms);
        } else {
            eprintln!(
                "build_damm_live_pools: fee terms/owner unavailable for mint {mint} (epoch={epoch:?}); dependent DAMM pools will be skipped"
            );
        }
    }

    let mut out = Vec::new();
    for pool in &mut decoded_damm {
        let (Some(token_a_t22), Some(token_b_t22)) = (
            terms_by_mint.get(&pool.token_a_mint).copied(),
            terms_by_mint.get(&pool.token_b_mint).copied(),
        ) else {
            continue;
        };
        pool.token_a_t22 = token_a_t22;
        pool.token_b_t22 = token_b_t22;
        pool.token_a_t22_fetched = true;
        pool.token_b_t22_fetched = true;
        out.push(LivePool::DammV2 { pool: pool.clone() });
    }
    out
}

/// Build live Raydium AMM v4 pools: decoded AmmInfo + vault balances.
/// Pools whose decoded mints fail sanity (in decode) are skipped upstream.
fn build_ammv4_live_pools(
    candidate_rpcs: &[(String, String)],
    decoded_amm4: Vec<raydium::DecodedRaydiumAmmV4Pool>,
) -> Vec<LivePool> {
    if decoded_amm4.is_empty() {
        return Vec::new();
    }
    let mut vault_keys: Vec<String> = Vec::new();
    for pool in &decoded_amm4 {
        vault_keys.push(pool.coin_vault.clone());
        vault_keys.push(pool.pc_vault.clone());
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
    for pool in decoded_amm4 {
        if let (Some(vc), Some(vp)) = (amounts.get(&pool.coin_vault), amounts.get(&pool.pc_vault)) {
            out.push(LivePool::RaydiumAmmV4 {
                vault_coin_raw: *vc,
                vault_pc_raw: *vp,
                pool,
            });
        }
    }
    out
}

/// Build live PumpSwap pools: decoded Pool + vault balances + resolved fees
/// (FeeProgram tiers/flat when the fee-config account exists, else
/// GlobalConfig bps — mirroring SDK `computeFeesBps`) + epoch T22 terms per
/// mint. Fail-closed: any missing vault/config/mint/terms skips the pool.
/// Fetched accounts are recorded into the snapshot tracker when the batch
/// is single-slot (same pattern as CLMM config fetches).
fn build_pump_live_pools(
    candidate_rpcs: &[(String, String)],
    decoded: Vec<raydium::DecodedPumpPool>,
    mut market_snapshot: Option<&mut MarketSnapshot>,
) -> Vec<LivePool> {
    if decoded.is_empty() {
        return Vec::new();
    }
    let global_addr = raydium::pump_global_config_pda().unwrap_or_default();
    let fee_addr = raydium::pump_fee_config_pda().unwrap_or_default();
    let mut keys: Vec<String> = vec![global_addr.clone(), fee_addr.clone()];
    for p in &decoded {
        keys.push(p.pool_base_token_account.clone());
        keys.push(p.pool_quote_token_account.clone());
        keys.push(p.base_mint.clone());
        keys.push(p.quote_mint.clone());
    }
    keys.sort();
    keys.dedup();
    // One synchronized batch fetch (recorded when single-slot).
    let mut acc_map: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
    let mut fetched_any = false;
    for (lbl, url) in candidate_rpcs {
        if let Ok((accs, min_slot, max_slot)) =
            get_multiple_accounts_batched_single_rpc(url, &keys, "confirmed", 100)
        {
            let synchronized = min_slot == max_slot;
            for (k, acc_opt) in keys.iter().zip(accs.iter()) {
                if let Some((owner, data)) = acc_opt {
                    if synchronized {
                        if let Some(snap) = market_snapshot.as_mut() {
                            snap.record_account(
                                k,
                                max_slot,
                                owner,
                                data.len(),
                                &format!("http:{lbl}"),
                            );
                        }
                    }
                    acc_map.insert(k.clone(), (owner.clone(), data.clone()));
                }
            }
            fetched_any = true;
            break;
        }
    }
    if !fetched_any {
        return Vec::new();
    }
    let Some((_, global_data)) = acc_map.get(&global_addr) else {
        return Vec::new();
    };
    let Ok(global) = raydium::decode_pump_global_config(global_data) else {
        return Vec::new();
    };
    // Fee-config account present-but-undecodable => fail closed for all pools
    // (on-chain program would use its tiers; quoting global bps could diverge).
    let fee_config = match acc_map.get(&fee_addr) {
        Some((_, fdata)) => match raydium::decode_pump_fee_config(fdata) {
            Ok(fc) => Some(fc),
            Err(_) => return Vec::new(),
        },
        None => None,
    };
    let recipient = global
        .protocol_fee_recipients
        .iter()
        .find(|r| r.as_str() != "11111111111111111111111111111111")
        .cloned();
    let Some(recipient) = recipient else {
        return Vec::new();
    };
    // Epoch only needed when a T22 mint is present (mirror DAMM builder).
    let has_t22 = decoded.iter().any(|p| {
        [acc_map.get(&p.base_mint), acc_map.get(&p.quote_mint)]
            .iter()
            .flatten()
            .any(|(owner, _)| crate::decode::is_token_2022(owner))
    });
    let epoch = if has_t22 {
        candidate_rpcs
            .iter()
            .find_map(|(_, url)| crate::rpc::get_current_epoch(url).ok())
    } else {
        None
    };
    let terms_for = |mint: &str| -> Option<(u128, u128)> {
        let (owner, data) = acc_map.get(mint)?;
        if owner == SPL_TOKEN_PROGRAM {
            Some((0, u128::MAX))
        } else if crate::decode::is_token_2022(owner) {
            epoch.and_then(|e| crate::decode::mint_transfer_fee_terms(owner, data, e).ok())
        } else {
            None
        }
    };
    let amount_of = |key: &str| -> Option<u128> {
        acc_map
            .get(key)
            .and_then(|(_, d)| raydium::decode_token_account_amount(d).ok())
    };
    let mut out = Vec::new();
    for pool in decoded {
        let (Some(vault_base_raw), Some(vault_quote_raw)) = (
            amount_of(&pool.pool_base_token_account),
            amount_of(&pool.pool_quote_token_account),
        ) else {
            continue;
        };
        let (Some(token_base_t22), Some(token_quote_t22)) =
            (terms_for(&pool.base_mint), terms_for(&pool.quote_mint))
        else {
            continue;
        };
        let base_supply = acc_map
            .get(&pool.base_mint)
            .and_then(|(_, d)| {
                d.get(36..44)
                    .map(|b| u64::from_le_bytes(b.try_into().expect("mint supply slice")))
            })
            .unwrap_or(0);
        let market_cap = vault_quote_raw
            .checked_mul(u128::from(base_supply))
            .and_then(|n| n.checked_div(vault_base_raw))
            .unwrap_or(0);
        let is_pump_pool = raydium::pump_pool_authority_pda(&pool.base_mint)
            .map(|pda| pda == pool.creator)
            .unwrap_or(false);
        let mut fees = match &fee_config {
            Some(fc) => raydium::pump_select_fees(fc, is_pump_pool, market_cap),
            None => raydium::PumpFees {
                lp_fee_bps: global.lp_fee_bps,
                protocol_fee_bps: global.protocol_fee_bps,
                creator_fee_bps: global.coin_creator_fee_bps,
            },
        };
        if pool.coin_creator == "11111111111111111111111111111111" {
            fees.creator_fee_bps = 0;
        }
        out.push(LivePool::PumpSwap {
            pool,
            vault_base_raw,
            vault_quote_raw,
            fees,
            token_base_t22,
            token_quote_t22,
            global_config: global_addr.clone(),
            fee_config: fee_addr.clone(),
            protocol_fee_recipient: recipient.clone(),
        });
    }
    out
}

/// Fresh single-source batch fetch of live pools (+ directional BinArrays for
/// DLMM, trade-fee config for Raydium CLMM), recording accounts into the
/// snapshot tracker when the batch shares one slot. Used for DW-B trigger /
/// detection requotes so a positive result always rests on a slot-consistent
/// snapshot. Returns decoded pools keyed by address (failures absent).
/// Allocate a bounded BinArray window so pool accounts, BitmapExtensions, and
/// every selected DLMM BinArray fit in one atomic `getMultipleAccounts` call.
/// `None` means even one active BinArray per DLMM pool cannot fit safely.
fn dlmm_route_array_budget(
    total_pool_count: usize,
    dlmm_pool_count: usize,
    extension_count: usize,
) -> Option<(i64, usize)> {
    const RPC_ACCOUNT_LIMIT: usize = 100;
    const MAX_CONTIGUOUS_WINDOW: usize = 5;
    if dlmm_pool_count == 0 {
        return Some((0, 0));
    }
    let non_dlmm_pool_count = total_pool_count.checked_sub(dlmm_pool_count)?;
    // Pool and BitmapExtension accounts are already counted above.
    // Reserve DLMM's additional 2 mints + 2 vaults + oracle, and a
    // conservative 8-account dependency allowance for each other venue.
    let dlmm_fixed = dlmm_pool_count.checked_mul(5)?;
    let other_fixed = non_dlmm_pool_count.checked_mul(8)?;
    let fixed_accounts = total_pool_count
        .checked_add(extension_count)?
        .checked_add(dlmm_fixed)?
        .checked_add(other_fixed)?;
    let available = RPC_ACCOUNT_LIMIT.checked_sub(fixed_accounts)?;
    let per_pool_budget = available / dlmm_pool_count;
    if per_pool_budget == 0 {
        return None;
    }
    let window = ((per_pool_budget.saturating_sub(1)) / 2).min(MAX_CONTIGUOUS_WINDOW);
    let contiguous_count = window.checked_mul(2)?.checked_add(1)?;
    let per_direction_cap = per_pool_budget.saturating_sub(contiguous_count) / 2;
    let total_selected = dlmm_pool_count
        .checked_mul(contiguous_count.checked_add(per_direction_cap.checked_mul(2)?)?)?;
    if fixed_accounts.checked_add(total_selected)? > RPC_ACCOUNT_LIMIT {
        return None;
    }
    Some((i64::try_from(window).ok()?, per_direction_cap))
}
fn fetch_live_pools_fresh(
    candidate_rpcs: &[(String, String)],
    pool_addrs: &[String],
    usage_inputs: &BTreeMap<String, Vec<String>>,
    market_snapshot: &mut MarketSnapshot,
    clear_warmup_observations: bool,
) -> BTreeMap<String, LivePool> {
    let mut out: BTreeMap<String, LivePool> = BTreeMap::new();
    if pool_addrs.is_empty() {
        return out;
    }
    // Fetch LbPairs and their possible BitmapExtension PDAs in one RPC
    // response. Separate sequential reads cannot guarantee exact slot equality.
    let extension_pdas: Vec<Option<String>> = pool_addrs
        .iter()
        .map(|address| decode::derive_bitmap_extension_pda(address).ok())
        .collect();
    let extension_keys: Vec<String> = extension_pdas.iter().filter_map(Clone::clone).collect();
    let mut combined_keys = pool_addrs.to_vec();
    combined_keys.extend(extension_keys.iter().cloned());

    let mut fetched: Option<FreshPoolSnapshot> = None;
    for (lbl, url) in candidate_rpcs {
        match get_multiple_accounts_batched_single_rpc(url, &combined_keys, "confirmed", 100) {
            Ok((accounts, min_s, max_s)) if accounts.len() == combined_keys.len() => {
                let (pool_accounts, extension_accounts) = accounts.split_at(pool_addrs.len());
                let mut extension_accounts_by_pool = vec![None; pool_addrs.len()];
                let mut extension_offset = 0usize;
                for (pool_index, extension_pda) in extension_pdas.iter().enumerate() {
                    if extension_pda.is_some() {
                        extension_accounts_by_pool[pool_index] =
                            extension_accounts.get(extension_offset).cloned().flatten();
                        extension_offset += 1;
                    }
                }
                fetched = Some(FreshPoolSnapshot {
                    pool_accounts: pool_accounts.to_vec(),
                    extension_accounts_by_pool,
                    min_slot: min_s,
                    max_slot: max_s,
                    rpc_label: lbl.clone(),
                });
                break;
            }
            Ok((accounts, min_s, max_s)) => {
                eprintln!(
                    "fresh pool snapshot incomplete from {lbl}: {} of {} accounts at slots {min_s}..{max_s}",
                    accounts.len(),
                    combined_keys.len()
                );
            }
            Err(error) => {
                eprintln!("fresh pool snapshot RPC failed from {lbl}: {error}");
            }
        }
    }
    let Some(FreshPoolSnapshot {
        pool_accounts: pool_accs,
        extension_accounts_by_pool,
        min_slot: pools_min_slot,
        max_slot: pools_slot,
        rpc_label: pools_lbl,
    }) = fetched
    else {
        return out;
    };
    let mut decoded_dlmm: Vec<decode::DecodedLbPair> = Vec::new();
    let mut decoded_damm: Vec<decode::DecodedDammV2Pool> = Vec::new();
    let mut decoded_clmm: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
    let mut decoded_cpmm: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
    let mut decoded_amm4: Vec<raydium::DecodedRaydiumAmmV4Pool> = Vec::new();
    let mut decoded_pump: Vec<raydium::DecodedPumpPool> = Vec::new();
    let mut batch_ba_keys: Vec<String> = Vec::new();
    let mut batch_ba_map: Vec<usize> = Vec::new();
    let mut batch_ba_indices: Vec<i64> = Vec::new();
    let route_dlmm_count = pool_accs
        .iter()
        .filter(|account| {
            account
                .as_ref()
                .is_some_and(|(owner, _)| owner == METEORA_DLMM_PROGRAM)
        })
        .count();
    let Some((bin_window, per_direction_cap)) =
        dlmm_route_array_budget(pool_addrs.len(), route_dlmm_count, route_dlmm_count)
    else {
        eprintln!("fresh DLMM route rejected: {} pools / {} DLMM pools cannot fit the 100-account atomic snapshot", pool_addrs.len(), route_dlmm_count);
        return out;
    };
    for (pool_index, (addr, acc_opt)) in pool_addrs.iter().zip(pool_accs.iter()).enumerate() {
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
                if let Ok(mut pair) = decode_lb_pair(addr, data) {
                    let pidx = decoded_dlmm.len();
                    let center = bin_array_index(pair.params.active_id);
                    let mut populated = pair.populated_bin_array_indices.clone();
                    // The BitmapExtension was fetched in the same getMultipleAccounts
                    // response as this LbPair, so both are from one context slot
                    // and one RPC provider. Never issue a second request here.
                    if pools_min_slot == pools_slot {
                        if let Some(ext_pda) =
                            extension_pdas.get(pool_index).and_then(Option::as_ref)
                        {
                            match extension_accounts_by_pool.get(pool_index) {
                                Some(Some((ext_owner, ext_data)))
                                    if ext_owner == METEORA_DLMM_PROGRAM =>
                                {
                                    market_snapshot.record_account(
                                        ext_pda,
                                        pools_slot,
                                        ext_owner,
                                        ext_data.len(),
                                        &format!("http:{pools_lbl}"),
                                    );
                                    match decode::decode_bitmap_extension_indices_for_pair(
                                        &pair.address,
                                        ext_data,
                                    ) {
                                        Ok(ext_indices) => {
                                            populated.extend(ext_indices);
                                            populated.sort_unstable();
                                            populated.dedup();
                                            pair.populated_bin_array_indices = populated.clone();
                                            pair.bitmap_extension_loaded = true;
                                        }
                                        Err(error) => {
                                            eprintln!(
                                                "fresh pool snapshot: BitmapExtension decode failed for {}: {error}",
                                                pair.address
                                            );
                                            continue;
                                        }
                                    }
                                }
                                Some(Some((ext_owner, _))) => {
                                    eprintln!(
                                        "fresh pool snapshot: BitmapExtension wrong owner for {} owner={ext_owner}",
                                        pair.address
                                    );
                                    continue;
                                }
                                Some(None) => {
                                    // Confirmed null is a complete observation: the
                                    // inline bitmap is the whole account-backed range.
                                    market_snapshot.record_absent_account(
                                        ext_pda,
                                        pools_slot,
                                        &format!("http:{pools_lbl}"),
                                    );
                                    pair.bitmap_extension_loaded = true;
                                }
                                None => {}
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
                    // Keep every route dependency inside one RPC response. A large
                    // fixed per-direction cap split this fetch across slots and made
                    // the route snapshot permanently ineligible. Expand only within
                    // the remaining 100-account budget; missing populated arrays fail closed.
                    let selected_indices = directional_bin_array_indices(
                        center,
                        &populated,
                        &dirs,
                        bin_window,
                        per_direction_cap,
                    );
                    eprintln!(
                        "fresh DLMM warmup {}: active_id={} active_array={} dirs={dirs:?} bitmap_arrays={} selected_arrays={}",
                        pair.address,
                        pair.params.active_id,
                        center,
                        populated.len(),
                        selected_indices.len()
                    );
                    for idx in selected_indices {
                        if let Ok(pda) = derive_bin_array_pda(&pair.address, idx) {
                            batch_ba_keys.push(pda);
                            batch_ba_map.push(pidx);
                            batch_ba_indices.push(idx);
                        }
                    }
                    decoded_dlmm.push(pair);
                }
            } else if owner == METEORA_DAMM_V2_PROGRAM {
                if let Ok(pool) = decode_damm_v2_pool(addr, data) {
                    decoded_damm.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_clmm_pool(addr, data) {
                    decoded_clmm.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_cpmm_pool(addr, data) {
                    decoded_cpmm.push(pool);
                }
            } else if owner == raydium::RAYDIUM_AMM_V4_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_amm_v4_pool(addr, data) {
                    decoded_amm4.push(pool);
                }
            } else if owner == raydium::PUMP_SWAP_PROGRAM {
                if let Ok(pool) = raydium::decode_pump_pool(addr, data) {
                    decoded_pump.push(pool);
                }
            }
        }
    }
    // CLMM quote dependencies (AmmConfig, token mints and tick arrays) are
    // decoded from the final route-scoped account response below. Do not make
    // separate warm-up RPCs for those same accounts: they add latency and can
    // produce a mixed-slot adapter. This placeholder cannot quote successfully
    // unless the final response rebuild replaces it.
    for pool in decoded_clmm {
        let address = pool.address.clone();
        out.insert(
            address,
            LivePool::RaydiumClmm {
                pool,
                trade_fee_rate_1e6: u32::MAX,
                token_0_t22: (0, 0),
                token_1_t22: (0, 0),
                ticks: Vec::new(),
                ticks_complete: false,
            },
        );
    }
    for lp in build_damm_live_pools(candidate_rpcs, decoded_damm.clone()) {
        out.insert(lp.address().to_string(), lp);
    }
    for lp in build_cpmm_live_pools(candidate_rpcs, decoded_cpmm) {
        out.insert(lp.address().to_string(), lp);
    }
    for lp in build_ammv4_live_pools(candidate_rpcs, decoded_amm4) {
        out.insert(lp.address().to_string(), lp);
    }
    for lp in build_pump_live_pools(candidate_rpcs, decoded_pump, Some(market_snapshot)) {
        out.insert(lp.address().to_string(), lp);
    }
    let mut bins_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
    let mut prices_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
    let mut loaded_ba_addresses = vec![Vec::<String>::new(); decoded_dlmm.len()];
    // BinArrays are fetched exactly once, together with the pools, bitmap
    // extensions, mints and auxiliary quote dependencies in final_snapshot_keys.
    let mut atomic_dlmm_snapshot_accepted = false;
    let mut final_mint_t22_terms = BTreeMap::<String, (u128, u128)>::new();
    // Final route-scoped snapshot: pool accounts, BitmapExtensions, selected
    // BinArrays, and both token mint accounts must fit in ONE getMultipleAccounts
    // response from ONE RPC provider. Earlier reads are discovery/warm-up only.
    if !pool_addrs.is_empty() {
        let mut dlmm_pool_indices = Vec::with_capacity(decoded_dlmm.len());
        let mut mapping_complete = true;
        for pair in &decoded_dlmm {
            match pool_addrs
                .iter()
                .position(|address| address == &pair.address)
            {
                Some(index) => dlmm_pool_indices.push(index),
                None => {
                    mapping_complete = false;
                    eprintln!(
                        "fresh atomic DLMM snapshot cannot map pool {}",
                        pair.address
                    );
                }
            }
        }
        let final_extension_keys: Vec<String> = dlmm_pool_indices
            .iter()
            .filter_map(|&pool_index| extension_pdas.get(pool_index).cloned().flatten())
            .collect();
        if final_extension_keys.len() != decoded_dlmm.len() {
            mapping_complete = false;
            eprintln!("fresh atomic DLMM snapshot has an invalid BitmapExtension PDA mapping");
        }
        // DLMM pools are inserted into `out` only after this final snapshot,
        // so their mint dependencies must be added explicitly here.
        let mut final_mint_keys: Vec<String> = decoded_dlmm
            .iter()
            .flat_map(|pair| [pair.token_x_mint.clone(), pair.token_y_mint.clone()])
            .chain(out.values().flat_map(|pool| match pool {
                LivePool::Dlmm { pair, .. } => {
                    vec![pair.token_x_mint.clone(), pair.token_y_mint.clone()]
                }
                LivePool::DammV2 { pool } => {
                    vec![pool.token_a_mint.clone(), pool.token_b_mint.clone()]
                }
                LivePool::RaydiumClmm { pool, .. } => {
                    vec![pool.token_mint_0.clone(), pool.token_mint_1.clone()]
                }
                LivePool::RaydiumCpmm { pool, .. } => {
                    vec![pool.token_0_mint.clone(), pool.token_1_mint.clone()]
                }
                LivePool::RaydiumAmmV4 { pool, .. } => {
                    vec![pool.coin_mint.clone(), pool.pc_mint.clone()]
                }
                LivePool::PumpSwap { pool, .. } => {
                    vec![pool.base_mint.clone(), pool.quote_mint.clone()]
                }
            }))
            .collect();
        final_mint_keys.sort();
        final_mint_keys.dedup();
        let mut final_auxiliary_keys: Vec<String> = out
            .values()
            .flat_map(LivePool::required_accounts)
            .filter(|key| {
                !pool_addrs.contains(key)
                    && !final_extension_keys.contains(key)
                    && !batch_ba_keys.contains(key)
                    && !final_mint_keys.contains(key)
            })
            .collect();
        // DLMM reserve vaults and oracle are quote-state dependencies too.
        for pair in &decoded_dlmm {
            final_auxiliary_keys.extend([
                pair.reserve_x.clone(),
                pair.reserve_y.clone(),
                pair.oracle.clone(),
            ]);
        }
        // Raydium CLMM tick arrays are quote inputs even though they are not
        // represented by LivePool::required_accounts yet. Fetch the five-array
        // neighborhood around the warm-up tick in the final route response.
        for live_pool in out.values() {
            if let LivePool::RaydiumClmm { pool, .. } = live_pool {
                let span = 60i32.saturating_mul(i32::from(pool.tick_spacing.max(1)));
                let start = raydium::tick_array_start_index(pool.tick_current, pool.tick_spacing);
                for offset in -2i32..=2 {
                    let array_start = start.saturating_add(offset.saturating_mul(span));
                    if let Ok(pda) = raydium::derive_tick_array_pda(&pool.address, array_start) {
                        final_auxiliary_keys.push(pda);
                    }
                }
            }
        }
        final_auxiliary_keys.sort();
        final_auxiliary_keys.dedup();
        let final_snapshot_keys = match build_route_snapshot_keys(
            pool_addrs,
            &final_extension_keys,
            &batch_ba_keys,
            &final_mint_keys,
            &final_auxiliary_keys,
        ) {
            Ok(keys) => keys,
            Err(error) => {
                mapping_complete = false;
                eprintln!("fresh atomic route snapshot rejected: {error}");
                Vec::new()
            }
        };

        if !mapping_complete {
            eprintln!("fresh atomic DLMM route snapshot rejected: dependency mapping incomplete");
        } else if final_snapshot_keys.len() <= 100 {
            if let Some((_, final_snapshot_url)) =
                candidate_rpcs.iter().find(|(label, _)| label == &pools_lbl)
            {
                match get_multiple_accounts_batched_single_rpc(final_snapshot_url, &final_snapshot_keys, "confirmed", 100) {
                    Ok((final_accounts, final_min_slot, final_max_slot))
                        if final_accounts.len() == final_snapshot_keys.len() && final_min_slot == final_max_slot =>
                    {
                        let pool_count = pool_addrs.len();
                        let extension_count = final_extension_keys.len();
                        let (final_pool_accounts, after_pools) = final_accounts.split_at(pool_count);
                        let (final_extension_accounts, after_extensions) = after_pools.split_at(extension_count);
                        let (final_bin_array_accounts, after_bin_arrays) =
                            after_extensions.split_at(batch_ba_keys.len());
                        let (final_mint_accounts, final_auxiliary_accounts) =
                            after_bin_arrays.split_at(final_mint_keys.len());

                        // Mint bytes and transfer-fee terms are quote inputs. Decode
                        // both classic SPL and Token-2022 from this exact final response.
                        let has_final_token_2022 = final_mint_accounts.iter().flatten()
                            .any(|(owner, _)| crate::decode::is_token_2022(owner));
                        let final_epoch = if has_final_token_2022 {
                            crate::rpc::get_current_epoch(final_snapshot_url).ok()
                        } else {
                            None
                        };
                        let mut final_mint_data_complete = true;
                        for (mint, account) in final_mint_keys.iter().zip(final_mint_accounts.iter()) {
                            let terms = match account {
                                Some((owner, _)) if owner == SPL_TOKEN_PROGRAM => Some((0, u128::MAX)),
                                Some((owner, data)) if crate::decode::is_token_2022(owner) => {
                                    final_epoch.and_then(|epoch| {
                                        crate::decode::mint_transfer_fee_terms(owner, data, epoch).ok()
                                    })
                                }
                                Some((owner, _)) => {
                                    eprintln!("fresh atomic route snapshot unsupported mint owner for {mint}: {owner}");
                                    None
                                }
                                None => {
                                    eprintln!("fresh atomic route snapshot missing mint account {mint}");
                                    None
                                }
                            };
                            if let (Some((owner, data)), Some(terms)) = (account.as_ref(), terms) {
                                market_snapshot.record_account(
                                    mint,
                                    final_max_slot,
                                    owner,
                                    data.len(),
                                    &format!("http:{pools_lbl}"),
                                );
                                final_mint_t22_terms.insert(mint.clone(), terms);
                            } else {
                                final_mint_data_complete = false;
                                if account.is_some() {
                                    eprintln!("fresh atomic route snapshot could not decode transfer-fee terms for mint {mint} (epoch={final_epoch:?})");
                                }
                            }
                        }
                        let mut final_auxiliary_data_complete = true;
                        let mut final_auxiliary_map: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
                        for (address, account) in final_auxiliary_keys.iter().zip(final_auxiliary_accounts.iter()) {
                            match account {
                                Some((owner, data)) => {
                                    market_snapshot.record_account(
                                        address,
                                        final_max_slot,
                                        owner,
                                        data.len(),
                                        &format!("http:{pools_lbl}"),
                                    );
                                    final_auxiliary_map.insert(address.clone(), (owner.clone(), data.clone()));
                                }
                                None => {
                                    final_auxiliary_data_complete = false;
                                    eprintln!("fresh atomic route snapshot missing auxiliary account {address}");
                                }
                            }
                        }

                        // The pool/bitmap state used to select BinArrays must not
                        // change between dependency discovery and this final batch.
                        // If it changes, retry on the next scan rather than quoting
                        // against a mixture of old dependencies and new pool state.
                        let mut final_pool_data_complete = true;
                        for (index, (address, final_account)) in pool_addrs.iter().zip(final_pool_accounts.iter()).enumerate() {
                            match (pool_accs.get(index).and_then(Option::as_ref), final_account.as_ref()) {
                                (Some((old_owner, _)), Some((new_owner, new_data))) if old_owner == new_owner => {
                                    // Pool state is intentionally allowed to advance between
                                    // warm-up and final read: the final response is authoritative.
                                    // Rebuild DAMM v2 from the final bytes; DLMM is rebuilt below
                                    // together with its final BinArrays. Other venues stay gated.
                                    if new_owner == METEORA_DAMM_V2_PROGRAM {
                                        let previous = out.get(address).cloned();
                                        match (previous, decode_damm_v2_pool(address, new_data)) {
                                            (Some(LivePool::DammV2 { pool: previous }), Ok(mut fresh))
                                                if fresh.token_a_mint == previous.token_a_mint
                                                    && fresh.token_b_mint == previous.token_b_mint =>
                                            {
                                                fresh.token_a_t22 = previous.token_a_t22;
                                                fresh.token_b_t22 = previous.token_b_t22;
                                                fresh.token_a_t22_fetched = previous.token_a_t22_fetched;
                                                fresh.token_b_t22_fetched = previous.token_b_t22_fetched;
                                                out.insert(address.clone(), LivePool::DammV2 { pool: fresh });
                                            }
                                            _ => {
                                                final_pool_data_complete = false;
                                                eprintln!("fresh atomic DAMM v2 pool could not be rebuilt from final account bytes: {address}");
                                            }
                                        }
                                    } else if new_owner == raydium::RAYDIUM_CLMM_PROGRAM {
                                        let previous = out.get(address).cloned();
                                        let rebuilt = (|| -> Result<LivePool, String> {
                                            let previous = previous.ok_or_else(|| "warm-up CLMM pool missing".to_string())?;
                                            let LivePool::RaydiumClmm {
                                                pool: previous_pool,
                                                ..
                                            } = previous else {
                                                return Err("warm-up pool adapter is not Raydium CLMM".to_string());
                                            };
                                            let fresh_pool = raydium::decode_raydium_clmm_pool(address, new_data)
                                                .map_err(|error| format!("final PoolState decode: {error}"))?;
                                            if fresh_pool.token_mint_0 != previous_pool.token_mint_0
                                                || fresh_pool.token_mint_1 != previous_pool.token_mint_1
                                            {
                                                return Err("final PoolState changed token mint identity".to_string());
                                            }
                                            let (config_owner, config_data) = final_auxiliary_map
                                                .get(&fresh_pool.amm_config)
                                                .ok_or_else(|| format!("final AmmConfig {} missing", fresh_pool.amm_config))?;
                                            if config_owner != raydium::RAYDIUM_CLMM_PROGRAM {
                                                return Err(format!("AmmConfig owner mismatch: {config_owner}"));
                                            }
                                            let trade_fee_rate_1e6 = raydium::decode_raydium_clmm_trade_fee_rate(config_data)
                                                .map_err(|error| format!("final AmmConfig decode: {error}"))?;
                                            let token_0_t22 = final_mint_t22_terms
                                                .get(&fresh_pool.token_mint_0)
                                                .copied()
                                                .ok_or_else(|| format!("final mint terms missing for {}", fresh_pool.token_mint_0))?;
                                            let token_1_t22 = final_mint_t22_terms
                                                .get(&fresh_pool.token_mint_1)
                                                .copied()
                                                .ok_or_else(|| format!("final mint terms missing for {}", fresh_pool.token_mint_1))?;
                                            let span = 60i32.saturating_mul(i32::from(fresh_pool.tick_spacing.max(1)));
                                            let start = raydium::tick_array_start_index(fresh_pool.tick_current, fresh_pool.tick_spacing);
                                            let mut ticks = Vec::new();
                                            let mut active_array_present = false;
                                            for offset in -2i32..=2 {
                                                let array_start = start.saturating_add(offset.saturating_mul(span));
                                                let pda = raydium::derive_tick_array_pda(&fresh_pool.address, array_start)
                                                    .map_err(|error| format!("tick-array PDA {array_start}: {error}"))?;
                                                let Some((owner, array_data)) = final_auxiliary_map.get(&pda) else {
                                                    continue;
                                                };
                                                if owner != raydium::RAYDIUM_CLMM_PROGRAM {
                                                    return Err(format!("tick-array owner mismatch for {pda}: {owner}"));
                                                }
                                                if array_start == start { active_array_present = true; }
                                                let decoded = raydium::decode_tick_array_boundaries(array_data)
                                                    .map_err(|error| format!("tick-array decode {pda}: {error}"))?;
                                                for tick in decoded {
                                                    let sqrt_price_x64 = raydium::sqrt_price_x64_at_tick(tick.tick_index)
                                                        .map_err(|error| format!("tick sqrt price {}: {error}", tick.tick_index))?;
                                                    if sqrt_price_x64 > 0 {
                                                        ticks.push(arbitrage_lab::venues::ClmmTickBoundary {
                                                            tick_index: tick.tick_index,
                                                            sqrt_price_x64,
                                                            liquidity_net: tick.liquidity_net,
                                                            limit_orders_unfilled_raw: u128::from(tick.orders_amount)
                                                                .saturating_add(u128::from(tick.part_filled_orders_remaining)),
                                                        });
                                                    }
                                                }
                                            }
                                            if !active_array_present {
                                                return Err(format!("active tick array {start} not present in final response"));
                                            }
                                            ticks.sort_by_key(|tick| tick.tick_index);
                                            ticks.dedup_by_key(|tick| tick.tick_index);
                                            Ok(LivePool::RaydiumClmm {
                                                pool: fresh_pool,
                                                trade_fee_rate_1e6,
                                                token_0_t22,
                                                token_1_t22,
                                                ticks,
                                                // The five-array window is bounded; the exact quote
                                                // rejects if it needs liquidity beyond loaded ticks.
                                                ticks_complete: false,
                                            })
                                        })();
                                        match rebuilt {
                                            Ok(fresh) => { out.insert(address.clone(), fresh); }
                                            Err(error) => {
                                                final_pool_data_complete = false;
                                                eprintln!("fresh atomic Raydium CLMM rebuild failed for {address}: {error}");
                                            }
                                        }
                                    }
                                }
                                (Some(_), Some(_)) => {
                                    final_pool_data_complete = false;
                                    eprintln!("fresh atomic route pool owner changed during dependency discovery: {address}");
                                }
                                _ => {
                                    final_pool_data_complete = false;
                                    eprintln!("fresh atomic route pool missing from initial/final snapshot: {address}");
                                }
                            }
                        }

                        let mut final_pairs = decoded_dlmm.clone();
                        for (dlmm_index, original_pair) in decoded_dlmm.iter().enumerate() {
                            let pool_index = dlmm_pool_indices[dlmm_index];
                            let address = &original_pair.address;
                            let Some((owner, data)) = final_pool_accounts.get(pool_index).and_then(Option::as_ref) else {
                                final_pool_data_complete = false;
                                continue;
                            };
                            if owner != METEORA_DLMM_PROGRAM {
                                final_pool_data_complete = false;
                                eprintln!("fresh atomic LbPair wrong owner for {address}: {owner}");
                                continue;
                            }

                            let initial_extension = extension_accounts_by_pool.get(pool_index).cloned().flatten();
                            let final_extension = final_extension_accounts.get(dlmm_index).cloned().flatten();
                            if initial_extension != final_extension {
                                final_pool_data_complete = false;
                                eprintln!("fresh atomic BitmapExtension changed during dependency discovery: {address}");
                            }
                            match decode_lb_pair(address, data) {
                                Ok(mut pair) => {
                                    match final_extension.as_ref() {
                                        Some((extension_owner, extension_data)) if extension_owner == METEORA_DLMM_PROGRAM => {
                                            match decode::decode_bitmap_extension_indices_for_pair(address, extension_data) {
                                                Ok(extension_indices) => {
                                                    pair.populated_bin_array_indices.extend(extension_indices);
                                                    pair.populated_bin_array_indices.sort_unstable();
                                                    pair.populated_bin_array_indices.dedup();
                                                    pair.bitmap_extension_loaded = true;
                                                }
                                                Err(error) => {
                                                    final_pool_data_complete = false;
                                                    eprintln!("fresh atomic BitmapExtension decode failed for {address}: {error}");
                                                }
                                            }
                                        }
                                        Some((extension_owner, _)) => {
                                            final_pool_data_complete = false;
                                            eprintln!("fresh atomic BitmapExtension wrong owner for {address}: {extension_owner}");
                                        }
                                        None => {}
                                    }
                                    let active_array = bin_array_index(pair.params.active_id);
                                    if decode::needs_bitmap_extension(active_array) && !pair.bitmap_extension_loaded {
                                        final_pool_data_complete = false;
                                        eprintln!("fresh atomic snapshot lacks BitmapExtension coverage for {address} active_array={active_array}");
                                    }
                                    final_pairs[dlmm_index] = pair;
                                }
                                Err(error) => {
                                    final_pool_data_complete = false;
                                    eprintln!("fresh atomic LbPair decode failed for {address}: {error}");
                                }
                            }
                        }

                        let mut final_bins = vec![BTreeMap::new(); decoded_dlmm.len()];
                        let mut final_prices = vec![BTreeMap::new(); decoded_dlmm.len()];
                        let mut final_loaded_addresses = vec![Vec::<String>::new(); decoded_dlmm.len()];
                        let mut final_bin_data_complete = true;
                        for (index, account) in final_bin_array_accounts.iter().enumerate() {
                            let Some(&dlmm_index) = batch_ba_map.get(index) else {
                                final_bin_data_complete = false;
                                continue;
                            };
                            let Some(&array_index) = batch_ba_indices.get(index) else {
                                final_bin_data_complete = false;
                                continue;
                            };
                            match account {
                                Some((owner, data)) if owner == METEORA_DLMM_PROGRAM => {
                                    if let Some(pair) = final_pairs.get(dlmm_index) {
                                        match decode::decode_bin_array_for_pair(&pair.address, data, &mut final_bins[dlmm_index], &mut final_prices[dlmm_index]) {
                                            Ok(_) => final_loaded_addresses[dlmm_index].push(batch_ba_keys[index].clone()),
                                            Err(error) => {
                                                final_bin_data_complete = false;
                                                eprintln!("fresh atomic DLMM BinArray decode failed pool={} array_index={}: {error}", pair.address, array_index);
                                            }
                                        }
                                    } else {
                                        final_bin_data_complete = false;
                                    }
                                }
                                Some((owner, _)) => {
                                    final_bin_data_complete = false;
                                    eprintln!("fresh atomic DLMM BinArray wrong owner pda={} owner={owner}", batch_ba_keys[index]);
                                }
                                None => {
                                    if final_pairs.get(dlmm_index).is_some_and(|pair| pair.populated_bin_array_indices.contains(&array_index)) {
                                        final_bin_data_complete = false;
                                        eprintln!("fresh atomic DLMM snapshot missing populated BinArray pool={} index={}", final_pairs[dlmm_index].address, array_index);
                                    }
                                }
                            }
                        }

                        // A route may never quote without the active BinArray itself.
                        for (dlmm_index, pair) in final_pairs.iter().enumerate() {
                            let active_array = bin_array_index(pair.params.active_id);
                            let requested = batch_ba_map.iter().zip(batch_ba_indices.iter()).any(|(&pool_index, &array_index)| pool_index == dlmm_index && array_index == active_array);
                            if !requested || !final_bins[dlmm_index].contains_key(&pair.params.active_id) {
                                final_bin_data_complete = false;
                                eprintln!("fresh atomic DLMM snapshot lacks active bin {} / array {} for {}", pair.params.active_id, active_array, pair.address);
                            }
                        }

                        if final_pool_data_complete && final_bin_data_complete && final_mint_data_complete && final_auxiliary_data_complete {
                            if clear_warmup_observations {
                                // Route eligibility must use only this exact final
                                // one-request response, never mixed warm-up slot versions.
                                market_snapshot.clear_accounts();
                            }
                            let final_slot = final_max_slot;
                            let final_source = format!("http:{pools_lbl}");
                            for (address, account) in pool_addrs.iter().zip(final_pool_accounts.iter()) {
                                if let Some((owner, data)) = account {
                                    market_snapshot.record_account(address, final_slot, owner, data.len(), &final_source);
                                }
                            }
                            for (dlmm_index, &pool_index) in dlmm_pool_indices.iter().enumerate() {
                                let Some(extension_pda) = extension_pdas[pool_index].as_ref() else {
                                    continue;
                                };
                                match final_extension_accounts.get(dlmm_index) {
                                    Some(Some((owner, data))) if owner == METEORA_DLMM_PROGRAM => {
                                        market_snapshot.record_account(
                                            extension_pda,
                                            final_slot,
                                            owner,
                                            data.len(),
                                            &final_source,
                                        );
                                    }
                                    // The optional BitmapExtension is part of the
                                    // dependency set even when it does not exist.
                                    // Record the confirmed null from this exact final
                                    // response so route consistency does not mistake
                                    // a valid inline-bitmap pool for a missing account.
                                    Some(None) => {
                                        market_snapshot.record_absent_account(
                                            extension_pda,
                                            final_slot,
                                            &final_source,
                                        );
                                    }
                                    _ => {}
                                }
                            }
                            for (address, account) in final_mint_keys.iter().zip(final_mint_accounts.iter()) {
                                if let Some((owner, data)) = account {
                                    market_snapshot.record_account(
                                        address,
                                        final_slot,
                                        owner,
                                        data.len(),
                                        &final_source,
                                    );
                                }
                            }
                            for (address, account) in final_auxiliary_keys
                                .iter()
                                .zip(final_auxiliary_accounts.iter())
                            {
                                if let Some((owner, data)) = account {
                                    market_snapshot.record_account(
                                        address,
                                        final_slot,
                                        owner,
                                        data.len(),
                                        &final_source,
                                    );
                                }
                            }
                            for (address, account) in batch_ba_keys.iter().zip(final_bin_array_accounts.iter()) {
                                if let Some((owner, data)) = account {
                                    market_snapshot.record_account(address, final_slot, owner, data.len(), &final_source);
                                }
                            }
                            decoded_dlmm = final_pairs;
                            bins_vec = final_bins;
                            prices_vec = final_prices;
                            loaded_ba_addresses = final_loaded_addresses;
                            atomic_dlmm_snapshot_accepted = true;
                            eprintln!("fresh atomic route snapshot accepted: pools={} dlmm_pools={} bin_arrays={} slot={} provider={}", pool_addrs.len(), decoded_dlmm.len(), batch_ba_keys.len(), final_slot, pools_lbl);
                        } else {
                            eprintln!("fresh atomic route snapshot rejected: pool_or_extension_complete={} bin_data_complete={} mint_data_complete={} auxiliary_data_complete={}", final_pool_data_complete, final_bin_data_complete, final_mint_data_complete, final_auxiliary_data_complete);
                        }
                    }
                    Ok((accounts, min_slot, max_slot)) => eprintln!("fresh atomic route snapshot incomplete: {} of {} accounts at slots {min_slot}..{max_slot}", accounts.len(), final_snapshot_keys.len()),
                    Err(error) => eprintln!("fresh atomic route snapshot RPC failed: {error}"),
                }
            }
        } else {
            eprintln!(
                "fresh atomic route snapshot exceeds getMultipleAccounts limit: {} accounts",
                final_snapshot_keys.len()
            );
        }
    }
    if !atomic_dlmm_snapshot_accepted && !decoded_dlmm.is_empty() {
        eprintln!("fresh DLMM pools withheld: no complete one-slot route snapshot was accepted");
    }
    if atomic_dlmm_snapshot_accepted {
        // Use transfer-fee terms decoded from the same final account response;
        // never perform a second mint read and mix it into the route quote.
        let t22_terms = &final_mint_t22_terms;
        for (i, pair) in decoded_dlmm.into_iter().enumerate() {
            let addr = pair.address.clone();
            let (Some(&token_x_t22), Some(&token_y_t22)) = (
                t22_terms.get(&pair.token_x_mint),
                t22_terms.get(&pair.token_y_mint),
            ) else {
                eprintln!("fetch_live_pools_fresh: skipping DLMM pool {addr} (Token-2022 fee terms unavailable)");
                continue;
            };
            let bin_array_addresses = loaded_ba_addresses[i].clone();
            let requested_arrays = batch_ba_map
                .iter()
                .filter(|&&pool_index| pool_index == i)
                .count();
            eprintln!(
            "fresh DLMM result {}: active_id={} active_array={} requested_arrays={} loaded_arrays={} decoded_bins={} active_bin_loaded={}",
            addr,
            pair.params.active_id,
            bin_array_index(pair.params.active_id),
            requested_arrays,
            bin_array_addresses.len(),
            bins_vec[i].len(),
            bins_vec[i].contains_key(&pair.params.active_id)
        );
            out.insert(
                addr,
                LivePool::Dlmm {
                    pair,
                    bins: bins_vec[i].clone(),
                    bin_prices_q64: prices_vec[i].clone(),
                    bin_array_addresses,
                    token_x_t22,
                    token_y_t22,
                },
            );
        }
    }
    out
}

/// Fresh requote of one rotated cycle on a just-fetched slot-consistent
/// snapshot; non-atomic snapshots lose profit eligibility (same rule as the
/// initial verification loop). `None` when any leg pool fails to fetch/decode.
fn invalidate_non_atomic_quote(ver: &mut optimizer::MultiHopVerification, reason: String) {
    // A warm-up quote is diagnostic only. If the final route response is
    // incomplete or its venue state was not rebuilt, expose no borrow/PnL as
    // a verified result and prevent it from becoming a RouteEvaluation.
    ver.onchain_verified = false;
    ver.quote_error = Some(reason.clone());
    ver.optimal_loan_raw = 0;
    ver.optimal_loan_human = 0.0;
    ver.final_out_raw = 0;
    ver.kamino_flash_fee_raw = 0;
    ver.network_costs_raw = 0;
    ver.gross_profit_raw = 0;
    ver.net_profit_raw = 0;
    ver.net_profit_human = 0.0;
    ver.profitable = false;
    ver.note = format!("quote withheld: {reason}");
}

fn fresh_requote_cycle(
    rc: &RotatedCycle,
    usage_inputs: &BTreeMap<String, Vec<String>>,
    candidate_rpcs: &[(String, String)],
    snapshot_id: u64,
    fees: &FeeInputs,
    ts: i64,
) -> Option<(MultiHopVerification, RouteSnapshotCheck)> {
    // A route gets a private snapshot registry. The global market registry is
    // useful for telemetry, but must never mix account versions from different
    // cycles when deciding one cycle's atomic eligibility.
    let mut route_snapshot = MarketSnapshot::new(snapshot_id);
    let fetched = fetch_live_pools_fresh(
        candidate_rpcs,
        &rc.pools,
        usage_inputs,
        &mut route_snapshot,
        true,
    );
    let mut pools: Vec<LivePool> = Vec::with_capacity(rc.pools.len());
    for a in &rc.pools {
        pools.push(fetched.get(a)?.clone());
    }
    let unsupported_atomic_kinds: Vec<&str> = pools
        .iter()
        .filter(|pool| match pool {
            LivePool::Dlmm { .. } | LivePool::DammV2 { .. } => false,
            LivePool::RaydiumClmm { pool, .. } => pool
                .dynamic_fee_info
                .is_some_and(|info| i64::try_from(info.last_update_timestamp).is_err()),
            _ => true,
        })
        .map(LivePool::kind)
        .collect();
    let has_unsupported_atomic_adapter = !unsupported_atomic_kinds.is_empty();
    if has_unsupported_atomic_adapter {
        eprintln!(
            "route venue adapters require final-state decoder: {}",
            unsupported_atomic_kinds.join(",")
        );
    }
    let mut ver = verify_multi_hop_cycle(&rc.tokens, &pools, rc.api_spread_bps, 9, fees, ts);
    // Expand to every quote-state account (BinArrays, vaults, configs,
    // tick arrays): pool-state-only checks would accept dependencies
    // fetched at different slots than the pools themselves.
    let mut snap_required = rc.pools.clone();
    for lp in &pools {
        snap_required.extend(lp.required_accounts());
        match lp {
            LivePool::Dlmm { pair, .. } => {
                snap_required.push(pair.token_x_mint.clone());
                snap_required.push(pair.token_y_mint.clone());
                if let Ok(extension) = decode::derive_bitmap_extension_pda(&pair.address) {
                    snap_required.push(extension);
                }
            }
            LivePool::DammV2 { pool } => {
                snap_required.push(pool.token_a_mint.clone());
                snap_required.push(pool.token_b_mint.clone());
            }
            LivePool::RaydiumClmm { pool, .. } => {
                let span = 60i32.saturating_mul(i32::from(pool.tick_spacing.max(1)));
                let start = raydium::tick_array_start_index(pool.tick_current, pool.tick_spacing);
                for offset in -2i32..=2 {
                    let array_start = start.saturating_add(offset.saturating_mul(span));
                    if let Ok(pda) = raydium::derive_tick_array_pda(&pool.address, array_start) {
                        snap_required.push(pda);
                    }
                }
            }
            // Other venue adapters still have external quote dependencies
            // (vaults/config/tick arrays) that are not yet decoded from the
            // final route response. Their missing versions below fail closed.
            _ => {}
        }
    }
    snap_required.sort();
    snap_required.dedup();
    // Final strict route eligibility requires every quote dependency to be
    // observed at exactly the same context slot and from the same RPC source.
    // A four-slot tolerance is useful for warm-up telemetry, not atomic quotes.
    let mut snap_check = route_snapshot.check_route_consistency(&snap_required, 0, true);
    if has_unsupported_atomic_adapter {
        // The final response contains their account bytes, but their venue
        // adapters have not yet reconstructed quotes from those bytes.
        // Do not promote warm-up vault/config/tick values into an executable quote.
        snap_check.complete = false;
        snap_check.reason = Some(format!(
            "venue quote-state decoder has not yet rebuilt these adapters from the final route response: {}",
            unsupported_atomic_kinds.join(",")
        ));
        ver.profitable = false;
        ver.note = snap_check
            .reason
            .clone()
            .unwrap_or_else(|| "unsupported atomic venue adapter".to_string());
    }
    if !snap_check.complete {
        ver.profitable = false;
        ver.note = format!(
            "exact quote completed but rejected for profit eligibility: non-atomic route snapshot ({})",
            snap_check.reason.as_deref().unwrap_or("unknown snapshot inconsistency")
        );
    }
    Some((ver, snap_check))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|arg| arg == "--liquidation-monitor") {
        let market = args
            .windows(2)
            .find(|pair| pair[0] == "--market")
            .map(|pair| pair[1].as_str());
        let cfg = EnvConfig::load_from_path(&find_env_path()).unwrap_or_default();
        match liquidation_monitor::scan(&cfg.rpc_endpoints, market) {
            Ok(report) => match serde_json::to_string_pretty(&report) {
                Ok(output) => println!("{output}"),
                Err(_) => {
                    eprintln!("liquidation monitor report serialization failed");
                    std::process::exit(1);
                }
            },
            Err(error) => {
                eprintln!("liquidation monitor failed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let cli = parse_cli_options(&args);
    if cli.wsol_dlmm_discovery_only {
        let started = Instant::now();
        let (pools, stats) = discover_wsol_dlmm_pools();
        let discovery_cfg = EnvConfig::load_from_path(&find_env_path()).unwrap_or_default();
        let onchain_pool_addresses = crate::discovery::fetch_wsol_dlmm_pool_addresses_onchain(
            &discovery_cfg.rpc_endpoints,
            1_000,
        );
        let onchain_pool_count = onchain_pool_addresses.len();
        let timestamp_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        let record = serde_json::json!({
            "mode": "READ_ONLY_WSOL_DLMM_DISCOVERY_ONLY",
            "timestamp_unix_ms": timestamp_unix_ms,
            "elapsed_ms": started.elapsed().as_secs_f64() * 1000.0,
            "stats": stats,
            "pools": pools,
            "onchain_pool_count": onchain_pool_count,
            "onchain_pool_addresses": onchain_pool_addresses,
        });
        if let Some(path) = cli.jsonl_out.as_deref() {
            match serde_json::to_string(&record) {
                Ok(line) => {
                    use std::io::Write as _;
                    match std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(path)
                    {
                        Ok(mut file) => {
                            if let Err(error) = writeln!(file, "{line}") {
                                eprintln!("WSOL discovery JSONL write failed: {error}");
                            }
                        }
                        Err(error) => eprintln!("WSOL discovery JSONL open failed: {error}"),
                    }
                }
                Err(error) => eprintln!("WSOL discovery JSON serialization failed: {error}"),
            }
        }
        match serde_json::to_string_pretty(&record) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("WSOL discovery JSON serialization failed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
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
    if args.iter().any(|arg| arg == "--devnet-probe") {
        match devnet_probe::run(&cfg.devnet_endpoints) {
            Ok(()) => return,
            Err(error) => {
                eprintln!("DEVNET_READ_ONLY_PROBE_FAILED: {error}");
                std::process::exit(2);
            }
        }
    }

    let live_probe_max_pools = cfg.live_probe_max_pools.unwrap_or(160).clamp(1, 512);
    let live_probe_max_rpc_providers = cfg.live_probe_max_rpc_providers.unwrap_or(2).clamp(1, 4);
    eprintln!(
        "live-probe config: pool_limit={} liveness_rpc_providers={} route_slot_spread_max=4 mode=read-only",
        live_probe_max_pools, live_probe_max_rpc_providers
    );

    // 2. Concurrent RPC probe across all .env providers
    let t1 = Instant::now();
    let (rpc_probes, best_rpc) = probe_all_rpcs(&cfg.rpc_endpoints);
    // getSlot is a liveness check, not a throughput test. Rank providers using
    // the actual getMultipleAccounts path before choosing the primary RPC.
    let rpc_probe_accounts = vec![
        WSOL_MINT.to_string(),
        "11111111111111111111111111111111".to_string(),
        "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA".to_string(),
        "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb".to_string(),
        "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL".to_string(),
    ];
    let (rpc_account_probes, best_account_rpc) =
        probe_all_rpcs_by_account_batch(&cfg.rpc_endpoints, &rpc_probe_accounts);
    for probe in &rpc_account_probes {
        eprintln!(
            "RPC account-path probe: provider={} complete={}/{} slot={:?} latency_ms={} error={:?}",
            probe.label,
            probe.accounts_present,
            probe.accounts_total,
            probe.slot,
            probe.latency_ms,
            probe.error
        );
    }
    let rpc_probe_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let (selected_rpc_label, selected_rpc_url) =
        best_account_rpc.or(best_rpc).unwrap_or_else(|| {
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

    // 2c. Helius-specific measurements (read-only): mainnet / Z2 / devnet
    // health checks + DAS mint enrichment + venue-scoped priority fee
    // levels. Key comes from .env and is never printed.
    let helius_api_key = cfg.helius_api_key.clone();
    let mut helius_health_checks: Vec<helius_api::HeliusHealthCheck> = Vec::new();
    let mut helius_das_mints = helius_api::DasBatchResult {
        requested: 0,
        returned: 0,
        latency_ms: 0,
        mints: Vec::new(),
        error: None,
    };
    let mut helius_priority_fee = helius_api::PriorityFeeEstimate {
        latency_ms: 0,
        min_lamports_per_cu: None,
        low_lamports_per_cu: None,
        medium_lamports_per_cu: None,
        high_lamports_per_cu: None,
        very_high_lamports_per_cu: None,
        unsafe_max_lamports_per_cu: None,
        error: None,
    };
    if let Some(key) = helius_api_key.as_deref() {
        let mainnet_url = helius_api::mainnet_rpc_url(key);
        let z2_url = helius_api::mainnet_z2_rpc_url(key);
        let devnet_url = helius_api::devnet_rpc_url(key);
        helius_health_checks.push(helius_api::helius_health_check("MAINNET", &mainnet_url));
        helius_health_checks.push(helius_api::helius_health_check("Z2", &z2_url));
        for (label, url) in cfg.devnet_endpoints.iter() {
            if url != &devnet_url {
                helius_health_checks.push(helius_api::helius_health_check(
                    &format!("DEVNET[{label}]"),
                    url,
                ));
            }
        }
        helius_health_checks.push(helius_api::helius_health_check("DEVNET", &devnet_url));
        // Venue programs the routes actually lock (priority-fee scope).
        helius_priority_fee = helius_api::get_priority_fee_estimate(
            &mainnet_url,
            &[
                METEORA_DLMM_PROGRAM.to_string(),
                METEORA_DAMM_V2_PROGRAM.to_string(),
            ],
        );
    } else {
        helius_health_checks.push(helius_api::HeliusHealthCheck {
            endpoint_kind: "NONE".to_string(),
            url_label: "no HELIUS_API_KEY in .env".to_string(),
            ok: false,
            latency_ms: 0,
            slot: None,
            epoch: None,
            error: Some("skipped: no Helius key".to_string()),
        });
    }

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
    // A bounded diagnostic run must not fan out into the global WSOL index.
    // Production discovery retains the complete WSOL inventory by default.
    let (wsol_dlmm_pools, wsol_dlmm_discovery) = if cli.targeted_only {
        (Vec::new(), WsolDlmmDiscoveryStats::default())
    } else {
        discover_wsol_dlmm_pools()
    };
    push_unique_pools(&mut discovered_dlmm, wsol_dlmm_pools);
    let mut discovered_damm_v2: Vec<DiscoveredPool> = Vec::new();
    let mut discovered_raydium_standard: Vec<DiscoveredPool> = Vec::new();
    let mut discovered_raydium_clmm: Vec<DiscoveredPool> = Vec::new();
    // Query configured pairs concurrently across all 4 venues inside each pair
    // (cuts targeted discovery latency ~3-4x while preserving deterministic merge order).
    for pair in &configured_pairs {
        let (dlmm, damm, rs, rc) = std::thread::scope(|scope| {
            let j_dlmm = scope.spawn(|| discover_dlmm_pools_for_pair(pair, 5).0);
            let j_damm = scope.spawn(|| discover_damm_v2_pools_for_pair(pair, 4).0);
            let j_rs = scope.spawn(|| {
                discover_raydium_pools_for_pair(
                    &pair.mint_a,
                    &pair.mint_b,
                    "standard",
                    "RAYDIUM_STD",
                    5,
                )
                .0
            });
            let j_rc = scope.spawn(|| {
                discover_raydium_pools_for_pair(
                    &pair.mint_a,
                    &pair.mint_b,
                    "concentrated",
                    "RAYDIUM_CLMM",
                    5,
                )
                .0
            });
            (
                j_dlmm.join().unwrap_or_default(),
                j_damm.join().unwrap_or_default(),
                j_rs.join().unwrap_or_default(),
                j_rc.join().unwrap_or_default(),
            )
        });
        push_unique_pools(&mut discovered_dlmm, dlmm);
        push_unique_pools(&mut discovered_damm_v2, damm);
        push_unique_pools(&mut discovered_raydium_standard, rs);
        push_unique_pools(&mut discovered_raydium_clmm, rc);
    }
    let mut volatile_raw = Vec::new();
    if !cli.targeted_only {
        // Independent network discovery sources run concurrently at expanded
        // capacity (2,000 records per source); results are merged deterministically.
        let (damm_result, raydium_result, volatile_result) = std::thread::scope(|scope| {
            let damm_job = scope.spawn(|| {
                let started = Instant::now();
                let result = discover_all_meteora_damm_v2_pools(2_000);
                eprintln!(
                    "discovery DAMM_V2 complete: pools={} elapsed_ms={}",
                    result.0.len(),
                    started.elapsed().as_millis()
                );
                result
            });
            let raydium_job = scope.spawn(|| {
                let started = Instant::now();
                let result = discover_all_raydium_top_pools(2_000);
                eprintln!(
                    "discovery RAYDIUM complete: pools={} elapsed_ms={}",
                    result.0.len(),
                    started.elapsed().as_millis()
                );
                result
            });
            let volatile_job = scope.spawn(|| {
                let started = Instant::now();
                let result = discover_volatile_multi_pool_pairs(2_000);
                eprintln!(
                    "discovery VOLATILE complete: pairs={} elapsed_ms={}",
                    result.0.len(),
                    started.elapsed().as_millis()
                );
                result
            });
            let damm = damm_job.join().unwrap_or_else(|_| (Vec::new(), 0));
            let raydium = raydium_job.join().unwrap_or_else(|_| (Vec::new(), 0));
            let volatile = volatile_job.join().unwrap_or_else(|_| (Vec::new(), 0));
            (damm, raydium, volatile)
        });
        push_unique_pools(&mut discovered_damm_v2, damm_result.0);
        // Unrestricted ALL-token discovery across Raydium top active pools.
        for p in raydium_result.0 {
            if p.pool_type == "RAYDIUM_CLMM" {
                push_unique_pools(&mut discovered_raydium_clmm, vec![p]);
            } else {
                push_unique_pools(&mut discovered_raydium_standard, vec![p]);
            }
        }
        volatile_raw = volatile_result.0;
    }
    // Expand Cross-DEX Raydium discovery to the top 25 volatile mint pairs from Meteora
    for (_, pools) in volatile_raw.iter().take(25) {
        if let Some(p) = pools.first() {
            if let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) {
                let (rs, _) = discover_raydium_pools_for_pair(mx, my, "standard", "RAYDIUM_STD", 2);
                push_unique_pools(&mut discovered_raydium_standard, rs);
                let (rc, _) =
                    discover_raydium_pools_for_pair(mx, my, "concentrated", "RAYDIUM_CLMM", 2);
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
    if trending_limit > 0 && !cli.targeted_only {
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
        let (Some(mx), Some(my), Some(price)) =
            (p.token_x.as_deref(), p.token_y.as_deref(), p.current_price)
        else {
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
    // 1) ONLY supported protocols with on-chain decoders (DLMM, DAMM_V2, RAYDIUM_CLMM, RAYDIUM_CPMM).
    // 2) Only tokens present in >= 2 distinct supported pools.
    // 3) Strict research-backed quality gate (TVL >= $5k, Vol24h >= $2k, fee <= 250bps,
    //    dampened V/TVL turnover, fee viability, cross-venue pair overlap bonus).
    // 4) Balanced venue-diverse cap at `live_probe_max_pools` so no single venue starves others.
    let is_supported = |p: &DiscoveredPool| -> bool {
        matches!(
            p.pool_type.as_str(),
            "DLMM" | "DAMM_V2" | "RAYDIUM_CLMM" | "RAYDIUM_CPMM"
        ) && p
            .current_price
            .is_some_and(|price| price.is_finite() && price > 0.0)
            && p.liquidity_usd.is_finite()
            && p.liquidity_usd > 0.0
    };
    let mut candidate_pool_list: Vec<&DiscoveredPool> = Vec::new();
    let mut seen_candidate_addrs = std::collections::BTreeSet::<&str>::new();
    for p in discovered_dlmm
        .iter()
        .chain(discovered_damm_v2.iter())
        .chain(discovered_raydium_clmm.iter())
        .chain(discovered_raydium_standard.iter())
    {
        if is_supported(p) && seen_candidate_addrs.insert(p.address.as_str()) {
            candidate_pool_list.push(p);
        }
    }
    for (_, pools) in &volatile_raw {
        for p in pools {
            if is_supported(p) && seen_candidate_addrs.insert(p.address.as_str()) {
                candidate_pool_list.push(p);
            }
        }
    }
    let raw_supported_count = candidate_pool_list.len();
    // Count distinct pools per mint and distinct venues per unordered pair
    let mut mint_pool_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut pair_venues: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
    for p in &candidate_pool_list {
        if let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) {
            *mint_pool_counts.entry(mx.to_string()).or_insert(0) += 1;
            *mint_pool_counts.entry(my.to_string()).or_insert(0) += 1;
            pair_venues
                .entry(pair_key_of_mints(mx, my))
                .or_default()
                .insert(p.pool_type.clone());
        }
    }
    let pair_venue_count = |p: &DiscoveredPool| -> usize {
        if let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) {
            pair_venues
                .get(&pair_key_of_mints(mx, my))
                .map(|s| s.len())
                .unwrap_or(1)
        } else {
            1
        }
    };
    let mut scored_cross_venue: Vec<(&DiscoveredPool, f64)> = Vec::new();
    let mut scored_single_venue: Vec<(&DiscoveredPool, f64)> = Vec::new();
    for p in candidate_pool_list.iter().copied() {
        let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) else {
            continue;
        };
        if mint_pool_counts.get(mx).copied().unwrap_or(0) < 2
            || mint_pool_counts.get(my).copied().unwrap_or(0) < 2
        {
            continue;
        }
        let venues = pair_venue_count(p);
        let Some(score) = discovery::pool_arb_quality_score(p, venues) else {
            continue;
        };
        if venues >= 2 {
            scored_cross_venue.push((p, score));
        } else {
            scored_single_venue.push((p, score));
        }
    }
    let strict_cross_count = scored_cross_venue.len();
    let mut scored_strict = scored_cross_venue;
    // Include strict single-venue pools only if cross-venue set does not fill target cap
    if scored_strict.len() < live_probe_max_pools {
        scored_strict.extend(scored_single_venue);
    }
    let strict_passed_count = scored_strict.len();
    eprintln!(
        "discovery monitor filter: raw_supported={} strict_cross_venue={} strict_total={} target_cap={}",
        raw_supported_count, strict_cross_count, strict_passed_count, live_probe_max_pools
    );
    // Graceful fallback only if strict filter yields too few pools to fill a useful graph
    let min_target_floor = (live_probe_max_pools / 4).max(16);
    if scored_strict.len() < min_target_floor {
        let mut included: std::collections::BTreeSet<&str> = scored_strict
            .iter()
            .map(|(p, _)| p.address.as_str())
            .collect();
        for p in candidate_pool_list {
            let (Some(mx), Some(my)) = (p.token_x.as_deref(), p.token_y.as_deref()) else {
                continue;
            };
            if mint_pool_counts.get(mx).copied().unwrap_or(0) < 2
                || mint_pool_counts.get(my).copied().unwrap_or(0) < 2
                || !included.insert(p.address.as_str())
            {
                continue;
            }
            let turnover = (p.volume_24h_usd / p.liquidity_usd.max(1.0)).clamp(0.05, 10.0);
            let fallback_score = p.liquidity_usd.ln_1p() * turnover.sqrt() * 0.25;
            scored_strict.push((p, fallback_score));
        }
    }
    // Sort within each venue by descending composite arb quality score, then
    // round-robin select across venues so no single venue starves the others.
    let mut by_venue: BTreeMap<&str, Vec<(&DiscoveredPool, f64)>> = BTreeMap::new();
    for item in scored_strict {
        by_venue
            .entry(item.0.pool_type.as_str())
            .or_default()
            .push(item);
    }
    for list in by_venue.values_mut() {
        list.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.address.cmp(&b.0.address))
        });
    }
    let venue_order = ["DLMM", "RAYDIUM_CLMM", "DAMM_V2", "RAYDIUM_CPMM"];
    let mut venue_idx: BTreeMap<&str, usize> = BTreeMap::new();
    let mut elite_pools: Vec<&DiscoveredPool> = Vec::with_capacity(live_probe_max_pools);
    while elite_pools.len() < live_probe_max_pools {
        let mut progressed = false;
        for venue in venue_order {
            if elite_pools.len() >= live_probe_max_pools {
                break;
            }
            if let Some(list) = by_venue.get(venue) {
                let idx = venue_idx.entry(venue).or_insert(0);
                if *idx < list.len() {
                    elite_pools.push(list[*idx].0);
                    *idx += 1;
                    progressed = true;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    let mut selected_venue_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &elite_pools {
        *selected_venue_counts
            .entry(p.pool_type.as_str())
            .or_insert(0) += 1;
    }
    eprintln!(
        "discovery filter: raw_supported={} strict_passed={} selected={} venue_mix={:?}",
        raw_supported_count,
        strict_passed_count,
        elite_pools.len(),
        selected_venue_counts
    );
    // Liveness gate: a DLMM pool enters the graph only after its LbPair is
    // fetched/decoded from one RPC source with <=4 slots of spread. Pools with no inline
    // arrays additionally require a non-empty, parent-verified BitmapExtension
    // from that same provider. RPC/decode uncertainty fails closed.
    let mut liveness_dropped_pools = 0usize;
    {
        let dlmm_addrs: Vec<String> = elite_pools
            .iter()
            .filter(|p| p.pool_type == "DLMM")
            .map(|p| p.address.clone())
            .collect();
        if !dlmm_addrs.is_empty() {
            let mut gate_urls: Vec<String> = vec![selected_rpc_url.clone()];
            for pr in &rpc_probes {
                if pr.ok {
                    if let Some((_, url)) = cfg
                        .rpc_endpoints
                        .iter()
                        .find(|(label, _)| label == &pr.label)
                    {
                        if !gate_urls.contains(url) {
                            gate_urls.push(url.clone());
                        }
                    }
                }
            }

            // This is a discovery liveness prefilter, not an executable route
            // snapshot. Keep it bounded: at most two healthy providers, with
            // same-provider chunks fetched concurrently and checked as one slot range.
            // Final route snapshots remain one request capped at 100 accounts.
            gate_urls.truncate(live_probe_max_rpc_providers);
            let liveness_started = Instant::now();
            // Interleave each LbPair with its BitmapExtension so both keys land
            // in the same <=100-account getMultipleAccounts chunk. Batch context
            // slots are then comparable per pool rather than across inventories.
            let mut gate_keys = Vec::with_capacity(dlmm_addrs.len().saturating_mul(2));
            let mut gate_pair_positions = Vec::with_capacity(dlmm_addrs.len());
            let mut gate_extension_positions = Vec::with_capacity(dlmm_addrs.len());
            for address in &dlmm_addrs {
                gate_pair_positions.push(gate_keys.len());
                gate_keys.push(address.clone());
                match decode::derive_bitmap_extension_pda(address) {
                    Ok(extension) => {
                        gate_extension_positions.push(Some(gate_keys.len()));
                        gate_keys.push(extension);
                    }
                    Err(error) => {
                        eprintln!("DLMM liveness: BitmapExtension PDA derivation failed for {address}: {error}");
                        gate_extension_positions.push(None);
                    }
                }
            }

            eprintln!(
                "DLMM liveness: start pools={} pair_plus_bitmap_accounts={} providers={}",
                dlmm_addrs.len(),
                gate_keys.len(),
                gate_urls.len()
            );
            let mut gate_snapshot = None;
            for (provider_index, url) in gate_urls.iter().enumerate() {
                let provider_started = Instant::now();
                eprintln!(
                    "DLMM liveness: provider attempt {}/{}",
                    provider_index + 1,
                    gate_urls.len()
                );
                match get_multiple_accounts_batched_with_slots_single_rpc(
                    url,
                    &gate_keys,
                    "confirmed",
                    100,
                ) {
                    Ok((accounts, account_slots, min_slot, max_slot))
                        if accounts.len() == gate_keys.len()
                            && account_slots.len() == gate_keys.len() =>
                    {
                        eprintln!(
                            "DLMM liveness: provider batch complete accounts={} slots={}..{} global_spread={} elapsed_ms={}",
                            accounts.len(),
                            min_slot,
                            max_slot,
                            max_slot.saturating_sub(min_slot),
                            provider_started.elapsed().as_millis()
                        );
                        gate_snapshot =
                            Some((accounts, account_slots, min_slot, max_slot, url.clone()));
                        break;
                    }
                    Ok((accounts, account_slots, min_slot, max_slot)) => {
                        eprintln!(
                            "DLMM liveness: provider returned incomplete account vector ({} accounts, {} slot contexts for {}) at slots {min_slot}..{max_slot} elapsed_ms={}",
                            accounts.len(),
                            account_slots.len(),
                            gate_keys.len(),
                            provider_started.elapsed().as_millis()
                        );
                    }
                    Err(error) => {
                        eprintln!(
                            "DLMM liveness RPC failed after {}ms: {error}",
                            provider_started.elapsed().as_millis()
                        );
                    }
                }
            }

            let mut rejected = std::collections::BTreeSet::<String>::new();
            match gate_snapshot {
                Some((accounts, account_slots, _min_slot, _max_slot, _source_url))
                    if accounts.len() == gate_keys.len()
                        && account_slots.len() == gate_keys.len() =>
                {
                    for (index, address) in dlmm_addrs.iter().enumerate() {
                        let pair_position = gate_pair_positions
                            .get(index)
                            .copied()
                            .unwrap_or(usize::MAX);
                        let account = accounts.get(pair_position).cloned().flatten();
                        let pool_slot = account_slots.get(pair_position).copied().unwrap_or(0);
                        let extension_position =
                            gate_extension_positions.get(index).copied().flatten();
                        let (extension_account, extension_slot) = match extension_position {
                            Some(position) => (
                                Some(accounts.get(position).cloned().unwrap_or(None)),
                                account_slots.get(position).copied(),
                            ),
                            None => (None, None),
                        };

                        if extension_position.is_some()
                            && extension_slot
                                .is_none_or(|slot| pool_slot == 0 || slot.abs_diff(pool_slot) > 4)
                        {
                            eprintln!(
                                "DLMM liveness: rejecting only incoherent pair/bitmap pool={} pair_slot={} extension_slot={:?}",
                                address, pool_slot, extension_slot
                            );
                            rejected.insert(address.clone());
                            continue;
                        }

                        let pair = match account.as_ref() {
                            Some((owner, data)) if owner == METEORA_DLMM_PROGRAM => {
                                match decode_lb_pair(address, data) {
                                    Ok(pair) if pair.status == 0 => pair,
                                    Ok(_) => {
                                        eprintln!("DLMM liveness: disabled pool {address}");
                                        rejected.insert(address.clone());
                                        continue;
                                    }
                                    Err(error) => {
                                        eprintln!("DLMM liveness: LbPair decode failed for {address}: {error}");
                                        rejected.insert(address.clone());
                                        continue;
                                    }
                                }
                            }
                            _ => {
                                eprintln!("DLMM liveness: missing or wrong-owner LbPair {address}");
                                rejected.insert(address.clone());
                                continue;
                            }
                        };

                        let inline_has_liquidity = !pair.populated_bin_array_indices.is_empty();
                        let extension_index_count = match extension_account {
                            Some(Some((ref owner, ref data))) if owner == METEORA_DLMM_PROGRAM => {
                                match decode::decode_bitmap_extension_indices_for_pair(
                                    address,
                                    data.as_slice(),
                                ) {
                                    Ok(indices) => indices.len(),
                                    Err(error) => {
                                        eprintln!("DLMM liveness: BitmapExtension decode failed for {address}: {error}");
                                        rejected.insert(address.clone());
                                        continue;
                                    }
                                }
                            }
                            Some(Some(_)) => {
                                eprintln!(
                                    "DLMM liveness: BitmapExtension has wrong owner for {address}"
                                );
                                rejected.insert(address.clone());
                                continue;
                            }
                            Some(None) | None => 0,
                        };
                        let extension_has_liquidity = extension_index_count > 0;

                        if !inline_has_liquidity && !extension_has_liquidity {
                            let extension_present = extension_account
                                .as_ref()
                                .is_some_and(|account| account.is_some());
                            eprintln!(
                                "DLMM liveness: no populated bitmap for {address}; active_id={} inline_indices={} extension_present={} extension_indices={}",
                                pair.params.active_id,
                                pair.populated_bin_array_indices.len(),
                                extension_present,
                                extension_index_count
                            );
                            rejected.insert(address.clone());
                        }
                    }
                }
                Some((_, _, min_slot, max_slot, _)) => {
                    eprintln!(
                        "DLMM liveness: rejecting incomplete account batch at slots {min_slot}..{max_slot}"
                    );
                    rejected.extend(dlmm_addrs.iter().cloned());
                }
                None => {
                    eprintln!("DLMM liveness: all RPC providers failed the combined LbPair/BitmapExtension fetch");
                    rejected.extend(dlmm_addrs.iter().cloned());
                }
            }
            eprintln!(
                "DLMM liveness: finished accepted={} rejected={} elapsed_ms={}",
                dlmm_addrs.len().saturating_sub(rejected.len()),
                rejected.len(),
                liveness_started.elapsed().as_millis()
            );

            if !rejected.is_empty() {
                liveness_dropped_pools = rejected.len();
                elite_pools.retain(|pool| !rejected.contains(&pool.address));
                eprintln!(
                    "liveness gate: dropped {} DLMM pools with missing, incoherent, disabled, undecodable, or empty bitmap state before SPFA",
                    rejected.len()
                );
            }
        }
    }
    let selected_hydration_addrs: Vec<String> =
        elite_pools.iter().map(|p| p.address.clone()).collect();
    for p in elite_pools {
        push_pool_edges(p);
    }
    let unique_tokens_in_graph = token_mints.len();
    let total_directed_edges_in_graph = graph_edges.len();
    let spfa_negative_cycles =
        graph::detect_negative_cycles_with_depth(&token_mints, &graph_edges, 40, cli.max_hops);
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

    // 3d. DAS mint enrichment (Helius getAssetBatch, 10 credits/request, max
    // 1,000 ids): authoritative decimals/symbol for the discovered graph
    // mints instead of guessing. Read-only; sampled to the limit.
    if let Some(key) = helius_api_key.as_deref() {
        let mut das_mints: Vec<String> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for p in discovered_dlmm
            .iter()
            .chain(discovered_damm_v2.iter())
            .chain(
                discovered_raydium_standard
                    .iter()
                    .chain(discovered_raydium_clmm.iter()),
            )
        {
            if let Some(mint) = &p.token_x {
                seen.insert(mint.clone());
            }
            if let Some(mint) = &p.token_y {
                seen.insert(mint.clone());
            }
        }
        for m in seen {
            if das_mints.len() >= 1_000 {
                break;
            }
            das_mints.push(m);
        }
        if !das_mints.is_empty() {
            helius_das_mints =
                helius_api::das_get_asset_batch(&helius_api::mainnet_rpc_url(key), &das_mints);
        }
    }

    // 4. Fetch pools + Kamino reserves + mints (automatic failover across healthy .env RPCs!)
    let t3 = Instant::now();
    let mut candidate_rpcs: Vec<(String, String)> =
        vec![(selected_rpc_label.clone(), selected_rpc_url.clone())];
    // Keep account-method-proven providers first in failover order.
    for probe in &rpc_account_probes {
        if probe.ok && probe.label != selected_rpc_label {
            if let Some(endpoint) = cfg
                .rpc_endpoints
                .iter()
                .find(|(label, _)| label == &probe.label)
            {
                if !candidate_rpcs
                    .iter()
                    .any(|(label, _)| label == &probe.label)
                {
                    candidate_rpcs.push(endpoint.clone());
                }
            }
        }
    }
    // Retain getSlot-only healthy endpoints as last-resort fallbacks.
    let mut slot_only_fallbacks: Vec<_> = rpc_probes
        .iter()
        .filter(|probe| probe.ok && probe.label != selected_rpc_label)
        .collect();
    slot_only_fallbacks.sort_by_key(|probe| probe.latency_ms);
    for probe in slot_only_fallbacks {
        if !candidate_rpcs
            .iter()
            .any(|(label, _)| label == &probe.label)
        {
            if let Some(endpoint) = cfg
                .rpc_endpoints
                .iter()
                .find(|(label, _)| label == &probe.label)
            {
                candidate_rpcs.push(endpoint.clone());
            }
        }
    }
    let mut target_addrs: Vec<String> = Vec::new();
    if let Some((p1, p2)) = custom_pools {
        target_addrs.push(p1);
        target_addrs.push(p2);
    } else {
        // Hydrate a broad, liquidity-qualified pool universe for continuous
        // monitoring. This is discovery warm-up only; final route eligibility
        // still re-fetches <=100 accounts in one atomic request per route.
        let mut seen_targets = std::collections::BTreeSet::new();
        for address in &selected_hydration_addrs {
            if target_addrs.len() >= live_probe_max_pools {
                break;
            }
            if seen_targets.insert(address.clone()) {
                target_addrs.push(address.clone());
            }
        }
        // Top up from remaining supported pools only if the ranked elite set was smaller
        if target_addrs.len() < live_probe_max_pools {
            for pool in discovered_dlmm
                .iter()
                .chain(discovered_raydium_clmm.iter())
                .chain(discovered_damm_v2.iter())
                .chain(discovered_raydium_standard.iter())
                .filter(|pool| is_supported(pool))
            {
                if target_addrs.len() >= live_probe_max_pools {
                    break;
                }
                if seen_targets.insert(pool.address.clone()) {
                    target_addrs.push(pool.address.clone());
                }
            }
        }
        // If Meteora's indexed Data API is unavailable, fall back to the
        // on-chain LbPair account index filtered by WSOL mint offsets. Hydrate
        // these addresses below; zero-liquidity/undecodable pools still fail
        // the live bin/vault/quote gates and cannot become profitable routes.
        let api_qualified_count = target_addrs.len();
        let mut onchain_discovered_count = 0usize;
        if target_addrs.len() < live_probe_max_pools {
            let onchain_wsol = crate::discovery::fetch_wsol_dlmm_pool_addresses_onchain(
                &candidate_rpcs,
                live_probe_max_pools,
            );
            onchain_discovered_count = onchain_wsol.len();
            for address in onchain_wsol {
                if target_addrs.len() >= live_probe_max_pools {
                    break;
                }
                if seen_targets.insert(address.clone()) {
                    target_addrs.push(address);
                }
            }
        }
        eprintln!(
            "pool monitor inventory: api_qualified={} onchain_wsol_indexed={} selected_for_hydration={}",
            api_qualified_count,
            onchain_discovered_count,
            target_addrs.len()
        );
    }
    // PumpSwap pools have no REST discovery listing in this probe: bounded
    // on-chain program scan (pubkeys only), merged into the same synchronized
    // snapshot fetch (deduped against existing targets).
    if target_addrs.len() < live_probe_max_pools {
        let pump_addrs = crate::discovery::fetch_pump_swap_pool_addresses(&candidate_rpcs);
        for address in pump_addrs {
            if target_addrs.len() >= live_probe_max_pools {
                break;
            }
            if !target_addrs.contains(&address) {
                target_addrs.push(address);
            }
        }
    }

    // Include each DLMM BitmapExtension in the SAME broad hydration request
    // set as its LbPair. A separate later RPC read can be many slots newer and
    // make every extension ineligible before BinArray discovery starts.
    let dlmm_target_addresses: std::collections::BTreeSet<String> = discovered_dlmm
        .iter()
        .map(|pool| pool.address.clone())
        .collect();
    let mut initial_bitmap_extension_keys = Vec::<String>::new();
    let mut initial_bitmap_extension_key_to_account_index = BTreeMap::<String, usize>::new();
    let mut initial_pool_account_indices = Vec::<usize>::with_capacity(target_addrs.len());
    let mut seen_initial_extensions = std::collections::BTreeSet::new();
    let mut fetch_list = Vec::<String>::with_capacity(target_addrs.len().saturating_mul(2) + 3);
    // Interleave pool and optional bitmap keys. This guarantees a pool and its
    // BitmapExtension are in the same <=100-account batch at every chunk boundary.
    for address in &target_addrs {
        initial_pool_account_indices.push(fetch_list.len());
        fetch_list.push(address.clone());
        if dlmm_target_addresses.contains(address) {
            match decode::derive_bitmap_extension_pda(address) {
                Ok(extension) if seen_initial_extensions.insert(extension.clone()) => {
                    let account_index = fetch_list.len();
                    initial_bitmap_extension_key_to_account_index
                        .insert(extension.clone(), account_index);
                    initial_bitmap_extension_keys.push(extension.clone());
                    fetch_list.push(extension);
                }
                Ok(_) => {}
                Err(error) => eprintln!(
                    "initial pool hydration: BitmapExtension PDA derivation failed for {}: {error}",
                    address
                ),
            }
        }
    }
    let kamino_account_index = fetch_list.len();
    fetch_list.push(KAMINO_SOL_RESERVE_MAIN.to_string());
    let sol_mint_account_index = fetch_list.len();
    fetch_list.push(SOL_MINT.to_string());
    let usdc_mint_account_index = fetch_list.len();
    fetch_list.push(USDC_MINT.to_string());
    eprintln!(
        "initial pool hydration: pools={} bitmap_extensions={} total_accounts={}",
        target_addrs.len(),
        initial_bitmap_extension_keys.len(),
        fetch_list.len()
    );
    let mut snap1_result = None;
    eprintln!(
        "initial pool hydration: start accounts={} providers={}",
        fetch_list.len(),
        candidate_rpcs.len()
    );
    for (provider_index, (label, url)) in candidate_rpcs.iter().enumerate() {
        let provider_started = Instant::now();
        match get_multiple_accounts_batched_with_slots_single_rpc(
            url,
            &fetch_list,
            "confirmed",
            100,
        ) {
            Ok((accounts, account_slots, min_slot, max_slot))
                if accounts.len() == fetch_list.len()
                    && account_slots.len() == fetch_list.len() =>
            {
                let spread = max_slot.saturating_sub(min_slot);
                eprintln!(
                    "initial pool hydration: complete provider={label} attempt={}/{} accounts={} slots={}..{} spread={} elapsed_ms={} (broad warm-up; route freshness is checked separately)",
                    provider_index + 1,
                    candidate_rpcs.len(),
                    accounts.len(),
                    min_slot,
                    max_slot,
                    spread,
                    provider_started.elapsed().as_millis()
                );
                snap1_result = Some((
                    AccountFetch {
                        slot: max_slot,
                        accounts,
                        latency_ms: provider_started.elapsed().as_millis() as u64,
                    },
                    account_slots,
                    min_slot,
                    max_slot,
                    label.clone(),
                    url.clone(),
                ));
                break;
            }
            Ok((accounts, account_slots, min_slot, max_slot)) => {
                eprintln!(
                    "initial pool hydration rejected on {label}: incomplete response accounts={}/{} slots={}/{}",
                    accounts.len(),
                    fetch_list.len(),
                    account_slots.len(),
                    fetch_list.len()
                );
                let _ = (min_slot, max_slot);
            }
            Err(error) => eprintln!(
                "initial pool hydration failed on {label} after {}ms: {error}",
                provider_started.elapsed().as_millis()
            ),
        }
    }
    let Some((
        snap1,
        snap1_account_slots,
        snap1_min_slot,
        snap1_max_slot,
        selected_rpc_label,
        selected_rpc_url,
    )) = snap1_result
    else {
        eprintln!("Fatal: no single RPC provider returned a complete initial hydration; broad warm-up is slot-tolerant, while executable routes remain strict-atomic");
        std::process::exit(1);
    };

    // Re-order successful broad hydration provider first, then cap every
    // subsequent warm-up, mint, vault and quote-support fetch to the configured
    // provider budget. Final route snapshots still use one request on one RPC.
    let winning_provider = (selected_rpc_label.clone(), selected_rpc_url.clone());
    candidate_rpcs
        .retain(|(label, url)| label != &winning_provider.0 && url != &winning_provider.1);
    candidate_rpcs.insert(0, winning_provider);
    candidate_rpcs.truncate(live_probe_max_rpc_providers);
    eprintln!(
        "live-probe RPC providers: primary={} bounded_fallbacks={}",
        candidate_rpcs
            .first()
            .map(|(label, _)| label.as_str())
            .unwrap_or("none"),
        candidate_rpcs.len()
    );

    let t_dec = Instant::now();
    let mut dlmm_pairs = Vec::new();
    let mut damm_pools = Vec::new();
    let mut decoded_clmm_init: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
    let mut decoded_cpmm_init: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
    let mut decoded_amm4_init: Vec<raydium::DecodedRaydiumAmmV4Pool> = Vec::new();
    let mut decoded_pump_init: Vec<raydium::DecodedPumpPool> = Vec::new();
    let n_pools = target_addrs.len();

    // Decode the initial Meteora pools fetched with the Kamino WSOL reserve.
    for (i, target_address) in target_addrs.iter().enumerate().take(n_pools) {
        let Some(account_index) = initial_pool_account_indices.get(i).copied() else {
            continue;
        };
        if let Some((owner, data)) = snap1.accounts.get(account_index).and_then(Option::as_ref) {
            if owner == METEORA_DLMM_PROGRAM {
                if let Ok(pair) = decode_lb_pair(target_address, data) {
                    dlmm_pairs.push(pair);
                }
            } else if owner == METEORA_DAMM_V2_PROGRAM {
                if let Ok(pool) = decode_damm_v2_pool(target_address, data) {
                    damm_pools.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_clmm_pool(target_address, data) {
                    decoded_clmm_init.push(pool);
                }
            } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_cpmm_pool(target_address, data) {
                    decoded_cpmm_init.push(pool);
                }
            } else if owner == raydium::RAYDIUM_AMM_V4_PROGRAM {
                if let Ok(pool) = raydium::decode_raydium_amm_v4_pool(target_address, data) {
                    decoded_amm4_init.push(pool);
                }
            } else if owner == raydium::PUMP_SWAP_PROGRAM {
                if let Ok(pool) = raydium::decode_pump_pool(target_address, data) {
                    decoded_pump_init.push(pool);
                }
            }
        }
    }
    let mut market_snapshot = MarketSnapshot::new(1);
    let mut raydium_initial_pools: Vec<LivePool> =
        build_clmm_live_pools(&candidate_rpcs, decoded_clmm_init);
    raydium_initial_pools.extend(build_cpmm_live_pools(&candidate_rpcs, decoded_cpmm_init));
    raydium_initial_pools.extend(build_ammv4_live_pools(&candidate_rpcs, decoded_amm4_init));
    // NOTE: market_snapshot is constructed later in main; initial pump pools
    // therefore record no snapshot accounts here (fresh-requote path records
    // them), so initial-verification snapshot checks stay profit-ineligible
    // for pump legs until a fresh requote — fail-closed, documented.
    raydium_initial_pools.extend(build_pump_live_pools(
        &candidate_rpcs,
        decoded_pump_init,
        None,
    ));
    let sol_reserve: Option<DecodedKaminoReserve> = snap1
        .accounts
        .get(kamino_account_index)
        .and_then(Option::as_ref)
        .and_then(|(_, data)| decode_kamino_reserve(KAMINO_SOL_RESERVE_MAIN, data).ok());
    let _sol_is_t22 = snap1
        .accounts
        .get(sol_mint_account_index)
        .and_then(Option::as_ref)
        .map(|(owner, _)| is_token_2022(owner))
        .unwrap_or(false);
    let _usdc_is_t22 = snap1
        .accounts
        .get(usdc_mint_account_index)
        .and_then(Option::as_ref)
        .map(|(owner, _)| is_token_2022(owner))
        .unwrap_or(false);

    // Read each BitmapExtension from the same provider and context slot as
    // its LbPair. Never combine an extension bitmap from a later slot with an
    // older pair state: it determines which additional BinArrays are real.
    let mut bitmap_extension_keys = Vec::<String>::new();
    let mut bitmap_extension_key_to_pidx = BTreeMap::<String, usize>::new();
    for (pool_index, pair) in dlmm_pairs.iter().enumerate() {
        if let Ok(extension) = decode::derive_bitmap_extension_pda(&pair.address) {
            bitmap_extension_key_to_pidx.insert(extension.clone(), pool_index);
            bitmap_extension_keys.push(extension);
        }
    }
    let mut dlmm_bitmap_extension_records: Vec<(String, String, Vec<u8>, u64)> = Vec::new();
    let mut dlmm_bitmap_extension_absent_records: Vec<(String, u64)> = Vec::new();
    let mut bitmap_extensions_loaded = 0usize;
    let mut bitmap_extensions_absent = 0usize;
    let mut bitmap_extensions_rejected = 0usize;
    // BitmapExtension bytes were fetched alongside the LbPair in the initial
    // hydration request set. Do not issue a later standalone read: it can be
    // many slots newer and invalidate every pool's bitmap coverage.
    for (extension_address, &pool_index) in &bitmap_extension_key_to_pidx {
        let Some(pair_address) = dlmm_pairs.get(pool_index).map(|pair| pair.address.clone()) else {
            bitmap_extensions_rejected += 1;
            continue;
        };
        let Some(&extension_account_index) =
            initial_bitmap_extension_key_to_account_index.get(extension_address)
        else {
            bitmap_extensions_rejected += 1;
            continue;
        };
        let Some(target_index) = target_addrs
            .iter()
            .position(|address| address == &pair_address)
        else {
            bitmap_extensions_rejected += 1;
            continue;
        };
        let pair_slot = initial_pool_account_indices
            .get(target_index)
            .and_then(|account_index| snap1_account_slots.get(*account_index))
            .copied()
            .unwrap_or(0);
        let extension_slot = snap1_account_slots
            .get(extension_account_index)
            .copied()
            .unwrap_or(0);
        if pair_slot == 0 || extension_slot == 0 || extension_slot.abs_diff(pair_slot) > 4 {
            bitmap_extensions_rejected += 1;
            eprintln!(
                "DLMM bitmap warm-up: incoherent initial response pool={} pair_slot={} extension_slot={}",
                pair_address, pair_slot, extension_slot
            );
            continue;
        }
        let Some(extension_account) = snap1.accounts.get(extension_account_index) else {
            bitmap_extensions_rejected += 1;
            continue;
        };
        let Some(pair) = dlmm_pairs.get_mut(pool_index) else {
            bitmap_extensions_rejected += 1;
            continue;
        };
        match extension_account {
            None => {
                // A null account in a confirmed response proves there is no
                // extension account; the inline bitmap is the complete range.
                pair.bitmap_extension_loaded = true;
                dlmm_bitmap_extension_absent_records
                    .push((extension_address.clone(), extension_slot));
                bitmap_extensions_absent += 1;
            }
            Some((owner, data)) if owner == METEORA_DLMM_PROGRAM => {
                match decode::decode_bitmap_extension_indices_for_pair(&pair.address, data) {
                    Ok(extension_indices) => {
                        pair.populated_bin_array_indices.extend(extension_indices);
                        pair.populated_bin_array_indices.sort_unstable();
                        pair.populated_bin_array_indices.dedup();
                        pair.bitmap_extension_loaded = true;
                        dlmm_bitmap_extension_records.push((
                            extension_address.clone(),
                            owner.clone(),
                            data.clone(),
                            extension_slot,
                        ));
                        bitmap_extensions_loaded += 1;
                    }
                    Err(error) => {
                        eprintln!(
                            "DLMM bitmap warm-up: decode failed pool={} error={error}",
                            pair_address
                        );
                        bitmap_extensions_rejected += 1;
                    }
                }
            }
            Some((owner, _)) => {
                eprintln!(
                    "DLMM bitmap warm-up: wrong owner pool={} owner={}",
                    pair_address, owner
                );
                bitmap_extensions_rejected += 1;
            }
        }
    }
    eprintln!(
        "DLMM bitmap warm-up: total={} loaded={} confirmed_absent={} rejected={} (same initial hydration)",
        bitmap_extension_keys.len(),
        bitmap_extensions_loaded,
        bitmap_extensions_absent,
        bitmap_extensions_rejected
    );

    // Build the initial BinArray set around each active bin. Every candidate
    // route fetches its own additional BinArrays later; this warm-up set includes
    // populated inline AND extension arrays in both possible swap directions.
    let mut bin_array_keys: Vec<String> = Vec::new();
    let mut bin_array_map: Vec<(usize, i64)> = Vec::new();
    let mut seen_bin_arrays = std::collections::BTreeSet::new();
    for (pool_index, pair) in dlmm_pairs.iter().enumerate() {
        let center = bin_array_index(pair.params.active_id);
        let populated = pair.populated_bin_array_indices.clone();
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

    // Fetch BinArrays AND every DLMM swap-side account from one RPC source.
    // The reserve vaults and oracle are part of the actual swap account set;
    // omitting them from the immutable snapshot would make route checks lie.
    let mut dlmm_aux_keys = Vec::<String>::new();
    let mut seen_dlmm_aux = std::collections::BTreeSet::new();
    let mut dlmm_reserve_keys = std::collections::BTreeSet::new();
    let mut dlmm_mint_keys = std::collections::BTreeSet::new();
    for pair in &dlmm_pairs {
        if seen_dlmm_aux.insert(pair.address.clone()) {
            dlmm_aux_keys.push(pair.address.clone());
        }
        if let Ok(bitmap_key) = decode::derive_bitmap_extension_pda(&pair.address) {
            if seen_dlmm_aux.insert(bitmap_key.clone()) {
                dlmm_aux_keys.push(bitmap_key);
            }
        }
        for key in [&pair.reserve_x, &pair.reserve_y] {
            dlmm_reserve_keys.insert(key.clone());
            if seen_dlmm_aux.insert(key.clone()) {
                dlmm_aux_keys.push(key.clone());
            }
        }
        let key = &pair.oracle;
        if seen_dlmm_aux.insert(key.clone()) {
            dlmm_aux_keys.push(key.clone());
        }
        for key in [&pair.token_x_mint, &pair.token_y_mint] {
            dlmm_mint_keys.insert(key.clone());
            if seen_dlmm_aux.insert(key.clone()) {
                dlmm_aux_keys.push(key.clone());
            }
        }
    }
    let combined_bin_aux_keys = bin_array_keys
        .iter()
        .chain(dlmm_aux_keys.iter())
        .cloned()
        .collect::<Vec<_>>();
    let mut bin_arrays_rpc_label = selected_rpc_label.clone();
    let mut all_ba_accounts: Vec<Option<(String, Vec<u8>)>> = vec![None; bin_array_keys.len()];
    let mut all_dlmm_aux_accounts: Vec<Option<(String, Vec<u8>)>> = vec![None; dlmm_aux_keys.len()];
    let mut all_bin_aux_account_slots: Vec<u64> = vec![0; combined_bin_aux_keys.len()];
    let mut _ba_min_slot = 0u64;
    let mut snap2_slot = 0u64;
    let mut pool_snapshot_complete_by_index = vec![false; dlmm_pairs.len()];
    let mut pool_snapshot_source_labels = vec![None::<String>; dlmm_pairs.len()];
    let mut dlmm_aux_source_labels = vec![None::<String>; dlmm_aux_keys.len()];

    // Each pool is hydrated from one bounded <=100-account response containing
    // its LbPair, BitmapExtension, BinArrays, reserves/vaults, oracle and mints.
    // This avoids a giant multi-thousand-account response that Helius and other
    // RPCs truncate/time out. Route execution still performs a separate
    // <=100-account atomic requote for every candidate cycle.
    let mut bin_positions_by_pool = vec![Vec::<usize>::new(); dlmm_pairs.len()];
    for (bin_position, (pool_index, _)) in bin_array_map.iter().enumerate() {
        if let Some(positions) = bin_positions_by_pool.get_mut(*pool_index) {
            positions.push(bin_position);
        }
    }
    let dlmm_aux_key_to_index: BTreeMap<String, usize> = dlmm_aux_keys
        .iter()
        .enumerate()
        .map(|(index, key)| (key.clone(), index))
        .collect();
    let mut pool_fetch_jobs =
        Vec::<(usize, Vec<String>, Vec<(bool, usize)>)>::with_capacity(dlmm_pairs.len());
    let mut pool_fetch_jobs_rejected = 0usize;

    for (pool_index, pair) in dlmm_pairs.iter().enumerate() {
        let mut keys = Vec::<String>::new();
        let mut response_targets = Vec::<(bool, usize)>::new();
        let mut seen = std::collections::BTreeSet::<String>::new();

        for &bin_position in bin_positions_by_pool
            .get(pool_index)
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            if let Some(key) = bin_array_keys.get(bin_position) {
                if seen.insert(key.clone()) {
                    keys.push(key.clone());
                    response_targets.push((true, bin_position));
                }
            }
        }

        let mut auxiliary_candidates = vec![
            pair.address.clone(),
            pair.reserve_x.clone(),
            pair.reserve_y.clone(),
            pair.oracle.clone(),
            pair.token_x_mint.clone(),
            pair.token_y_mint.clone(),
        ];
        if let Ok(bitmap_key) = decode::derive_bitmap_extension_pda(&pair.address) {
            auxiliary_candidates.push(bitmap_key);
        }
        for key in auxiliary_candidates {
            let Some(&aux_position) = dlmm_aux_key_to_index.get(&key) else {
                continue;
            };
            if seen.insert(key.clone()) {
                keys.push(key);
                response_targets.push((false, aux_position));
            }
        }

        if keys.is_empty() || keys.len() > 100 || keys.len() != response_targets.len() {
            eprintln!(
                "DLMM per-pool warm-up rejected pool={} accounts={} (must be 1..=100)",
                pair.address,
                keys.len()
            );
            pool_fetch_jobs_rejected += 1;
            continue;
        }
        pool_fetch_jobs.push((pool_index, keys, response_targets));
    }

    let bin_aux_started = Instant::now();
    eprintln!(
        "DLMM per-pool BinArray/Vault warm-up: pools={} bins={} auxiliary={} jobs={} invalid_jobs={} providers={} max_in_flight=3",
        dlmm_pairs.len(),
        bin_array_keys.len(),
        dlmm_aux_keys.len(),
        pool_fetch_jobs.len(),
        pool_fetch_jobs_rejected,
        candidate_rpcs.len()
    );

    let mut remaining_jobs: Vec<usize> = (0..pool_fetch_jobs.len()).collect();
    for (provider_index, (label, url)) in candidate_rpcs.iter().enumerate() {
        if remaining_jobs.is_empty() {
            break;
        }
        let provider_started = Instant::now();
        let mut next_remaining = Vec::<usize>::new();
        let mut failed_count = 0usize;
        let mut first_failure: Option<String> = None;

        for group in remaining_jobs.chunks(3) {
            let group_results = std::thread::scope(|scope| {
                let handles: Vec<_> = group
                    .iter()
                    .map(|job_index| {
                        let job_index = *job_index;
                        let keys = &pool_fetch_jobs[job_index].1;
                        scope.spawn(move || {
                            (job_index, get_multiple_accounts(url, keys, "confirmed"))
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| {
                        handle
                            .join()
                            .map_err(|_| "per-pool RPC worker panicked".to_string())
                    })
                    .collect::<Result<Vec<_>, String>>()
            });
            let results = match group_results {
                Ok(results) => results,
                Err(error) => {
                    failed_count += group.len();
                    next_remaining.extend(group.iter().copied());
                    if first_failure.is_none() {
                        first_failure = Some(error);
                    }
                    continue;
                }
            };

            for (job_index, result) in results {
                let (pool_index, keys, response_targets) = &pool_fetch_jobs[job_index];
                match result {
                    Ok(fetched) if fetched.accounts.len() == keys.len() => {
                        pool_snapshot_complete_by_index[*pool_index] = true;
                        pool_snapshot_source_labels[*pool_index] = Some(label.clone());
                        snap2_slot = snap2_slot.max(fetched.slot);
                        if _ba_min_slot == 0 {
                            _ba_min_slot = fetched.slot;
                        } else {
                            _ba_min_slot = _ba_min_slot.min(fetched.slot);
                        }
                        for (response_index, (is_bin_array, target_index)) in
                            response_targets.iter().enumerate()
                        {
                            let account = fetched
                                .accounts
                                .get(response_index)
                                .cloned()
                                .unwrap_or(None);
                            if *is_bin_array {
                                if let Some(destination) = all_ba_accounts.get_mut(*target_index) {
                                    *destination = account;
                                }
                                if let Some(slot) = all_bin_aux_account_slots.get_mut(*target_index)
                                {
                                    *slot = fetched.slot;
                                }
                            } else {
                                if let Some(destination) =
                                    all_dlmm_aux_accounts.get_mut(*target_index)
                                {
                                    *destination = account;
                                }
                                let slot_index = bin_array_keys.len() + *target_index;
                                if let Some(slot) = all_bin_aux_account_slots.get_mut(slot_index) {
                                    *slot = fetched.slot;
                                }
                                if let Some(source) = dlmm_aux_source_labels.get_mut(*target_index)
                                {
                                    *source = Some(label.clone());
                                }
                            }
                        }
                    }
                    Ok(fetched) => {
                        failed_count += 1;
                        next_remaining.push(job_index);
                        if first_failure.is_none() {
                            first_failure = Some(format!(
                                "incomplete response {} of {} accounts",
                                fetched.accounts.len(),
                                keys.len()
                            ));
                        }
                    }
                    Err(error) => {
                        failed_count += 1;
                        next_remaining.push(job_index);
                        if first_failure.is_none() {
                            first_failure = Some(error);
                        }
                    }
                }
            }
        }

        let succeeded = remaining_jobs.len().saturating_sub(failed_count);
        eprintln!(
            "DLMM per-pool warm-up: provider={} attempt={}/{} succeeded={} failed={} remaining={} elapsed_ms={} first_error={}",
            label,
            provider_index + 1,
            candidate_rpcs.len(),
            succeeded,
            failed_count,
            next_remaining.len(),
            provider_started.elapsed().as_millis(),
            first_failure.as_deref().unwrap_or("none")
        );
        remaining_jobs = next_remaining;
    }

    let all_pool_snapshots_complete = pool_fetch_jobs_rejected == 0
        && pool_snapshot_complete_by_index
            .iter()
            .all(|complete| *complete);
    if !remaining_jobs.is_empty() {
        eprintln!(
            "DLMM per-pool warm-up: unresolved_pools={} after {} provider(s)",
            remaining_jobs.len() + pool_fetch_jobs_rejected,
            candidate_rpcs.len()
        );
    }
    let distinct_sources: std::collections::BTreeSet<String> = pool_snapshot_source_labels
        .iter()
        .flatten()
        .cloned()
        .collect();
    if distinct_sources.len() == 1 {
        if let Some(source) = distinct_sources.iter().next() {
            bin_arrays_rpc_label = source.clone();
        }
    } else if distinct_sources.len() > 1 {
        bin_arrays_rpc_label = "MULTI_PROVIDER_WARMUP".to_string();
    }

    let combined_snapshot_min_slot = if _ba_min_slot == 0 {
        snap1_min_slot
    } else {
        snap1_min_slot.min(_ba_min_slot)
    };
    let combined_snapshot_max_slot = snap1_max_slot.max(snap2_slot);
    // Partial inventory warm-up is useful: one failed Pool must not discard
    // 151 independently complete Pool snapshots. Per-pool completeness is
    // tracked below; executable routes still require their own final atomic read.
    let warmup_snapshot_available = dlmm_pairs.is_empty()
        || pool_snapshot_complete_by_index
            .iter()
            .any(|complete| *complete);
    // A broad inventory can naturally span many slots. This diagnostic is
    // deliberately not a route-eligibility gate: each DLMM pool above came
    // from one bounded request, and each executable route is freshly refetched
    // in one <=100-account request with <=4 slot spread.
    let warmup_snapshot_coherent = warmup_snapshot_available
        && distinct_sources.len() <= 1
        && combined_snapshot_max_slot.saturating_sub(combined_snapshot_min_slot) <= 4;
    eprintln!(
        "pool warm-up snapshot: available={} all_pool_requests_complete={} globally_coherent={} bin_arrays={} auxiliary_accounts={} pools={}..{} slots={}..{} spread={} sources={} elapsed_ms={}",
        warmup_snapshot_available,
        all_pool_snapshots_complete,
        warmup_snapshot_coherent,
        all_ba_accounts.len(),
        all_dlmm_aux_accounts.len(),
        pool_snapshot_complete_by_index.iter().filter(|complete| **complete).count(),
        dlmm_pairs.len(),
        combined_snapshot_min_slot,
        combined_snapshot_max_slot,
        combined_snapshot_max_slot.saturating_sub(combined_snapshot_min_slot),
        distinct_sources.len(),
        bin_aux_started.elapsed().as_millis()
    );
    let snapshot_meta = SnapshotMeta::evaluate(
        combined_snapshot_min_slot,
        combined_snapshot_max_slot,
        selected_rpc_label.clone(),
        bin_arrays_rpc_label.clone(),
        4,
        t3,
    );
    let snapshot_fetch_ms = t3.elapsed().as_secs_f64() * 1000.0;

    // External references are diagnostics only; they never decide final profitability.
    let (jup_sol_to_usdc, jup_sol_probe) = probe_jupiter_quote(
        cfg.jupiter_api_key.as_deref(),
        SOL_MINT,
        USDC_MINT,
        10_000_000_000,
    );
    let (jup_usdc_to_sol, jup_usdc_probe) = probe_jupiter_quote(
        cfg.jupiter_api_key.as_deref(),
        USDC_MINT,
        SOL_MINT,
        1_000_000_000,
    );
    let (birdeye_sol_price, birdeye_probe) =
        probe_birdeye_price(cfg.birdeye_api_key.as_deref(), SOL_MINT);
    let (jito_tip_floor_lamports, jito_probe) = fetch_jito_tip_floor_lamports();
    let external_api_probes = vec![jup_sol_probe, jup_usdc_probe, birdeye_probe, jito_probe];

    let base_network_fee_lamports = 5_000u64;
    let priority_fee_microlamports_per_cu =
        get_priority_fee_microlamports(&selected_rpc_url, &target_addrs).unwrap_or(0);
    let observed_priority_fee_total_lamports = ((u128::from(priority_fee_microlamports_per_cu)
        * u128::from(DEFAULT_CU_LIMIT))
        / 1_000_000u128)
        .min(u128::from(u64::MAX)) as u64;
    let priority_fee_total_lamports = execution_cu_fee_lamports(
        cli.execution_mode,
        observed_priority_fee_total_lamports,
        cli.min_cu_fee_lamports,
    );

    let priority_fee_micro = priority_fee_microlamports_per_cu;
    let (blockhash, _blockhash_fetch_ms) =
        get_latest_blockhash(&selected_rpc_url).unwrap_or_else(|_| (String::new(), 0));

    // Decode all fetched BinArrays into per-pool quote maps.
    let t_dec2 = Instant::now();
    let mut bins_per_dlmm = vec![BTreeMap::new(); dlmm_pairs.len()];
    let mut prices_per_dlmm = vec![BTreeMap::new(); dlmm_pairs.len()];
    let mut bin_array_addresses_per_dlmm = vec![Vec::<String>::new(); dlmm_pairs.len()];
    for (index, account) in all_ba_accounts.iter().enumerate() {
        if let Some((owner, data)) = account {
            let pool_index = bin_array_map[index].0;
            if owner == METEORA_DLMM_PROGRAM {
                if let Some(pair) = dlmm_pairs.get(pool_index) {
                    if decode::decode_bin_array_for_pair(
                        &pair.address,
                        data,
                        &mut bins_per_dlmm[pool_index],
                        &mut prices_per_dlmm[pool_index],
                    )
                    .is_ok()
                    {
                        // Only pass existing, owner-verified, decoded BinArray
                        // accounts to the swap instruction. Bitmap-known but
                        // unfetched arrays are rejected by quote-state validation.
                        bin_array_addresses_per_dlmm[pool_index]
                            .push(bin_array_keys[index].clone());
                    }
                }
            }
        }
    }

    let http_src = format!("http:{selected_rpc_label}");
    // Decode reserve balances from individually atomic per-pool warm-up requests.
    // The global inventory is telemetry only and may span more than four slots.
    let mut dlmm_vault_balances = BTreeMap::<String, u128>::new();
    let mut dlmm_mint_decimals = BTreeMap::<String, u8>::new();
    let mut dlmm_aux_account_map = BTreeMap::<String, (String, Vec<u8>)>::new();
    let mut dlmm_aux_response_map = BTreeMap::<String, Option<(String, Vec<u8>)>>::new();
    if warmup_snapshot_available {
        for (key, account) in dlmm_aux_keys.iter().zip(all_dlmm_aux_accounts.iter()) {
            dlmm_aux_response_map.insert(key.clone(), account.clone());
            if let Some((owner, data)) = account {
                dlmm_aux_account_map.insert(key.clone(), (owner.clone(), data.clone()));
                if dlmm_reserve_keys.contains(key)
                    && (owner == SPL_TOKEN_PROGRAM || owner == decode::TOKEN_2022_PROGRAM)
                {
                    if let Ok(amount) = raydium::decode_token_account_amount(data) {
                        dlmm_vault_balances.insert(key.clone(), amount);
                    }
                }
                if dlmm_mint_keys.contains(key) {
                    if let Ok(decimals) = decode::decode_mint_decimals(owner, data) {
                        dlmm_mint_decimals.insert(key.clone(), decimals);
                    }
                }
            }
        }
    }
    // Re-decode every LbPair and its bitmap extension from the SAME RPC batch
    // as its BinArrays. The first pool read is only for discovering PDA keys;
    // it is never mixed with later bin inventory as an executable snapshot.
    let mut dlmm_pair_refresh_complete_by_pool = BTreeMap::<String, bool>::new();
    let mut dlmm_bitmap_coverage_by_pool = BTreeMap::<String, bool>::new();
    for (pool_index, pair) in dlmm_pairs.iter_mut().enumerate() {
        let address = pair.address.clone();
        if !pool_snapshot_complete_by_index
            .get(pool_index)
            .copied()
            .unwrap_or(false)
        {
            dlmm_pair_refresh_complete_by_pool.insert(address, false);
            continue;
        }
        let Some((owner, data)) = dlmm_aux_account_map.get(&pair.address) else {
            dlmm_pair_refresh_complete_by_pool.insert(address, false);
            continue;
        };
        if owner != METEORA_DLMM_PROGRAM {
            dlmm_pair_refresh_complete_by_pool.insert(address, false);
            continue;
        }
        let Ok(mut fresh_pair) = decode_lb_pair(&pair.address, data) else {
            dlmm_pair_refresh_complete_by_pool.insert(address, false);
            continue;
        };
        let bitmap_coverage_complete = if let Ok(bitmap_key) =
            decode::derive_bitmap_extension_pda(&pair.address)
        {
            match dlmm_aux_response_map.get(&bitmap_key) {
                // Confirmed absence proves the inline bitmap is the complete universe.
                Some(None) => true,
                Some(Some((bitmap_owner, bitmap_data))) if bitmap_owner == METEORA_DLMM_PROGRAM => {
                    if let Ok(extension_indices) =
                        decode::decode_bitmap_extension_indices_for_pair(&pair.address, bitmap_data)
                    {
                        fresh_pair
                            .populated_bin_array_indices
                            .extend(extension_indices);
                        fresh_pair.populated_bin_array_indices.sort_unstable();
                        fresh_pair.populated_bin_array_indices.dedup();
                        fresh_pair.bitmap_extension_loaded = true;
                        true
                    } else {
                        false
                    }
                }
                Some(Some(_)) | None => false,
            }
        } else {
            false
        };
        dlmm_bitmap_coverage_by_pool.insert(address.clone(), bitmap_coverage_complete);
        dlmm_pair_refresh_complete_by_pool.insert(address, bitmap_coverage_complete);
        *pair = fresh_pair;
    }
    let dlmm_pair_refresh_complete = !dlmm_pairs.is_empty()
        && dlmm_pairs.iter().all(|pair| {
            dlmm_pair_refresh_complete_by_pool
                .get(&pair.address)
                .copied()
                .unwrap_or(false)
        });
    if dlmm_pairs.is_empty() {
        // No DLMM Pools is vacuously complete; this does not imply liquidity.
        // Keep the report flag false to avoid presenting an empty inventory as ready.
    }

    for (extension_address, owner, data, slot) in &dlmm_bitmap_extension_records {
        market_snapshot.record_account(extension_address, *slot, owner, data.len(), &http_src);
    }
    for (extension_address, slot) in &dlmm_bitmap_extension_absent_records {
        market_snapshot.record_absent_account(extension_address, *slot, &http_src);
    }
    for (i, target_address) in target_addrs.iter().enumerate().take(n_pools) {
        let Some(account_index) = initial_pool_account_indices.get(i).copied() else {
            continue;
        };
        if let Some((owner, data)) = snap1.accounts.get(account_index).and_then(Option::as_ref) {
            market_snapshot.record_account(
                target_address,
                snap1_account_slots
                    .get(account_index)
                    .copied()
                    .unwrap_or(snap1.slot),
                owner,
                data.len(),
                &http_src,
            );
        }
    }
    if let Some((owner, data)) = snap1
        .accounts
        .get(kamino_account_index)
        .and_then(Option::as_ref)
    {
        market_snapshot.record_account(
            KAMINO_SOL_RESERVE_MAIN,
            snap1_account_slots
                .get(kamino_account_index)
                .copied()
                .unwrap_or(snap1.slot),
            owner,
            data.len(),
            &http_src,
        );
    }
    if let Some((owner, data)) = snap1
        .accounts
        .get(sol_mint_account_index)
        .and_then(Option::as_ref)
    {
        market_snapshot.record_account(
            SOL_MINT,
            snap1_account_slots
                .get(sol_mint_account_index)
                .copied()
                .unwrap_or(snap1.slot),
            owner,
            data.len(),
            &http_src,
        );
    }
    if let Some((owner, data)) = snap1
        .accounts
        .get(usdc_mint_account_index)
        .and_then(Option::as_ref)
    {
        market_snapshot.record_account(
            USDC_MINT,
            snap1_account_slots
                .get(usdc_mint_account_index)
                .copied()
                .unwrap_or(snap1.slot),
            owner,
            data.len(),
            &http_src,
        );
    }
    if warmup_snapshot_available {
        for (i, account) in all_ba_accounts.iter().enumerate() {
            let Some((pool_index, array_index)) = bin_array_map.get(i).copied() else {
                continue;
            };
            let Some(source_label) = pool_snapshot_source_labels
                .get(pool_index)
                .and_then(Option::as_deref)
            else {
                continue;
            };
            let source = format!("http:{source_label}");
            let account_slot = all_bin_aux_account_slots.get(i).copied().unwrap_or(0);
            if account_slot == 0 {
                continue;
            }
            if let Some((owner, data)) = account {
                market_snapshot.record_account(
                    &bin_array_keys[i],
                    account_slot,
                    owner,
                    data.len(),
                    &source,
                );
            } else if !dlmm_pairs
                .get(pool_index)
                .is_some_and(|pair| pair.populated_bin_array_indices.contains(&array_index))
            {
                // A confirmed null for a bitmap-proven empty array is an
                // observed absence, not an unknown dependency. A missing
                // bitmap-populated array stays absent and the quote fails closed.
                market_snapshot.record_absent_account(&bin_array_keys[i], account_slot, &source);
            }
        }
        for (index, (key, account)) in dlmm_aux_keys
            .iter()
            .zip(all_dlmm_aux_accounts.iter())
            .enumerate()
        {
            let Some(source_label) = dlmm_aux_source_labels.get(index).and_then(Option::as_deref)
            else {
                continue;
            };
            let source = format!("http:{source_label}");
            let account_slot = all_bin_aux_account_slots
                .get(bin_array_keys.len() + index)
                .copied()
                .unwrap_or(0);
            if account_slot == 0 {
                continue;
            }
            if let Some((owner, data)) = account {
                market_snapshot.record_account(key, account_slot, owner, data.len(), &source);
            } else if bitmap_extension_key_to_pidx.contains_key(key) {
                // Confirmed null means the optional BitmapExtension is absent.
                market_snapshot.record_absent_account(key, account_slot, &source);
            }
        }
    }

    // DW-B timing split: phase 1 (short, confirmed) seeds the overlay state;
    // phase 2 (the remainder of --watch-secs, processed, batched) runs the
    // continuous decay-scheduling/repricing loop after initial verification.
    let phase1_watch_secs = cli.watch_secs.clamp(1, 3);
    let phase2_watch_secs = cli.watch_secs.saturating_sub(phase1_watch_secs);

    // Live WebSocket state update overlay using ONLY the single fastest WS endpoint
    let mut ws_stream_summary: Option<WsStreamSummary> = None;
    // Pair/bitmap changes invalidate the warm-up DLMM snapshot; the next
    // full hydration cycle must rebuild it before quotes become eligible.
    let mut invalidated_dlmm_pools = std::collections::BTreeSet::<usize>::new();
    let t_wss = Instant::now();
    if let Some((ref ws_lbl, ref ws_url)) = best_ws {
        let mut sub_keys: Vec<String> = target_addrs.clone();
        // Subscribe to the broad pool universe plus its highest-value live
        // dependencies. Keep the initial WS fan-out bounded; later dependency
        // changes are handled by the dynamic phase-2 subscription diff.
        let mut sub_seen = target_addrs
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let mut priority_dependencies = bitmap_extension_keys.clone();
        priority_dependencies.extend(bin_array_keys.iter().cloned());
        for pool in &raydium_initial_pools {
            priority_dependencies.extend(pool.required_accounts());
        }
        for key in priority_dependencies {
            if sub_keys.len() >= 256 {
                break;
            }
            if sub_seen.insert(key.clone()) {
                sub_keys.push(key);
            }
        }
        let ba_key_to_pidx: BTreeMap<String, usize> = bin_array_keys
            .iter()
            .zip(bin_array_map.iter())
            .map(|(k, &(pidx, _))| (k.clone(), pidx))
            .collect();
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
        for (extension, &pidx) in &bitmap_extension_key_to_pidx {
            if let Some(pair) = dlmm_pairs.get(pidx) {
                dep_idx.register_account(extension, &pair.address);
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
                    // A fresh LbPair cannot reuse BinArrays/BitmapExtension
                    // decoded from the older snap1/snap2 state.
                    invalidated_dlmm_pools.insert(pos);
                }
            } else if let Some(&pidx) = bitmap_extension_key_to_pidx.get(pk) {
                if upd.slot >= snap1.slot {
                    // Extension contents changed after warm-up hydration.
                    invalidated_dlmm_pools.insert(pidx);
                }
            } else if let Some(pos) = damm_pools.iter().position(|p| &p.address == pk) {
                if upd.slot >= snap1.slot && upd.owner == METEORA_DAMM_V2_PROGRAM {
                    if let Ok(fresh) = decode_damm_v2_pool(pk, &upd.data) {
                        damm_pools[pos] = fresh;
                    }
                }
            } else if let Some(&pidx) = ba_key_to_pidx.get(pk) {
                if upd.slot >= snap2_slot && upd.owner == METEORA_DLMM_PROGRAM {
                    if let Some(pair) = dlmm_pairs.get(pidx) {
                        let _ = decode::decode_bin_array_for_pair(
                            &pair.address,
                            &upd.data,
                            &mut bins_per_dlmm[pidx],
                            &mut prices_per_dlmm[pidx],
                        );
                    }
                }
            }
        }
        let _ = affected_total;
        ws_stream_summary = Some(summary);
    }
    let mut ws_stream_ms = t_wss.elapsed().as_secs_f64() * 1000.0;

    let mut live_pools: Vec<LivePool> = Vec::new();
    let t22_terms = resolve_dlmm_t22_terms(&candidate_rpcs, &dlmm_pairs);
    for (i, pair) in dlmm_pairs.into_iter().enumerate() {
        if !pool_snapshot_complete_by_index
            .get(i)
            .copied()
            .unwrap_or(false)
            || !dlmm_pair_refresh_complete_by_pool
                .get(&pair.address)
                .copied()
                .unwrap_or(false)
        {
            eprintln!(
                "initial build: skipping DLMM pool {} because its own BinArray/Vault/Bitmap snapshot is incomplete",
                pair.address
            );
            continue;
        }
        if invalidated_dlmm_pools.contains(&i) {
            eprintln!(
                "initial build: skipping DLMM pool {} because its pair/bitmap snapshot changed during warm-up",
                pair.address
            );
            continue;
        }
        let (Some(&token_x_t22), Some(&token_y_t22)) = (
            t22_terms.get(&pair.token_x_mint),
            t22_terms.get(&pair.token_y_mint),
        ) else {
            eprintln!(
                "initial build: skipping DLMM pool {} (Token-2022 fee terms unavailable)",
                pair.address
            );
            continue;
        };
        let bin_array_addresses = bin_array_addresses_per_dlmm[i].clone();
        live_pools.push(LivePool::Dlmm {
            pair,
            bins: bins_per_dlmm[i].clone(),
            bin_prices_q64: prices_per_dlmm[i].clone(),
            bin_array_addresses,
            token_x_t22,
            token_y_t22,
        });
    }
    live_pools.extend(build_damm_live_pools(&candidate_rpcs, damm_pools));
    live_pools.extend(raydium_initial_pools);
    let decode_ms = decode_part1_ms + t_dec2.elapsed().as_secs_f64() * 1000.0;

    // Derive SOL/USD strictly from Birdeye or the highest-TVL explicit SOL/USDC
    // pool (orientation-aware, sanity-bounded to $1..$10,000) so an arbitrary
    // token/SOL pool can never corrupt USD profit/borrow metrics.
    let sol_usdc_fallback_price = discovered_dlmm
        .iter()
        .chain(discovered_raydium_clmm.iter())
        .chain(discovered_damm_v2.iter())
        .filter(|p| match (p.token_x.as_deref(), p.token_y.as_deref()) {
            (Some(mx), Some(my)) => {
                (mx == SOL_MINT && my == USDC_MINT) || (mx == USDC_MINT && my == SOL_MINT)
            }
            _ => false,
        })
        .filter_map(|p| {
            let raw = p.current_price?;
            if !raw.is_finite() || raw <= 0.0 {
                return None;
            }
            let usd_per_sol = if p.token_x.as_deref() == Some(SOL_MINT) {
                raw
            } else {
                1.0 / raw
            };
            if (1.0..=10_000.0).contains(&usd_per_sol) {
                Some((p.liquidity_usd, usd_per_sol))
            } else {
                None
            }
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, price)| price);
    let ref_sol_price = birdeye_sol_price
        .filter(|p| p.is_finite() && (1.0..=10_000.0).contains(p))
        .or(sol_usdc_fallback_price)
        .unwrap_or(0.0);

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
        if let Some(sr) = evaluate_split_routing(
            &live_pools[0],
            &live_pools[1],
            SOL_MINT,
            100_000_000_000,
            now_ts,
        ) {
            strategy_2_split_routing.push(sr);
        }
        if let Some(sr) = evaluate_split_routing(
            &live_pools[0],
            &live_pools[1],
            USDC_MINT,
            5_000_000_000,
            now_ts,
        ) {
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
    if !cli.strict_atomic {
        if let Some(ref reserve) = sol_reserve {
            if reserve.mint_pubkey == WSOL_MINT
                && reserve.available_amount > 0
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
                    min_cu_fee_lamports: cli.min_cu_fee_lamports,
                    tip_share_bps: cli.tip_share_bps,
                    min_jito_tip_lamports: cli.min_jito_tip_lamports,
                    extra_token_2022_fee_bps: 0,
                    success_probability_bps: cli.success_probability_bps,
                    failure_cost_lamports: cli.failure_cost_lamports,
                    required_net_profit_raw: arbitrage_lab::policy::policy_v1()
                        .required_net_profit_raw(),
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
    }
    if cli.strict_atomic {
        eprintln!(
            "strict-atomic: skipped cached two-pool optimizer; all executable sizing comes from fresh route snapshots"
        );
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
        let extension_pdas: Vec<Option<String>> = uncached_addrs
            .iter()
            .map(|address| decode::derive_bitmap_extension_pda(address).ok())
            .collect();
        let extension_keys: Vec<String> = extension_pdas.iter().filter_map(Clone::clone).collect();
        let mut combined_pool_keys = uncached_addrs.clone();
        combined_pool_keys.extend(extension_keys);
        let mut fetched_pools: Option<FreshPoolSnapshot> = None;
        for (lbl, url) in &candidate_rpcs {
            match get_multiple_accounts_batched_single_rpc(
                url,
                &combined_pool_keys,
                "confirmed",
                100,
            ) {
                Ok((accounts, min_s, max_s)) if accounts.len() == combined_pool_keys.len() => {
                    let (pool_accounts, extension_accounts) =
                        accounts.split_at(uncached_addrs.len());
                    let mut extension_accounts_by_pool = vec![None; uncached_addrs.len()];
                    let mut extension_offset = 0usize;
                    for (pool_index, extension_pda) in extension_pdas.iter().enumerate() {
                        if extension_pda.is_some() {
                            extension_accounts_by_pool[pool_index] =
                                extension_accounts.get(extension_offset).cloned().flatten();
                            extension_offset += 1;
                        }
                    }
                    fetched_pools = Some(FreshPoolSnapshot {
                        pool_accounts: pool_accounts.to_vec(),
                        extension_accounts_by_pool,
                        min_slot: min_s,
                        max_slot: max_s,
                        rpc_label: lbl.clone(),
                    });
                    break;
                }
                Ok((accounts, min_s, max_s)) => {
                    eprintln!(
                        "cycle pool/BitmapExtension snapshot incomplete from {lbl}: {} of {} accounts at slots {min_s}..{max_s}",
                        accounts.len(),
                        combined_pool_keys.len()
                    );
                }
                Err(error) => {
                    eprintln!("cycle pool/BitmapExtension RPC failed from {lbl}: {error}");
                }
            }
        }
        if let Some(FreshPoolSnapshot {
            pool_accounts: pool_accs,
            extension_accounts_by_pool,
            min_slot: pools_min_slot,
            max_slot: pools_slot,
            rpc_label: pools_lbl,
        }) = fetched_pools
        {
            // Directional usage per pool: input mint(s) this pool is consumed
            // with across all SPFA cycles (rotation preserves per-pool direction).
            let mut usage_inputs: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for cyc in &spfa_negative_cycles {
                for (i, paddr) in cyc.pools.iter().enumerate() {
                    if let Some(inp) = cyc.tokens.get(i) {
                        usage_inputs
                            .entry(paddr.clone())
                            .or_default()
                            .push(inp.clone());
                    }
                }
            }
            let mut decoded_dlmm: Vec<decode::DecodedLbPair> = Vec::new();
            let mut decoded_clmm: Vec<raydium::DecodedRaydiumClmmPool> = Vec::new();
            let mut decoded_cpmm: Vec<raydium::DecodedRaydiumCpmmPool> = Vec::new();
            let mut decoded_amm4: Vec<raydium::DecodedRaydiumAmmV4Pool> = Vec::new();
            let mut decoded_pump: Vec<raydium::DecodedPumpPool> = Vec::new();
            let mut batch_ba_keys: Vec<String> = Vec::new();
            let mut batch_ba_map: Vec<usize> = Vec::new();
            let mut batch_ba_indices: Vec<i64> = Vec::new();
            for (pool_index, (addr, acc_opt)) in
                uncached_addrs.iter().zip(pool_accs.iter()).enumerate()
            {
                if let Some((owner, data)) = acc_opt {
                    if pools_min_slot == pools_slot {
                        market_snapshot.record_account(
                            addr,
                            pools_slot,
                            owner,
                            data.len(),
                            &format!("http:{pools_lbl}"),
                        );
                    }
                    if owner == METEORA_DLMM_PROGRAM {
                        if let Ok(mut pair) = decode_lb_pair(addr, data) {
                            let pidx = decoded_dlmm.len();
                            let center = bin_array_index(pair.params.active_id);
                            let mut populated = pair.populated_bin_array_indices.clone();
                            // BitmapExtension was fetched in the same response as
                            // the LbPair above; do not make a second slot-racing RPC call.
                            if let (Some(ext_pda), Some(Some((ext_owner, ext_data)))) = (
                                extension_pdas.get(pool_index).and_then(Option::as_ref),
                                extension_accounts_by_pool.get(pool_index),
                            ) {
                                if ext_owner == METEORA_DLMM_PROGRAM {
                                    market_snapshot.record_account(
                                        ext_pda,
                                        pools_slot,
                                        ext_owner,
                                        ext_data.len(),
                                        &format!("http:{pools_lbl}"),
                                    );
                                    match decode::decode_bitmap_extension_indices_for_pair(
                                        &pair.address,
                                        ext_data,
                                    ) {
                                        Ok(ext_indices) => {
                                            populated.extend(ext_indices);
                                            populated.sort_unstable();
                                            populated.dedup();
                                            pair.populated_bin_array_indices = populated.clone();
                                            pair.bitmap_extension_loaded = true;
                                        }
                                        Err(error) => eprintln!(
                                            "cycle BitmapExtension decode failed for {}: {error}",
                                            pair.address
                                        ),
                                    }
                                } else {
                                    eprintln!(
                                        "cycle BitmapExtension wrong owner for {}: {}",
                                        pair.address, ext_owner
                                    );
                                }
                            }
                            // 3. Directional selection: nearest populated arrays in
                            // each swap direction this pool is used in (+ window).
                            let mut dirs: Vec<i32> = Vec::new();
                            for inp in usage_inputs.get(&pair.address).cloned().unwrap_or_default()
                            {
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
                                    batch_ba_indices.push(idx);
                                }
                            }
                            decoded_dlmm.push(pair);
                        }
                    } else if owner == METEORA_DAMM_V2_PROGRAM {
                        if let Ok(pool) = decode_damm_v2_pool(addr, data) {
                            pool_cache.insert(addr.clone(), LivePool::DammV2 { pool });
                        }
                    } else if owner == raydium::RAYDIUM_CLMM_PROGRAM {
                        if let Ok(pool) = raydium::decode_raydium_clmm_pool(addr, data) {
                            decoded_clmm.push(pool);
                        }
                    } else if owner == raydium::RAYDIUM_CPMM_PROGRAM {
                        if let Ok(pool) = raydium::decode_raydium_cpmm_pool(addr, data) {
                            decoded_cpmm.push(pool);
                        }
                    } else if owner == raydium::RAYDIUM_AMM_V4_PROGRAM {
                        if let Ok(pool) = raydium::decode_raydium_amm_v4_pool(addr, data) {
                            decoded_amm4.push(pool);
                        }
                    } else if owner == raydium::PUMP_SWAP_PROGRAM {
                        if let Ok(pool) = raydium::decode_pump_pool(addr, data) {
                            decoded_pump.push(pool);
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
                for (_lbl, url) in &candidate_rpcs {
                    if let Ok((cfg_accs, cfg_min_slot, cfg_max_slot)) =
                        get_multiple_accounts_batched_single_rpc(url, &cfg_keys, "confirmed", 100)
                    {
                        for (k, acc_opt) in cfg_keys.iter().zip(cfg_accs) {
                            if let Some((owner, cdata)) = acc_opt {
                                if cfg_min_slot == cfg_max_slot {
                                    market_snapshot.record_account(
                                        k,
                                        cfg_max_slot,
                                        &owner,
                                        cdata.len(),
                                        &format!("http:{_lbl}"),
                                    );
                                }
                                if let Ok(fr) = raydium::decode_raydium_clmm_trade_fee_rate(&cdata)
                                {
                                    cfg_fees.insert(k.clone(), fr);
                                }
                            }
                        }
                        break;
                    }
                }
                let ticks_by_pool = fetch_clmm_tick_boundaries(&candidate_rpcs, &decoded_clmm);
                let t22_terms = resolve_clmm_t22_terms(&candidate_rpcs, &decoded_clmm);
                for pool in decoded_clmm {
                    if let Some(&trade_fee_rate_1e6) = cfg_fees.get(&pool.amm_config) {
                        let (Some(&t0), Some(&t1)) = (
                            t22_terms.get(&pool.token_mint_0),
                            t22_terms.get(&pool.token_mint_1),
                        ) else {
                            continue;
                        };
                        pool_cache.insert(
                            pool.address.clone(),
                            LivePool::RaydiumClmm {
                                ticks: ticks_by_pool
                                    .get(&pool.address)
                                    .cloned()
                                    .unwrap_or_default(),
                                ticks_complete: false,
                                pool,
                                trade_fee_rate_1e6,
                                token_0_t22: t0,
                                token_1_t22: t1,
                            },
                        );
                    }
                }
            }
            for lp in build_cpmm_live_pools(&candidate_rpcs, decoded_cpmm) {
                pool_cache.insert(lp.address().to_string(), lp);
            }
            for lp in build_ammv4_live_pools(&candidate_rpcs, decoded_amm4) {
                pool_cache.insert(lp.address().to_string(), lp);
            }
            for lp in
                build_pump_live_pools(&candidate_rpcs, decoded_pump, Some(&mut market_snapshot))
            {
                pool_cache.insert(lp.address().to_string(), lp);
            }
            let mut bins_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
            let mut prices_vec = vec![BTreeMap::new(); decoded_dlmm.len()];
            let mut loaded_ba_addresses = vec![Vec::<String>::new(); decoded_dlmm.len()];
            if !batch_ba_keys.is_empty() {
                for (_lbl, url) in &candidate_rpcs {
                    match get_multiple_accounts_batched_single_rpc(
                        url,
                        &batch_ba_keys,
                        "confirmed",
                        100,
                    ) {
                        Ok((ba_accs, ba_min_slot, ba_max_slot)) => {
                            eprintln!(
                                "cycle DLMM BinArray batch: requested={} returned={} slots={}..{}",
                                batch_ba_keys.len(),
                                ba_accs.len(),
                                ba_min_slot,
                                ba_max_slot
                            );
                            for (idx, acc_opt) in ba_accs.into_iter().enumerate() {
                                let pidx = batch_ba_map[idx];
                                let Some((owner, data)) = acc_opt else {
                                    eprintln!(
                                        "cycle DLMM BinArray missing pool={} array_index={} pda={}",
                                        decoded_dlmm
                                            .get(pidx)
                                            .map(|pair| pair.address.as_str())
                                            .unwrap_or("unknown"),
                                        batch_ba_indices[idx],
                                        batch_ba_keys[idx]
                                    );
                                    continue;
                                };
                                if ba_min_slot == ba_max_slot {
                                    market_snapshot.record_account(
                                        &batch_ba_keys[idx],
                                        ba_max_slot,
                                        &owner,
                                        data.len(),
                                        &format!("http:{_lbl}"),
                                    );
                                }
                                if owner != METEORA_DLMM_PROGRAM {
                                    eprintln!(
                                        "cycle DLMM BinArray wrong owner pool={} pda={} owner={}",
                                        decoded_dlmm
                                            .get(pidx)
                                            .map(|pair| pair.address.as_str())
                                            .unwrap_or("unknown"),
                                        batch_ba_keys[idx],
                                        owner
                                    );
                                    continue;
                                }
                                if let Some(pair) = decoded_dlmm.get(pidx) {
                                    match decode::decode_bin_array_for_pair(
                                        &pair.address,
                                        &data,
                                        &mut bins_vec[pidx],
                                        &mut prices_vec[pidx],
                                    ) {
                                        Ok(_) => {
                                            loaded_ba_addresses[pidx]
                                                .push(batch_ba_keys[idx].clone());
                                        }
                                        Err(error) => eprintln!(
                                            "cycle DLMM BinArray decode failed pool={} pda={}: {error}",
                                            pair.address,
                                            batch_ba_keys[idx]
                                        ),
                                    }
                                }
                            }
                            break;
                        }
                        Err(error) => {
                            eprintln!("cycle DLMM BinArray RPC failed from {_lbl}: {error}");
                        }
                    }
                }
            }
            // Re-fetch every DLMM route dependency in one final RPC response.
            // The earlier reads are warm-up only; the quote uses these final
            // BinArray bytes, and pool/extension bytes must be unchanged.
            if !decoded_dlmm.is_empty() && decoded_dlmm.len() == uncached_addrs.len() {
                let mut final_snapshot_keys = uncached_addrs.clone();
                let final_extension_keys: Vec<String> =
                    extension_pdas.iter().filter_map(Clone::clone).collect();
                final_snapshot_keys.extend(final_extension_keys.iter().cloned());
                final_snapshot_keys.extend(batch_ba_keys.iter().cloned());

                if final_snapshot_keys.len() <= 100 {
                    if let Some((_, final_snapshot_url)) =
                        candidate_rpcs.iter().find(|(label, _)| label == &pools_lbl)
                    {
                        match get_multiple_accounts_batched_single_rpc(
                            final_snapshot_url,
                            &final_snapshot_keys,
                            "confirmed",
                            100,
                        ) {
                            Ok((final_accounts, final_min_slot, final_max_slot))
                                if final_accounts.len() == final_snapshot_keys.len()
                                    && final_min_slot == final_max_slot =>
                            {
                                let pool_count = uncached_addrs.len();
                                let extension_count = final_extension_keys.len();
                                let (final_pool_accounts, after_pools) =
                                    final_accounts.split_at(pool_count);
                                let (final_extension_accounts, final_bin_array_accounts) =
                                    after_pools.split_at(extension_count);

                                let mut final_extensions_by_pool = vec![None; uncached_addrs.len()];
                                let mut extension_offset = 0usize;
                                for (pool_index, extension_pda) in extension_pdas.iter().enumerate()
                                {
                                    if extension_pda.is_some() {
                                        final_extensions_by_pool[pool_index] =
                                            final_extension_accounts
                                                .get(extension_offset)
                                                .cloned()
                                                .flatten();
                                        extension_offset += 1;
                                    }
                                }

                                // Decode the final pool bytes, not the warm-up
                                // pool state. Active bins can move between the two reads.
                                let mut final_pairs = decoded_dlmm.clone();
                                let mut final_pool_data_complete = true;
                                for (pool_index, (address, account)) in uncached_addrs
                                    .iter()
                                    .zip(final_pool_accounts.iter())
                                    .enumerate()
                                {
                                    let Some((owner, data)) = account else {
                                        final_pool_data_complete = false;
                                        eprintln!(
                                            "atomic DLMM snapshot missing pool account {address}"
                                        );
                                        continue;
                                    };
                                    if owner != METEORA_DLMM_PROGRAM {
                                        final_pool_data_complete = false;
                                        eprintln!(
                                            "atomic DLMM snapshot wrong pool owner {address}: {owner}"
                                        );
                                        continue;
                                    }
                                    match decode_lb_pair(address, data) {
                                        Ok(mut pair) => {
                                            if let Some((extension_owner, extension_data)) =
                                                final_extensions_by_pool[pool_index].as_ref()
                                            {
                                                if extension_owner == METEORA_DLMM_PROGRAM {
                                                    match decode::decode_bitmap_extension_indices_for_pair(
                                                        address,
                                                        extension_data,
                                                    ) {
                                                        Ok(extension_indices) => {
                                                            pair.populated_bin_array_indices
                                                                .extend(extension_indices);
                                                            pair.populated_bin_array_indices
                                                                .sort_unstable();
                                                            pair.populated_bin_array_indices
                                                                .dedup();
                                                            pair.bitmap_extension_loaded = true;
                                                        }
                                                        Err(error) => {
                                                            final_pool_data_complete = false;
                                                            eprintln!(
                                                                "atomic DLMM snapshot BitmapExtension decode failed for {address}: {error}"
                                                            );
                                                        }
                                                    }
                                                } else {
                                                    final_pool_data_complete = false;
                                                    eprintln!(
                                                        "atomic DLMM snapshot BitmapExtension wrong owner for {address}: {extension_owner}"
                                                    );
                                                }
                                            }
                                            let active_array =
                                                bin_array_index(pair.params.active_id);
                                            if decode::needs_bitmap_extension(active_array)
                                                && !pair.bitmap_extension_loaded
                                            {
                                                final_pool_data_complete = false;
                                                eprintln!(
                                                    "atomic DLMM snapshot lacks BitmapExtension coverage for active array {active_array} on {address}"
                                                );
                                            }
                                            final_pairs[pool_index] = pair;
                                        }
                                        Err(error) => {
                                            final_pool_data_complete = false;
                                            eprintln!(
                                                "atomic DLMM snapshot LbPair decode failed for {address}: {error}"
                                            );
                                        }
                                    }
                                }

                                let mut final_bins = vec![BTreeMap::new(); decoded_dlmm.len()];
                                let mut final_prices = vec![BTreeMap::new(); decoded_dlmm.len()];
                                let mut final_loaded_addresses =
                                    vec![Vec::<String>::new(); decoded_dlmm.len()];
                                let mut final_bin_data_complete = true;

                                for (index, account) in final_bin_array_accounts.iter().enumerate()
                                {
                                    let pool_index = batch_ba_map[index];
                                    match account {
                                        Some((owner, data)) if owner == METEORA_DLMM_PROGRAM => {
                                            if let Some(pair) = final_pairs.get(pool_index) {
                                                match decode::decode_bin_array_for_pair(
                                                    &pair.address,
                                                    data,
                                                    &mut final_bins[pool_index],
                                                    &mut final_prices[pool_index],
                                                ) {
                                                    Ok(_) => final_loaded_addresses[pool_index]
                                                        .push(batch_ba_keys[index].clone()),
                                                    Err(error) => {
                                                        final_bin_data_complete = false;
                                                        eprintln!(
                                                            "atomic DLMM snapshot BinArray decode failed pool={} array_index={}: {error}",
                                                            pair.address,
                                                            batch_ba_indices[index]
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                        Some((owner, _)) => {
                                            final_bin_data_complete = false;
                                            eprintln!(
                                                "atomic DLMM snapshot wrong BinArray owner pda={} owner={owner}",
                                                batch_ba_keys[index]
                                            );
                                        }
                                        None => {
                                            let pool_index = batch_ba_map[index];
                                            if final_pairs.get(pool_index).is_some_and(|pair| {
                                                pair.populated_bin_array_indices
                                                    .contains(&batch_ba_indices[index])
                                            }) {
                                                final_bin_data_complete = false;
                                                eprintln!(
                                                    "atomic DLMM snapshot missing bitmap-populated BinArray pool={} array_index={}",
                                                    final_pairs[pool_index].address,
                                                    batch_ba_indices[index]
                                                );
                                            }
                                        }
                                    }
                                }

                                if final_pool_data_complete && final_bin_data_complete {
                                    let final_slot = final_max_slot;
                                    let final_source = format!("http:{pools_lbl}");
                                    for (address, account) in
                                        uncached_addrs.iter().zip(final_pool_accounts.iter())
                                    {
                                        if let Some((owner, data)) = account {
                                            market_snapshot.record_account(
                                                address,
                                                final_slot,
                                                owner,
                                                data.len(),
                                                &final_source,
                                            );
                                        }
                                    }
                                    for (pool_index, extension_pda) in
                                        extension_pdas.iter().enumerate()
                                    {
                                        if let (Some(extension_pda), Some((owner, data))) = (
                                            extension_pda.as_ref(),
                                            final_extensions_by_pool[pool_index].as_ref(),
                                        ) {
                                            if owner == METEORA_DLMM_PROGRAM {
                                                market_snapshot.record_account(
                                                    extension_pda,
                                                    final_slot,
                                                    owner,
                                                    data.len(),
                                                    &final_source,
                                                );
                                            }
                                        }
                                    }
                                    for (address, account) in
                                        batch_ba_keys.iter().zip(final_bin_array_accounts.iter())
                                    {
                                        if let Some((owner, data)) = account {
                                            market_snapshot.record_account(
                                                address,
                                                final_slot,
                                                owner,
                                                data.len(),
                                                &final_source,
                                            );
                                        }
                                    }
                                    decoded_dlmm = final_pairs;
                                    bins_vec = final_bins;
                                    prices_vec = final_prices;
                                    loaded_ba_addresses = final_loaded_addresses;
                                    eprintln!(
                                        "atomic DLMM route snapshot accepted: pools={} bin_arrays={} slot={} provider={}",
                                        uncached_addrs.len(),
                                        batch_ba_keys.len(),
                                        final_slot,
                                        pools_lbl
                                    );
                                } else {
                                    eprintln!(
                                        "atomic DLMM route snapshot rejected: pool_data_complete={} bin_data_complete={} slot={}",
                                        final_pool_data_complete,
                                        final_bin_data_complete,
                                        final_max_slot
                                    );
                                }
                            }
                            Ok((accounts, min_slot, max_slot)) => {
                                eprintln!(
                                    "atomic DLMM route snapshot incomplete: {} of {} accounts at slots {min_slot}..{max_slot}",
                                    accounts.len(),
                                    final_snapshot_keys.len()
                                );
                            }
                            Err(error) => {
                                eprintln!("atomic DLMM route snapshot RPC failed: {error}");
                            }
                        }
                    } else {
                        eprintln!("atomic DLMM route snapshot provider {pools_lbl} is unavailable");
                    }
                } else {
                    eprintln!(
                        "global DLMM inventory finalization skipped: {} accounts exceed one getMultipleAccounts request; each candidate route will be refreshed independently with the 100-account cap",
                        final_snapshot_keys.len()
                    );
                }
            }

            let t22_terms = resolve_dlmm_t22_terms(&candidate_rpcs, &decoded_dlmm);
            for (i, pair) in decoded_dlmm.into_iter().enumerate() {
                let addr = pair.address.clone();
                let (Some(&token_x_t22), Some(&token_y_t22)) = (
                    t22_terms.get(&pair.token_x_mint),
                    t22_terms.get(&pair.token_y_mint),
                ) else {
                    eprintln!("phase-2 fetch: skipping DLMM pool {addr} (Token-2022 fee terms unavailable)");
                    continue;
                };
                let bin_array_addresses = loaded_ba_addresses[i].clone();
                let requested_arrays = batch_ba_map
                    .iter()
                    .filter(|&&pool_index| pool_index == i)
                    .count();
                eprintln!(
                    "cycle DLMM result {}: active_id={} active_array={} requested_arrays={} loaded_arrays={} decoded_bins={} active_bin_loaded={}",
                    addr,
                    pair.params.active_id,
                    bin_array_index(pair.params.active_id),
                    requested_arrays,
                    bin_array_addresses.len(),
                    bins_vec[i].len(),
                    bins_vec[i].contains_key(&pair.params.active_id)
                );
                pool_cache.insert(
                    addr,
                    LivePool::Dlmm {
                        pair,
                        bins: bins_vec[i].clone(),
                        bin_prices_q64: prices_vec[i].clone(),
                        bin_array_addresses,
                        token_x_t22,
                        token_y_t22,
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
            min_cu_fee_lamports: cli.min_cu_fee_lamports,
            tip_share_bps: cli.tip_share_bps,
            min_jito_tip_lamports: cli.min_jito_tip_lamports,
            extra_token_2022_fee_bps: 0,
            success_probability_bps: cli.success_probability_bps,
            failure_cost_lamports: cli.failure_cost_lamports,
            required_net_profit_raw: arbitrage_lab::policy::policy_v1().required_net_profit_raw(),
        });
    let mut rotated_cycles: Vec<RotatedCycle> = Vec::new();
    let mut route_usage_inputs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for candidate in &spfa_negative_cycles {
        for (i, pool_address) in candidate.pools.iter().enumerate() {
            if let Some(input_mint) = candidate.tokens.get(i) {
                route_usage_inputs
                    .entry(pool_address.clone())
                    .or_default()
                    .push(input_mint.clone());
            }
        }
    }

    // Strict route snapshots are independent: fetch them concurrently in small,
    // bounded batches, while each route still gets its own route-local snapshot.
    // Never combine account state across routes or across RPC providers.
    let strict_route_rpcs: Vec<(String, String)> = candidate_rpcs.iter().take(3).cloned().collect();
    eprintln!(
        "strict route RPC set: primary={} providers={} max_in_flight=2",
        strict_route_rpcs
            .first()
            .map(|(label, _)| label.as_str())
            .unwrap_or("none"),
        strict_route_rpcs.len()
    );
    let mut strict_fresh_results: Vec<Option<(MultiHopVerification, RouteSnapshotCheck)>> =
        (0..spfa_negative_cycles.len()).map(|_| None).collect();
    if cli.strict_atomic {
        if let Some(fees) = cycle_fees.as_ref() {
            // Match the RPC warm-up worker cap: the live run showed that four
            // simultaneous route starts trigger SHYFT HTTP 429 responses.
            const MAX_PARALLEL_ROUTE_SNAPSHOTS: usize = 2;
            let mut tasks: Vec<(usize, RotatedCycle)> = Vec::new();
            for (cycle_index, candidate) in spfa_negative_cycles.iter().enumerate() {
                let (tokens, pools) = graph::rotate_cycle_to_preferred_mint(
                    &candidate.tokens,
                    &candidate.pools,
                    &[WSOL_MINT],
                );
                if tokens.first().map(String::as_str) != Some(WSOL_MINT)
                    || tokens.last().map(String::as_str) != Some(WSOL_MINT)
                    || !pools.iter().all(|address| pool_cache.contains_key(address))
                {
                    continue;
                }
                // Do not spend several RPC round trips hydrating adapters that
                // the strict route decoder will reject anyway. This mirrors the
                // exact unsupported-adapter gate in fresh_requote_cycle().
                let atomic_adapter_supported = pools.iter().all(|address| {
                    pool_cache.get(address).is_some_and(|pool| match pool {
                        LivePool::Dlmm { .. } | LivePool::DammV2 { .. } => true,
                        LivePool::RaydiumClmm { pool, .. } => !pool
                            .dynamic_fee_info
                            .is_some_and(|info| i64::try_from(info.last_update_timestamp).is_err()),
                        _ => false,
                    })
                });
                if !atomic_adapter_supported {
                    continue;
                }
                tasks.push((
                    cycle_index,
                    RotatedCycle {
                        canonical_key: candidate.canonical_key.clone(),
                        tokens,
                        pools,
                        api_spread_bps: candidate.net_spread_bps,
                        pool_names: candidate.pool_names.clone(),
                    },
                ));
            }
            let snapshot_id = market_snapshot.snapshot_id;
            eprintln!(
                "strict snapshot prefetch: routes={} max_in_flight={} account_limit=100 required_slot_spread=0",
                tasks.len(),
                MAX_PARALLEL_ROUTE_SNAPSHOTS
            );
            for batch in tasks.chunks(MAX_PARALLEL_ROUTE_SNAPSHOTS) {
                let batch_results = std::thread::scope(|scope| {
                    let handles: Vec<_> = batch
                        .iter()
                        .map(|(cycle_index, route)| {
                            let usage_inputs = &route_usage_inputs;
                            let rpc_endpoints = &strict_route_rpcs;
                            let fee_inputs = fees;
                            let timestamp = now_ts;
                            scope.spawn(move || {
                                let started = Instant::now();
                                let result = fresh_requote_cycle(
                                    route,
                                    usage_inputs,
                                    rpc_endpoints,
                                    snapshot_id,
                                    fee_inputs,
                                    timestamp,
                                );
                                eprintln!(
                                    "strict route worker: index={} elapsed_ms={} verified={}",
                                    cycle_index + 1,
                                    started.elapsed().as_millis(),
                                    result.is_some()
                                );
                                (*cycle_index, result)
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .filter_map(|handle| handle.join().ok())
                        .collect::<Vec<_>>()
                });
                for (cycle_index, result) in batch_results {
                    strict_fresh_results[cycle_index] = result;
                }
            }
        }
    }

    for (cycle_index, cyc) in spfa_negative_cycles.iter().enumerate() {
        if cli.strict_atomic {
            eprintln!(
                "strict route evaluation: start {}/{} hops={} pools={}",
                cycle_index + 1,
                spfa_negative_cycles.len(),
                cyc.pools.len(),
                cyc.pools.join(",")
            );
        }
        // A valid flash-loan cycle must start and finish in the exact WSOL SPL mint.
        let (tokens, pools) =
            graph::rotate_cycle_to_preferred_mint(&cyc.tokens, &cyc.pools, &[WSOL_MINT]);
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
                min_cu_fee_lamports: cli.min_cu_fee_lamports,
                tip_share_bps: cli.tip_share_bps,
                min_jito_tip_lamports: cli.min_jito_tip_lamports,
                extra_token_2022_fee_bps: 0,
                success_probability_bps: cli.success_probability_bps,
                failure_cost_lamports: cli.failure_cost_lamports,
                required_net_profit_raw: arbitrage_lab::policy::policy_v1()
                    .required_net_profit_raw(),
            };
            // Consistency must cover every quote-state account (BinArrays,
            // vaults, configs, tick arrays), not just pool state addresses:
            // expand through each pool's required_accounts().
            let mut snap_required = pools.clone();
            for lp in &cyc_live_pools {
                snap_required.extend(lp.required_accounts());
            }
            snap_required.sort();
            snap_required.dedup();
            let snap_check = market_snapshot.check_route_consistency(&snap_required, 4, true);
            let rc = RotatedCycle {
                canonical_key: cyc.canonical_key.clone(),
                tokens: tokens.clone(),
                pools: pools.clone(),
                api_spread_bps: cyc.net_spread_bps,
                pool_names: cyc.pool_names.clone(),
            };
            rotated_cycles.push(rc.clone());
            // In strict-atomic mode the cached warm-up quote is never eligible.
            // Do not spend a full optimizer budget on it only to discard it below:
            // the authoritative quote is the fresh route-scoped snapshot.
            let mut ver = if cli.strict_atomic {
                verify_multi_hop_cycle(&[], &[], cyc.net_spread_bps, dec, &fees, now_ts)
            } else {
                verify_multi_hop_cycle(
                    &tokens,
                    &cyc_live_pools,
                    cyc.net_spread_bps,
                    dec,
                    &fees,
                    now_ts,
                )
            };
            // The global discovery snapshot is a coarse prefilter only. If a
            // quote looks positive but its dependencies span slots, fetch this
            // route again with a bounded one-call DLMM/DAMM snapshot before
            // deciding eligibility. Never promote the cached quote itself.
            let mut fresh_snapshot_checked = false;
            if cli.strict_atomic {
                // Every cycle gets its own final one-response snapshot and a new
                // exact-in/borrow-size optimization. Cached quotes never qualify,
                // whether their preliminary PnL was positive or negative.
                let fresh_result = strict_fresh_results
                    .get_mut(cycle_index)
                    .and_then(Option::take);
                if let Some((fresh, fresh_check)) = fresh_result {
                    let fresh_snapshot_complete = fresh_check.complete;
                    route_snapshot_checks.push(fresh_check.clone());
                    ver = fresh;
                    fresh_snapshot_checked = true;
                    if !fresh_snapshot_complete {
                        let reason = fresh_check.reason.clone().unwrap_or_else(|| {
                            "route-scoped final snapshot is incomplete".to_string()
                        });
                        invalidate_non_atomic_quote(&mut ver, reason);
                        candidate_registry.non_atomic_evaluated_warnings += 1;
                        candidate_registry.record_exclusion("non_atomic");
                    }
                } else {
                    invalidate_non_atomic_quote(
                        &mut ver,
                        "route-scoped atomic snapshot unavailable, unsupported, or exceeds the 100-account request limit".to_string(),
                    );
                    candidate_registry.non_atomic_evaluated_warnings += 1;
                    candidate_registry.record_exclusion("non_atomic");
                }
            } else if !snap_check.complete {
                let reason = snap_check
                    .reason
                    .clone()
                    .unwrap_or_else(|| "route snapshot is incomplete or non-atomic".to_string());
                invalidate_non_atomic_quote(&mut ver, reason);
                candidate_registry.non_atomic_evaluated_warnings += 1;
                candidate_registry.record_exclusion("non_atomic");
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
            if !fresh_snapshot_checked {
                route_snapshot_checks.push(snap_check);
            }
            if cli.strict_atomic {
                let final_snapshot_complete = fresh_snapshot_checked
                    && route_snapshot_checks
                        .last()
                        .is_some_and(|check| check.complete);
                eprintln!(
                    "strict route evaluation: complete {}/{} profitable={} verified={} snapshot_complete={} snapshot_reason={:?} missing_accounts={:?} loan_raw={} net_profit_raw={} evaluations={} rejection={:?}",
                    cycle_index + 1,
                    spfa_negative_cycles.len(),
                    ver.profitable,
                    ver.onchain_verified,
                    final_snapshot_complete,
                    route_snapshot_checks.last().and_then(|check| check.reason.as_deref()),
                    route_snapshot_checks
                        .last()
                        .map(|check| &check.missing_accounts),
                    ver.optimal_loan_raw,
                    ver.net_profit_raw,
                    ver.search_evaluations,
                    ver.rejection_bucket
                );
            }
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
            let mut auxiliary_to_pools: BTreeMap<String, std::collections::BTreeSet<String>> =
                BTreeMap::new();
            for (addr, lp) in &pool_cache {
                let dependencies = lp.required_accounts();
                dep_idx2.register_pool_dependencies(addr, &dependencies);
                for dependency in dependencies {
                    if dependency != *addr {
                        auxiliary_to_pools
                            .entry(dependency.clone())
                            .or_default()
                            .insert(addr.clone());
                    }
                }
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
            // Subscribe to every declared price/execution dependency. Do not
            // truncate this list: an unsubscribed vault/config/BinArray can
            // silently leave a stale quote eligible for repricing.
            let mut subs: Vec<String> = Vec::new();
            let mut seen_sub: std::collections::BTreeSet<String> =
                std::collections::BTreeSet::new();
            for dependency in auxiliary_to_pools.keys() {
                if seen_sub.insert(dependency.clone()) {
                    subs.push(dependency.clone());
                }
            }
            for p in pool_cache.keys() {
                if seen_sub.insert(p.clone()) {
                    subs.push(p.clone());
                }
            }
            // Kamino WSOL reserve state (available/fee) prices every route:
            // keep it subscribed for the whole watch like any pool dependency.
            if seen_sub.insert(KAMINO_SOL_RESERVE_MAIN.to_string()) {
                subs.push(KAMINO_SOL_RESERVE_MAIN.to_string());
            }
            // Live desired-subscription set for dynamic mid-stream diffs:
            // pools reloaded/added during phase 2 contribute their BinArrays,
            // vaults, configs and tick arrays here (bounded per flush).
            let mut subscribed_set: std::collections::BTreeSet<String> =
                subs.iter().cloned().collect();
            let ws_src2 = format!("ws:{ws_lbl2}");
            let mut on_batch = |batch: &[(String, crate::ws_stream::WsAccountUpdate)],
                                reqs: &mut SubscriptionRequests| {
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
                        let decoded = if let Some(LivePool::Dlmm {
                            pair,
                            bins,
                            bin_prices_q64,
                            ..
                        }) = pool_cache.get_mut(&pool_addr)
                        {
                            upd.owner == METEORA_DLMM_PROGRAM
                                && decode::decode_bin_array_for_pair(
                                    &pair.address,
                                    &upd.data,
                                    bins,
                                    bin_prices_q64,
                                )
                                .is_ok()
                        } else {
                            false
                        };
                        if !decoded {
                            // A malformed or wrong-owner BinArray must never
                            // leave the previous liquidity map quote-eligible.
                            pool_cache.remove(&pool_addr);
                        }
                        updated_pools.insert(pool_addr);
                    } else if pool_cache.contains_key(addr) {
                        let replaced = match pool_cache.get(addr).cloned() {
                            Some(LivePool::Dlmm { .. }) if upd.owner == METEORA_DLMM_PROGRAM => {
                                // LbPair changes can alter active_id, status,
                                // activation, bitmap and fee state. Existing
                                // BinArrays/BitmapExtension are from an older
                                // snapshot and cannot be reused with this pair.
                                // Invalidate until a fresh same-slot hydration
                                // rebuilds the complete DLMM working set.
                                None
                            }
                            Some(LivePool::DammV2 { pool: previous })
                                if upd.owner == METEORA_DAMM_V2_PROGRAM =>
                            {
                                decode_damm_v2_pool(addr, &upd.data)
                                    .ok()
                                    .filter(|fresh| {
                                        fresh.token_a_mint == previous.token_a_mint
                                            && fresh.token_b_mint == previous.token_b_mint
                                    })
                                    .map(|mut pool| {
                                        // Mint fee terms were fetched separately at the current
                                        // epoch. Keep them only while mint identities are stable.
                                        pool.token_a_t22 = previous.token_a_t22;
                                        pool.token_b_t22 = previous.token_b_t22;
                                        pool.token_a_t22_fetched = previous.token_a_t22_fetched;
                                        pool.token_b_t22_fetched = previous.token_b_t22_fetched;
                                        LivePool::DammV2 { pool }
                                    })
                            }
                            Some(LivePool::RaydiumClmm {
                                trade_fee_rate_1e6,
                                ticks,
                                ticks_complete,
                                token_0_t22,
                                token_1_t22,
                                ..
                            }) if upd.owner == raydium::RAYDIUM_CLMM_PROGRAM => {
                                raydium::decode_raydium_clmm_pool(addr, &upd.data).ok().map(
                                    |pool| LivePool::RaydiumClmm {
                                        pool,
                                        trade_fee_rate_1e6,
                                        token_0_t22,
                                        token_1_t22,
                                        ticks,
                                        ticks_complete,
                                    },
                                )
                            }
                            Some(LivePool::RaydiumCpmm {
                                pool: previous,
                                config,
                                vault_0_raw,
                                vault_1_raw,
                                token_0_t22,
                                token_1_t22,
                            }) if upd.owner == raydium::RAYDIUM_CPMM_PROGRAM => {
                                raydium::decode_raydium_cpmm_pool(addr, &upd.data)
                                    .ok()
                                    .filter(|fresh| {
                                        fresh.amm_config == previous.amm_config
                                            && fresh.token_0_vault == previous.token_0_vault
                                            && fresh.token_1_vault == previous.token_1_vault
                                            && fresh.observation_key == previous.observation_key
                                            && fresh.token_0_mint == previous.token_0_mint
                                            && fresh.token_1_mint == previous.token_1_mint
                                    })
                                    .map(|pool| LivePool::RaydiumCpmm {
                                        pool,
                                        config,
                                        vault_0_raw,
                                        vault_1_raw,
                                        token_0_t22,
                                        token_1_t22,
                                    })
                            }
                            Some(LivePool::RaydiumAmmV4 {
                                pool: previous,
                                vault_coin_raw,
                                vault_pc_raw,
                            }) if upd.owner == raydium::RAYDIUM_AMM_V4_PROGRAM => {
                                raydium::decode_raydium_amm_v4_pool(addr, &upd.data)
                                    .ok()
                                    .filter(|fresh| {
                                        fresh.coin_vault == previous.coin_vault
                                            && fresh.pc_vault == previous.pc_vault
                                            && fresh.coin_mint == previous.coin_mint
                                            && fresh.pc_mint == previous.pc_mint
                                    })
                                    .map(|pool| LivePool::RaydiumAmmV4 {
                                        pool,
                                        vault_coin_raw,
                                        vault_pc_raw,
                                    })
                            }
                            _ => None,
                        };
                        if let Some(new_pool) = replaced {
                            pool_cache.insert(addr.clone(), new_pool);
                        } else {
                            // A pool update that cannot be decoded/reconciled
                            // with its existing dependencies makes the quote unusable.
                            pool_cache.remove(addr);
                        }
                        updated_pools.insert(addr.clone());
                    } else if let Some(dependent_pools) = auxiliary_to_pools.get(addr) {
                        for pool_addr in dependent_pools {
                            let refreshed = if let Some(pool_state) = pool_cache.get_mut(pool_addr)
                            {
                                match pool_state {
                                    LivePool::RaydiumCpmm { pool, config, .. }
                                        if addr == &pool.amm_config
                                            && upd.owner == raydium::RAYDIUM_CPMM_PROGRAM =>
                                    {
                                        raydium::decode_cpmm_amm_config(&upd.data)
                                            .map(|fresh| *config = fresh)
                                            .is_ok()
                                    }
                                    LivePool::RaydiumCpmm {
                                        pool, vault_0_raw, ..
                                    } if addr == &pool.token_0_vault
                                        && (upd.owner == pool.token_0_program
                                            || upd.owner == decode::TOKEN_2022_PROGRAM) =>
                                    {
                                        raydium::decode_token_account_amount(&upd.data)
                                            .map(|amount| *vault_0_raw = amount)
                                            .is_ok()
                                    }
                                    LivePool::RaydiumCpmm {
                                        pool, vault_1_raw, ..
                                    } if addr == &pool.token_1_vault
                                        && (upd.owner == pool.token_1_program
                                            || upd.owner == decode::TOKEN_2022_PROGRAM) =>
                                    {
                                        raydium::decode_token_account_amount(&upd.data)
                                            .map(|amount| *vault_1_raw = amount)
                                            .is_ok()
                                    }
                                    LivePool::RaydiumCpmm { pool, .. }
                                        if addr == &pool.observation_key =>
                                    {
                                        true
                                    }
                                    LivePool::RaydiumAmmV4 {
                                        pool,
                                        vault_coin_raw,
                                        ..
                                    } if addr == &pool.coin_vault
                                        && upd.owner == SPL_TOKEN_PROGRAM =>
                                    {
                                        raydium::decode_token_account_amount(&upd.data)
                                            .map(|amount| *vault_coin_raw = amount)
                                            .is_ok()
                                    }
                                    LivePool::RaydiumAmmV4 {
                                        pool, vault_pc_raw, ..
                                    } if addr == &pool.pc_vault
                                        && upd.owner == SPL_TOKEN_PROGRAM =>
                                    {
                                        raydium::decode_token_account_amount(&upd.data)
                                            .map(|amount| *vault_pc_raw = amount)
                                            .is_ok()
                                    }
                                    // CLMM config/tick state and unknown auxiliary
                                    // dependencies are not safely decoded here.
                                    // Invalidate rather than reprice stale state.
                                    _ => false,
                                }
                            } else {
                                false
                            };
                            if !refreshed {
                                pool_cache.remove(pool_addr);
                            }
                            updated_pools.insert(pool_addr.clone());
                        }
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
                    let Some(rc) = rotated_cycles.get(idx) else {
                        continue;
                    };
                    let pools_now = match rc
                        .pools
                        .iter()
                        .map(|a| pool_cache.get(a).cloned())
                        .collect::<Option<Vec<_>>>()
                    {
                        Some(pools) => pools,
                        None => {
                            // A leg was invalidated by this batch (DLMM LbPair change,
                            // malformed BinArray, unrefreshable CLMM/CPMM dependency).
                            // Reload the cycle's pools from a fresh single-source
                            // snapshot instead of leaving the cycle dead until exit;
                            // if the reload is incomplete, invalidate the recorded
                            // verification so a stale profitable result can never be
                            // selected downstream (registry counters adjusted to match).
                            let fetched = fetch_live_pools_fresh(
                                &strict_route_rpcs,
                                &rc.pools,
                                &usage_inputs,
                                &mut market_snapshot,
                                false,
                            );
                            let mut reloaded: Vec<LivePool> = Vec::with_capacity(rc.pools.len());
                            let mut complete = true;
                            for a in &rc.pools {
                                match fetched.get(a) {
                                    Some(lp) => {
                                        pool_cache.insert(a.clone(), lp.clone());
                                        reloaded.push(lp.clone());
                                    }
                                    None => {
                                        complete = false;
                                        break;
                                    }
                                }
                            }
                            if complete {
                                // Register the reloaded pools' dependencies exactly
                                // like the initial build, so updates to their (possibly
                                // new) BinArrays/vaults/configs reprice this cycle.
                                // The end-of-batch dynamic-subscription diff (below)
                                // then subscribes any accounts not yet streaming.
                                for lp in &reloaded {
                                    let addr = lp.address().to_string();
                                    let deps = lp.required_accounts();
                                    dep_idx2.register_pool_dependencies(&addr, &deps);
                                    for d in &deps {
                                        if *d != addr {
                                            auxiliary_to_pools
                                                .entry(d.clone())
                                                .or_default()
                                                .insert(addr.clone());
                                        }
                                    }
                                    if let LivePool::Dlmm {
                                        bin_array_addresses,
                                        ..
                                    } = lp
                                    {
                                        for ba in bin_array_addresses {
                                            dep_idx2.register_account(ba, &addr);
                                            ba_to_pool.insert(ba.clone(), addr.clone());
                                        }
                                    }
                                }
                                reloaded
                            } else {
                                if let Some(pos) = spfa_onchain_verification.iter().position(|v| {
                                    v.cycle_tokens == rc.tokens && v.cycle_pools == rc.pools
                                }) {
                                    let old = spfa_onchain_verification[pos].clone();
                                    registry_remove_verification(&mut candidate_registry, &old);
                                    spfa_onchain_verification[pos].onchain_verified = false;
                                    spfa_onchain_verification[pos].profitable = false;
                                    spfa_onchain_verification[pos].rejection_bucket =
                                        optimizer::RejectionBucket::InsufficientLiquidity;
                                    spfa_onchain_verification[pos].quote_error = Some(
                                        "pool invalidated by WS update and fresh reload incomplete (fail-closed)"
                                            .to_string(),
                                    );
                                    spfa_onchain_verification[pos].note =
                                        "invalidated: WS pool invalidation, reload incomplete"
                                            .to_string();
                                    let new = spfa_onchain_verification[pos].clone();
                                    registry_add_verification(&mut candidate_registry, &new);
                                }
                                continue;
                            }
                        }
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
                        if let Some((fresh, _fresh_snapshot_check)) = fresh_requote_cycle(
                            rc,
                            &usage_inputs,
                            &strict_route_rpcs,
                            market_snapshot.snapshot_id,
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
                                &strict_route_rpcs,
                                market_snapshot.snapshot_id,
                                &fees2,
                                batch_ts,
                            )
                        });
                    let survived = fresh_opt
                        .as_ref()
                        .map(|(verification, _)| verification.profitable)
                        .unwrap_or(false);
                    if let Some((fresh, _fresh_snapshot_check)) = fresh_opt {
                        replace_verification(
                            &mut candidate_registry,
                            &mut spfa_onchain_verification,
                            fresh.clone(),
                        );
                        stream_requotes.push(fresh);
                    }
                    lazy_watchlist.record_trigger(cand, survived);
                }
                // Dynamic subscriptions (Part 2): fail-closed invalidation for
                // accounts whose subscription could not be established, then
                // diff the desired set (current pool cache + Kamino reserve)
                // against active subscriptions. Bounded per flush (256);
                // remainder is picked up next flush. Reloaded pools' new
                // BinArrays/vaults/tick arrays are covered here.
                for failed_pk in std::mem::take(&mut reqs.failed) {
                    for pool_addr in dep_idx2.affected_pools(&failed_pk) {
                        if pool_cache.remove(&pool_addr).is_some() {
                            updated_pools.insert(pool_addr);
                        }
                    }
                    for idx in dep_idx2.affected_cycles(&failed_pk) {
                        let Some(rc) = rotated_cycles.get(idx) else {
                            continue;
                        };
                        if let Some(pos) = spfa_onchain_verification
                            .iter()
                            .position(|v| v.cycle_tokens == rc.tokens && v.cycle_pools == rc.pools)
                        {
                            let old = spfa_onchain_verification[pos].clone();
                            registry_remove_verification(&mut candidate_registry, &old);
                            spfa_onchain_verification[pos].onchain_verified = false;
                            spfa_onchain_verification[pos].profitable = false;
                            spfa_onchain_verification[pos].rejection_bucket =
                                optimizer::RejectionBucket::InsufficientLiquidity;
                            spfa_onchain_verification[pos].quote_error = Some(format!(
                                "subscription failed for {failed_pk}; fail-closed invalidation"
                            ));
                            spfa_onchain_verification[pos].note =
                                "invalidated: dynamic subscription failure".to_string();
                            let new = spfa_onchain_verification[pos].clone();
                            registry_add_verification(&mut candidate_registry, &new);
                        }
                    }
                }
                if !updated_pools.is_empty() {
                    let mut desired: std::collections::BTreeSet<String> =
                        std::collections::BTreeSet::new();
                    desired.insert(KAMINO_SOL_RESERVE_MAIN.to_string());
                    for (addr, lp) in &pool_cache {
                        desired.insert(addr.clone());
                        desired.extend(lp.required_accounts());
                    }
                    let (to_sub, to_unsub) = subscription_diff(&desired, &subscribed_set, 256);
                    for pk in &to_sub {
                        subscribed_set.insert(pk.clone());
                    }
                    for pk in &to_unsub {
                        subscribed_set.remove(pk);
                    }
                    reqs.subscribe.extend(to_sub);
                    reqs.unsubscribe.extend(to_unsub);
                }
            };
            ws_stream_summary_phase2 = Some(stream_account_updates_batched_dynamic(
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
            if !r.profitable || r.optimal_loan_raw == 0 {
                return false;
            }
            let mut required = vec![KAMINO_SOL_RESERVE_MAIN.to_string()];
            for address in [&r.leg1_pool, &r.leg2_pool] {
                let Some(pool) = live_pools.iter().find(|pool| pool.address() == *address) else {
                    return false;
                };
                required.extend(pool.required_accounts());
            }
            required.sort();
            required.dedup();
            market_snapshot
                .check_route_consistency(&required, 0, true)
                .complete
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
    // Diagnostic-only fallback is still an exact on-chain quote with a real
    // selected loan and complete route traces; it is never treated as profitable.
    let best_diagnostic_multi_hop = spfa_onchain_verification
        .iter()
        .filter(|verification| {
            verification.onchain_verified
                && verification.optimal_loan_raw > 0
                && verification.hop_traces.len() >= 2
        })
        .max_by_key(|verification| verification.net_profit_raw);
    let expected_profit_before_tip_lamports = best_route
        .as_ref()
        .map(|br| {
            let net_lamports = br.net_profit_raw;
            net_lamports.saturating_add(i128::from(jito_tip_floor_lamports))
        })
        .or_else(|| {
            best_verified_multi_hop.map(|verification| {
                verification
                    .net_profit_raw
                    .saturating_add(i128::from(jito_tip_floor_lamports))
            })
        })
        .unwrap_or(0);
    let other_costs_lamports =
        base_network_fee_lamports.saturating_add(priority_fee_total_lamports);
    let jito_bid_decision = estimate_landing_aware_jito_tip(
        expected_profit_before_tip_lamports,
        other_costs_lamports,
        jito_tip_floor_lamports,
        jito_max_tip_share_bps,
        min_net_profit_lamports,
    );
    let dynamic_jito_tip_lamports = jito_bid_decision.tip_lamports;
    let best_multi_hop_route = best_verified_multi_hop
        .and_then(|verification| {
            optimizer::route_evaluation_from_multi_hop(
                verification,
                sol_reserve
                    .as_ref()
                    .map(|reserve| reserve.flash_loan_fee_sf)
                    .unwrap_or(0),
                base_network_fee_lamports,
                priority_fee_total_lamports,
                dynamic_jito_tip_lamports,
            )
        })
        .or_else(|| {
            if cli.simulate_anyway {
                best_diagnostic_multi_hop.and_then(|verification| {
                    optimizer::route_evaluation_from_multi_hop(
                        verification,
                        sol_reserve
                            .as_ref()
                            .map(|reserve| reserve.flash_loan_fee_sf)
                            .unwrap_or(0),
                        base_network_fee_lamports,
                        priority_fee_total_lamports,
                        0,
                    )
                })
            } else {
                None
            }
        });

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
    // Deterministic targeted route for `--simulate-fixed <pool1> <pool2>`:
    // fetch exactly those two pools fresh, size with the pure optimizer via
    // optimize_route, and simulate that fixed route (still unprofitable-
    // labeled in the JSON; simulation is read-only regardless).
    let fixed_route_eval: Option<RouteEvaluation> =
        cli.simulate_fixed.clone().and_then(|(a1, a2)| {
            let res = sol_reserve.as_ref()?;
            let usage: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let fetched = fetch_live_pools_fresh(
                &strict_route_rpcs,
                &[a1.clone(), a2.clone()],
                &usage,
                &mut market_snapshot,
                false,
            );
            // Prefer the fresh fetch: quote and transaction build must use
            // the SAME pool snapshot (see replacement below).
            let find_pool = |addr: &str| -> Option<LivePool> {
                fetched.get(addr).cloned().or_else(|| {
                    live_pools
                        .iter()
                        .find(|p| p.address() == addr)
                        .cloned()
                })
            };
            let l1 = match find_pool(&a1) {
                Some(p) => p,
                None => {
                    eprintln!(
                        "simulate-fixed: leg1 pool {a1} not fetched/decoded (fail-closed)"
                    );
                    return None;
                }
            };
            let l2 = match find_pool(&a2) {
                Some(p) => p,
                None => {
                    eprintln!(
                        "simulate-fixed: leg2 pool {a2} not fetched/decoded (fail-closed)"
                    );
                    return None;
                }
            };
            // Replace any pre-existing copies with the exact fetched pools
            // used for quoting, so the transaction builder (which searches
            // live_pools first) cannot silently build from a different
            // snapshot than the one that was quoted.
            for p in [l1.clone(), l2.clone()] {
                match live_pools.iter_mut().find(|x| x.address() == p.address()) {
                    Some(existing) => *existing = p,
                    None => live_pools.push(p),
                }
            }
            let (x0, x1) = l1.token_pair();
            eprintln!(
                "simulate-fixed: leg1 {} quote@10M = {:?}",
                l1.kind(),
                l1.quote(WSOL_MINT, 10_000_000, now_ts).map(|(o, _, _, _)| o)
            );
            eprintln!(
                "simulate-fixed: leg2 {} quote@leg1out = {:?}",
                l2.kind(),
                l1.quote(WSOL_MINT, 10_000_000, now_ts)
                    .and_then(|(o1, _, _, _)| l2.quote(
                        if l2.token_pair().0 == WSOL_MINT {
                            l2.token_pair().1
                        } else {
                            l2.token_pair().0
                        },
                        o1,
                        now_ts
                    ))
                    .map(|(o, _, _, _)| o)
            );
            let mid = if x0 == WSOL_MINT {
                x1
            } else if x1 == WSOL_MINT {
                x0
            } else {
                return None;
            };
            let fees = FeeInputs {
                kamino_flash_fee_sf: res.flash_loan_fee_sf,
                kamino_available_raw: u128::from(res.available_amount),
                base_network_fee_lamports,
                priority_fee_lamports: priority_fee_total_lamports,
                min_loan_lamports: cli.min_loan_lamports,
                wallet_wsol_lamports: cli.wallet_wsol_lamports,
                execution_mode: cli.execution_mode,
                min_cu_fee_lamports: cli.min_cu_fee_lamports,
                tip_share_bps: cli.tip_share_bps,
                min_jito_tip_lamports: cli.min_jito_tip_lamports,
                extra_token_2022_fee_bps: 0,
                success_probability_bps: cli.success_probability_bps,
                failure_cost_lamports: cli.failure_cost_lamports,
                required_net_profit_raw: arbitrage_lab::policy::policy_v1()
                    .required_net_profit_raw(),
            };
            let eval = optimize_route(&l1, &l2, WSOL_MINT, mid, 9, &fees, now_ts);
            eprintln!(
                "simulate-fixed: route {} -> {} loan={} net={} profitable={} evals={} note={} quote_error={:?}",
                eval.leg1_kind,
                eval.leg2_kind,
                eval.optimal_loan_raw,
                eval.net_profit_raw,
                eval.profitable,
                eval.search_evaluations,
                eval.note,
                eval.quote_error
            );
            Some(eval)
        });
    // Best-effort fallback for `--simulate-anyway` diagnostics: the least-bad
    // evaluated route (still labeled unprofitable everywhere it is reported).
    let benchmark_route: Option<RouteEvaluation> = if cli.simulate_fixed.is_some()
        && fixed_route_eval.is_none()
    {
        // The user named a specific route; if it could not be loaded we must
        // never silently substitute the best auto-discovered route into
        // their simulation.
        eprintln!(
            "simulate-fixed: requested pool route could not be loaded/decoded; refusing to substitute another route for simulation (fail-closed)"
        );
        None
    } else {
        fixed_route_eval
            .clone()
            .or_else(
                || match (best_route.clone(), best_multi_hop_route.clone()) {
                    (Some(two_leg), Some(multi_hop)) => {
                        Some(if two_leg.net_profit_raw >= multi_hop.net_profit_raw {
                            two_leg
                        } else {
                            multi_hop
                        })
                    }
                    (Some(two_leg), None) => Some(two_leg),
                    (None, Some(multi_hop)) => Some(multi_hop),
                    (None, None) => None,
                },
            )
            .or_else(|| {
                if cli.simulate_anyway {
                    routes_evaluated
                        .iter()
                        .max_by_key(|r| r.net_profit_raw)
                        .cloned()
                } else {
                    None
                }
            })
    };
    let tx_v1_build_benchmark = benchmark_route.as_ref().and_then(|br| {
        // Verified multi-hop cycles may use pools fetched during SPFA
        // hydration that live only in `pool_cache` (never promoted into
        // `live_pools`). Every lookup in this build must consult both, or
        // a verified profitable multi-hop route silently fails to build.
        let find_route_pool = |addr: &str| -> Option<&LivePool> {
            live_pools
                .iter()
                .find(|p| p.address() == addr)
                .or_else(|| pool_cache.get(addr))
        };
        let res = sol_reserve.as_ref()?;
        let selected_multi_hop = if cli.simulate_fixed.is_none() {
            spfa_onchain_verification.iter().find(|verification| {
                verification.onchain_verified
                    && verification.optimal_loan_raw > 0
                    && verification.hop_traces.len() >= 2
                    && (verification.profitable || cli.simulate_anyway)
                    && best_route
                        .as_ref()
                        .is_none_or(|two_leg| verification.net_profit_raw > two_leg.net_profit_raw)
                    && verification.net_profit_raw == br.net_profit_raw
                    && verification.cycle_pools.first().map(String::as_str)
                        == Some(br.leg1_pool.as_str())
                    && verification.cycle_pools.last().map(String::as_str)
                        == Some(br.leg2_pool.as_str())
            })
        } else {
            None
        };
        let route_tokens = selected_multi_hop
            .map(|verification| verification.cycle_tokens.clone())
            .unwrap_or_else(|| {
                let pool = find_route_pool(&br.leg1_pool);
                match pool.map(LivePool::token_pair) {
                    Some((a, b)) if a == WSOL_MINT => {
                        vec![WSOL_MINT.to_string(), b.to_string(), WSOL_MINT.to_string()]
                    }
                    Some((a, b)) if b == WSOL_MINT => {
                        vec![WSOL_MINT.to_string(), a.to_string(), WSOL_MINT.to_string()]
                    }
                    _ => Vec::new(),
                }
            });
        let route_pools = selected_multi_hop
            .map(|verification| verification.cycle_pools.clone())
            .unwrap_or_else(|| vec![br.leg1_pool.clone(), br.leg2_pool.clone()]);
        if route_tokens.len() < 3
            || route_tokens.len() != route_pools.len() + 1
            || route_tokens.first().map(String::as_str) != Some(WSOL_MINT)
            || route_tokens.last().map(String::as_str) != Some(WSOL_MINT)
        {
            return None;
        }
        for (hop_index, pool_address) in route_pools.iter().enumerate() {
            let pool = find_route_pool(pool_address)?;
            let (token_a, token_b) = pool.token_pair();
            let input_mint = route_tokens.get(hop_index)?;
            let output_mint = route_tokens.get(hop_index + 1)?;
            if !((token_a == input_mint && token_b == output_mint)
                || (token_b == input_mint && token_a == output_mint))
            {
                return None;
            }
        }
        let intermediate_mints: Vec<String> = route_tokens[1..route_tokens.len() - 1].to_vec();
        let user_borrow_ata = derive_ata(&payer, &res.token_program, &res.mint_pubkey).ok()?;
        // Per-mint token-program owners (SPL vs Token-2022) fetched once so
        // ATA derivation and swap metas use the correct program per mint.
        let mut mint_program: BTreeMap<String, String> = BTreeMap::new();
        let mut mint_account_data: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        {
            let mut mints = route_tokens.clone();
            for p in live_pools
                .iter()
                .chain(pool_cache.values())
                .filter(|p| route_pools.iter().any(|address| address == p.address()))
            {
                let (a, b) = p.token_pair();
                mints.push(a.to_string());
                mints.push(b.to_string());
            }
            mints.sort();
            mints.dedup();
            let accs = fetch_accounts_by_rpc(&candidate_rpcs, &mints);
            for (mint, account) in mints.iter().zip(accs.iter()) {
                if let Some((owner, data)) = account {
                    mint_program.insert(mint.clone(), owner.clone());
                    mint_account_data.insert(mint.clone(), data.clone());
                }
            }
        }
        // TransferHook program per mint (fail-closed on malformed TLV).
        // Hook extra accounts use the DLMM SDK fallback: when the hook
        // program requires no resolved extra metas beyond itself, the hook
        // program account itself is passed as the single slice account.
        // Hooks needing resolved ExtraAccountMetaList PDAs will fail
        // simulation closed (documented limitation).
        let mut mint_hook_program: BTreeMap<String, String> = BTreeMap::new();
        for (mint, owner) in &mint_program {
            if let Some(data) = mint_account_data.get(mint) {
                match decode::decode_mint_transfer_hook_program(owner, data) {
                    Ok(Some(program_id)) => {
                        mint_hook_program.insert(mint.clone(), program_id);
                    }
                    Ok(None) => {}
                    Err(_) => return None,
                }
            }
        }
        // Only DAMM v2 and Raydium CPMM have complete Token-2022 transfer-fee
        // terms in their exact quote adapters. DLMM, Raydium CLMM and AMM v4
        // currently do not; do not compose a transaction from a quote that
        // ignored a transfer fee on either side of one of those pools.
        let token_2022_mints: std::collections::BTreeSet<String> = mint_program
            .iter()
            .filter(|(_, owner)| owner.as_str() == decode::TOKEN_2022_PROGRAM)
            .map(|(mint, _)| mint.clone())
            .collect();
        for (hop_index, pool_address) in route_pools.iter().enumerate() {
            let pool = find_route_pool(pool_address)?;
            let input_mint = route_tokens.get(hop_index)?;
            let output_mint = route_tokens.get(hop_index + 1)?;
            let hop_has_token_2022 =
                token_2022_mints.contains(input_mint) || token_2022_mints.contains(output_mint);
            // DLMM exception: T2022 mints whose transfer fee is currently
            // zero need no fee modeling in the DLMM quote (fees would be
            // deducted by the token program on-chain but are zero).
            let dlmm_zero_fee = matches!(pool, LivePool::Dlmm { .. })
                && [input_mint, output_mint].iter().all(|m| {
                    if !token_2022_mints.contains(*m) {
                        return true;
                    }
                    let Some(owner) = mint_program.get(*m) else {
                        return false;
                    };
                    let Some(data) = mint_account_data.get(*m) else {
                        return false;
                    };
                    decode::mint_transfer_fee_terms(owner, data, snap2_slot / 432_000)
                        .map(|(bps, _)| bps == 0)
                        .unwrap_or(false)
                });
            if hop_has_token_2022 && !dlmm_zero_fee && !pool.supports_token_2022_transfer_fees() {
                return None;
            }
        }

        // TransferHook mints: supported only between two DLMM legs, where
        // swap2 RemainingAccountsInfo slices + hook accounts are emitted by
        // make_pool_metas. Any other venue composition rejects fail-closed.
        for (idx, mint) in intermediate_mints.iter().enumerate() {
            if !mint_hook_program.contains_key(mint) {
                continue;
            }
            let prev_dlmm = route_pools
                .get(idx)
                .and_then(|a| find_route_pool(a).map(|p| matches!(p, LivePool::Dlmm { .. })));
            let next_dlmm = route_pools
                .get(idx + 1)
                .and_then(|a| find_route_pool(a).map(|p| matches!(p, LivePool::Dlmm { .. })));
            if prev_dlmm != Some(true) || next_dlmm != Some(true) {
                return None;
            }
        }
        mint_program.insert(WSOL_MINT.to_string(), res.token_program.clone());
        if route_tokens
            .iter()
            .any(|mint| mint != WSOL_MINT && !mint_program.contains_key(mint))
        {
            return None;
        }
        let token_program_for = |mint: &str| -> String {
            mint_program
                .get(mint)
                .cloned()
                .unwrap_or_else(|| SPL_TOKEN_PROGRAM.to_string())
        };
        let mut token_atas: BTreeMap<String, String> = BTreeMap::new();
        token_atas.insert(WSOL_MINT.to_string(), user_borrow_ata.clone());
        let mut ata_creations = vec![crate::tx_builder::AtaCreationSpec {
            ata: user_borrow_ata.clone(),
            mint: res.mint_pubkey.clone(),
            token_program: res.token_program.clone(),
        }];
        let mut created_mints = std::collections::BTreeSet::new();
        for mint in &intermediate_mints {
            if mint == WSOL_MINT || !created_mints.insert(mint.clone()) {
                continue;
            }
            let token_program = token_program_for(mint);
            if token_program != SPL_TOKEN_PROGRAM && token_program != decode::TOKEN_2022_PROGRAM {
                return None;
            }
            let ata = derive_ata(&payer, &token_program, mint).ok()?;
            token_atas.insert(mint.clone(), ata.clone());
            ata_creations.push(crate::tx_builder::AtaCreationSpec {
                ata,
                mint: mint.clone(),
                token_program,
            });
        }

        // Memo program required by DLMM swap2 `memo_program` account:
        // address constraint in local IDL
        // (Solana-DeFi-Knowledge/04-REFERENCES/meteora-dlmm-idl.json swap2).
        const ANCHOR_SPL_MEMO_PROGRAM: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";
        const DAMM_V2_POOL_AUTHORITY: &str = "HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC";

        let event_authority_pda = |program: &str| -> String {
            let prog_bytes = bs58::decode(program).into_vec().unwrap_or_default();
            if prog_bytes.len() != 32 {
                return program.to_string();
            }
            let mut prog = [0u8; 32];
            prog.copy_from_slice(&prog_bytes);
            match crate::decode::find_program_address(&[b"__event_authority"], &prog) {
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
        // DLMM `swap2` (+memo, hook slices before bin arrays), DAMM v2
        // `swap2`, Raydium CLMM `SwapV2`, Raydium CPMM `SwapBaseInput`,
        // Raydium AMM v4 `SwapBaseInV2`.
        // Third return: DLMM swap2 hook slices [(AccountsType, length)].
        let make_pool_metas = |pool_addr: &str,
                               input_mint: &str,
                               _output_mint: &str,
                               input_ata: &str,
                               output_ata: &str|
         -> (String, Vec<AccountMetaSpec>, Vec<(u8, u8)>) {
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
            if let Some(lp) = find_route_pool(pool_addr) {
                match lp {
                    LivePool::Dlmm { pair, bins, .. } => {
                        let center = bin_array_index(pair.params.active_id);
                        // Direction follows the actual input mint, never pool
                        // address ordering: X->Y walks lower bin IDs; Y->X
                        // walks higher IDs. Opposite-side arrays are not
                        // passed to the instruction.
                        let swap_for_y = input_mint == pair.token_x_mint;
                        let mut arr_idx: Vec<i64> =
                            bins.keys().map(|id| bin_array_index(*id)).collect();
                        arr_idx.sort_unstable();
                        arr_idx.dedup();
                        arr_idx.retain(|idx| {
                            if swap_for_y {
                                *idx <= center
                            } else {
                                *idx >= center
                            }
                        });
                        if swap_for_y {
                            arr_idx.reverse();
                        }
                        if arr_idx.is_empty() {
                            return (METEORA_DLMM_PROGRAM.to_string(), Vec::new(), Vec::new());
                        }
                        let uses_extension = arr_idx
                            .iter()
                            .any(|idx| arbitrage_lab::dlmm::requires_bitmap_extension(*idx));
                        let bitmap_ext = if uses_extension {
                            if !pair.bitmap_extension_loaded {
                                return (METEORA_DLMM_PROGRAM.to_string(), Vec::new(), Vec::new());
                            }
                            match decode::derive_bitmap_extension_pda(&pair.address) {
                                Ok(address) => address,
                                Err(_) => {
                                    return (
                                        METEORA_DLMM_PROGRAM.to_string(),
                                        Vec::new(),
                                        Vec::new(),
                                    );
                                }
                            }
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
                            meta(ANCHOR_SPL_MEMO_PROGRAM, false),
                            meta(&event_authority_pda(METEORA_DLMM_PROGRAM), false),
                            meta(METEORA_DLMM_PROGRAM, false),
                        ];
                        // TransferHook slices (X then Y, SDK fallback shape):
                        // when a mint has a hook program, pass the hook
                        // program account itself as the single slice account
                        // (matches DLMM TS SDK when extra-meta resolution
                        // returns empty). Hooks needing resolved PDAs fail
                        // simulation closed - documented limitation.
                        let mut hook_slices: Vec<(u8, u8)> = Vec::new();
                        if let Some(prog) = mint_hook_program.get(&pair.token_x_mint) {
                            hook_slices.push((0, 1));
                            metas.push(meta(prog, false));
                        }
                        if let Some(prog) = mint_hook_program.get(&pair.token_y_mint) {
                            hook_slices.push((1, 1));
                            metas.push(meta(prog, false));
                        }
                        // Only decoded, parent-verified BinArrays in the
                        // active swap direction are supplied, in walk order.
                        for idx in arr_idx {
                            let Ok(pda) = derive_bin_array_pda(&pair.address, idx) else {
                                return (METEORA_DLMM_PROGRAM.to_string(), Vec::new(), Vec::new());
                            };
                            metas.push(meta(&pda, true));
                        }
                        (METEORA_DLMM_PROGRAM.to_string(), metas, hook_slices)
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
                        (METEORA_DAMM_V2_PROGRAM.to_string(), metas, Vec::new())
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
                        let start0 =
                            raydium::tick_array_start_index(pool.tick_current, pool.tick_spacing);
                        let dir: i32 = if zero_for_one { -1 } else { 1 };
                        let starts = [start0, start0.saturating_add(dir.saturating_mul(span))];
                        let needs_ext = starts.iter().any(|s| {
                            let idx = s.div_euclid(span.max(1));
                            !(-512..=511).contains(&idx)
                        });
                        let pool_bytes = bs58::decode(&pool.address).into_vec().unwrap_or_default();
                        if needs_ext && pool_bytes.len() == 32 {
                            if let Some(ext) = pda_under(
                                raydium::RAYDIUM_CLMM_PROGRAM,
                                &[b"pool_tick_array_bitmap_extension", &pool_bytes],
                            ) {
                                metas.push(meta(&ext, true));
                            }
                        }
                        for s in starts {
                            if let Ok(pda) = raydium::derive_tick_array_pda(&pool.address, s) {
                                metas.push(meta(&pda, true));
                            }
                        }
                        (raydium::RAYDIUM_CLMM_PROGRAM.to_string(), metas, Vec::new())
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
                        (raydium::RAYDIUM_CPMM_PROGRAM.to_string(), metas, Vec::new())
                    }
                    LivePool::RaydiumAmmV4 { pool, .. } => {
                        // SwapBaseInV2 (tag 16), 8 accounts:
                        // [token_program, amm, amm_authority, pool_coin,
                        //  pool_pc, user_source, user_dest, user_owner]
                        let authority =
                            pda_under(raydium::RAYDIUM_AMM_V4_PROGRAM, &[b"amm authority"])
                                .unwrap_or_else(|| raydium::RAYDIUM_AMM_V4_PROGRAM.to_string());
                        let metas = vec![
                            meta(&token_program_for(input_mint), false),
                            meta(&pool.address, true),
                            meta(&authority, false),
                            meta(&pool.coin_vault, true),
                            meta(&pool.pc_vault, true),
                            meta(input_ata, true),
                            meta(output_ata, true),
                            signer(&payer),
                        ];
                        (
                            raydium::RAYDIUM_AMM_V4_PROGRAM.to_string(),
                            metas,
                            Vec::new(),
                        )
                    }
                    LivePool::PumpSwap {
                        pool,
                        global_config,
                        fee_config,
                        protocol_fee_recipient,
                        ..
                    } => {
                        // PumpSwap buy_exact_quote_in (quote in, 23 accounts) /
                        // sell (base in, 21 accounts) per official IDL.
                        // Direction sentinel rides hook_slices[0]=(base_is_input as u8, 0),
                        // decoded at the SwapLegSpec push site (pump_base_is_input field).
                        let base_is_input = input_mint == pool.base_mint;
                        let (user_base_ata, user_quote_ata) = if base_is_input {
                            (input_ata, output_ata)
                        } else {
                            (output_ata, input_ata)
                        };
                        let creator_authority = pda_under(
                            raydium::PUMP_SWAP_PROGRAM,
                            &[
                                b"creator_vault",
                                &bs58::decode(&pool.coin_creator)
                                    .into_vec()
                                    .unwrap_or_default(),
                            ],
                        )
                        .unwrap_or_else(|| raydium::PUMP_SWAP_PROGRAM.to_string());
                        let creator_vault_ata = derive_ata(
                            &creator_authority,
                            &token_program_for(&pool.quote_mint),
                            &pool.quote_mint,
                        )
                        .unwrap_or_default();
                        let protocol_fee_ata = derive_ata(
                            protocol_fee_recipient,
                            &token_program_for(&pool.quote_mint),
                            &pool.quote_mint,
                        )
                        .unwrap_or_default();
                        if creator_vault_ata.is_empty() || protocol_fee_ata.is_empty() {
                            return (
                                raydium::PUMP_SWAP_PROGRAM.to_string(),
                                Vec::new(),
                                Vec::new(),
                            );
                        }
                        let user_signer = AccountMetaSpec {
                            pubkey: payer.clone(),
                            is_signer: true,
                            is_writable: true,
                        };
                        let mut metas = vec![
                            meta(&pool.address, true),
                            user_signer,
                            meta(global_config, false),
                            meta(&pool.base_mint, false),
                            meta(&pool.quote_mint, false),
                            meta(user_base_ata, true),
                            meta(user_quote_ata, true),
                            meta(&pool.pool_base_token_account, true),
                            meta(&pool.pool_quote_token_account, true),
                            meta(protocol_fee_recipient, false),
                            meta(&protocol_fee_ata, true),
                            meta(&token_program_for(&pool.base_mint), false),
                            meta(&token_program_for(&pool.quote_mint), false),
                            meta("11111111111111111111111111111111", false),
                            meta(crate::tx_builder::ASSOCIATED_TOKEN_PROGRAM, false),
                            meta(&event_authority_pda(raydium::PUMP_SWAP_PROGRAM), false),
                            meta(raydium::PUMP_SWAP_PROGRAM, false),
                            meta(&creator_vault_ata, true),
                            meta(&creator_authority, false),
                        ];
                        if !base_is_input {
                            // buy_exact_quote_in only: volume accumulators.
                            let global_vol = pda_under(
                                raydium::PUMP_SWAP_PROGRAM,
                                &[b"global_volume_accumulator"],
                            )
                            .unwrap_or_else(|| raydium::PUMP_SWAP_PROGRAM.to_string());
                            let user_vol = pda_under(
                                raydium::PUMP_SWAP_PROGRAM,
                                &[
                                    b"user_volume_accumulator",
                                    &bs58::decode(&payer).into_vec().unwrap_or_default(),
                                ],
                            )
                            .unwrap_or_else(|| raydium::PUMP_SWAP_PROGRAM.to_string());
                            metas.push(meta(&global_vol, false));
                            metas.push(meta(&user_vol, true));
                        }
                        metas.push(meta(fee_config, false));
                        metas.push(meta(raydium::PUMP_FEE_PROGRAM, false));
                        (
                            raydium::PUMP_SWAP_PROGRAM.to_string(),
                            metas,
                            vec![(u8::from(base_is_input), 0u8)],
                        )
                    }
                }
            } else {
                (METEORA_DLMM_PROGRAM.to_string(), Vec::new(), Vec::new())
            }
        };

        let mut swap_legs = Vec::with_capacity(route_pools.len());
        for (hop_index, pool_address) in route_pools.iter().enumerate() {
            let live_pool = find_route_pool(pool_address)?;
            let quoted_boundaries = if let Some(verification) = selected_multi_hop {
                verification.hop_traces.get(hop_index)?.bins_crossed
            } else if hop_index == 0 {
                br.leg1_bins_crossed
            } else {
                br.leg2_bins_crossed
            };
            // The CLMM composer includes the current and one adjacent TickArray
            // only. Two arrays contain at most 120 tick entries; reject larger
            // walks instead of building an instruction missing later arrays.
            if matches!(live_pool, LivePool::RaydiumClmm { .. }) && quoted_boundaries > 120 {
                return None;
            }

            let input_mint = route_tokens.get(hop_index)?;
            let output_mint = route_tokens.get(hop_index + 1)?;
            let input_ata = token_atas.get(input_mint)?;
            let output_ata = token_atas.get(output_mint)?;
            let (program_id, accounts, hook_slices) =
                make_pool_metas(pool_address, input_mint, output_mint, input_ata, output_ata);
            if accounts.is_empty() {
                return None;
            }
            let (amount_in, min_amount_out) = if let Some(verification) = selected_multi_hop {
                let trace = verification.hop_traces.get(hop_index)?;
                if trace.pool_address != *pool_address
                    || trace.input_mint != *input_mint
                    || trace.output_mint != *output_mint
                {
                    return None;
                }
                (
                    u64::try_from(trace.input_amount_raw).ok()?,
                    u64::try_from(trace.net_output_raw).ok()?,
                )
            } else {
                if route_pools.len() != 2 {
                    return None;
                }
                if hop_index == 0 {
                    (
                        u64::try_from(br.optimal_loan_raw).ok()?,
                        u64::try_from(br.leg1_out_raw).ok()?,
                    )
                } else {
                    (
                        u64::try_from(br.leg1_out_raw).ok()?,
                        u64::try_from(br.leg2_out_raw).ok()?,
                    )
                }
            };
            if amount_in == 0 || min_amount_out == 0 {
                return None;
            }
            // PumpSwap direction sentinel from make_pool_metas hook_slices[0]
            // (consumed here; PumpSwap legs carry no hook slices downstream).
            let is_pump = program_id == raydium::PUMP_SWAP_PROGRAM;
            let pump_base_is_input =
                is_pump && hook_slices.first().map(|(t, _)| *t == 1).unwrap_or(false);
            swap_legs.push(SwapLegSpec {
                pump_base_is_input,
                program_id,
                accounts,
                amount_in,
                min_amount_out,
                hook_slices: if is_pump { Vec::new() } else { hook_slices },
            });
        }
        if swap_legs.len() < 2 {
            return None;
        }
        let first_leg = swap_legs.first()?;
        let second_leg = swap_legs.get(1)?;
        let params = FlashArbTxParams {
            payer: payer.clone(),
            blockhash: blockhash.clone(),
            cu_limit: DEFAULT_CU_LIMIT,
            priority_fee_total_lamports,
            loan_amount: u64::try_from(br.optimal_loan_raw).ok()?,
            min_out_leg1: first_leg.min_amount_out,
            min_out_leg2: second_leg.min_amount_out,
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
            user_borrow_ata: user_borrow_ata.clone(),
            ata_creations,
            leg1_program: first_leg.program_id.clone(),
            leg1_accounts: first_leg.accounts.clone(),
            leg2_program: second_leg.program_id.clone(),
            leg2_accounts: second_leg.accounts.clone(),
            leg1_hook_slices: first_leg.hook_slices.clone(),
            leg2_hook_slices: second_leg.hook_slices.clone(),
        };
        match benchmark_tx_v1_build_with_legs(&params, &swap_legs) {
            Ok(b) => {
                if (cli.simulate_positive && br.profitable)
                    || cli.simulate_anyway
                    || cli.simulate_fixed.is_some()
                {
                    let sim_cfg = crate::tx_builder::TxV1Config {
                        compute_unit_limit: params.cu_limit,
                        loaded_accounts_data_size_limit:
                            crate::tx_builder::DEFAULT_LOADED_ACCOUNTS_DATA_SIZE,
                        priority_fee_total_lamports: params.priority_fee_total_lamports,
                        heap_size_bytes: 65_536,
                    };
                    // Diagnostics-only (best-effort unprofitable route): relax
                    // exact-quote min-outs by 0.1% so state drift between
                    // quote and simulation does not mask deeper failures.
                    // Profitable routes keep exact quoted minimums.
                    let sim_params = params.clone();
                    let mut sim_legs = swap_legs.clone();
                    if !br.profitable {
                        for leg in &mut sim_legs {
                            leg.min_amount_out = leg.min_amount_out.saturating_mul(9_990) / 10_000;
                        }
                    }
                    match crate::tx_builder::build_atomic_flash_arb_v1_multihop_instructions(
                        &sim_params,
                        &sim_legs,
                    ) {
                        Ok(sim_ixs) => {
                            match crate::tx_builder::compile_v1_transaction_unsigned(
                                &params.payer,
                                &params.blockhash,
                                &sim_cfg,
                                &sim_ixs,
                            ) {
                                Ok((wire, _, _)) => {
                                    use base64::Engine as _;
                                    simulation_wire_b64 = Some(
                                        base64::engine::general_purpose::STANDARD.encode(&wire),
                                    );
                                }
                                Err(e) => eprintln!(
                                    "simulate-positive: wire compile failed (fail-closed): {e}"
                                ),
                            }
                        }
                        Err(e) => {
                            eprintln!("simulate-positive: sim ix build failed (fail-closed): {e}")
                        }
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

    let dlmm_liquidity_profiles = live_pools
        .iter()
        .filter_map(|pool| {
            pool.dlmm_liquidity_profile(
                snap2_slot,
                warmup_snapshot_available
                    && match pool {
                        LivePool::Dlmm { pair, .. } => dlmm_pair_refresh_complete_by_pool
                            .get(&pair.address)
                            .copied()
                            .unwrap_or(false),
                        _ => false,
                    },
                match pool {
                    LivePool::Dlmm { pair, .. } => dlmm_bitmap_coverage_by_pool
                        .get(&pair.address)
                        .copied()
                        .unwrap_or(false),
                    _ => false,
                },
                &dlmm_vault_balances,
                &dlmm_mint_decimals,
            )
        })
        .collect::<Vec<_>>();

    let report = FullReport {
        mode: "READ_ONLY_LIVE_PROBE_NO_BROADCAST".to_string(),
        tx_standard: "Solana Transaction V1 (SIMD-0385, 0x81, 4096B, Jito Bundle)".to_string(),
        selected_rpc_label,
        selected_ws_label,
        snapshot_slot_pools: snap1.slot,
        snapshot_slot_bin_arrays: snap2_slot,
        bin_array_batch_min_slot: _ba_min_slot,
        bin_array_batch_consistent: warmup_snapshot_coherent,
        dlmm_pair_refresh_complete,
        dlmm_bitmap_coverage_complete_count: dlmm_bitmap_coverage_by_pool
            .values()
            .filter(|complete| **complete)
            .count(),
        slot_spread: snapshot_meta.slot_spread,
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
        wsol_dlmm_discovery,
        trending_discovery,
        discovered_dlmm,
        dlmm_liquidity_profiles,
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
        observed_priority_fee_total_lamports,
        priority_fee_total_lamports,
        jito_tip_floor_lamports,
        helius_health_checks,
        helius_das_mints,
        helius_priority_fee,
        routes_evaluated,
        best_route,
        best_multi_hop_route,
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
    let mut simulation_record: Option<(bool, Option<u64>, Option<String>, u64)> = None;
    if cli.simulate_positive || cli.simulate_fixed.is_some() {
        // Real read-only simulateTransaction on the selected RPC cluster
        // (sigVerify=false, replaceRecentBlockhash=true inside rpc.rs).
        // NEVER signs or broadcasts; any failure is reported verbatim and
        // fail-closed (the route is NOT verified profitable).
        match (&benchmark_route, &simulation_wire_b64) {
            (Some(br), Some(wire))
                if br.profitable || cli.simulate_anyway || cli.simulate_fixed.is_some() =>
            {
                eprintln!(
                    "simulate-positive: simulating unsigned V1 tx for {} {} profitable={} (read-only, no broadcast) ...",
                    br.net_profit_human, br.borrow_symbol, br.profitable
                );
                match crate::rpc::simulate_v1_transaction(&selected_rpc_url, wire) {
                    Ok(res) if res.ok => {
                        eprintln!(
                            "simulate-positive: SIMULATION_OK units_consumed={:?} latency_ms={} (still unsigned/unbroadcast)",
                            res.units_consumed, res.latency_ms
                        );
                        simulation_record = Some((true, res.units_consumed, None, res.latency_ms));
                    }
                    Ok(res) => {
                        eprintln!(
                            "simulate-positive: SIMULATION_FAILED fail-closed err={:?} units_consumed={:?} logs_tail={:?}",
                            res.err, res.units_consumed, res.logs_tail
                        );
                        simulation_record =
                            Some((false, res.units_consumed, res.err.clone(), res.latency_ms));
                    }
                    Err(e) => {
                        eprintln!("simulate-positive: SIMULATION_FAILED fail-closed rpc_error={e}");
                        simulation_record = Some((false, None, Some(e), 0));
                    }
                }
            }
            (Some(br), None)
                if br.profitable || cli.simulate_anyway || cli.simulate_fixed.is_some() =>
            {
                eprintln!(
                    "simulate-positive: SIMULATION_NOT_ATTEMPTED (no unsigned wire could be built; fail-closed)"
                );
            }
            _ => eprintln!(
                "simulate-positive: no profitable route with a built wire; simulation gate inactive"
            ),
        }
    }
    // Optional DB persistence: append JSONL events for db/persist_events.py
    // (no SQLite driver dependency in Rust; Python applicator owns writes).
    if let Some(ref db_path) = cli.persist_db {
        use std::io::Write as _;
        let mut evals: Vec<&RouteEvaluation> = report.routes_evaluated.iter().collect();
        // The simulated route may be a multi-hop evaluation that never
        // entered `routes_evaluated` (2-leg only): register it exactly once
        // so optimization + simulation events link to its evaluation row,
        // for both --simulate-fixed and auto-selected multi-hop routes.
        let sim_eval_index: Option<usize> = benchmark_route.as_ref().map(|br| {
            if let Some(pos) = evals.iter().position(|r| {
                r.leg1_pool == br.leg1_pool
                    && r.leg2_pool == br.leg2_pool
                    && r.optimal_loan_raw == br.optimal_loan_raw
            }) {
                pos
            } else {
                evals.push(br);
                evals.len() - 1
            }
        });
        let slot_val = snap1.slot;
        let mut lines: Vec<String> = Vec::new();
        for r in &evals {
            lines.push(
                serde_json::json!({
                    "kind": "evaluation",
                    "fields": {
                        "leg1_pool": r.leg1_pool, "leg1_kind": r.leg1_kind,
                        "leg2_pool": r.leg2_pool, "leg2_kind": r.leg2_kind,
                        "borrow_mint": r.borrow_mint, "borrow_decimals": r.borrow_decimals,
                        "optimal_loan_raw": r.optimal_loan_raw.to_string(),
                        "gross_profit_raw": r.gross_profit_raw.to_string(),
                        "net_profit_raw": r.net_profit_raw.to_string(),
                        "expected_net_raw": r.expected_net_raw.map(|v| v.to_string()),
                        "success_probability_bps": r.success_probability_bps,
                        "failure_cost_borrow_raw": r.failure_cost_borrow_raw.map(|v| v.to_string()),
                        "required_net_profit_raw": "1",
                        "profitable": if r.profitable { 1 } else { 0 },
                        "search_evaluations": r.search_evaluations,
                        "effective_hi_raw": r.max_reachable_loan_raw.to_string(),
                        "quote_error": r.quote_error, "note": r.note, "slot": slot_val,
                    }
                })
                .to_string(),
            );
        }
        if let Some(idx) = sim_eval_index {
            if let Some(br) = &benchmark_route {
                lines.push(
                    serde_json::json!({
                        "kind": "optimization", "evaluation_index": idx,
                        "fields": {
                            "objective_mode": if br.expected_net_raw.is_some() { "expected" } else { "quoted" },
                            "best_loan_raw": br.optimal_loan_raw.to_string(),
                            "final_out_raw": br.leg2_out_raw.to_string(),
                            "flash_fee_raw": br.kamino_flash_fee_raw.to_string(),
                            "fixed_external_raw": br.network_costs_in_borrow_raw.to_string(),
                            "jito_tip_raw": br.jito_tip_lamports.to_string(),
                            "net_profit_raw": br.net_profit_raw.to_string(),
                            "expected_net_raw": br.expected_net_raw.map(|v| v.to_string()),
                            "evaluations_used": br.search_evaluations,
                            "effective_hi_raw": br.max_reachable_loan_raw.to_string(),
                            "lo_raw": cli.min_loan_lamports.to_string(),
                        }
                    })
                    .to_string(),
                );
            }
        }
        if let Some((ok, units, err, latency)) = simulation_record {
            use sha2::Digest as _;
            let wire_hash = simulation_wire_b64.as_ref().map(|w| {
                let mut h = sha2::Sha256::new();
                h.update(w.as_bytes());
                h.finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            });
            lines.push(
                serde_json::json!({
                    "kind": "simulation", "evaluation_index": sim_eval_index,
                    "fields": {
                        "cluster": report.selected_rpc_label.clone(),
                        "tx_version": "V1",
                        "wire_sha256": wire_hash,
                        "cu_limit": DEFAULT_CU_LIMIT,
                        "priority_fee_lamports": priority_fee_total_lamports,
                        "units_consumed": units,
                        "success": if ok { 1 } else { 0 },
                        "error": err,
                        "latency_ms": latency,
                    }
                })
                .to_string(),
            );
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(db_path)
        {
            for line in &lines {
                let _ = writeln!(f, "{line}");
            }
            eprintln!(
                "persist-db: appended {} events to {db_path} (run db/persist_events.py to commit)",
                lines.len()
            );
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
    #[test]
    fn route_snapshot_keys_are_deduplicated_and_never_chunked_over_100() {
        let keys = build_route_snapshot_keys(
            &["pool-a".to_string(), "pool-b".to_string()],
            &["extension-a".to_string()],
            &["bin-a".to_string(), "bin-b".to_string()],
            &[
                "mint-a".to_string(),
                "mint-b".to_string(),
                "mint-a".to_string(),
            ],
            &["vault-a".to_string()],
        )
        .expect("route fits in one atomic request");
        assert_eq!(keys.len(), 8);
        assert_eq!(keys[0], "pool-a");
        assert_eq!(keys[6], "mint-b");
        assert_eq!(keys[7], "vault-a");

        let oversized: Vec<String> = (0..101).map(|index| format!("account-{index}")).collect();
        assert!(build_route_snapshot_keys(&oversized, &[], &[], &[], &[]).is_err());
    }

    #[test]
    fn dlmm_route_array_budget_stays_within_atomic_rpc_limit() {
        for (pool_count, dlmm_count, extension_count) in
            [(2usize, 2usize, 2usize), (3, 2, 2), (4, 4, 4)]
        {
            let (window, per_direction_cap) =
                dlmm_route_array_budget(pool_count, dlmm_count, extension_count)
                    .expect("route budget should fit");
            let contiguous = usize::try_from(window).expect("non-negative window") * 2 + 1;
            let selected = dlmm_count * (contiguous + per_direction_cap * 2);
            let non_dlmm_count = pool_count - dlmm_count;
            let reserved = pool_count + extension_count + dlmm_count * 5 + non_dlmm_count * 8;
            assert!(reserved + selected <= 100);
        }
        assert!(dlmm_route_array_budget(15, 15, 15).is_none());
        let (window, cap) = dlmm_route_array_budget(3, 2, 2).expect("mixed DLMM/DAMM budget");
        assert_eq!(window, 5);
        assert_eq!(cap, 13);
        assert!(dlmm_route_array_budget(60, 60, 60).is_none());
        assert_eq!(dlmm_route_array_budget(2, 0, 0), Some((0, 0)));
    }
    use crate::decode::find_program_address;
    use crate::tx_builder::{
        compile_v1_transaction_unsigned, compute_dynamic_jito_tip, TxV1Config, TX_V1_VERSION_BYTE,
    };

    #[test]
    fn env_loader_skips_private_keys() {
        let raw = "HELIUS_RPC_URL=https://mainnet.helius-rpc.com/?api-key=REDACTED\nSOLANA_PRIVATE_KEY=secret\nOPERATOR_PUBLIC_KEY=11111111111111111111111111111111\n";
        let cfg = EnvConfig::parse(raw);
        assert!(cfg
            .skipped_secret_key_names
            .contains(&"SOLANA_PRIVATE_KEY".to_string()));
        assert!(!cfg
            .loaded_key_names
            .contains(&"SOLANA_PRIVATE_KEY".to_string()));
    }

    #[test]
    fn pda_derivation_is_off_curve() {
        let prog = [1u8; 32];
        let (pda, _) =
            find_program_address(&[b"bin_array", &[2u8; 32], &0i64.to_le_bytes()], &prog)
                .expect("valid off-curve PDA");
        assert!(curve25519_dalek::edwards::CompressedEdwardsY(pda)
            .decompress()
            .is_none());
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
        let out_y =
            crate::decode::dlmm_swap_in_bin_safe(big_in, q64, true).expect("no overflow X->Y");
        assert_eq!(out_y, big_in);
        let out_x =
            crate::decode::dlmm_swap_in_bin_safe(big_in, q64, false).expect("no overflow Y->X");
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
        // SIMD-0385 layout (solana-sdk byte_layout_with_config pattern):
        // [0]=0x81 [1..4]=header [4..8]=mask 0x1F [8..40]=blockhash
        // [40]=num_instructions [41]=num_addresses [42..]=addresses
        // then config values priority(u64),cu(u32),loaded(u32),heap(u32),
        // then ix headers, then payloads.
        assert_eq!(wire[1], 1); // num_required_signatures (payer only)
        assert_eq!(u32::from_le_bytes(wire[4..8].try_into().unwrap()), 0x1F);
        assert_eq!(wire[40], 1); // num_instructions
        assert_eq!(usize::from(wire[41]), count); // num_addresses
        let cfg_off = 42 + 32 * count;
        assert_eq!(
            u64::from_le_bytes(wire[cfg_off..cfg_off + 8].try_into().unwrap()),
            10_000
        );
        assert_eq!(
            u32::from_le_bytes(wire[cfg_off + 8..cfg_off + 12].try_into().unwrap()),
            450_000
        );
        assert_eq!(
            u32::from_le_bytes(wire[cfg_off + 12..cfg_off + 16].try_into().unwrap()),
            16 * 1024 * 1024
        );
        assert_eq!(
            u32::from_le_bytes(wire[cfg_off + 16..cfg_off + 20].try_into().unwrap()),
            65_536
        );
        let hdr_off = cfg_off + 20;
        assert_eq!(usize::from(wire[hdr_off + 1]), 1); // num_accounts
        assert_eq!(
            u16::from_le_bytes(wire[hdr_off + 2..hdr_off + 4].try_into().unwrap()),
            4
        );
        assert_eq!(&wire[hdr_off + 4..hdr_off + 9], &[0, 1, 2, 3, 4]);
        assert!(wire[msg_len..].iter().all(|&b| b == 0)); // zero tail sig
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
            ata_creations: vec![],
            leg1_program: arbitrage_lab::policy::METEORA_DLMM_PROGRAM.to_string(),
            leg1_accounts: vec![],
            leg2_program: arbitrage_lab::policy::METEORA_DLMM_PROGRAM.to_string(),
            leg2_accounts: vec![],
            leg1_hook_slices: vec![],
            leg2_hook_slices: vec![],
        };
        let ixs_zero = tx_builder::build_atomic_flash_arb_v1_instructions(&params_zero)
            .expect("build 2-leg v1 instructions");
        assert_eq!(ixs_zero.len(), 4); // borrow, swap1, swap2, repay (NO tip!)

        let mut params_tip = params_zero;
        params_tip.dynamic_jito_tip_lamports = 25_000;
        let ixs_tip = tx_builder::build_atomic_flash_arb_v1_instructions(&params_tip)
            .expect("build 2-leg v1 instructions with tip");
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
        assert_eq!(
            tx_builder::compute_ev_jito_tip(10_000, 5_000, 1_000, 5_000, 2_500, 1_000),
            0
        );
        assert_eq!(
            tx_builder::compute_ev_jito_tip(100_000, 5_000, 1_000, 8_000, 2_500, 1_000),
            25_000
        );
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
            ata_creations: vec![tx_builder::AtaCreationSpec {
                ata: payer.to_string(),
                mint: payer.to_string(),
                token_program: SPL_TOKEN_PROGRAM.to_string(),
            }],
            leg1_program: payer.to_string(),
            leg1_accounts: vec![],
            leg2_program: payer.to_string(),
            leg2_accounts: vec![],
            leg1_hook_slices: vec![],
            leg2_hook_slices: vec![],
        };
        let legs_3 = vec![
            tx_builder::SwapLegSpec {
                pump_base_is_input: false,
                program_id: arbitrage_lab::policy::METEORA_DLMM_PROGRAM.to_string(),
                accounts: vec![],
                amount_in: 100,
                min_amount_out: 90,
                hook_slices: vec![],
            },
            tx_builder::SwapLegSpec {
                pump_base_is_input: false,
                program_id: arbitrage_lab::policy::METEORA_DLMM_PROGRAM.to_string(),
                accounts: vec![],
                amount_in: 90,
                min_amount_out: 80,
                hook_slices: vec![],
            },
            tx_builder::SwapLegSpec {
                pump_base_is_input: false,
                program_id: arbitrage_lab::policy::METEORA_DLMM_PROGRAM.to_string(),
                accounts: vec![],
                amount_in: 80,
                min_amount_out: 105,
                hook_slices: vec![],
            },
        ];
        let ixs = tx_builder::build_atomic_flash_arb_v1_multihop_instructions(&params, &legs_3)
            .expect("build 3-hop v1 instructions");
        assert_eq!(ixs.len(), 7); // ATA + borrow + 3 swaps + repay + tip
        assert_eq!(ixs[5].data[16], 1); // borrow index follows the ATA creation
        let benchmark = tx_builder::benchmark_tx_v1_build_with_legs(&params, &legs_3)
            .expect("benchmark exact 3-hop transaction");
        assert_eq!(benchmark.instruction_count, 7);
        assert_eq!(benchmark.borrow_ix_index, 1);
        assert_eq!(benchmark.repay_ix_index, 5);
        assert!(!benchmark.broadcast_performed);
        assert!(!benchmark.jito_bundle.submission_performed);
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
            "--wsol-dlmm-discovery-only".into(),
            "--targeted-only".into(),
            "--jsonl-out".into(),
            "out.jsonl".into(),
        ];
        let opts = parse_cli_options(&args);
        assert_eq!(opts.watch_secs, 30);
        assert_eq!(opts.max_hops, 6);
        assert!(opts.simulate_positive);
        assert!(opts.wsol_dlmm_discovery_only);
        assert!(opts.targeted_only);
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
        assert_eq!(
            opts.discovery_pairs[1].mint_b,
            "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"
        );
    }

    #[test]
    fn jito_uses_its_configured_cu_fee_not_market_priority_estimate() {
        assert_eq!(
            execution_cu_fee_lamports(optimizer::ExecutionMode::Jito, 6_758, 1_000),
            1_000
        );
        assert_eq!(
            execution_cu_fee_lamports(optimizer::ExecutionMode::Rpc, 6_758, 1_000),
            6_758
        );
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
        assert!(
            down.contains(&-18) && down.contains(&-8),
            "window -5..=5 always present"
        );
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
        // DLMM swap2: 28B (disc + in + min + empty RemainingAccountsInfo vec)
        let dlmm = crate::tx_builder::encode_swap_leg_data(
            arbitrage_lab::policy::METEORA_DLMM_PROGRAM,
            7,
            9,
            &[],
        )
        .expect("dlmm encoding");
        assert_eq!(dlmm.len(), 28);
        assert_eq!(&dlmm[..8], &[65, 75, 63, 76, 235, 91, 91, 136]);
        assert_eq!(u64::from_le_bytes(dlmm[8..16].try_into().unwrap()), 7);
        assert_eq!(u32::from_le_bytes(dlmm[24..28].try_into().unwrap()), 0);
        // DLMM swap2 with hook slices X+Y: count=2, entries [(0,1),(1,1)]
        let dlmm_hook = crate::tx_builder::encode_swap_leg_data(
            arbitrage_lab::policy::METEORA_DLMM_PROGRAM,
            7,
            9,
            &[(0, 1), (1, 1)],
        )
        .expect("dlmm hook encoding");
        assert_eq!(dlmm_hook.len(), 32);
        assert_eq!(u32::from_le_bytes(dlmm_hook[24..28].try_into().unwrap()), 2);
        assert_eq!(&dlmm_hook[28..32], &[0, 1, 1, 1]);
        // Invalid slice type for swaps fails closed.
        assert!(crate::tx_builder::encode_swap_leg_data(
            arbitrage_lab::policy::METEORA_DLMM_PROGRAM,
            7,
            9,
            &[(4, 1)],
        )
        .is_err());
        // Slices on non-DLMM venues fail closed.
        assert!(crate::tx_builder::encode_swap_leg_data(
            arbitrage_lab::policy::METEORA_DAMM_V2_PROGRAM,
            7,
            9,
            &[(0, 1)],
        )
        .is_err());
        // DAMM v2 swap2: 25B (disc + amount_0 + amount_1 + swap_mode ExactIn=0)
        let damm = crate::tx_builder::encode_swap_leg_data(
            arbitrage_lab::policy::METEORA_DAMM_V2_PROGRAM,
            7,
            9,
            &[],
        )
        .expect("damm encoding");
        assert_eq!(damm.len(), 25);
        assert_eq!(&damm[..8], &[65, 75, 63, 76, 235, 91, 91, 136]);
        assert_eq!(damm[24], 0);
        // AMM v4 SwapBaseInV2: tag 16 + in + min = 17B
        let amm4 = crate::tx_builder::encode_swap_leg_data(
            crate::raydium::RAYDIUM_AMM_V4_PROGRAM,
            7,
            9,
            &[],
        )
        .expect("amm v4 encoding");
        assert_eq!(amm4.len(), 17);
        assert_eq!(amm4[0], 16);
        assert_eq!(u64::from_le_bytes(amm4[1..9].try_into().unwrap()), 7);
        // CPMM swap_base_input: 24B distinct disc
        let cpmm = crate::tx_builder::encode_swap_leg_data(
            crate::raydium::RAYDIUM_CPMM_PROGRAM,
            7,
            9,
            &[],
        )
        .expect("cpmm encoding");
        assert_eq!(cpmm.len(), 24);
        assert_eq!(&cpmm[..8], &[143, 190, 90, 218, 196, 30, 51, 222]);
        // CLMM swap_v2: 41B disc + amount + threshold + sqrt_limit(0) + is_base_input(1)
        let clmm = crate::tx_builder::encode_swap_leg_data(
            crate::raydium::RAYDIUM_CLMM_PROGRAM,
            7,
            9,
            &[],
        )
        .expect("clmm encoding");
        assert_eq!(clmm.len(), 41);
        assert_eq!(&clmm[..8], &[43, 4, 237, 11, 26, 201, 30, 98]);
        assert_eq!(u64::from_le_bytes(clmm[8..16].try_into().unwrap()), 7);
        assert_eq!(u64::from_le_bytes(clmm[16..24].try_into().unwrap()), 9);
        assert_eq!(clmm[24..40], [0u8; 16]);
        assert_eq!(clmm[40], 1);
        // Unknown program must fail closed (no cross-venue fallback encoding).
        let unknown =
            crate::tx_builder::encode_swap_leg_data("11111111111111111111111111111111", 7, 9, &[]);
        assert!(
            unknown.is_err(),
            "unknown program must not encode: {unknown:?}"
        );
    }

    #[test]
    fn v1_compile_rejects_invalid_budgets_and_oversized_instruction_parts() {
        let payer = "11111111111111111111111111111111";
        let base_cfg = TxV1Config {
            compute_unit_limit: 450_000,
            loaded_accounts_data_size_limit: 16 * 1024 * 1024,
            priority_fee_total_lamports: 10_000,
            heap_size_bytes: 65_536,
        };
        let ixs = vec![tx_builder::IxSpec {
            program_id: payer.to_string(),
            accounts: vec![],
            data: vec![1],
        }];
        for bad in [
            TxV1Config {
                compute_unit_limit: 0,
                ..base_cfg.clone()
            },
            TxV1Config {
                compute_unit_limit: 1_400_001,
                ..base_cfg.clone()
            },
            TxV1Config {
                loaded_accounts_data_size_limit: 0,
                ..base_cfg.clone()
            },
            TxV1Config {
                loaded_accounts_data_size_limit: 64 * 1024 * 1024 + 1,
                ..base_cfg.clone()
            },
        ] {
            assert!(
                compile_v1_transaction_unsigned(payer, payer, &bad, &ixs).is_err(),
                "invalid budget must be rejected: {bad:?}"
            );
        }
        // Boundary values are accepted.
        let edge_cfg = TxV1Config {
            compute_unit_limit: 1_400_000,
            loaded_accounts_data_size_limit: 64 * 1024 * 1024,
            ..base_cfg.clone()
        };
        assert!(compile_v1_transaction_unsigned(payer, payer, &edge_cfg, &ixs).is_ok());
        // Oversized instruction parts must error, never truncate.
        let many_accounts = vec![tx_builder::IxSpec {
            program_id: payer.to_string(),
            accounts: (0..256)
                .map(|_| AccountMetaSpec {
                    pubkey: payer.to_string(),
                    is_signer: false,
                    is_writable: false,
                })
                .collect(),
            data: vec![1],
        }];
        assert!(compile_v1_transaction_unsigned(payer, payer, &base_cfg, &many_accounts).is_err());
        let big_data = vec![tx_builder::IxSpec {
            program_id: payer.to_string(),
            accounts: vec![],
            data: vec![0u8; 65_536],
        }];
        assert!(compile_v1_transaction_unsigned(payer, payer, &base_cfg, &big_data).is_err());
    }
}

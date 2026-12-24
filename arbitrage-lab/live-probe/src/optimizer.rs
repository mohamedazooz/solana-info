use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{BinState, LbPairParams};
use arbitrage_lab::math::{
    dlmm_fee_amount, dlmm_total_fee_rate, kamino_flash_loan_fee, DLMM_MAX_FEE_RATE,
};
use serde::Serialize;

use crate::decode::{
    dlmm_swap_in_bin_safe, quote_damm_v2_exact_in, DecodedDammV2Pool,
    DecodedLbPair, SOL_MINT, WSOL_MINT,
};
use crate::lazy_decay_sniper::{dlmm_fee_rate_at_timestamp, DecayWatchStage};

#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum LivePool {
    Dlmm {
        pair: DecodedLbPair,
        bins: BTreeMap<i32, BinState>,
        bin_prices_q64: BTreeMap<i32, u128>,
        bin_array_addresses: Vec<String>,
    },
    DammV2 {
        pool: DecodedDammV2Pool,
    },
    RaydiumClmm {
        pool: crate::raydium::DecodedRaydiumClmmPool,
        trade_fee_rate_1e6: u32,
        /// Fetched tick boundaries (decoded TickArrayState entries) for
        /// multi-tick walking; empty = active-range-only quote.
        ticks: Vec<arbitrage_lab::venues::ClmmTickBoundary>,
        /// True only when the caller fetched bitmap + neighboring arrays and
        /// asserts no further initialized ticks exist in either direction.
        ticks_complete: bool,
    },
    RaydiumCpmm {
        pool: crate::raydium::DecodedRaydiumCpmmPool,
        config: crate::raydium::DecodedCpmmAmmConfig,
        vault_0_raw: u128,
        vault_1_raw: u128,
    },
}

/// Exact-in DLMM quote using the live on-chain Q64.64 `bin.price` stored inside each `BinArray`.
/// Avoids `MAX_PRICE_EXPONENT=10_000` rejection on real SOL/USDC pools whose `active_id` is e.g. `-28_354`.
fn quote_dlmm_live(
    params: &LbPairParams,
    bins: &BTreeMap<i32, BinState>,
    bin_prices_q64: &BTreeMap<i32, u128>,
    amount_in_raw: u128,
    swap_for_y: bool,
    now_ts: i64,
    max_bins: usize,
) -> Result<(u128, u128, u128, usize), String> {
    let mut remaining = amount_in_raw;
    let mut volatility = params.updated_volatility(now_ts);
    let base_fee = params.base_fee_rate().map_err(|e| e.to_string())?;

    let mut active_id = params.active_id;
    let direction: i32 = if swap_for_y { -1 } else { 1 };
    let mut total_out = 0u128;
    let mut total_fee = 0u128;
    let mut last_rate = base_fee;
    let mut bins_crossed = 0usize;

    for _ in 0..max_bins {
        if remaining == 0 {
            break;
        }
        let Some(bin) = bins.get(&active_id).copied() else {
            // Missing from the fetched map means the bin array was never fetched
            // or does not exist on-chain (zero liquidity there). Mirror on-chain
            // bitmap traversal (`getNextBinArrayIndexWithLiquidity`): jump to the
            // next fetched bin in the swap direction instead of failing. Only
            // fail when no fetched bin remains in that direction.
            let next = if direction > 0 {
                bins.range((active_id + 1)..).next().map(|(id, _)| *id)
            } else {
                bins.range(..active_id).next_back().map(|(id, _)| *id)
            };
            match next {
                Some(id) => {
                    active_id = id;
                    continue;
                }
                None => {
                    return Err(format!(
                        "incomplete liquidity across fetched BinArrays: no fetched bin beyond {active_id} in swap direction"
                    ));
                }
            }
        };
        let available_out = if swap_for_y {
            bin.amount_y
        } else {
            bin.amount_x
        };
        if available_out == 0 {
            active_id = active_id.saturating_add(direction);
            continue;
        }
        let Some(&price_q64) = bin_prices_q64.get(&active_id) else {
            return Err(format!("missing price_q64 for bin {active_id}"));
        };
        if price_q64 == 0 {
            return Err("zero bin price".to_string());
        }

        let rate = dlmm_total_fee_rate(
            base_fee,
            volatility,
            u128::from(params.bin_step_bps),
            params.variable_fee_control,
            DLMM_MAX_FEE_RATE,
        )
        .map_err(|e| e.to_string())?;
        last_rate = rate;

        let step_out_and_fee = |input: u128| -> Result<(u128, u128), String> {
            if params.fee_on_input {
                let fee = dlmm_fee_amount(input, rate, true).map_err(|e| e.to_string())?;
                let out = dlmm_swap_in_bin_safe(input.saturating_sub(fee), price_q64, swap_for_y)?;
                Ok((out, fee))
            } else {
                let gross = dlmm_swap_in_bin_safe(input, price_q64, swap_for_y)?;
                let fee = dlmm_fee_amount(gross, rate, false).map_err(|e| e.to_string())?;
                Ok((gross.saturating_sub(fee), fee))
            }
        };

        let (full_out, full_fee) = step_out_and_fee(remaining)?;
        let (step_in, step_out_amt, step_fee) = if full_out <= available_out {
            (remaining, full_out, full_fee)
        } else {
            let mut lo = 0u128;
            let mut hi = remaining;
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if step_out_and_fee(mid)?.0 <= available_out {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            if lo == 0 {
                active_id = active_id.saturating_add(direction);
                continue;
            }
            let (o, f) = step_out_and_fee(lo)?;
            (lo, o, f)
        };

        remaining = remaining.saturating_sub(step_in);
        total_out = total_out.saturating_add(step_out_amt);
        total_fee = total_fee.saturating_add(step_fee);
        bins_crossed += 1;

        if remaining > 0 {
            active_id = active_id.saturating_add(direction);
            let dist = i64::from(params.index_reference).abs_diff(i64::from(active_id)) as u128;
            volatility = (params.volatility_reference + dist * 10_000)
                .min(params.max_volatility_accumulator);
        }
    }

    if remaining > 0 {
        return Err(format!(
            "incomplete liquidity across fetched BinArrays: exhausted {max_bins} bin steps at bin {active_id} with {remaining} input remaining"
        ));
    }
    Ok((total_out, total_fee, last_rate, bins_crossed))
}

impl LivePool {
    pub fn address(&self) -> &str {
        match self {
            LivePool::Dlmm { pair, .. } => &pair.address,
            LivePool::DammV2 { pool } => &pool.address,
            LivePool::RaydiumClmm { pool, .. } => &pool.address,
            LivePool::RaydiumCpmm { pool, .. } => &pool.address,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            LivePool::Dlmm { .. } => "DLMM",
            LivePool::DammV2 { .. } => "DAMM_V2",
            LivePool::RaydiumClmm { .. } => "RAYDIUM_CLMM",
            LivePool::RaydiumCpmm { .. } => "RAYDIUM_CPMM",
        }
    }

    /// Exact-in quote returning `(amount_out, pool_fee_in_raw, fee_rate_1e9, bins_crossed)`.
    pub fn quote(&self, input_mint: &str, amount_in: u128, now_ts: i64) -> Result<(u128, u128, u128, usize), String> {
        match self {
            LivePool::Dlmm {
                pair,
                bins,
                bin_prices_q64,
                ..
            } => {
                let swap_for_y = if input_mint == pair.token_x_mint {
                    true
                } else if input_mint == pair.token_y_mint {
                    false
                } else {
                    return Err("input mint not in DLMM pair".to_string());
                };
                quote_dlmm_live(
                    &pair.params,
                    bins,
                    bin_prices_q64,
                    amount_in,
                    swap_for_y,
                    now_ts,
                    10_000,
                )
            }
            LivePool::DammV2 { pool } => {
                let a_to_b = if input_mint == pool.token_a_mint {
                    true
                } else if input_mint == pool.token_b_mint {
                    false
                } else {
                    return Err("input mint not in DAMM v2 pool".to_string());
                };
                let (out, fee, rate) = quote_damm_v2_exact_in(pool, amount_in, a_to_b)?;
                Ok((out, fee, rate, 0))
            }
            LivePool::RaydiumClmm {
                pool,
                trade_fee_rate_1e6,
                ticks,
                ticks_complete,
            } => {
                let zero_for_one = if input_mint == pool.token_mint_0 {
                    true
                } else if input_mint == pool.token_mint_1 {
                    false
                } else {
                    return Err("input mint not in Raydium CLMM pool".to_string());
                };
                if ticks.is_empty() {
                    // No fetched tick arrays: active-range-only fallback.
                    let (out, fee, rate) = crate::raydium::quote_clmm_active_range_exact_in(
                        pool,
                        *trade_fee_rate_1e6,
                        amount_in,
                        zero_for_one,
                    )?;
                    return Ok((out, fee, rate, 1));
                }
                // Multi-tick walk via the pure-crate route (single source of
                // truth for crossing math + boundaries).
                let route = arbitrage_lab::venues::RaydiumClmmMultiTickRoute {
                    liquidity: pool.liquidity,
                    sqrt_price_x64: pool.sqrt_price_x64,
                    trade_fee_rate_1e6: *trade_fee_rate_1e6,
                    tick_spacing: pool.tick_spacing,
                    zero_for_one,
                    ticks: ticks.clone(),
                    dynamic_fee: None,
                    complete: *ticks_complete,
                };
                let out = arbitrage_lab::ExactRoute::final_out(&route, amount_in)
                    .ok_or_else(|| "CLMM multi-tick quote infeasible beyond fetched ticks".to_string())?;
                let fee_rate_1e6 = u128::from(*trade_fee_rate_1e6);
                let fee = amount_in
                    .saturating_mul(fee_rate_1e6)
                    .div_ceil(arbitrage_lab::venues::CLMM_FEE_DENOMINATOR);
                let crossed = arbitrage_lab::ExactRoute::boundary_inputs(&route)
                    .iter()
                    .filter(|&&b| b < amount_in)
                    .count();
                Ok((out, fee, fee_rate_1e6.saturating_mul(1_000), 1 + crossed))
            }
            LivePool::RaydiumCpmm {
                pool,
                config,
                vault_0_raw,
                vault_1_raw,
            } => {
                let input_is_0 = if input_mint == pool.token_0_mint {
                    true
                } else if input_mint == pool.token_1_mint {
                    false
                } else {
                    return Err("input mint not in Raydium CPMM pool".to_string());
                };
                // Creator fee adds to the effective rate on its configured side.
                let creator_applies = pool.enable_creator_fee
                    && (pool.creator_fee_on == 0
                        || (pool.creator_fee_on == 1 && input_is_0)
                        || (pool.creator_fee_on == 2 && !input_is_0));
                let eff_trade = config.trade_fee_rate.saturating_add(if creator_applies {
                    config.creator_fee_rate
                } else {
                    0
                });
                let state = arbitrage_lab::venues::CpmmNetState {
                    raw_vault_in: if input_is_0 { *vault_0_raw } else { *vault_1_raw },
                    raw_vault_out: if input_is_0 { *vault_1_raw } else { *vault_0_raw },
                    pending_protocol_fee_in: u128::from(if input_is_0 { pool.protocol_fees_token_0 } else { pool.protocol_fees_token_1 }),
                    pending_fund_fee_in: u128::from(if input_is_0 { pool.fund_fees_token_0 } else { pool.fund_fees_token_1 }),
                    pending_creator_fee_in: u128::from(if input_is_0 { pool.creator_fees_token_0 } else { pool.creator_fees_token_1 }),
                    pending_protocol_fee_out: u128::from(if input_is_0 { pool.protocol_fees_token_1 } else { pool.protocol_fees_token_0 }),
                    pending_fund_fee_out: u128::from(if input_is_0 { pool.fund_fees_token_1 } else { pool.fund_fees_token_0 }),
                    pending_creator_fee_out: u128::from(if input_is_0 { pool.creator_fees_token_1 } else { pool.creator_fees_token_0 }),
                    trade_fee_rate: u128::from(eff_trade),
                    protocol_fee_rate: u128::from(config.protocol_fee_rate),
                    fund_fee_rate: u128::from(config.fund_fee_rate),
                    token_in_t22_fee_bps: 0,
                    token_out_t22_fee_bps: 0,
                };
                let q = arbitrage_lab::venues::quote_cpmm_base_input(&state, amount_in)
                    .ok_or_else(|| "CPMM quote infeasible (net reserves/overflow)".to_string())?;
                Ok((q.net_amount_out, q.trade_fee, u128::from(eff_trade).saturating_mul(1_000), 1))
            }
        }
    }

    #[allow(dead_code)]
    pub fn token_pair(&self) -> (&str, &str) {
        match self {
            LivePool::Dlmm { pair, .. } => (&pair.token_x_mint, &pair.token_y_mint),
            LivePool::DammV2 { pool } => (&pool.token_a_mint, &pool.token_b_mint),
            LivePool::RaydiumClmm { pool, .. } => (&pool.token_mint_0, &pool.token_mint_1),
            LivePool::RaydiumCpmm { pool, .. } => (&pool.token_0_mint, &pool.token_1_mint),
        }
    }

    pub fn required_accounts(&self) -> Vec<String> {
        match self {
            LivePool::Dlmm { pair, bin_array_addresses, .. } => {
                let mut accounts = vec![pair.address.clone()];
                accounts.extend(bin_array_addresses.iter().cloned());
                accounts
            },
            LivePool::DammV2 { pool } => vec![pool.address.clone()],
            LivePool::RaydiumClmm { pool, .. } => vec![pool.address.clone(), pool.amm_config.clone()],
            LivePool::RaydiumCpmm { pool, .. } => vec![
                pool.address.clone(),
                pool.amm_config.clone(),
                pool.token_0_vault.clone(),
                pool.token_1_vault.clone(),
                pool.observation_key.clone(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CurvePoint {
    pub loan_raw: u128,
    pub loan_human: f64,
    pub leg1_out_raw: u128,
    pub leg2_out_raw: u128,
    pub leg1_fee_raw: u128,
    pub leg2_fee_raw: u128,
    pub leg1_bins_crossed: usize,
    pub leg2_bins_crossed: usize,
    pub kamino_flash_fee_raw: u128,
    pub network_costs_raw: u128,
    /// Dynamic Jito tip actually charged at this size (0 in RPC mode / when losing).
    pub jito_tip_raw: u128,
    pub gross_profit_raw: i128,
    pub net_profit_raw: i128,
    pub net_profit_human: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteEvaluation {
    pub borrow_mint: String,
    pub borrow_symbol: String,
    pub borrow_decimals: u8,
    pub leg1_pool: String,
    pub leg1_kind: String,
    pub leg2_pool: String,
    pub leg2_kind: String,
    pub optimal_loan_raw: u128,
    pub optimal_loan_human: f64,
    pub leg1_out_raw: u128,
    pub leg1_fee_raw: u128,
    pub leg1_fee_rate_bps: f64,
    pub leg1_bins_crossed: usize,
    pub leg2_out_raw: u128,
    pub leg2_fee_raw: u128,
    pub leg2_fee_rate_bps: f64,
    pub leg2_bins_crossed: usize,
    pub kamino_flash_fee_raw: u128,
    pub kamino_flash_fee_sf: u64,
    pub base_network_fee_lamports: u64,
    pub priority_fee_lamports: u64,
    pub jito_tip_lamports: u64,
    pub network_costs_in_borrow_raw: u128,
    pub gross_profit_raw: i128,
    pub net_profit_raw: i128,
    pub net_profit_human: f64,
    /// Executable Expected Value at the chosen size; `None` in quoted mode.
    pub expected_net_raw: Option<i128>,
    pub success_probability_bps: Option<u128>,
    pub failure_cost_borrow_raw: Option<u128>,
    pub profitable: bool,
    pub search_evaluations: usize,
    pub max_reachable_loan_raw: u128,
    pub max_reachable_loan_human: f64,
    pub liquidity_curve: Vec<CurvePoint>,
    /// First/primary quote failure (hop + pool + message); `None` when a quote completed.
    /// When `Some`, `gross/net = 0` means "not computed", never breakeven.
    pub quote_error: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DynamicFeeDecayInfo {
    pub pool: String,
    pub elapsed_secs: i64,
    pub filter_period_secs: u32,
    pub decay_period_secs: u32,
    pub stale_volatility_accumulator: u128,
    pub live_decayed_volatility_accumulator: u128,
    pub base_fee_bps: f64,
    pub stale_total_fee_bps: f64,
    pub live_total_fee_bps: f64,
    pub fee_decay_bps_saved: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SplitRoutingResult {
    pub input_mint: String,
    pub total_input_raw: u128,
    pub single_pool_best_out_raw: u128,
    pub single_pool_address: String,
    pub split_best_out_raw: u128,
    pub best_ratio_pool_a_pct: u8,
    pub best_ratio_pool_b_pct: u8,
    pub improvement_raw: i128,
    pub improvement_bps: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackrunTrigger {
    pub roundtrip_fee_bps: f64,
    pub min_spread_bps_to_breakeven: f64,
    pub note: String,
}

pub fn analyze_fee_decay(pool: &LivePool, now_ts: i64) -> Option<DynamicFeeDecayInfo> {
    let LivePool::Dlmm { pair, .. } = pool else {
        return None;
    };
    let p = &pair.params;
    let base_rate = p.base_fee_rate().ok()?;
    let stale_vol = p.volatility_accumulator;
    let live_vol = p.updated_volatility(now_ts);
    let stale_total = dlmm_total_fee_rate(
        base_rate,
        stale_vol,
        u128::from(p.bin_step_bps),
        p.variable_fee_control,
        DLMM_MAX_FEE_RATE,
    )
    .ok()?;
    let live_total = dlmm_total_fee_rate(
        base_rate,
        live_vol,
        u128::from(p.bin_step_bps),
        p.variable_fee_control,
        DLMM_MAX_FEE_RATE,
    )
    .ok()?;
    let elapsed = now_ts.saturating_sub(p.last_update_timestamp).max(0);
    Some(DynamicFeeDecayInfo {
        pool: pair.address.clone(),
        elapsed_secs: elapsed,
        filter_period_secs: p.filter_period,
        decay_period_secs: p.decay_period,
        stale_volatility_accumulator: stale_vol,
        live_decayed_volatility_accumulator: live_vol,
        base_fee_bps: base_rate as f64 / 100_000.0,
        stale_total_fee_bps: stale_total as f64 / 100_000.0,
        live_total_fee_bps: live_total as f64 / 100_000.0,
        fee_decay_bps_saved: stale_total.saturating_sub(live_total) as f64 / 100_000.0,
    })
}

/// Strategy 2 (Angeris-Chitra Split Routing): compare sending `total_input_raw` into one pool
/// vs splitting across Pool A and Pool B (testing 0%..=100% in 5% steps).
pub fn evaluate_split_routing(
    pool_a: &LivePool,
    pool_b: &LivePool,
    input_mint: &str,
    total_input_raw: u128,
    now_ts: i64,
) -> Option<SplitRoutingResult> {
    let out_a_full = pool_a.quote(input_mint, total_input_raw, now_ts).ok().map(|x| x.0).unwrap_or(0);
    let out_b_full = pool_b.quote(input_mint, total_input_raw, now_ts).ok().map(|x| x.0).unwrap_or(0);
    let (single_best, single_addr) = if out_a_full >= out_b_full {
        (out_a_full, pool_a.address().to_string())
    } else {
        (out_b_full, pool_b.address().to_string())
    };
    if single_best == 0 {
        return None;
    }

    let mut best_out = single_best;
    let mut best_pct_a = if out_a_full >= out_b_full { 100u8 } else { 0u8 };
    let mut best_in_a = if out_a_full >= out_b_full {
        total_input_raw
    } else {
        0
    };
    for step in 1..20u8 {
        let pct_a = step * 5;
        let in_a = (total_input_raw * u128::from(pct_a)) / 100;
        let in_b = total_input_raw.saturating_sub(in_a);
        if let (Ok((oa, _, _, _)), Ok((ob, _, _, _))) = (
            pool_a.quote(input_mint, in_a, now_ts),
            pool_b.quote(input_mint, in_b, now_ts),
        ) {
            let sum = oa.saturating_add(ob);
            if sum > best_out {
                best_out = sum;
                best_pct_a = pct_a;
                best_in_a = in_a;
            }
        }
    }
    // Fine integer refinement in +/- 5% window around the best coarse split ratio
    let window = (total_input_raw / 20).max(1);
    let mut lo = best_in_a.saturating_sub(window);
    let mut hi = best_in_a.saturating_add(window).min(total_input_raw);
    for _ in 0..16 {
        if hi <= lo + 2 {
            break;
        }
        let third = (hi - lo) / 3;
        let m1 = lo + third;
        let m2 = hi - third;
        let s1 = match (
            pool_a.quote(input_mint, m1, now_ts),
            pool_b.quote(input_mint, total_input_raw.saturating_sub(m1), now_ts),
        ) {
            (Ok((oa, _, _, _)), Ok((ob, _, _, _))) => Some(oa.saturating_add(ob)),
            _ => None,
        };
        let s2 = match (
            pool_a.quote(input_mint, m2, now_ts),
            pool_b.quote(input_mint, total_input_raw.saturating_sub(m2), now_ts),
        ) {
            (Ok((oa, _, _, _)), Ok((ob, _, _, _))) => Some(oa.saturating_add(ob)),
            _ => None,
        };
        match (s1, s2) {
            (Some(v1), Some(v2)) => {
                if v1 >= v2 {
                    hi = m2;
                    if v1 > best_out {
                        best_out = v1;
                        best_pct_a = ((m1.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
                    }
                } else {
                    lo = m1;
                    if v2 > best_out {
                        best_out = v2;
                        best_pct_a = ((m2.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
                    }
                }
            }
            (Some(v1), None) => {
                hi = m2;
                if v1 > best_out {
                    best_out = v1;
                    best_pct_a = ((m1.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
                }
            }
            (None, Some(v2)) => {
                lo = m1;
                if v2 > best_out {
                    best_out = v2;
                    best_pct_a = ((m2.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
                }
            }
            (None, None) => break,
        }
    }
    let improvement = best_out as i128 - single_best as i128;
    let imp_bps = (improvement as f64 / single_best as f64) * 10_000.0;
    Some(SplitRoutingResult {
        input_mint: input_mint.to_string(),
        total_input_raw,
        single_pool_best_out_raw: single_best,
        single_pool_address: single_addr,
        split_best_out_raw: best_out,
        best_ratio_pool_a_pct: best_pct_a,
        best_ratio_pool_b_pct: 100 - best_pct_a,
        improvement_raw: improvement,
        improvement_bps: imp_bps,
    })
}

/// Strategy 4 (Backrunning Trigger): compute the minimum price dislocation (in bps)
/// needed on a whale swap to flip net profit strictly positive after ALL fees.
pub fn compute_backrun_trigger(route: &RouteEvaluation) -> BackrunTrigger {
    let kamino_fee_bps = (route.kamino_flash_fee_sf as f64 / (1u128 << 60) as f64) * 10_000.0;
    let rt_fee_bps = route.leg1_fee_rate_bps + route.leg2_fee_rate_bps + kamino_fee_bps;
    let fixed_cost_bps = if route.optimal_loan_raw > 0 {
        (route.network_costs_in_borrow_raw as f64 / route.optimal_loan_raw as f64) * 10_000.0
    } else {
        0.5
    };
    let breakeven = rt_fee_bps + fixed_cost_bps;
    BackrunTrigger {
        roundtrip_fee_bps: rt_fee_bps,
        min_spread_bps_to_breakeven: breakeven,
        note: format!(
            "A whale swap creating >= {:.2} bps skew triggers profitable backrun on {}->{}",
            breakeven,
            &route.leg1_pool[..route.leg1_pool.len().min(8)],
            &route.leg2_pool[..route.leg2_pool.len().min(8)]
        ),
    }
}

/// Single line item in the unified `CostLedger`.
/// Prevents adding raw fee amounts from different token denominations (e.g. lamports + micro-USDC + HYPE).
#[derive(Debug, Clone, Serialize)]
pub struct CostEntry {
    pub category: String,
    pub raw_amount: u128,
    pub raw_unit_mint: String,
    pub raw_decimals: Option<u8>,
    /// Converted into the cycle's borrow asset raw unit using snapshot-consistent rates.
    pub converted_borrow_raw: Option<u128>,
    /// `true` when `quote_exact_in` already deducted this fee from `amount_out`.
    /// Entries with `already_deducted_in_quote == true` are NEVER subtracted a second time.
    pub already_deducted_in_quote: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostLedger {
    pub borrow_mint: String,
    pub borrow_decimals: u8,
    pub entries: Vec<CostEntry>,
    /// Sum of `converted_borrow_raw` for external costs NOT already deducted by swap quotes.
    pub total_external_costs_borrow_raw: u128,
    /// Informational sum of swap fees already reflected inside `amount_out`. NEVER double-deducted.
    pub total_swap_fees_informational_borrow_raw: u128,
    pub unconverted_entries: usize,
    pub complete: bool,
}

impl CostLedger {
    pub fn build(
        borrow_mint: &str,
        borrow_decimals: u8,
        entries: Vec<CostEntry>,
    ) -> Self {
        let mut total_external = 0u128;
        let mut total_swap_info = 0u128;
        let mut unconverted = 0usize;
        for e in &entries {
            match e.converted_borrow_raw {
                Some(v) => {
                    if e.already_deducted_in_quote {
                        total_swap_info = total_swap_info.saturating_add(v);
                    } else {
                        total_external = total_external.saturating_add(v);
                    }
                }
                None => {
                    if !e.already_deducted_in_quote && e.raw_amount > 0 {
                        unconverted += 1;
                    }
                }
            }
        }
        Self {
            borrow_mint: borrow_mint.to_string(),
            borrow_decimals,
            entries,
            total_external_costs_borrow_raw: total_external,
            total_swap_fees_informational_borrow_raw: total_swap_info,
            unconverted_entries: unconverted,
            complete: unconverted == 0,
        }
    }
}

/// Per-hop forensic accounting trace so reviewers can reconcile `A_0 -> A_1 -> ... -> A_n`
/// and confirm zero double-counting of swap fees.
#[derive(Debug, Clone, Serialize)]
pub struct HopTrace {
    pub hop_index: usize,
    pub pool_address: String,
    pub pool_kind: String,
    pub input_mint: String,
    pub output_mint: String,
    pub input_amount_raw: u128,
    pub net_output_raw: u128,
    pub swap_fee_raw: u128,
    pub fee_unit_mint: String,
    pub fee_rate_bps: f64,
    pub already_deducted_in_quote: bool,
    pub bins_crossed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CapitalSource {
    // Single-variant by locked design (2026-12-24): flash loan ALWAYS.
    // Kept as an enum so the report schema stays explicit about funding source.
    KaminoFlashLoan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ExecutionMode {
    Jito,
    Rpc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RejectionBucket {
    Profitable,
    NegativeSpotSpread,
    SubCostSpread,
    InsufficientLiquidity,
    InvalidRoute,
    IncompleteLedger,
}

/// Compute dynamic profit-share Jito tip:
/// `jito_tip = max(min_tip, floor(tip_share_bps * pre_tip_profit / 10_000))`
/// ONLY when `pre_tip_profit > min_tip`. Otherwise returns `0` (never pay tip on a losing trade!).
pub fn compute_profit_share_jito_tip(
    pre_tip_profit_lamports: i128,
    min_jito_tip_lamports: u64,
    tip_share_bps: u64,
) -> u64 {
    if pre_tip_profit_lamports <= i128::from(min_jito_tip_lamports) {
        return 0;
    }
    let share = (pre_tip_profit_lamports as u128).saturating_mul(u128::from(tip_share_bps)) / 10_000;
    let tip = share.max(u128::from(min_jito_tip_lamports));
    tip.min(u128::from(u64::MAX)) as u64
}

/// Capital source is ALWAYS `CapitalSource::KaminoFlashLoan` (user-locked
/// 2026-12-24): the flash fee is charged on every route and the loan cap is the
/// live Kamino reserve liquidity, even when wallet WSOL inventory would cover
/// the loan. `wallet_wsol_lamports` is retained in the signature (CLI/diagnostics
/// compatibility) and deliberately ignored for pricing.
pub fn select_capital_source(_loan_raw: u128, _wallet_wsol_lamports: u64) -> CapitalSource {
    CapitalSource::KaminoFlashLoan
}

#[derive(Debug, Clone, Serialize)]
pub struct MultiHopVerification {
    pub cycle_tokens: Vec<String>,
    pub cycle_pools: Vec<String>,
    pub api_estimated_spread_bps: f64,
    pub onchain_verified: bool,
    pub rejection_bucket: RejectionBucket,
    pub capital_source: CapitalSource,
    pub optimal_loan_raw: u128,
    pub optimal_loan_human: f64,
    pub borrow_decimals: u8,
    pub final_out_raw: u128,
    pub hop_fees_raw: Vec<u128>,
    pub hop_fee_mints: Vec<String>,
    pub hop_bins_crossed: Vec<usize>,
    pub hop_traces: Vec<HopTrace>,
    pub cost_ledger: CostLedger,
    pub kamino_flash_fee_raw: u128,
    pub network_costs_raw: u128,
    pub gross_profit_raw: i128,
    pub net_profit_raw: i128,
    pub net_profit_human: f64,
    pub search_evaluations: usize,
    pub local_peaks_refined: usize,
    pub max_reachable_loan_raw: u128,
    /// First/primary quote failure (hop + pool + message); `None` when a quote completed.
    /// When `Some`, `gross/net = 0` means "not computed", never breakeven.
    pub quote_error: Option<String>,
    pub profitable: bool,
    pub note: String,
}

/// Find local-maximum indices in a slice of `(loan, net_profit)` samples (plus global max).
/// Guards against non-unimodal profit curves caused by discrete DLMM bin steps and dynamic fee jumps.
fn find_promising_peak_indices(samples: &[(u128, i128)], max_peaks: usize) -> Vec<usize> {
    if samples.is_empty() {
        return vec![];
    }
    let mut peaks = Vec::new();
    for i in 0..samples.len() {
        let left_ok = i == 0 || samples[i].1 >= samples[i - 1].1;
        let right_ok = i + 1 == samples.len() || samples[i].1 >= samples[i + 1].1;
        if left_ok && right_ok {
            peaks.push(i);
        }
    }
    peaks.sort_by(|&a, &b| samples[b].1.cmp(&samples[a].1));
    peaks.truncate(max_peaks.max(1));
    peaks
}

/// Small-size failures (dust rounding to zero output / fee underflow) usually
/// heal by sizing UP; liquidity failures (missing/incomplete bins, mint
/// mismatch, overflow) must be probed DOWNWARD to find the reachable ceiling.
fn is_small_size_error(error: &str) -> bool {
    error.contains("zero output") || error.contains("fee")
}

struct ReachableProbe {
    /// Smallest known quote-valid loan (may be below `min_loan`).
    first_ok: Option<u128>,
    /// Largest known quote-valid loan (0 when nothing quoted successfully).
    reachable_max: u128,
    /// Primary failure at/near `min_loan` when nothing quoted; `None` on success.
    primary_error: Option<String>,
    evals: usize,
}

/// Probe the quote-valid loan interval `[first_ok, reachable_max]` without ever
/// burning evaluations above the liquidity cap: up-doubling for small-size
/// errors, down-halving (to `dust_floor`) for terminal liquidity errors, then
/// binary refinement of the ceiling. `eval_ok` must be a pure quote check.
fn probe_reachable<F>(
    mut eval_ok: F,
    min_loan: u128,
    hi_cap: u128,
    dust_floor: u128,
) -> ReachableProbe
where
    F: FnMut(u128) -> Result<(), String>,
{
    let mut evals = 0usize;
    if hi_cap == 0 || min_loan > hi_cap {
        return ReachableProbe {
            first_ok: None,
            reachable_max: 0,
            primary_error: Some(format!(
                "viable-loan floor {min_loan} exceeds live liquidity cap {hi_cap}"
            )),
            evals,
        };
    }
    let start = min_loan.clamp(dust_floor, hi_cap);
    let mut first_ok: Option<u128> = None;
    let mut known_fail: Option<u128> = None;
    let mut primary_error: Option<String> = None;

    evals += 1;
    match eval_ok(start) {
        Ok(()) => first_ok = Some(start),
        Err(e) if is_small_size_error(&e) => {
            // Dust collapse at `start`: size UP by doubling.
            let mut cand = start;
            let mut last_err = e;
            while cand < hi_cap {
                cand = cand.saturating_mul(2).min(hi_cap);
                evals += 1;
                match eval_ok(cand) {
                    Ok(()) => {
                        first_ok = Some(cand);
                        break;
                    }
                    Err(e2) => {
                        let terminal = !is_small_size_error(&e2);
                        last_err = e2;
                        if terminal {
                            known_fail = Some(cand);
                            break;
                        }
                        if cand >= hi_cap {
                            break;
                        }
                    }
                }
            }
            if first_ok.is_none() {
                primary_error = Some(last_err);
            }
        }
        Err(e) => {
            // Terminal liquidity error at `start`: size DOWN by halving so a
            // below-floor reachable ceiling is reported instead of loan=0.
            primary_error = Some(e);
            let mut cand = start;
            while cand > dust_floor {
                cand = (cand / 2).max(dust_floor);
                evals += 1;
                if eval_ok(cand).is_ok() {
                    first_ok = Some(cand);
                    known_fail = Some(start);
                    break;
                }
                if cand <= dust_floor {
                    break;
                }
            }
            if first_ok.is_some() {
                primary_error = None;
            }
        }
    }

    let Some(first) = first_ok else {
        return ReachableProbe {
            first_ok: None,
            reachable_max: 0,
            primary_error,
            evals,
        };
    };

    // Ceiling: doubling (unless a failing size is already known), then binary refine.
    let mut reachable = first;
    if reachable < hi_cap {
        if known_fail.is_none() {
            let mut probe = reachable;
            while probe < hi_cap {
                let next = probe.saturating_mul(2).min(hi_cap);
                evals += 1;
                if eval_ok(next).is_ok() {
                    reachable = next;
                    probe = next;
                } else {
                    known_fail = Some(next);
                    break;
                }
            }
        }
        if let Some(mut hi_f) = known_fail {
            let mut lo_f = reachable;
            for _ in 0..24 {
                if hi_f <= lo_f + 1 {
                    break;
                }
                let mid = lo_f + (hi_f - lo_f) / 2;
                evals += 1;
                if eval_ok(mid).is_ok() {
                    lo_f = mid;
                    reachable = mid;
                } else {
                    hi_f = mid;
                }
            }
        }
    }

    ReachableProbe {
        first_ok: Some(first),
        reachable_max: reachable,
        primary_error: None,
        evals,
    }
}

/// Exact multi-hop on-chain verifier for any 2-hop / 3-hop / 4-hop candidate cycle.
/// - Runs exact `u128` bin-by-bin quotes for every hop using live decoded `LbPair` + `BinArray` state.
/// - Builds a unified `CostLedger` converting all costs into the borrow asset unit (no double-counting).
/// - Discovers actual reachable liquidity, sweeps log-spaced points, and refines ALL top local peaks
///   via integer ternary search so non-unimodal curves are handled safely.
pub fn verify_multi_hop_cycle(
    cycle_tokens: &[String],
    cycle_pools: &[LivePool],
    api_estimated_spread_bps: f64,
    borrow_decimals: u8,
    fees: &FeeInputs,
    now_ts: i64,
) -> MultiHopVerification {
    let hops = cycle_pools.len();
    let borrow_mint = cycle_tokens
        .first()
        .cloned()
        .unwrap_or_default();
    let empty_ledger = CostLedger::build(&borrow_mint, borrow_decimals, vec![]);
    let closes_in_wsol = cycle_tokens.first().map(String::as_str) == Some(WSOL_MINT)
        && cycle_tokens.last().map(String::as_str) == Some(WSOL_MINT);
    if hops < 2 || cycle_tokens.len() != hops + 1 || !closes_in_wsol {
        return MultiHopVerification {
            cycle_tokens: cycle_tokens.to_vec(),
            cycle_pools: cycle_pools.iter().map(|p| p.address().to_string()).collect(),
            api_estimated_spread_bps,
            onchain_verified: false,
            rejection_bucket: RejectionBucket::InvalidRoute,
            capital_source: CapitalSource::KaminoFlashLoan,
            optimal_loan_raw: 0,
            optimal_loan_human: 0.0,
            borrow_decimals,
            final_out_raw: 0,
            hop_fees_raw: vec![],
            hop_fee_mints: vec![],
            hop_bins_crossed: vec![],
            hop_traces: vec![],
            cost_ledger: empty_ledger,
            kamino_flash_fee_raw: 0,
            network_costs_raw: 0,
            gross_profit_raw: 0,
            net_profit_raw: 0,
            net_profit_human: 0.0,
            search_evaluations: 0,
            local_peaks_refined: 0,
            max_reachable_loan_raw: 0,
            quote_error: Some(
                "invalid cycle: must contain 2+ hops and start/end in canonical WSOL mint"
                    .to_string(),
            ),
            profitable: false,
            note: "invalid cycle: must contain 2+ hops and start/end in canonical WSOL mint".to_string(),
        };
    }

    let scale = 10u128.pow(u32::from(borrow_decimals));
    // Viability floor (default 0.01 WSOL = 10_000_000 lamports): profitability
    // gate only. Probing still searches below it so the reachable ceiling is
    // reported honestly instead of a hardcoded loan=0.
    let min_loan = fees.min_loan_lamports.max(10_000);
    let borrow_mint = &cycle_tokens[0];
    // Flash loan is ALWAYS Kamino (locked): cap is live reserve liquidity only.
    let hi_cap = fees.kamino_available_raw;

    type EvalCycleOut = (
        u128,
        Vec<u128>,
        Vec<String>,
        Vec<usize>,
        Vec<HopTrace>,
        CostLedger,
        u128,
        i128,
        i128,
    );
    let eval_cycle = |loan: u128| -> Result<EvalCycleOut, String> {
        if loan == 0 || loan > fees.kamino_available_raw {
            return Err("loan exceeds live Kamino reserve liquidity".to_string());
        }
        let mut amt = loan;
        let mut hop_fees = Vec::with_capacity(hops);
        let mut hop_fee_mints = Vec::with_capacity(hops);
        let mut hop_bins = Vec::with_capacity(hops);
        let mut hop_traces = Vec::with_capacity(hops);
        let mut ledger_entries = Vec::with_capacity(hops + 6);

        for i in 0..hops {
            let in_mint = &cycle_tokens[i];
            let out_mint = &cycle_tokens[i + 1];
            let in_amt = amt;
            let (out, fee, rate_1e9, bins) = cycle_pools[i]
                .quote(in_mint, in_amt, now_ts)
                .map_err(|e| {
                    format!(
                        "hop {i} pool {} input_mint {in_mint}: {e}",
                        cycle_pools[i].address()
                    )
                })?;
            if out == 0 {
                return Err(format!("hop {i} produced zero output; route is not executable at this size"));
            }
            // Only the first-hop fee is denominated in WSOL. Later hop fees remain
            // informational in their own mint because they are embedded in quote output.
            let fee_in_borrow = if i == 0 { Some(fee) } else { None };
            hop_traces.push(HopTrace {
                hop_index: i,
                pool_address: cycle_pools[i].address().to_string(),
                pool_kind: cycle_pools[i].kind().to_string(),
                input_mint: in_mint.clone(),
                output_mint: out_mint.clone(),
                input_amount_raw: in_amt,
                net_output_raw: out,
                swap_fee_raw: fee,
                fee_unit_mint: in_mint.clone(),
                fee_rate_bps: rate_1e9 as f64 / 100_000.0,
                already_deducted_in_quote: true,
                bins_crossed: bins,
            });
            let inferred_dec = if in_mint == WSOL_MINT {
                Some(9)
            } else if in_mint == crate::decode::USDC_MINT {
                Some(6)
            } else {
                None
            };
            ledger_entries.push(CostEntry {
                category: format!(
                    "{}_swap_fee_hop_{i}",
                    cycle_pools[i].kind().to_ascii_lowercase()
                ),
                raw_amount: fee,
                raw_unit_mint: in_mint.clone(),
                raw_decimals: inferred_dec,
                converted_borrow_raw: fee_in_borrow,
                // IMPORTANT: quote_dlmm_live / quote_damm_v2 / quote_clmm ALREADY deduct swap fee from `out`!
                already_deducted_in_quote: true,
            });
            amt = out;
            hop_fees.push(fee);
            hop_fee_mints.push(in_mint.clone());
            hop_bins.push(bins);
        }

        // Flash loan ALWAYS (locked): fee is charged even when wallet inventory
        // would cover the loan; wallet size no longer selects the capital source.
        let flash_fee =
            kamino_flash_loan_fee(loan, fees.kamino_flash_fee_sf).map_err(|e| e.to_string())?;
        if flash_fee > 0 {
            ledger_entries.push(CostEntry {
                category: "kamino_flash_fee".to_string(),
                raw_amount: flash_fee,
                raw_unit_mint: borrow_mint.clone(),
                raw_decimals: Some(borrow_decimals),
                converted_borrow_raw: Some(flash_fee),
                already_deducted_in_quote: false,
            });
        }

        // External Token-2022 transfer fee (only when explicitly configured as NOT in quote).
        if fees.extra_token_2022_fee_bps > 0 {
            let t22_fee = loan
                .saturating_mul(u128::from(fees.extra_token_2022_fee_bps))
                .div_ceil(10_000);
            ledger_entries.push(CostEntry {
                category: "token_2022_transfer_fee".to_string(),
                raw_amount: t22_fee,
                raw_unit_mint: borrow_mint.clone(),
                raw_decimals: Some(borrow_decimals),
                converted_borrow_raw: Some(t22_fee),
                already_deducted_in_quote: false,
            });
        }

        // Mandatory base costs (never double-pay priority fee on top of Jito tip in Jito mode!)
        let mandatory_cu_fee = match fees.execution_mode {
            ExecutionMode::Jito => fees.min_cu_fee_lamports,
            ExecutionMode::Rpc => fees.priority_fee_lamports,
        };
        for (cat, lamports) in [
            ("base_tx_fee", fees.base_network_fee_lamports),
            ("priority_fee", mandatory_cu_fee),
            ("ata_creation", fees.ata_creation_lamports),
        ] {
            if lamports == 0 && (cat == "ata_creation" || cat == "priority_fee") {
                continue;
            }
            let converted = fees.lamports_to_borrow_raw(lamports, borrow_mint, borrow_decimals);
            ledger_entries.push(CostEntry {
                category: cat.to_string(),
                raw_amount: u128::from(lamports),
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: converted,
                already_deducted_in_quote: false,
            });
        }

        let mandatory_ledger = CostLedger::build(borrow_mint, borrow_decimals, ledger_entries.clone());
        let gross = amt as i128 - loan as i128;
        let pre_tip_profit = gross - mandatory_ledger.total_external_costs_borrow_raw as i128;
        let dyn_tip = match fees.execution_mode {
            ExecutionMode::Jito => compute_profit_share_jito_tip(
                pre_tip_profit,
                fees.min_jito_tip_lamports,
                fees.tip_share_bps,
            ),
            ExecutionMode::Rpc => 0,
        };
        if dyn_tip > 0 {
            ledger_entries.push(CostEntry {
                category: "jito_tip_dynamic".to_string(),
                raw_amount: u128::from(dyn_tip),
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: fees.lamports_to_borrow_raw(dyn_tip, borrow_mint, borrow_decimals),
                already_deducted_in_quote: false,
            });
        }

        let ledger = CostLedger::build(borrow_mint, borrow_decimals, ledger_entries);
        let net = gross - ledger.total_external_costs_borrow_raw as i128;
        Ok((amt, hop_fees, hop_fee_mints, hop_bins, hop_traces, ledger, flash_fee, gross, net))
    };

    // 1. Probe the quote-valid interval. Tiny raw amounts can round to zero on
    // a low-decimal intermediate mint (size UP); missing/incomplete liquidity
    // at the floor must size DOWN (to dust) so a below-floor reachable ceiling
    // is found and reported instead of aborting with loan=0.
    let probe = probe_reachable(
        |loan| eval_cycle(loan).map(|_| ()),
        min_loan,
        hi_cap,
        1_000u128,
    );
    let mut evals = probe.evals;
    let reachable_max = probe.reachable_max;
    let eff_floor = probe.first_ok.unwrap_or(min_loan);

    // 2. Log-spaced coarse sweep over [first quote-valid size, reachable_max]
    type CycEval = (u128, u128, Vec<u128>, Vec<String>, Vec<usize>, Vec<HopTrace>, CostLedger, u128, i128, i128);
    let mut best: Option<CycEval> = None;
    let mut samples: Vec<(u128, i128)> = Vec::new();
    let log_lo = (eff_floor as f64).ln();
    let log_hi = (reachable_max.max(eff_floor) as f64).ln();
    for s in 0..=48 {
        if probe.first_ok.is_none() {
            break;
        }
        let frac = s as f64 / 48.0;
        let loan = (log_lo + frac * (log_hi - log_lo)).exp().round() as u128;
        let loan = loan.clamp(eff_floor, reachable_max);
        if samples.last().map(|x| x.0) == Some(loan) {
            continue;
        }
        evals += 1;
        if let Ok((out, hf, hfm, hb, ht, ledger, ff, gp, np)) = eval_cycle(loan) {
            samples.push((loan, np));
            if best.as_ref().map(|b| np > b.9).unwrap_or(true) {
                best = Some((loan, out, hf, hfm, hb, ht, ledger, ff, gp, np));
            }
        }
    }

    // 3. Multi-peak integer ternary refinement (handles non-unimodal curves!)
    let peak_indices = find_promising_peak_indices(&samples, 4);
    let peaks_refined = peak_indices.len();
    for pk in peak_indices {
        let mut lo = if pk > 0 { samples[pk - 1].0 } else { eff_floor };
        let mut hi = if pk + 1 < samples.len() { samples[pk + 1].0 } else { reachable_max };
        for _ in 0..24 {
            if hi <= lo + 10 {
                break;
            }
            let third = (hi - lo) / 3;
            let m1 = lo + third;
            let m2 = hi - third;
            evals += 2;
            let r1 = eval_cycle(m1).ok();
            let r2 = eval_cycle(m2).ok();
            match (r1, r2) {
                (Some(a), Some(b)) => {
                    if a.8 >= b.8 {
                        hi = m2;
                        if best.as_ref().map(|x| a.8 > x.9).unwrap_or(true) {
                            best = Some((m1, a.0, a.1, a.2, a.3, a.4, a.5, a.6, a.7, a.8));
                        }
                    } else {
                        lo = m1;
                        if best.as_ref().map(|x| b.8 > x.9).unwrap_or(true) {
                            best = Some((m2, b.0, b.1, b.2, b.3, b.4, b.5, b.6, b.7, b.8));
                        }
                    }
                }
                (Some(a), None) => {
                    hi = m2;
                    if best.as_ref().map(|x| a.8 > x.9).unwrap_or(true) {
                        best = Some((m1, a.0, a.1, a.2, a.3, a.4, a.5, a.6, a.7, a.8));
                    }
                }
                (None, Some(b)) => {
                    lo = m1;
                    if best.as_ref().map(|x| b.8 > x.9).unwrap_or(true) {
                        best = Some((m2, b.0, b.1, b.2, b.3, b.4, b.5, b.6, b.7, b.8));
                    }
                }
                (None, None) => break,
            }
        }
    }

    if let Some((loan, out, hf, hfm, hb, ht, ledger, ff, gp, np)) = best {
        let denom = scale as f64;
        let net_costs_excl_flash = ledger
            .total_external_costs_borrow_raw
            .saturating_sub(ff);
        // The 0.01 SOL floor is a viability gate: a below-floor quote is fully
        // verified and reported (reachable ceiling + net), but never profitable.
        let profitable = ledger.complete && np > 0 && loan >= min_loan;
        let capital_source = select_capital_source(loan, fees.wallet_wsol_lamports);
        let rejection_bucket = if !ledger.complete {
            RejectionBucket::IncompleteLedger
        } else if profitable {
            RejectionBucket::Profitable
        } else if gp <= 0 {
            RejectionBucket::NegativeSpotSpread
        } else {
            RejectionBucket::SubCostSpread
        };
        MultiHopVerification {
            cycle_tokens: cycle_tokens.to_vec(),
            cycle_pools: cycle_pools.iter().map(|p| p.address().to_string()).collect(),
            api_estimated_spread_bps,
            onchain_verified: true,
            rejection_bucket,
            capital_source,
            optimal_loan_raw: loan,
            optimal_loan_human: loan as f64 / denom,
            borrow_decimals,
            final_out_raw: out,
            hop_fees_raw: hf,
            hop_fee_mints: hfm,
            hop_bins_crossed: hb,
            hop_traces: ht,
            cost_ledger: ledger,
            kamino_flash_fee_raw: ff,
            network_costs_raw: net_costs_excl_flash,
            gross_profit_raw: gp,
            net_profit_raw: np,
            net_profit_human: np as f64 / denom,
            search_evaluations: evals,
            local_peaks_refined: peaks_refined,
            max_reachable_loan_raw: reachable_max,
            quote_error: None,
            profitable,
            note: if profitable {
                "VERIFIED POSITIVE ON-CHAIN MULTI-HOP CYCLE (unsimulated, read-only)".to_string()
            } else if loan < min_loan {
                format!(
                    "on-chain quote reachable only below viable-loan floor (best loan {loan} < floor {min_loan}); reachable ceiling {reachable_max} reported, net computed but below viability gate"
                )
            } else {
                "on-chain bin-by-bin quote rejected after unified CostLedger + slippage".to_string()
            },
        }
    } else {
        MultiHopVerification {
            cycle_tokens: cycle_tokens.to_vec(),
            cycle_pools: cycle_pools.iter().map(|p| p.address().to_string()).collect(),
            api_estimated_spread_bps,
            onchain_verified: false,
            rejection_bucket: RejectionBucket::InsufficientLiquidity,
            capital_source: CapitalSource::KaminoFlashLoan,
            optimal_loan_raw: 0,
            optimal_loan_human: 0.0,
            borrow_decimals,
            final_out_raw: 0,
            hop_fees_raw: vec![],
            hop_fee_mints: vec![],
            hop_bins_crossed: vec![],
            hop_traces: vec![],
            cost_ledger: empty_ledger,
            kamino_flash_fee_raw: 0,
            // Unified mandatory network cost (no priority+tip double count);
            // gross/net stay 0 here because no quote completed (see quote_error).
            network_costs_raw: fees
                .lamports_to_borrow_raw(
                    fees.base_network_fee_lamports.saturating_add(match fees.execution_mode {
                        ExecutionMode::Jito => fees.min_cu_fee_lamports,
                        ExecutionMode::Rpc => fees.priority_fee_lamports,
                    }),
                    borrow_mint,
                    borrow_decimals,
                )
                .unwrap_or(0),
            gross_profit_raw: 0,
            net_profit_raw: 0,
            net_profit_human: 0.0,
            search_evaluations: evals,
            local_peaks_refined: 0,
            max_reachable_loan_raw: reachable_max,
            quote_error: probe.primary_error.clone(),
            profitable: false,
            note: format!(
                "quote failed at every probed size (down to dust floor): {}",
                probe.primary_error.as_deref().unwrap_or("unknown quote error")
            ),
        }
    }
}

/// Projected breakeven found by fee-decay scheduling (DW-B): at `t_trigger`
/// the same cycle (bins held unchanged — a projection, re-verified with fresh
/// state at trigger time) becomes profitable purely because the DLMM
/// variable fee decays across its `filter_period`/`decay_period` boundaries.
#[derive(Debug, Clone)]
pub struct DecayBreakeven {
    pub t_trigger: i64,
    pub stage: DecayWatchStage,
    pub dlmm_pool: String,
    pub fee_now_1e9: u128,
    pub fee_trigger_1e9: u128,
    pub loan_raw: u128,
    pub gross_profit_raw: i128,
    pub net_profit_raw: i128,
}

/// Find the earliest timestamp at which a currently-sub-cost cycle becomes
/// profitable solely through DLMM lazy volatility-fee decay.
///
/// Gates (locked defaults):
/// - current quote completed (`onchain_verified`), gross > 0, net <= 0
///   (failure is cost-side only — empty/wrong-direction pools never schedule);
/// - at least one DLMM leg has `variable_fee_control > 0` and nonzero
///   volatility, and its total fee rate drops by >= 1 bp at the trigger;
/// - projected net at the trigger clears
///   `max(min_jito_tip, 2 × mandatory fixed costs)` and exceeds current net;
/// - the trigger verification itself is profitable (complete ledger,
///   loan >= viable floor, net > 0) under the unified flash-always ledger.
///
/// Fee-as-function-of-time is a 3-level step function of the on-chain params
/// (keep reference / reduced reference / zero), so only the
/// `last_update + filter_period` and `last_update + decay_period` boundaries
/// of each DLMM leg are evaluated, earliest first.
pub fn find_decay_breakeven(
    cycle_tokens: &[String],
    cycle_pools: &[LivePool],
    api_estimated_spread_bps: f64,
    borrow_decimals: u8,
    fees: &FeeInputs,
    now_ts: i64,
    current: &MultiHopVerification,
) -> Option<DecayBreakeven> {
    if !current.onchain_verified || current.gross_profit_raw <= 0 || current.net_profit_raw > 0 {
        return None;
    }
    // DLMM legs exposed to variable-fee decay.
    let dlmm_legs: Vec<(&LivePool, &crate::decode::DecodedLbPair)> = cycle_pools
        .iter()
        .filter_map(|p| match p {
            LivePool::Dlmm { pair, .. }
                if pair.params.variable_fee_control > 0
                    && pair.params.volatility_accumulator > 0 =>
            {
                Some((p, pair))
            }
            _ => None,
        })
        .collect();
    if dlmm_legs.is_empty() {
        return None;
    }
    let mut boundaries: std::collections::BTreeSet<i64> = std::collections::BTreeSet::new();
    for (_, pair) in &dlmm_legs {
        for t in [
            pair.params.last_update_timestamp
                .saturating_add(i64::from(pair.params.filter_period)),
            pair.params.last_update_timestamp
                .saturating_add(i64::from(pair.params.decay_period)),
        ] {
            if t > now_ts && t.saturating_sub(now_ts) <= 86_400 {
                boundaries.insert(t);
            }
        }
    }
    if boundaries.is_empty() {
        return None;
    }
    let fixed_lamports = fees.base_network_fee_lamports.saturating_add(match fees.execution_mode {
        ExecutionMode::Jito => fees.min_cu_fee_lamports,
        ExecutionMode::Rpc => fees.priority_fee_lamports,
    });
    let threshold_net = i128::from(fees.min_jito_tip_lamports)
        .max(2 * i128::from(fixed_lamports));

    for t_trigger in boundaries.into_iter().take(6) {
        // Require a >= 1bp total-fee drop on at least one DLMM leg at t_trigger.
        let mut drop_leg: Option<(&crate::decode::DecodedLbPair, u128, u128)> = None;
        for (_, pair) in &dlmm_legs {
            if let (Ok((_, fee_now)), Ok((_, fee_tr))) = (
                dlmm_fee_rate_at_timestamp(&pair.params, now_ts),
                dlmm_fee_rate_at_timestamp(&pair.params, t_trigger),
            ) {
                if fee_now.saturating_sub(fee_tr) >= 100_000 {
                    drop_leg = Some((pair, fee_now, fee_tr));
                    break;
                }
            }
        }
        let Some((leg_pair, fee_now_1e9, fee_trigger_1e9)) = drop_leg else {
            continue;
        };
        let ver_t = verify_multi_hop_cycle(
            cycle_tokens,
            cycle_pools,
            api_estimated_spread_bps,
            borrow_decimals,
            fees,
            t_trigger,
        );
        if ver_t.onchain_verified
            && ver_t.profitable
            && ver_t.net_profit_raw >= threshold_net
            && ver_t.net_profit_raw > current.net_profit_raw
        {
            let t_filter = leg_pair
                .params
                .last_update_timestamp
                .saturating_add(i64::from(leg_pair.params.filter_period));
            return Some(DecayBreakeven {
                t_trigger,
                stage: if t_trigger <= t_filter {
                    DecayWatchStage::FilterDecay
                } else {
                    DecayWatchStage::FullDecay
                },
                dlmm_pool: leg_pair.address.clone(),
                fee_now_1e9,
                fee_trigger_1e9,
                loan_raw: ver_t.optimal_loan_raw,
                gross_profit_raw: ver_t.gross_profit_raw,
                net_profit_raw: ver_t.net_profit_raw,
            });
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct FeeInputs {
    pub kamino_flash_fee_sf: u64,
    pub kamino_available_raw: u128,
    pub base_network_fee_lamports: u64,
    pub priority_fee_lamports: u64,
    /// Minimum viable loan size (prevents 1,000-lamport dust collapse).
    pub min_loan_lamports: u128,
    /// Wallet WSOL inventory (diagnostics only since 2026-12-24): capital is
    /// ALWAYS the Kamino flash loan, so this never zeroes the flash fee and
    /// never extends the loan cap beyond `kamino_available_raw`.
    pub wallet_wsol_lamports: u64,
    /// Execution mode (`Jito` uses dynamic profit-share tip + `min_cu_fee_lamports`; `Rpc` uses `priority_fee_lamports`).
    pub execution_mode: ExecutionMode,
    /// Minimal CU fee when submitting via Jito bundle.
    pub min_cu_fee_lamports: u64,
    /// Dynamic Jito tip share of `pre_tip_profit` in bps (e.g. 6500 = 65%).
    pub tip_share_bps: u64,
    /// Minimum Jito tip floor in lamports (only paid when `pre_tip_profit > min_jito_tip_lamports`).
    pub min_jito_tip_lamports: u64,
    /// Optional ATA / account creation rent cost in lamports.
    pub ata_creation_lamports: u64,
    /// Optional external Token-2022 transfer fee in bps (ONLY if NOT already deducted by quote).
    pub extra_token_2022_fee_bps: u64,
    /// Executable Expected Value inputs. Both must be `Some` to enable EV
    /// mode; if exactly one is set the pure optimizer fails closed
    /// (`UnknownCost`). `None`/`None` = quoted-net mode (legacy).
    pub success_probability_bps: Option<u128>,
    pub failure_cost_lamports: Option<u64>,
    /// Policy required-profit gate in borrow raw units
    /// (`Policy::required_net_profit_raw` for WSOL = lamports).
    pub required_net_profit_raw: u128,
}

impl FeeInputs {
    /// Convert lamports into borrow-mint raw units conservatively (rounding UP).
    /// Returns `None` if `borrow_mint` is neither SOL nor USDC (never blindly assume USDC!).
    pub fn lamports_to_borrow_raw(
        &self,
        lamports: u64,
        borrow_mint: &str,
        borrow_decimals: u8,
    ) -> Option<u128> {
        if borrow_mint == WSOL_MINT && borrow_decimals == 9 {
            // WSOL and lamports share the same 1e9 raw-unit scale: exact 1:1 conversion.
            Some(u128::from(lamports))
        } else {
            // This strategy is WSOL-anchored. Never invent an FX rate for another mint.
            None
        }
    }
}

struct EvalPoint {
    loan: u128,
    leg1_out: u128,
    leg1_fee: u128,
    leg1_rate: u128,
    leg1_bins: usize,
    leg2_out: u128,
    leg2_fee: u128,
    leg2_rate: u128,
    leg2_bins: usize,
    flash_fee: u128,
    net_costs: u128,
    jito_tip: u128,
    gross_profit: i128,
    net_profit: i128,
}

fn evaluate_once(
    leg1: &LivePool,
    leg2: &LivePool,
    borrow_mint: &str,
    mid_mint: &str,
    loan_raw: u128,
    fees: &FeeInputs,
    now_ts: i64,
) -> Result<EvalPoint, String> {
    if borrow_mint != WSOL_MINT || loan_raw == 0 || loan_raw > fees.kamino_available_raw {
        return Err("route must borrow WSOL and stay within live Kamino reserve liquidity".to_string());
    }
    let (leg1_out, leg1_fee, leg1_rate, leg1_bins) = leg1
        .quote(borrow_mint, loan_raw, now_ts)
        .map_err(|e| format!("hop 0 pool {} input_mint {borrow_mint}: {e}", leg1.address()))?;
    if leg1_out == 0 {
        return Err("first hop produced zero output".to_string());
    }
    let (leg2_out, leg2_fee, leg2_rate, leg2_bins) = leg2
        .quote(mid_mint, leg1_out, now_ts)
        .map_err(|e| format!("hop 1 pool {} input_mint {mid_mint}: {e}", leg2.address()))?;
    if leg2_out == 0 {
        return Err("closing hop produced zero WSOL output".to_string());
    }
    // Flash loan ALWAYS (locked), identical to the multi-hop CostLedger path.
    let flash_fee =
        kamino_flash_loan_fee(loan_raw, fees.kamino_flash_fee_sf).map_err(|e| e.to_string())?;
    if borrow_mint != WSOL_MINT {
        return Err("only canonical WSOL borrowing is supported by this lab strategy".to_string());
    }
    // Unified mandatory network cost: base fee + CU fee for the selected mode
    // (Jito: min_cu_fee; RPC: priority fee) — never priority + tip together.
    let mandatory_lamports = fees
        .base_network_fee_lamports
        .saturating_add(match fees.execution_mode {
            ExecutionMode::Jito => fees.min_cu_fee_lamports,
            ExecutionMode::Rpc => fees.priority_fee_lamports,
        });
    let Some(mandatory_cost) = fees.lamports_to_borrow_raw(mandatory_lamports, borrow_mint, 9)
    else {
        return Err("network costs cannot be converted into WSOL raw units".to_string());
    };
    let gross_profit = leg2_out as i128 - loan_raw as i128;
    let pre_tip_profit = gross_profit - flash_fee as i128 - mandatory_cost as i128;
    let jito_tip = match fees.execution_mode {
        ExecutionMode::Jito => {
            compute_profit_share_jito_tip(pre_tip_profit, fees.min_jito_tip_lamports, fees.tip_share_bps)
        }
        ExecutionMode::Rpc => 0,
    };
    let net_costs = mandatory_cost.saturating_add(u128::from(jito_tip));
    let net_profit = pre_tip_profit - i128::from(jito_tip);
    Ok(EvalPoint {
        loan: loan_raw,
        leg1_out,
        leg1_fee,
        leg1_rate,
        leg1_bins,
        leg2_out,
        leg2_fee,
        leg2_rate,
        leg2_bins,
        flash_fee,
        net_costs,
        jito_tip: u128::from(jito_tip),
        gross_profit,
        net_profit,
    })
}

/// Optimize flash-loan size over the entire reachable liquidity range (NO arbitrary USD cap).
/// Sizing is delegated to the pure-crate `optimize_borrow` (integer geometric
/// coarse -> liquidity boundaries -> multi-peak refinement -> +/-4, hard
/// 256-evaluation budget, EV-aware when FeeInputs execution terms are set).
/// f64 remains only in human-readable reporting fields.
pub fn optimize_route(
    leg1: &LivePool,
    leg2: &LivePool,
    borrow_mint: &str,
    mid_mint: &str,
    borrow_decimals: u8,
    fees: &FeeInputs,
    now_ts: i64,
) -> RouteEvaluation {
    let symbol = if borrow_mint == WSOL_MINT { "SOL" } else { "UNSUPPORTED" };
    let scale = 10u128.pow(u32::from(borrow_decimals));
    // Viability floor (profitability gate only); probing searches below it to
    // dust so the reachable ceiling and net are reported honestly.
    let min_loan = fees.min_loan_lamports.max(1_000);
    let hard_max = fees.kamino_available_raw;

    // 1. Pure-crate adaptive sizing (geometric coarse -> boundaries ->
    // multi-peak refinement -> +/-4; budget-counted; EV-aware when FeeInputs
    // execution terms are present). Replaces the former f64 log-grid +
    // ternary search in this function.
    struct TwoLegRoute<'x> {
        leg1: &'x LivePool,
        leg2: &'x LivePool,
        borrow: &'x str,
        mid: &'x str,
        now: i64,
    }
    impl arbitrage_lab::ExactRoute for TwoLegRoute<'_> {
        fn final_out(&self, amount_in: u128) -> Option<u128> {
            let (o1, _, _, _) = self.leg1.quote(self.borrow, amount_in, self.now).ok()?;
            if o1 == 0 {
                return None;
            }
            let (o2, _, _, _) = self.leg2.quote(self.mid, o1, self.now).ok()?;
            if o2 == 0 {
                None
            } else {
                Some(o2)
            }
        }
        fn boundary_inputs(&self) -> Vec<u128> {
            // DLMM leg-1 bin-exhaustion candidates in borrow units (pure
            // helper recomputes bin prices; candidates only, exact live
            // quotes remain authoritative for profit).
            match self.leg1 {
                LivePool::Dlmm { pair, bins, .. } => {
                    let swap_for_y = self.borrow == pair.token_x_mint;
                    arbitrage_lab::venues::dlmm_forward_boundaries(
                        &pair.params,
                        bins,
                        swap_for_y,
                        self.now,
                    )
                }
                _ => Vec::new(),
            }
        }
    }

    let mandatory_lamports = fees
        .base_network_fee_lamports
        .saturating_add(match fees.execution_mode {
            ExecutionMode::Jito => fees.min_cu_fee_lamports,
            ExecutionMode::Rpc => fees.priority_fee_lamports,
        });
    let pure_costs = arbitrage_lab::NetCostTerms {
        flash_fee_sf: Some(fees.kamino_flash_fee_sf),
        fixed_external_borrow_raw: fees.lamports_to_borrow_raw(
            mandatory_lamports,
            borrow_mint,
            borrow_decimals,
        ),
        ata_borrow_raw: Some(u128::from(fees.ata_creation_lamports)),
        jito: arbitrage_lab::JitoTerms {
            enabled: matches!(fees.execution_mode, ExecutionMode::Jito),
            min_tip_borrow_raw: u128::from(fees.min_jito_tip_lamports),
            tip_share_bps: u128::from(fees.tip_share_bps),
        },
        execution: if fees.success_probability_bps.is_some()
            || fees.failure_cost_lamports.is_some()
        {
            Some(arbitrage_lab::ExecutionExpectation {
                success_probability_bps: fees.success_probability_bps,
                failure_cost_borrow_raw: fees.failure_cost_lamports.and_then(|l| {
                    fees.lamports_to_borrow_raw(l, borrow_mint, borrow_decimals)
                }),
            })
        } else {
            None
        },
    };
    let pure_bounds = arbitrage_lab::BorrowBounds {
        lo_raw: min_loan,
        policy_cap_raw: u128::MAX,
        reserve_available_raw: Some(hard_max),
        required_net_profit_raw: fees.required_net_profit_raw,
    };
    let two_leg = TwoLegRoute {
        leg1,
        leg2,
        borrow: borrow_mint,
        mid: mid_mint,
        now: now_ts,
    };
    let pure_outcome = arbitrage_lab::optimize_borrow(
        &two_leg,
        &pure_bounds,
        &pure_costs,
        &arbitrage_lab::OptimizerConfig::default(),
    );
    let (
        evals,
        reachable_max,
        best,
        expected_net_raw,
        success_probability_bps,
        failure_cost_borrow_raw,
        sizing_profitable,
        probe_error,
    ): (
        usize,
        u128,
        Option<EvalPoint>,
        Option<i128>,
        Option<u128>,
        Option<u128>,
        bool,
        Option<String>,
    ) = match &pure_outcome {
        arbitrage_lab::SizingOutcome::Optimal(opt) => {
            let pt = evaluate_once(leg1, leg2, borrow_mint, mid_mint, opt.best_loan_raw, fees, now_ts).ok();
            let err = if pt.is_none() {
                Some(
                    "pure optimizer best size failed live re-evaluation (snapshot drift)"
                        .to_string(),
                )
            } else {
                None
            };
            (
                opt.evaluations_used,
                opt.effective_hi_raw,
                pt,
                opt.expected_net_raw,
                opt.success_probability_bps,
                opt.failure_cost_borrow_raw,
                opt.profitable,
                err,
            )
        }
        arbitrage_lab::SizingOutcome::NoFeasibleQuote {
            evaluations_used,
            effective_hi_raw,
        } => (
            *evaluations_used,
            effective_hi_raw.unwrap_or(hard_max),
            None,
            None,
            None,
            None,
            false,
            Some("no feasible quote within evaluation budget at any probed size".to_string()),
        ),
        arbitrage_lab::SizingOutcome::UnknownCost { component } => (
            0,
            hard_max,
            None,
            None,
            None,
            None,
            false,
            Some(format!("unknown cost component: {component} (fail-closed)")),
        ),
        arbitrage_lab::SizingOutcome::InvalidBounds { reason } => (
            0,
            hard_max,
            None,
            None,
            None,
            None,
            false,
            Some(format!("invalid sizing bounds: {reason}")),
        ),
        arbitrage_lab::SizingOutcome::MissingReserve => (
            0,
            hard_max,
            None,
            None,
            None,
            None,
            false,
            Some("missing Kamino reserve availability (fail-closed)".to_string()),
        ),
    };
    let _ = &pure_outcome;

    // Build human-readable full-liquidity curve samples (up to 100% of reachable liquidity)
    let denom = scale as f64;
    let mut curve_targets: Vec<u128> = if borrow_mint == SOL_MINT {
        vec![
            scale / 10,     // 0.1 SOL
            scale,          // 1 SOL
            10 * scale,     // 10 SOL
            50 * scale,     // 50 SOL
            100 * scale,    // 100 SOL
            500 * scale,    // 500 SOL
            1_000 * scale,  // 1,000 SOL
            5_000 * scale,  // 5,000 SOL
            10_000 * scale, // 10,000 SOL
        ]
    } else {
        vec![
            10 * scale,      // 10 USDC
            100 * scale,     // 100 USDC
            1_000 * scale,   // 1,000 USDC
            5_000 * scale,   // 5,000 USDC
            10_000 * scale,  // 10,000 USDC
            50_000 * scale,  // 50,000 USDC
            100_000 * scale, // 100,000 USDC
            500_000 * scale, // 500,000 USDC
        ]
    };
    curve_targets.retain(|&v| v >= min_loan && v < reachable_max);
    curve_targets.push(reachable_max);
    let mut liquidity_curve = Vec::new();
    for loan in curve_targets {
        if let Ok(pt) = evaluate_once(leg1, leg2, borrow_mint, mid_mint, loan, fees, now_ts) {
            liquidity_curve.push(CurvePoint {
                loan_raw: pt.loan,
                loan_human: pt.loan as f64 / denom,
                leg1_out_raw: pt.leg1_out,
                leg2_out_raw: pt.leg2_out,
                leg1_fee_raw: pt.leg1_fee,
                leg2_fee_raw: pt.leg2_fee,
                leg1_bins_crossed: pt.leg1_bins,
                leg2_bins_crossed: pt.leg2_bins,
                kamino_flash_fee_raw: pt.flash_fee,
                network_costs_raw: pt.net_costs,
                jito_tip_raw: pt.jito_tip,
                gross_profit_raw: pt.gross_profit,
                net_profit_raw: pt.net_profit,
                net_profit_human: pt.net_profit as f64 / denom,
            });
        }
    }

    if let Some(cur_best) = best {
        let denom = scale as f64;
        RouteEvaluation {
            borrow_mint: borrow_mint.to_string(),
            borrow_symbol: symbol.to_string(),
            borrow_decimals,
            leg1_pool: leg1.address().to_string(),
            leg1_kind: leg1.kind().to_string(),
            leg2_pool: leg2.address().to_string(),
            leg2_kind: leg2.kind().to_string(),
            optimal_loan_raw: cur_best.loan,
            optimal_loan_human: cur_best.loan as f64 / denom,
            leg1_out_raw: cur_best.leg1_out,
            leg1_fee_raw: cur_best.leg1_fee,
            leg1_fee_rate_bps: cur_best.leg1_rate as f64 / 100_000.0,
            leg1_bins_crossed: cur_best.leg1_bins,
            leg2_out_raw: cur_best.leg2_out,
            leg2_fee_raw: cur_best.leg2_fee,
            leg2_fee_rate_bps: cur_best.leg2_rate as f64 / 100_000.0,
            leg2_bins_crossed: cur_best.leg2_bins,
            kamino_flash_fee_raw: cur_best.flash_fee,
            kamino_flash_fee_sf: fees.kamino_flash_fee_sf,
            base_network_fee_lamports: fees.base_network_fee_lamports,
            priority_fee_lamports: fees.priority_fee_lamports,
            // Actual dynamic tip charged at the best size (0 when losing / RPC mode).
            jito_tip_lamports: cur_best.jito_tip.min(u128::from(u64::MAX)) as u64,
            network_costs_in_borrow_raw: cur_best.net_costs,
            gross_profit_raw: cur_best.gross_profit,
            net_profit_raw: cur_best.net_profit,
            net_profit_human: cur_best.net_profit as f64 / denom,
            expected_net_raw,
            success_probability_bps,
            failure_cost_borrow_raw,
            profitable: sizing_profitable && cur_best.loan >= min_loan,
            search_evaluations: evals,
            max_reachable_loan_raw: reachable_max,
            max_reachable_loan_human: reachable_max as f64 / denom,
            liquidity_curve,
            quote_error: None,
            note: if sizing_profitable && cur_best.loan >= min_loan {
                "positive objective (quoted net or executable EV) on live snapshot (unsimulated, read-only)".to_string()
            } else if cur_best.loan < min_loan {
                format!(
                    "on-chain quote reachable only below viable-loan floor (best loan {} < floor {min_loan}); reachable ceiling {reachable_max} reported",
                    cur_best.loan
                )
            } else {
                "no positive arbitrage spread after all live fees".to_string()
            },
        }
    } else {
        RouteEvaluation {
            borrow_mint: borrow_mint.to_string(),
            borrow_symbol: symbol.to_string(),
            borrow_decimals,
            leg1_pool: leg1.address().to_string(),
            leg1_kind: leg1.kind().to_string(),
            leg2_pool: leg2.address().to_string(),
            leg2_kind: leg2.kind().to_string(),
            optimal_loan_raw: 0,
            optimal_loan_human: 0.0,
            leg1_out_raw: 0,
            leg1_fee_raw: 0,
            leg1_fee_rate_bps: 0.0,
            leg1_bins_crossed: 0,
            leg2_out_raw: 0,
            leg2_fee_raw: 0,
            leg2_fee_rate_bps: 0.0,
            leg2_bins_crossed: 0,
            kamino_flash_fee_raw: 0,
            kamino_flash_fee_sf: fees.kamino_flash_fee_sf,
            base_network_fee_lamports: fees.base_network_fee_lamports,
            priority_fee_lamports: fees.priority_fee_lamports,
            jito_tip_lamports: 0,
            network_costs_in_borrow_raw: fees
                .lamports_to_borrow_raw(
                    fees.base_network_fee_lamports.saturating_add(match fees.execution_mode {
                        ExecutionMode::Jito => fees.min_cu_fee_lamports,
                        ExecutionMode::Rpc => fees.priority_fee_lamports,
                    }),
                    borrow_mint,
                    borrow_decimals,
                )
                .unwrap_or(u128::MAX),
            gross_profit_raw: 0,
            net_profit_raw: 0,
            net_profit_human: 0.0,
            expected_net_raw,
            success_probability_bps,
            failure_cost_borrow_raw,
            profitable: false,
            search_evaluations: evals,
            max_reachable_loan_raw: reachable_max,
            max_reachable_loan_human: reachable_max as f64 / denom,
            liquidity_curve: vec![],
            quote_error: probe_error.clone(),
            note: format!(
                "pure optimizer found no feasible/profitable size: {}",
                probe_error.as_deref().unwrap_or("unknown sizing failure")
            ),
        }
    }
}

/// Rank verified cycles strictly by executable on-chain net profit — NEVER by REST API spread bps.
#[allow(dead_code)]
pub fn sort_verifications_by_exact_net_profit(list: &mut [MultiHopVerification]) {
    list.sort_by(|a, b| {
        b.profitable
            .cmp(&a.profitable)
            .then_with(|| b.cost_ledger.complete.cmp(&a.cost_ledger.complete))
            .then_with(|| b.net_profit_raw.cmp(&a.net_profit_raw))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::USDC_MINT;

    fn make_dlmm_pool(
        addr: &str,
        token_x: &str,
        token_y: &str,
        active_id: i32,
        price_q64_bins: &[(i32, u128, u128, u128)], // (bin_id, amount_x, amount_y, price_q64)
        base_factor: u128,
        bin_step_bps: u32,
    ) -> LivePool {
        let mut bins = BTreeMap::new();
        let mut prices = BTreeMap::new();
        for &(bin_id, ax, ay, pq) in price_q64_bins {
            bins.insert(
                bin_id,
                BinState {
                    bin_id,
                    amount_x: ax,
                    amount_y: ay,
                    liquidity_supply: ax + ay,
                    open_order_amount: 0,
                },
            );
            prices.insert(bin_id, pq);
        }
        LivePool::Dlmm {
            pair: DecodedLbPair {
                address: addr.to_string(),
                params: LbPairParams {
                    active_id,
                    bin_step_bps,
                    base_factor,
                    base_fee_power_factor: 0,
                    filter_period: 30,
                    decay_period: 600,
                    reduction_factor: 5000,
                    variable_fee_control: 0,
                    max_volatility_accumulator: 350_000,
                    volatility_accumulator: 0,
                    volatility_reference: 0,
                    index_reference: active_id,
                    last_update_timestamp: 1_000,
                    protocol_share_bps: 0,
                    has_referral: false,
                    limit_order_mode: false,
                    fee_on_input: true,
                },
                token_x_mint: token_x.to_string(),
                token_y_mint: token_y.to_string(),
                reserve_x: "rx".to_string(),
                reserve_y: "ry".to_string(),
                oracle: "oracle".to_string(),
                status: 0,
                pair_type: 0,
                bin_array_bitmap: [0u64; 16],
            },
            bins,
            bin_prices_q64: prices,
            bin_array_addresses: vec![],
        }
    }

    fn base_fees(avail: u128) -> FeeInputs {
        FeeInputs {
            kamino_flash_fee_sf: 11_529_215_046_068, // ~0.001% (0.1 bps)
            kamino_available_raw: avail,
            base_network_fee_lamports: 5_000,
            priority_fee_lamports: 1_000,
            min_loan_lamports: 10_000_000,
            wallet_wsol_lamports: 0,
            execution_mode: ExecutionMode::Jito,
            min_cu_fee_lamports: 1_000,
            tip_share_bps: 6_500,
            min_jito_tip_lamports: 10_000,
            ata_creation_lamports: 0,
            extra_token_2022_fee_bps: 0,
        success_probability_bps: None,
        failure_cost_lamports: None,
        required_net_profit_raw: 1,
        }
    }

    #[test]
    fn rejects_non_wsol_anchored_cycle() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool("p1", USDC_MINT, SOL_MINT, 0, &[(0, 1_000_000, 1_000_000, q64)], 1, 1);
        let p2 = make_dlmm_pool("p2", SOL_MINT, USDC_MINT, 0, &[(0, 1_000_000, 1_000_000, q64)], 1, 1);
        let tokens = vec![USDC_MINT.to_string(), SOL_MINT.to_string(), USDC_MINT.to_string()];
        let result = verify_multi_hop_cycle(&tokens, &[p1, p2], 100.0, 6, &base_fees(10_000_000), 1_000);
        assert!(!result.onchain_verified);
        assert!(result.note.contains("WSOL"));
    }

    #[test]
    fn zero_output_intermediate_hop_is_not_marked_verified() {
        let tiny_price_q64 = 1u128;
        let p1 = make_dlmm_pool("zero_1", SOL_MINT, USDC_MINT, 0, &[(0, 1_000_000, 1_000_000, tiny_price_q64)], 1, 1);
        let p2 = make_dlmm_pool("zero_2", USDC_MINT, SOL_MINT, 0, &[(0, 1_000_000, 1_000_000, tiny_price_q64)], 1, 1);
        let tokens = vec![WSOL_MINT.to_string(), USDC_MINT.to_string(), WSOL_MINT.to_string()];
        let result = verify_multi_hop_cycle(&tokens, &[p1, p2], 100.0, 9, &base_fees(10_000_000), 1_000);
        assert!(!result.onchain_verified);
        assert!(!result.profitable);
    }
    #[test]
    fn two_leg_optimizer_never_exceeds_live_reserve_liquidity() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool("cap_a", SOL_MINT, USDC_MINT, 0, &[(0, 1_000_000_000, 1_000_000_000, q64)], 1, 1);
        let p2 = make_dlmm_pool("cap_b", USDC_MINT, SOL_MINT, 0, &[(0, 1_000_000_000, 1_000_000_000, q64)], 1, 1);
        let result = optimize_route(&p1, &p2, SOL_MINT, USDC_MINT, 9, &base_fees(500), 1_000);
        assert_eq!(result.optimal_loan_raw, 0);
        assert!(!result.profitable);
    }
    #[test]
    fn wsol_network_cost_conversion_is_exact_and_rejects_other_mints() {
        let fees = base_fees(10_000_000);
        assert_eq!(fees.lamports_to_borrow_raw(5_000, WSOL_MINT, 9), Some(5_000));
        assert_eq!(fees.lamports_to_borrow_raw(5_000, USDC_MINT, 6), None);
    }
    #[test]
    fn cost_ledger_never_double_counts_swap_fees_and_rejects_unconverted_external() {
        let entries = vec![
            CostEntry {
                category: "meteora_swap_fee_hop_0".to_string(),
                raw_amount: 50_000,
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: Some(50_000),
                already_deducted_in_quote: true,
            },
            CostEntry {
                category: "kamino_flash_fee".to_string(),
                raw_amount: 10_000,
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: Some(10_000),
                already_deducted_in_quote: false,
            },
            CostEntry {
                category: "jito_tip".to_string(),
                raw_amount: 10_000,
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: Some(10_000),
                already_deducted_in_quote: false,
            },
        ];
        let ledger = CostLedger::build(SOL_MINT, 9, entries);
        assert!(ledger.complete);
        assert_eq!(ledger.total_external_costs_borrow_raw, 20_000);
        assert_eq!(ledger.total_swap_fees_informational_borrow_raw, 50_000);

        let incomplete = CostLedger::build(
            "UNKNOWN_MINT",
            6,
            vec![CostEntry {
                category: "base_tx_fee".to_string(),
                raw_amount: 5_000,
                raw_unit_mint: SOL_MINT.to_string(),
                raw_decimals: Some(9),
                converted_borrow_raw: None,
                already_deducted_in_quote: false,
            }],
        );
        assert!(!incomplete.complete);
        assert_eq!(incomplete.unconverted_entries, 1);
    }

    #[test]
    fn multi_hop_verifier_handles_multi_bin_and_token_2022_fee() {
        let q64 = 1u128 << 64;
        // Pool 1: SOL -> USDC at 1.00 (crosses 2 bins: bin 0 and bin -1)
        let p1 = make_dlmm_pool(
            "pool_su",
            SOL_MINT,
            USDC_MINT,
            0,
            &[
                (0, 100_000_000_000, 10_000_000_000, q64),
                (-1, 100_000_000_000, 50_000_000_000, (q64 * 99) / 100),
            ],
            1, // tiny fee
            1,
        );
        // Pool 2: USDC -> SOL at 1.02 (profitable 200 bps edge before fees)
        // Since swap_for_y=true multiplies by price_q64, price = 1.02 gives 1.02 SOL per USDC.
        let p2 = make_dlmm_pool(
            "pool_us",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 102) / 100)],
            1,
            1,
        );
        let tokens = vec![SOL_MINT.to_string(), USDC_MINT.to_string(), SOL_MINT.to_string()];
        let fees_no_t22 = base_fees(100_000_000_000);
        let res_no_t22 = verify_multi_hop_cycle(&tokens, &[p1.clone(), p2.clone()], 200.0, 9, &fees_no_t22, 1_000);
        assert!(res_no_t22.onchain_verified);
        assert!(res_no_t22.cost_ledger.complete);
        assert!(res_no_t22.profitable);
        assert!(res_no_t22.hop_bins_crossed.iter().any(|&b| b >= 1));

        let mut fees_with_t22 = base_fees(100_000_000_000);
        fees_with_t22.extra_token_2022_fee_bps = 500; // 5% external transfer fee kills the 2% arb
        let res_with_t22 = verify_multi_hop_cycle(&tokens, &[p1, p2], 200.0, 9, &fees_with_t22, 1_000);
        assert!(res_with_t22.onchain_verified);
        assert!(!res_with_t22.profitable);
        assert!(res_with_t22.net_profit_raw < res_no_t22.net_profit_raw);
    }

    #[test]
    fn find_promising_peak_indices_detects_multimodal_curve() {
        let samples = vec![
            (10, -5),
            (20, 10),  // local peak 1
            (30, 2),
            (40, 25),  // local peak 2 (global max)
            (50, -3),
            (60, 15),  // local peak 3
            (70, -10),
        ];
        let peaks = find_promising_peak_indices(&samples, 3);
        assert_eq!(peaks, vec![3, 5, 1]);
    }

    #[test]
    fn rest_api_spread_cannot_override_exact_net_profit_ranking() {
        let q64 = 1u128 << 64;
        // Cycle A: profitable on-chain, tiny fake REST API spread (1 bps)
        let p_a1 = make_dlmm_pool("pa1", SOL_MINT, USDC_MINT, 0, &[(0, 100_000_000_000, 100_000_000_000, q64)], 1, 1);
        let p_a2 = make_dlmm_pool("pa2", USDC_MINT, SOL_MINT, 0, &[(0, 100_000_000_000, 100_000_000_000, (q64 * 102) / 100)], 1, 1);
        // Cycle B: losing on-chain, huge fake REST API spread (500 bps!)
        let p_b1 = make_dlmm_pool("pb1", SOL_MINT, USDC_MINT, 0, &[(0, 100_000_000_000, 100_000_000_000, q64)], 1, 1);
        let p_b2 = make_dlmm_pool("pb2", USDC_MINT, SOL_MINT, 0, &[(0, 100_000_000_000, 100_000_000_000, (q64 * 98) / 100)], 1, 1);
        let tokens = vec![SOL_MINT.to_string(), USDC_MINT.to_string(), SOL_MINT.to_string()];
        let fees = base_fees(100_000_000_000);

        let a = verify_multi_hop_cycle(&tokens, &[p_a1, p_a2], 1.0, 9, &fees, 1_000);
        let b = verify_multi_hop_cycle(&tokens, &[p_b1, p_b2], 500.0, 9, &fees, 1_000);
        assert!(a.profitable);
        assert!(!b.profitable);

        // Verify protocol-specific fee attribution (NOT hardcoded meteora_swap_fee)
        assert!(a.cost_ledger.entries.iter().any(|e| e.category == "dlmm_swap_fee_hop_0"));
        assert!(a.cost_ledger.entries.iter().any(|e| e.category == "dlmm_swap_fee_hop_1"));

        let mut list = vec![b, a];
        sort_verifications_by_exact_net_profit(&mut list);
        assert_eq!(list[0].cycle_pools[0], "pa1"); // exact net profit wins over fake 500 bps REST spread!
    }

    #[test]
    fn rejects_unclosed_cycle_and_insufficient_kamino_liquidity() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool("p1", SOL_MINT, USDC_MINT, 0, &[(0, 100_000_000_000, 100_000_000_000, q64)], 1, 1);
        let p2 = make_dlmm_pool("p2", USDC_MINT, "OTHER", 0, &[(0, 100_000_000_000, 100_000_000_000, q64)], 1, 1);
        let fees = base_fees(100_000_000_000);

        let unclosed = verify_multi_hop_cycle(
            &[SOL_MINT.into(), USDC_MINT.into(), "OTHER".into()],
            &[p1.clone(), p2.clone()],
            100.0,
            9,
            &fees,
            1_000,
        );
        assert!(!unclosed.onchain_verified);
        assert!(!unclosed.profitable);

        let tiny_fees = base_fees(500);
        let starved = verify_multi_hop_cycle(
            &[SOL_MINT.into(), USDC_MINT.into(), SOL_MINT.into()],
            &[p1, p2],
            100.0,
            9,
            &tiny_fees,
            1_000,
        );
        assert!(!starved.profitable);
        assert_eq!(starved.max_reachable_loan_raw, 0);
    }

    #[test]
    fn decay_breakeven_finds_filter_boundary_when_fee_drop_unlocks_profit() {
        let q64 = 1u128 << 64;
        // Leg1: thin bin (11M USDC capacity) + spiked variable fee (~2% at
        // now=1010, inside filter period). Leg2 edge +2.05% before fees.
        let mut p1 = make_dlmm_pool(
            "decay_1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 11_000_000, q64)],
            1,
            100,
        );
        if let LivePool::Dlmm { pair, .. } = &mut p1 {
            pair.params.variable_fee_control = 5_000;
            pair.params.volatility_accumulator = 200_000;
            pair.params.volatility_reference = 200_000;
            pair.params.reduction_factor = 0; // full decay at filter boundary
            pair.params.filter_period = 30;
            pair.params.decay_period = 600;
            pair.params.last_update_timestamp = 1_000;
            pair.params.index_reference = 0;
        }
        let p2 = make_dlmm_pool(
            "decay_2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 10205) / 10000)],
            1,
            1,
        );
        let tokens = vec![WSOL_MINT.to_string(), USDC_MINT.to_string(), WSOL_MINT.to_string()];
        let fees = base_fees(100_000_000_000);
        let pools = vec![p1, p2];

        let ver_now = verify_multi_hop_cycle(&tokens, &pools, 200.0, 9, &fees, 1_010);
        assert!(ver_now.onchain_verified, "note={}", ver_now.note);
        assert!(ver_now.gross_profit_raw > 0, "gross={}", ver_now.gross_profit_raw);
        assert!(ver_now.net_profit_raw <= 0, "net={}", ver_now.net_profit_raw);
        assert!(!ver_now.profitable);

        let db = find_decay_breakeven(&tokens, &pools, 200.0, 9, &fees, 1_010, &ver_now)
            .expect("fee decay at t_filter must unlock a profitable projection");
        assert_eq!(db.t_trigger, 1_030); // last_update (1000) + filter_period (30)
        assert_eq!(db.stage, DecayWatchStage::FilterDecay);
        assert_eq!(db.dlmm_pool, "decay_1");
        assert!(db.fee_trigger_1e9 < db.fee_now_1e9);
        assert!(db.net_profit_raw >= 12_000, "net={}", db.net_profit_raw);
        assert!(db.loan_raw >= 10_000_000);

        // Already-decayed state is immediately profitable -> nothing to schedule.
        let ver_late = verify_multi_hop_cycle(&tokens, &pools, 200.0, 9, &fees, 1_700);
        assert!(find_decay_breakeven(&tokens, &pools, 200.0, 9, &fees, 1_700, &ver_late).is_none());
    }

    #[test]
    fn dynamic_cost_ledger_and_flash_always_capital_source_work() {
        assert_eq!(compute_profit_share_jito_tip(-1_000, 10_000, 6_500), 0);
        assert_eq!(compute_profit_share_jito_tip(10_000, 10_000, 6_500), 0);
        assert_eq!(compute_profit_share_jito_tip(100_000, 10_000, 6_500), 65_000);
        assert_eq!(compute_profit_share_jito_tip(12_000, 10_000, 6_500), 10_000);

        // Locked 2026-12-24: flash loan ALWAYS, even when the wallet covers it.
        assert_eq!(
            select_capital_source(1_000_000_000, 5_000_000_000),
            CapitalSource::KaminoFlashLoan
        );
        assert_eq!(
            select_capital_source(6_000_000_000, 5_000_000_000),
            CapitalSource::KaminoFlashLoan
        );
        assert_eq!(
            select_capital_source(1_000_000_000, 0),
            CapitalSource::KaminoFlashLoan
        );
    }

    #[test]
    fn empty_pool_propagates_quote_error_instead_of_silent_zero_loan() {
        // No bins fetched at all (dead pool): quote must fail with a propagated
        // reason, reachable ceiling 0, and NOT burn evaluations above the cap.
        let p1 = make_dlmm_pool("empty_1", SOL_MINT, USDC_MINT, 0, &[], 1, 1);
        let p2 = make_dlmm_pool(
            "ok_2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, 1u128 << 64)],
            1,
            1,
        );
        let tokens = vec![WSOL_MINT.to_string(), USDC_MINT.to_string(), WSOL_MINT.to_string()];
        let res = verify_multi_hop_cycle(&tokens, &[p1, p2], 100.0, 9, &base_fees(100_000_000_000), 1_000);
        assert!(!res.onchain_verified);
        assert!(!res.profitable);
        assert_eq!(res.optimal_loan_raw, 0);
        assert_eq!(res.max_reachable_loan_raw, 0);
        assert_eq!(
            res.rejection_bucket,
            RejectionBucket::InsufficientLiquidity
        );
        let err = res.quote_error.expect("quote_error must propagate");
        assert!(err.contains("hop 0"), "error must name the failing hop: {err}");
        assert!(err.contains("empty_1"), "error must name the failing pool: {err}");
        // 1 probe at floor + down-halving to dust (10_000_000 -> ... -> 1250 ≈ 13)
        // — far below the old 1 + 49 burned above-cap evaluations for EVERY size.
        assert!(res.search_evaluations < 40, "evals={}", res.search_evaluations);
    }

    #[test]
    fn below_floor_reachable_ceiling_is_reported_and_flash_fee_always_charged() {
        let q64 = 1u128 << 64;
        // Leg1 can only fill loans whose USDC output <= 5_000_000 (price 1.0):
        // the 0.01 SOL floor (10_000_000) fails, but 5_000_000 quotes fine.
        let p1 = make_dlmm_pool(
            "thin_1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 5_000_000, q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "deep_2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 102) / 100)],
            1,
            1,
        );
        let tokens = vec![WSOL_MINT.to_string(), USDC_MINT.to_string(), WSOL_MINT.to_string()];
        let mut fees = base_fees(100_000_000_000);
        fees.wallet_wsol_lamports = 100_000_000_000; // wallet covers everything...
        let res = verify_multi_hop_cycle(&tokens, &[p1.clone(), p2.clone()], 200.0, 9, &fees, 1_000);
        assert!(res.onchain_verified, "note={}", res.note);
        assert!(res.quote_error.is_none());
        assert!(res.optimal_loan_raw > 0 && res.optimal_loan_raw < 10_000_000);
        assert!(res.max_reachable_loan_raw >= res.optimal_loan_raw);
        assert!(res.max_reachable_loan_raw < 10_000_000);
        // ...but profitability stays gated by the 0.01 SOL viable-loan floor.
        assert!(!res.profitable);
        // ...and the flash fee is STILL charged (flash-always), capital = Kamino.
        assert_eq!(res.capital_source, CapitalSource::KaminoFlashLoan);
        assert!(res.kamino_flash_fee_raw > 0);
    }

    #[test]
    fn quote_walker_jumps_over_unfetched_bins_to_next_fetched_bin() {
        let q64 = 1u128 << 64;
        // Bins 0 and -3 fetched, -1/-2 absent: a SOL->USDC swap (direction -1)
        // must jump 0 -> -3 (bitmap-style) rather than die on "missing bin".
        let p1 = make_dlmm_pool(
            "gap_1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[
                (0, 0, 1_000_000, q64),
                (-3, 0, 100_000_000_000, (q64 * 99) / 100),
            ],
            1,
            1,
        );
        let (out, _fee, _rate, crossed) = p1.quote(SOL_MINT, 50_000_000, 1_000).expect("jump quote");
        assert!(out > 1_000_000, "must consume bin -3 after jumping the gap, out={out}");
        assert_eq!(crossed, 2);
    }
}

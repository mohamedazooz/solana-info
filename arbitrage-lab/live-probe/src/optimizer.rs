use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{quote_exact_in as quote_dlmm_limit_orders, BinState, LbPairParams};
use arbitrage_lab::math::{
    dlmm_fee_amount, dlmm_total_fee_rate, kamino_flash_loan_fee, DLMM_MAX_FEE_RATE,
};
use serde::Serialize;

use crate::decode::{
    dlmm_swap_in_bin_safe, quote_damm_v2_exact_in, DecodedDammV2Pool, DecodedLbPair, SOL_MINT,
    WSOL_MINT,
};
use crate::lazy_decay_sniper::{dlmm_fee_rate_at_timestamp, DecayWatchStage};

/// Rent-exempt minimum for a 165-byte SPL token account (lamports).

#[derive(Debug, Clone, Serialize)]
pub struct DlmmLiquidityProfile {
    pub pool_address: String,
    pub snapshot_slot: u64,
    pub snapshot_complete: bool,
    pub bitmap_coverage_complete: bool,
    pub active_bin_id: i32,
    pub active_bin_array_index: i64,
    pub fetched_bin_arrays: usize,
    pub decoded_bins: usize,
    pub populated_x_bins: usize,
    pub populated_y_bins: usize,
    pub active_bin_x_raw: u128,
    pub active_bin_y_raw: u128,
    pub total_bin_x_raw: u128,
    pub total_bin_y_raw: u128,
    pub reserve_x_raw: Option<u128>,
    pub reserve_y_raw: Option<u128>,
    pub token_x_decimals: Option<u8>,
    pub token_y_decimals: Option<u8>,
    pub x_to_y_available_raw: u128,
    pub y_to_x_available_raw: u128,
    pub bin_step_bps: u32,
    pub loaded_bin_count: usize,
    pub non_empty_bins: usize,
    pub empty_loaded_bins: usize,
    pub total_limit_order_x_raw: u128,
    pub total_limit_order_y_raw: u128,
    pub bins: Vec<DlmmBinLiquidityRow>,
}

/// One decoded bin from a fetched standard DLMM BinArray (70 rows per array).
/// LP supply shares are accounting units, never token reserves or swap depth.
#[derive(Debug, Clone, Serialize)]
pub struct DlmmBinLiquidityRow {
    pub bin_id: i32,
    pub bin_array_index: i64,
    pub bin_array_account: Option<String>,
    pub bin_step_bps: u32,
    pub price_q64: Option<String>,
    pub price_y_per_x_human: Option<f64>,
    pub amount_x_raw: u128,
    pub amount_y_raw: u128,
    pub liquidity_supply_shares: u128,
    pub limit_order_open_raw: u128,
    pub limit_order_processed_remaining_raw: u128,
    pub limit_order_total_raw: u128,
    pub limit_order_side: Option<String>,
    pub x_to_y_mm_output_raw: u128,
    pub y_to_x_mm_output_raw: u128,
    pub x_to_y_limit_order_output_raw: u128,
    pub y_to_x_limit_order_output_raw: u128,
    pub x_to_y_total_output_capacity_raw: u128,
    pub y_to_x_total_output_capacity_raw: u128,
    pub populated: bool,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum LivePool {
    Dlmm {
        pair: DecodedLbPair,
        bins: BTreeMap<i32, BinState>,
        bin_prices_q64: BTreeMap<i32, u128>,
        bin_array_addresses: Vec<String>,
        token_x_t22: (u128, u128),
        token_y_t22: (u128, u128),
    },
    DammV2 {
        pool: DecodedDammV2Pool,
    },
    RaydiumClmm {
        pool: crate::raydium::DecodedRaydiumClmmPool,
        trade_fee_rate_1e6: u32,
        /// Epoch-selected fee bps and maximum raw fee for each pool mint.
        token_0_t22: (u128, u128),
        token_1_t22: (u128, u128),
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
        token_0_t22: (u128, u128),
        token_1_t22: (u128, u128),
    },
    RaydiumAmmV4 {
        pool: crate::raydium::DecodedRaydiumAmmV4Pool,
        vault_coin_raw: u128,
        vault_pc_raw: u128,
    },
    PumpSwap {
        pool: crate::raydium::DecodedPumpPool,
        vault_base_raw: u128,
        vault_quote_raw: u128,
        /// Fees resolved at snapshot build (fee-program tiers/flat or
        /// GlobalConfig fallback; creator zeroed when coin_creator is the
        /// default pubkey, per official SDK computeFeesBps).
        fees: crate::raydium::PumpFees,
        token_base_t22: (u128, u128),
        token_quote_t22: (u128, u128),
        /// GlobalConfig + FeeConfig PDA addresses the resolved fees rest on
        /// (snapshot-consistency required accounts).
        global_config: String,
        fee_config: String,
        /// First non-default protocol fee recipient from GlobalConfig
        /// (instruction account 9; program validates list membership).
        protocol_fee_recipient: String,
    },
}

fn clmm_dynamic_fee_params(
    info: Option<crate::raydium::DecodedClmmDynamicFee>,
) -> Option<arbitrage_lab::venues::ClmmDynamicFeeParams> {
    let info = info?;
    Some(arbitrage_lab::venues::ClmmDynamicFeeParams {
        dynamic_fee_control: u128::from(info.dynamic_fee_control),
        volatility_accumulator: u128::from(info.volatility_accumulator),
        volatility_reference: u128::from(info.volatility_reference),
        tick_spacing_index_reference: i64::from(info.tick_spacing_index_reference),
        last_update_timestamp: i64::try_from(info.last_update_timestamp).ok()?,
        max_volatility_accumulator: u128::from(info.max_volatility_accumulator),
        filter_period: u64::from(info.filter_period),
        decay_period: u64::from(info.decay_period),
        reduction_factor: u64::from(info.reduction_factor),
    })
}

fn clmm_effective_fee_rate_1e6(
    pool: &crate::raydium::DecodedRaydiumClmmPool,
    trade_fee_rate_1e6: u32,
    now_ts: i64,
) -> u128 {
    let surcharge = pool
        .dynamic_fee_info
        .map(|info| {
            let effective_volatility = crate::raydium::clmm_effective_volatility(
                &info,
                pool.tick_current,
                pool.tick_spacing,
                now_ts,
            );
            crate::raydium::clmm_dynamic_fee_rate(
                u128::from(info.dynamic_fee_control),
                effective_volatility,
                u128::from(pool.tick_spacing),
            )
        })
        .unwrap_or(0);
    u128::from(trade_fee_rate_1e6)
        .saturating_add(surcharge)
        .min(100_000)
}

fn transfer_fee_raw(amount: u128, terms: (u128, u128)) -> u128 {
    if amount == 0 || terms.0 == 0 {
        return 0;
    }
    amount.saturating_mul(terms.0).div_ceil(10_000).min(terms.1)
}

/// Quote limit-order DLMM pools with sparse BinArray coverage. An unset bitmap
/// bit proves that the corresponding array has no liquidity, so its bins can
/// be represented as zero-liquidity placeholders. A set bit without a fetched
/// account remains a hard error; it is never treated as zero liquidity.
fn quote_dlmm_limit_orders_with_bitmap_coverage(
    pair: &DecodedLbPair,
    bins: &BTreeMap<i32, BinState>,
    amount_in_raw: u128,
    swap_for_y: bool,
    now_ts: i64,
    input_terms: (u128, u128),
    output_terms: (u128, u128),
) -> Result<arbitrage_lab::dlmm::DlmmQuote, String> {
    let active_id = pair.params.active_id;
    let active_array = arbitrage_lab::dlmm::bin_array_index(active_id);
    let direction: i64 = if swap_for_y { -1 } else { 1 };
    let loaded_indices: std::collections::BTreeSet<i64> = bins
        .keys()
        .map(|bin_id| arbitrage_lab::dlmm::bin_array_index(*bin_id))
        .collect();
    let populated_indices: std::collections::BTreeSet<i64> =
        pair.populated_bin_array_indices.iter().copied().collect();

    if populated_indices.contains(&active_array) && !loaded_indices.contains(&active_array) {
        return Err(format!(
            "active BinArray {active_array} is marked populated but was not fetched"
        ));
    }

    let target_array = if direction < 0 {
        loaded_indices
            .iter()
            .copied()
            .filter(|index| *index <= active_array)
            .min()
            .unwrap_or(active_array)
    } else {
        loaded_indices
            .iter()
            .copied()
            .filter(|index| *index >= active_array)
            .max()
            .unwrap_or(active_array)
    };

    let mut quote_bins = bins.clone();
    let (first_array, last_array) = if direction < 0 {
        (target_array, active_array)
    } else {
        (active_array, target_array)
    };
    for array_index in first_array..=last_array {
        if loaded_indices.contains(&array_index) {
            continue;
        }
        if populated_indices.contains(&array_index) {
            return Err(format!(
                "bitmap marks BinArray {array_index} populated but account data is missing"
            ));
        }
        if crate::decode::needs_bitmap_extension(array_index) && !pair.bitmap_extension_loaded {
            return Err(format!(
                "BitmapExtension coverage is missing for unpopulated BinArray {array_index}"
            ));
        }
        let first_bin = array_index
            .checked_mul(70)
            .ok_or_else(|| "BinArray index overflow".to_string())?;
        for offset in 0..70i64 {
            let bin_id = i32::try_from(first_bin + offset)
                .map_err(|_| "BinArray bin id exceeds i32".to_string())?;
            quote_bins.entry(bin_id).or_insert(BinState {
                bin_id,
                amount_x: 0,
                amount_y: 0,
                liquidity_supply: 0,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            });
        }
    }

    let array_start = target_array
        .checked_mul(70)
        .ok_or_else(|| "BinArray boundary overflow".to_string())?;
    let array_end = array_start
        .checked_add(69)
        .ok_or_else(|| "BinArray boundary overflow".to_string())?;
    let active = i64::from(active_id);
    let max_bins_i64 = if direction < 0 {
        active.saturating_sub(array_start).saturating_add(1)
    } else {
        array_end.saturating_sub(active).saturating_add(1)
    };
    if max_bins_i64 <= 0 {
        return Err("active bin is outside directional BinArray coverage".to_string());
    }
    let max_bins = usize::try_from(max_bins_i64)
        .map_err(|_| "directional BinArray coverage exceeds usize".to_string())?
        .min(10_000);

    let quote = quote_dlmm_limit_orders(
        &pair.params,
        &quote_bins,
        amount_in_raw,
        swap_for_y,
        now_ts,
        max_bins,
        (input_terms.0, Some(input_terms.1)),
        (output_terms.0, Some(output_terms.1)),
    )
    .map_err(|error| format!("DLMM limit-order quote failed: {error}"))?;

    if quote.amount_left_raw > 0 {
        let beyond_array = target_array.saturating_add(direction);
        let further_populated = populated_indices.iter().any(|index| {
            if direction < 0 {
                *index < target_array
            } else {
                *index > target_array
            }
        });
        if further_populated {
            return Err(format!(
                "additional populated BinArrays exist beyond fetched coverage at {beyond_array}"
            ));
        }
        if crate::decode::needs_bitmap_extension(beyond_array) && !pair.bitmap_extension_loaded {
            return Err(format!(
                "BitmapExtension coverage is incomplete beyond BinArray {target_array}"
            ));
        }
        return Err(format!(
            "insufficient directional DLMM liquidity: {} input remains after {} bins",
            quote.amount_left_raw, quote.bins_crossed
        ));
    }
    Ok(quote)
}

/// Exact-in DLMM quote using the live on-chain Q64.64 bin.price stored inside each BinArray.
/// Avoids MAX_PRICE_EXPONENT=10_000 rejection on real SOL/USDC pools whose active_id is e.g. -28_354.
#[allow(clippy::too_many_arguments)]
fn quote_dlmm_live(
    params: &LbPairParams,
    bins: &BTreeMap<i32, BinState>,
    bin_prices_q64: &BTreeMap<i32, u128>,
    amount_in_raw: u128,
    swap_for_y: bool,
    now_ts: i64,
    max_bins: usize,
    populated_indices: &[i64],
    bitmap_extension_loaded: bool,
) -> Result<(u128, u128, u128, usize), String> {
    let mut remaining = amount_in_raw;
    let mut volatility = params
        .updated_volatility(now_ts)
        .map_err(|e: arbitrage_lab::dlmm::DlmmError| e.to_string())?;
    let base_fee = params.base_fee_rate().map_err(|e| e.to_string())?;

    let mut active_id = params.active_id;
    let direction: i32 = if swap_for_y { -1 } else { 1 };
    let mut total_out = 0u128;
    let mut total_fee = 0u128;
    let mut last_rate = base_fee;
    let mut bins_crossed = 0usize;
    // Coverage sets for the missing-bin policy below. A bin absent from an
    // array that WAS fetched (some bin of that array is in the map) steps
    // like an empty bin — real decoders insert all 70 bins, and sparse
    // fixtures rely on this. A bin in an array that was NOT fetched is a
    // different state: the bitmap decides whether it may be skipped.
    let loaded_arrays: std::collections::BTreeSet<i64> = bins
        .keys()
        .map(|id| arbitrage_lab::dlmm::bin_array_index(*id))
        .collect();
    let populated_set: std::collections::BTreeSet<i64> =
        populated_indices.iter().copied().collect();

    for _ in 0..max_bins {
        if remaining == 0 {
            break;
        }
        let Some(bin) = bins.get(&active_id).copied() else {
            let array_idx = arbitrage_lab::dlmm::bin_array_index(active_id);
            if loaded_arrays.contains(&array_idx) {
                // Fetched array, absent bin (sparse fixture): empty-bin step.
                active_id = active_id.saturating_add(direction);
                continue;
            }
            if populated_set.contains(&array_idx) {
                // Bitmap proves liquidity exists in this array but it was
                // never fetched: missing coverage is NOT zero liquidity and
                // must never be jumped over silently (the quote would
                // consume the wrong bins at the wrong prices).
                return Err(format!(
                    "incomplete directional coverage: populated BinArray {array_idx} in swap direction was not fetched (bin {active_id})"
                ));
            }
            if crate::decode::needs_bitmap_extension(array_idx) && !bitmap_extension_loaded {
                return Err(format!(
                    "incomplete directional coverage: BitmapExtension not loaded for unpopulated BinArray {array_idx} (bin {active_id})"
                ));
            }
            // Bitmap proves this array unpopulated: mirror the on-chain
            // `getNextBinArrayIndexWithLiquidity` jump to the next fetched
            // bin in the swap direction.
            let next = if direction > 0 {
                if active_id == i32::MAX {
                    None
                } else {
                    bins.range((active_id + 1)..).next().map(|(id, _)| *id)
                }
            } else {
                bins.range(..active_id).next_back().map(|(id, _)| *id)
            };
            match next {
                Some(id) => {
                    active_id = id;
                    continue;
                }
                None => {
                    let further_populated = populated_set.iter().any(|idx| {
                        if direction < 0 {
                            *idx < array_idx
                        } else {
                            *idx > array_idx
                        }
                    });
                    if further_populated {
                        return Err(format!(
                            "incomplete directional coverage: populated BinArrays exist beyond fetched coverage after bin {active_id}"
                        ));
                    }
                    return Err(format!(
                        "insufficient directional DLMM liquidity: no populated/fetched bin beyond {active_id} in swap direction"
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
            if params.fee_on_input_for(swap_for_y) {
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
            volatility = match params.volatility_at(now_ts, active_id) {
                Ok(v) => v,
                // Volatility overflow at an extreme bin id: the walk cannot
                // price this bin; report incomplete liquidity (fail-closed).
                Err(_) => {
                    return Err(format!(
                        "volatility unavailable at bin {active_id}: walk fails closed"
                    ))
                }
            };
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
            LivePool::RaydiumAmmV4 { pool, .. } => &pool.address,
            LivePool::PumpSwap { pool, .. } => &pool.address,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            LivePool::Dlmm { .. } => "DLMM",
            LivePool::DammV2 { .. } => "DAMM_V2",
            LivePool::RaydiumClmm { .. } => "RAYDIUM_CLMM",
            LivePool::RaydiumCpmm { .. } => "RAYDIUM_CPMM",
            LivePool::RaydiumAmmV4 { .. } => "RAYDIUM_AMM_V4",
            LivePool::PumpSwap { .. } => "PUMP_SWAP",
        }
    }

    /// Exact-in quote returning `(amount_out, pool_fee_in_raw, fee_rate_1e9, bins_crossed)`.
    pub fn quote(
        &self,
        input_mint: &str,
        amount_in: u128,
        now_ts: i64,
    ) -> Result<(u128, u128, u128, usize), String> {
        match self {
            LivePool::Dlmm {
                pair,
                bins,
                bin_prices_q64,
                token_x_t22,
                token_y_t22,
                ..
            } => {
                let swap_for_y = if input_mint == pair.token_x_mint {
                    true
                } else if input_mint == pair.token_y_mint {
                    false
                } else {
                    return Err("input mint not in DLMM pair".to_string());
                };
                let (input_terms, output_terms) = if swap_for_y {
                    (*token_x_t22, *token_y_t22)
                } else {
                    (*token_y_t22, *token_x_t22)
                };
                if pair.params.limit_order_mode {
                    let quote = quote_dlmm_limit_orders_with_bitmap_coverage(
                        pair,
                        bins,
                        amount_in,
                        swap_for_y,
                        now_ts,
                        input_terms,
                        output_terms,
                    )?;
                    if quote.amount_left_raw != 0 {
                        return Err(format!(
                            "DLMM limit-order quote left {} input unconsumed",
                            quote.amount_left_raw
                        ));
                    }
                    return Ok((
                        quote.output_after_transfer_fee_raw,
                        quote.total_fee_raw,
                        quote.total_fee_rate,
                        quote.bins_crossed,
                    ));
                }
                let input_fee = transfer_fee_raw(amount_in, input_terms);
                let pool_input = amount_in.saturating_sub(input_fee);
                let (gross_out, pool_fee, rate, bins_crossed) = quote_dlmm_live(
                    &pair.params,
                    bins,
                    bin_prices_q64,
                    pool_input,
                    swap_for_y,
                    now_ts,
                    10_000,
                    &pair.populated_bin_array_indices,
                    pair.bitmap_extension_loaded,
                )?;
                let output_fee = transfer_fee_raw(gross_out, output_terms);
                Ok((
                    gross_out.saturating_sub(output_fee),
                    pool_fee,
                    rate,
                    bins_crossed,
                ))
            }
            LivePool::DammV2 { pool } => {
                let a_to_b = if input_mint == pool.token_a_mint {
                    true
                } else if input_mint == pool.token_b_mint {
                    false
                } else {
                    return Err("input mint not in DAMM v2 pool".to_string());
                };
                let (out, fee, rate) = quote_damm_v2_exact_in(pool, amount_in, a_to_b, now_ts)?;
                Ok((out, fee, rate, 0))
            }
            LivePool::RaydiumClmm {
                pool,
                trade_fee_rate_1e6,
                token_0_t22,
                token_1_t22,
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
                let (input_terms, output_terms) = if zero_for_one {
                    (*token_0_t22, *token_1_t22)
                } else {
                    (*token_1_t22, *token_0_t22)
                };
                if ticks.is_empty() {
                    // Active-range fallback remains exact only when both
                    // Token-2022 transfer fees are zero; otherwise fail closed.
                    if input_terms.0 != 0 || output_terms.0 != 0 {
                        return Err(
                            "CLMM active-range quote lacks Token-2022 fee-aware route state"
                                .to_string(),
                        );
                    }
                    let effective_fee_rate =
                        clmm_effective_fee_rate_1e6(pool, *trade_fee_rate_1e6, now_ts);
                    let effective_fee_rate = u32::try_from(effective_fee_rate)
                        .map_err(|_| "CLMM effective fee rate exceeds u32".to_string())?;
                    let (out, fee, rate) = crate::raydium::quote_clmm_active_range_exact_in(
                        pool,
                        effective_fee_rate,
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
                    dynamic_fee: clmm_dynamic_fee_params(pool.dynamic_fee_info),
                    complete: *ticks_complete,
                    fee_on: pool.fee_on,
                    token_in_t22_fee_bps: input_terms.0,
                    token_in_t22_max_fee_raw: Some(input_terms.1),
                    token_out_t22_fee_bps: output_terms.0,
                    token_out_t22_max_fee_raw: Some(output_terms.1),
                    tick_current: pool.tick_current,
                    now_ts,
                };
                let out =
                    arbitrage_lab::ExactRoute::final_out(&route, amount_in).ok_or_else(|| {
                        "CLMM multi-tick quote infeasible beyond fetched ticks".to_string()
                    })?;
                let fee_rate_1e6 = clmm_effective_fee_rate_1e6(pool, *trade_fee_rate_1e6, now_ts);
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
                token_0_t22,
                token_1_t22,
            } => {
                let input_is_0 = if input_mint == pool.token_0_mint {
                    true
                } else if input_mint == pool.token_1_mint {
                    false
                } else {
                    return Err("input mint not in Raydium CPMM pool".to_string());
                };
                let (input_terms, output_terms) = if input_is_0 {
                    (*token_0_t22, *token_1_t22)
                } else {
                    (*token_1_t22, *token_0_t22)
                };
                let creator_on_input = if !pool.enable_creator_fee {
                    true
                } else {
                    match pool.creator_fee_on {
                        0 => true,
                        1 => input_is_0,
                        2 => !input_is_0,
                        _ => return Err("invalid CPMM creator_fee_on mode".to_string()),
                    }
                };
                let state = arbitrage_lab::venues::CpmmNetState {
                    raw_vault_in: if input_is_0 {
                        *vault_0_raw
                    } else {
                        *vault_1_raw
                    },
                    raw_vault_out: if input_is_0 {
                        *vault_1_raw
                    } else {
                        *vault_0_raw
                    },
                    pending_protocol_fee_in: u128::from(if input_is_0 {
                        pool.protocol_fees_token_0
                    } else {
                        pool.protocol_fees_token_1
                    }),
                    pending_fund_fee_in: u128::from(if input_is_0 {
                        pool.fund_fees_token_0
                    } else {
                        pool.fund_fees_token_1
                    }),
                    pending_creator_fee_in: u128::from(if input_is_0 {
                        pool.creator_fees_token_0
                    } else {
                        pool.creator_fees_token_1
                    }),
                    pending_protocol_fee_out: u128::from(if input_is_0 {
                        pool.protocol_fees_token_1
                    } else {
                        pool.protocol_fees_token_0
                    }),
                    pending_fund_fee_out: u128::from(if input_is_0 {
                        pool.fund_fees_token_1
                    } else {
                        pool.fund_fees_token_0
                    }),
                    pending_creator_fee_out: u128::from(if input_is_0 {
                        pool.creator_fees_token_1
                    } else {
                        pool.creator_fees_token_0
                    }),
                    trade_fee_rate: u128::from(config.trade_fee_rate),
                    protocol_fee_rate: u128::from(config.protocol_fee_rate),
                    fund_fee_rate: u128::from(config.fund_fee_rate),
                    token_in_t22_fee_bps: input_terms.0,
                    token_out_t22_fee_bps: output_terms.0,
                    token_in_t22_max_fee_raw: Some(input_terms.1),
                    token_out_t22_max_fee_raw: Some(output_terms.1),
                    creator_fee_rate: if pool.enable_creator_fee {
                        u128::from(config.creator_fee_rate)
                    } else {
                        0
                    },
                    creator_on_input,
                };
                let q = arbitrage_lab::venues::quote_cpmm_base_input(&state, amount_in)
                    .ok_or_else(|| "CPMM quote infeasible (net reserves/overflow)".to_string())?;
                Ok((
                    q.net_amount_out,
                    q.trade_fee,
                    u128::from(config.trade_fee_rate).saturating_mul(1_000),
                    1,
                ))
            }
            LivePool::RaydiumAmmV4 {
                pool,
                vault_coin_raw,
                vault_pc_raw,
            } => {
                // Program swap gate (raydium-amm processor.rs swap_base_in):
                // `swap_permission()` = Initialized(1) | SwapOnly(6) |
                // WaitingTrade(7); WaitingTrade additionally requires
                // now >= pool_open_time (processor flips it to SwapOnly).
                // Unknown/other statuses fail closed.
                let swap_allowed = match pool.status {
                    1 | 6 => true,
                    7 => now_ts >= i64::try_from(pool.pool_open_time).unwrap_or(i64::MAX),
                    _ => false,
                };
                if !swap_allowed {
                    return Err(format!(
                        "Raydium AMM v4 pool not swap-enabled (status={}, open_time={})",
                        pool.status, pool.pool_open_time
                    ));
                }
                let coin_to_pc = if input_mint == pool.coin_mint {
                    true
                } else if input_mint == pool.pc_mint {
                    false
                } else {
                    return Err("input mint not in Raydium AMM v4 pool".to_string());
                };
                let reserve_coin_net =
                    (*vault_coin_raw).saturating_sub(u128::from(pool.need_take_pnl_coin));
                let reserve_pc_net =
                    (*vault_pc_raw).saturating_sub(u128::from(pool.need_take_pnl_pc));
                let route = arbitrage_lab::venues::RaydiumAmmV4Route {
                    state: arbitrage_lab::venues::AmmV4State {
                        reserve_coin_net,
                        reserve_pc_net,
                        swap_fee_numerator: pool.swap_fee_numerator,
                        swap_fee_denominator: pool.swap_fee_denominator,
                    },
                    coin_to_pc,
                };
                let out = arbitrage_lab::ExactRoute::final_out(&route, amount_in)
                    .ok_or_else(|| "Raydium AMM v4 quote infeasible".to_string())?;
                if pool.swap_fee_denominator == 0 {
                    return Err("Raydium AMM v4 zero fee denominator".to_string());
                }
                let fee = amount_in
                    .saturating_mul(u128::from(pool.swap_fee_numerator))
                    .div_ceil(u128::from(pool.swap_fee_denominator));
                let rate = u128::from(pool.swap_fee_numerator).saturating_mul(1_000_000_000)
                    / u128::from(pool.swap_fee_denominator);
                Ok((out, fee, rate, 1))
            }
            LivePool::PumpSwap {
                pool,
                vault_base_raw,
                vault_quote_raw,
                fees,
                token_base_t22,
                token_quote_t22,
                ..
            } => {
                let base_is_input = if input_mint == pool.base_mint {
                    true
                } else if input_mint == pool.quote_mint {
                    false
                } else {
                    return Err("input mint not in PumpSwap pool".to_string());
                };
                let (in_terms, out_terms) = if base_is_input {
                    (*token_base_t22, *token_quote_t22)
                } else {
                    (*token_quote_t22, *token_base_t22)
                };
                let route = arbitrage_lab::venues::PumpSwapRoute {
                    state: arbitrage_lab::venues::PumpSwapState {
                        reserve_base_raw: *vault_base_raw,
                        reserve_quote_raw: *vault_quote_raw,
                        lp_fee_bps: fees.lp_fee_bps,
                        protocol_fee_bps: fees.protocol_fee_bps,
                        creator_fee_bps: fees.creator_fee_bps,
                        token_in_t22_fee_bps: in_terms.0,
                        token_in_t22_max_fee_raw: Some(in_terms.1),
                        token_out_t22_fee_bps: out_terms.0,
                        token_out_t22_max_fee_raw: Some(out_terms.1),
                    },
                    base_is_input,
                };
                let out = arbitrage_lab::ExactRoute::final_out(&route, amount_in)
                    .ok_or_else(|| "PumpSwap quote infeasible".to_string())?;
                // Informational fee (embedded in `out`): sell = output-side
                // component fees; buy = input withheld by aggregate bps.
                let total_bps = u128::from(fees.lp_fee_bps)
                    .saturating_add(u128::from(fees.protocol_fee_bps))
                    .saturating_add(u128::from(fees.creator_fee_bps));
                let fee = if base_is_input {
                    // Recompute raw curve output to report the fee slice.
                    let after_t22 = amount_in.saturating_sub(transfer_fee_raw(amount_in, in_terms));
                    let raw = (*vault_quote_raw).saturating_mul(after_t22)
                        / vault_base_raw.saturating_add(after_t22).max(1);
                    raw.saturating_sub(out)
                } else {
                    let after_t22 = amount_in.saturating_sub(transfer_fee_raw(amount_in, in_terms));
                    after_t22.saturating_sub(after_t22 * 10_000 / (10_000 + total_bps).max(1))
                };
                let rate = total_bps.saturating_mul(100_000);
                Ok((out, fee, rate, 1))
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
            LivePool::RaydiumAmmV4 { pool, .. } => (&pool.coin_mint, &pool.pc_mint),
            LivePool::PumpSwap { pool, .. } => (&pool.base_mint, &pool.quote_mint),
        }
    }

    pub fn required_accounts(&self) -> Vec<String> {
        match self {
            LivePool::Dlmm {
                pair,
                bin_array_addresses,
                ..
            } => {
                let mut accounts = vec![pair.address.clone()];
                accounts.extend(bin_array_addresses.iter().cloned());
                accounts
            }
            LivePool::DammV2 { pool } => vec![pool.address.clone()],
            LivePool::RaydiumClmm { pool, .. } => {
                vec![pool.address.clone(), pool.amm_config.clone()]
            }
            LivePool::RaydiumCpmm { pool, .. } => vec![
                pool.address.clone(),
                pool.amm_config.clone(),
                pool.token_0_vault.clone(),
                pool.token_1_vault.clone(),
                pool.observation_key.clone(),
            ],
            LivePool::RaydiumAmmV4 { pool, .. } => vec![
                pool.address.clone(),
                pool.coin_vault.clone(),
                pool.pc_vault.clone(),
            ],
            LivePool::PumpSwap {
                pool,
                global_config,
                fee_config,
                ..
            } => vec![
                pool.address.clone(),
                pool.pool_base_token_account.clone(),
                pool.pool_quote_token_account.clone(),
                global_config.clone(),
                fee_config.clone(),
            ],
        }
    }

    /// Mint in which the quoted venue fee is charged. Meteora CP-AMM and
    /// DLMM support output-side fees depending on collect_fee_mode and
    /// direction; PumpSwap fees are always quote-denominated; other
    /// adapters report input-side fees. (Restored Part 2: a concurrent
    /// refactor had inlined `in_mint` unconditionally, mis-denominating
    /// output-side fees in HopTrace/ledger reporting.)
    pub fn fee_unit_mint(&self, input_mint: &str, output_mint: &str) -> String {
        match self {
            LivePool::Dlmm { pair, .. } => {
                let swap_for_y = input_mint == pair.token_x_mint;
                if pair.params.fee_on_input_for(swap_for_y) {
                    input_mint.to_string()
                } else {
                    output_mint.to_string()
                }
            }
            LivePool::DammV2 { pool } => {
                let a_to_b = input_mint == pool.token_a_mint;
                let fees_on_input = match (pool.collect_fee_mode, a_to_b) {
                    (0, _) => false,
                    (1, false) | (2, false) => true,
                    (1, true) | (2, true) => false,
                    _ => true,
                };
                if fees_on_input {
                    input_mint.to_string()
                } else {
                    output_mint.to_string()
                }
            }
            LivePool::PumpSwap { pool, .. } => pool.quote_mint.clone(),
            _ => input_mint.to_string(),
        }
    }

    pub fn supports_token_2022_transfer_fees(&self) -> bool {
        match self {
            LivePool::Dlmm { .. }
            | LivePool::DammV2 { .. }
            | LivePool::RaydiumClmm { .. }
            | LivePool::RaydiumCpmm { .. }
            | LivePool::PumpSwap { .. } => true,
            LivePool::RaydiumAmmV4 { .. } => false,
        }
    }

    pub fn dlmm_liquidity_profile(
        &self,
        snapshot_slot: u64,
        snapshot_complete: bool,
        bitmap_coverage_complete: bool,
        vault_balances: &BTreeMap<String, u128>,
        mint_decimals: &BTreeMap<String, u8>,
    ) -> Option<DlmmLiquidityProfile> {
        let LivePool::Dlmm {
            pair,
            bins,
            bin_prices_q64,
            bin_array_addresses,
            ..
        } = self
        else {
            return None;
        };

        let active = bins.get(&pair.params.active_id).copied();
        let total_bin_x_raw = bins
            .values()
            .fold(0u128, |sum, bin| sum.saturating_add(bin.amount_x));
        let total_bin_y_raw = bins
            .values()
            .fold(0u128, |sum, bin| sum.saturating_add(bin.amount_y));
        let token_x_decimals = mint_decimals.get(&pair.token_x_mint).copied();
        let token_y_decimals = mint_decimals.get(&pair.token_y_mint).copied();
        let mut array_indices = std::collections::BTreeSet::new();
        let mut rows = Vec::with_capacity(bins.len());
        let mut non_empty_bins = 0usize;
        let mut total_limit_order_x_raw = 0u128;
        let mut total_limit_order_y_raw = 0u128;
        for (bin_id, bin) in bins {
            let array_index = arbitrage_lab::dlmm::bin_array_index(*bin_id);
            array_indices.insert(array_index);
            let open = bin.open_order_amount;
            let processed = bin.processed_order_remaining_amount;
            let limit_total = open.saturating_add(processed);
            let (limit_side, x_to_y_limit, y_to_x_limit) = if limit_total == 0 {
                (None, 0, 0)
            } else if bin.limit_order_ask_side {
                total_limit_order_x_raw = total_limit_order_x_raw.saturating_add(limit_total);
                (Some("ask_y_to_x".to_string()), 0, limit_total)
            } else {
                total_limit_order_y_raw = total_limit_order_y_raw.saturating_add(limit_total);
                (Some("bid_x_to_y".to_string()), limit_total, 0)
            };
            let populated = bin.amount_x > 0 || bin.amount_y > 0 || open > 0 || processed > 0;
            if populated {
                non_empty_bins = non_empty_bins.saturating_add(1);
            }
            let price_q64 = bin_prices_q64.get(bin_id).copied();
            let price_y_per_x_human = price_q64.and_then(|price| {
                let raw = price as f64 / 18_446_744_073_709_551_616.0_f64;
                match (token_x_decimals, token_y_decimals) {
                    (Some(dx), Some(dy)) if raw.is_finite() => {
                        let adjusted = raw * 10_f64.powi(i32::from(dx) - i32::from(dy));
                        adjusted.is_finite().then_some(adjusted)
                    }
                    _ => None,
                }
            });
            let bin_array_account =
                crate::decode::derive_bin_array_pda(&pair.address, array_index).ok();
            rows.push(DlmmBinLiquidityRow {
                bin_id: *bin_id,
                bin_array_index: array_index,
                bin_array_account,
                bin_step_bps: pair.params.bin_step_bps,
                price_q64: price_q64.map(|value| value.to_string()),
                price_y_per_x_human,
                amount_x_raw: bin.amount_x,
                amount_y_raw: bin.amount_y,
                liquidity_supply_shares: bin.liquidity_supply,
                limit_order_open_raw: open,
                limit_order_processed_remaining_raw: processed,
                limit_order_total_raw: limit_total,
                limit_order_side: limit_side,
                x_to_y_mm_output_raw: bin.amount_y,
                y_to_x_mm_output_raw: bin.amount_x,
                x_to_y_limit_order_output_raw: x_to_y_limit,
                y_to_x_limit_order_output_raw: y_to_x_limit,
                x_to_y_total_output_capacity_raw: bin.amount_y.saturating_add(x_to_y_limit),
                y_to_x_total_output_capacity_raw: bin.amount_x.saturating_add(y_to_x_limit),
                populated,
            });
        }
        rows.sort_by_key(|row| row.bin_id);
        let loaded_bin_count = rows.len();
        let empty_loaded_bins = loaded_bin_count.saturating_sub(non_empty_bins);
        Some(DlmmLiquidityProfile {
            pool_address: pair.address.clone(),
            snapshot_slot,
            snapshot_complete,
            bitmap_coverage_complete,
            active_bin_id: pair.params.active_id,
            active_bin_array_index: arbitrage_lab::dlmm::bin_array_index(pair.params.active_id),
            fetched_bin_arrays: bin_array_addresses.len(),
            decoded_bins: bins.len(),
            populated_x_bins: bins.values().filter(|bin| bin.amount_x > 0).count(),
            populated_y_bins: bins.values().filter(|bin| bin.amount_y > 0).count(),
            active_bin_x_raw: active.map(|bin| bin.amount_x).unwrap_or(0),
            active_bin_y_raw: active.map(|bin| bin.amount_y).unwrap_or(0),
            total_bin_x_raw,
            total_bin_y_raw,
            reserve_x_raw: vault_balances.get(&pair.reserve_x).copied(),
            reserve_y_raw: vault_balances.get(&pair.reserve_y).copied(),
            token_x_decimals,
            token_y_decimals,
            x_to_y_available_raw: total_bin_y_raw.saturating_add(total_limit_order_y_raw),
            y_to_x_available_raw: total_bin_x_raw.saturating_add(total_limit_order_x_raw),
            bin_step_bps: pair.params.bin_step_bps,
            loaded_bin_count,
            non_empty_bins,
            empty_loaded_bins,
            total_limit_order_x_raw,
            total_limit_order_y_raw,
            bins: rows,
        })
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
    let live_vol = p.updated_volatility(now_ts).ok()?;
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
    let out_a_full = pool_a
        .quote(input_mint, total_input_raw, now_ts)
        .ok()
        .map(|x| x.0)
        .unwrap_or(0);
    let out_b_full = pool_b
        .quote(input_mint, total_input_raw, now_ts)
        .ok()
        .map(|x| x.0)
        .unwrap_or(0);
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
                        best_pct_a =
                            ((m1.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
                    }
                } else {
                    lo = m1;
                    if v2 > best_out {
                        best_out = v2;
                        best_pct_a =
                            ((m2.saturating_mul(100)) / total_input_raw.max(1)).min(100) as u8;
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
    pub fn build(borrow_mint: &str, borrow_decimals: u8, entries: Vec<CostEntry>) -> Self {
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
    let share =
        (pre_tip_profit_lamports as u128).saturating_mul(u128::from(tip_share_bps)) / 10_000;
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
    /// First/primary quote failure (hop + pool + message); None when a quote completed.
    /// When Some, gross/net = 0 means not computed, never breakeven.
    pub quote_error: Option<String>,
    pub profitable: bool,
    pub note: String,
}

/// Convert a verified multi-hop result into the legacy report shape without
/// inventing missing hops or recomputing profitability from spot/API prices.
pub fn route_evaluation_from_multi_hop(
    verification: &MultiHopVerification,
    kamino_flash_fee_sf: u64,
    base_network_fee_lamports: u64,
    priority_fee_lamports: u64,
    jito_tip_lamports: u64,
) -> Option<RouteEvaluation> {
    if !verification.onchain_verified || verification.quote_error.is_some() {
        return None;
    }
    let first = verification.hop_traces.first()?;
    let last = verification.hop_traces.last()?;
    if verification.hop_traces.len() < 2 {
        return None;
    }
    let borrow_mint = verification.cycle_tokens.first()?.clone();
    let scale = 10f64.powi(i32::from(verification.borrow_decimals));
    let network_costs_in_borrow_raw = if borrow_mint == WSOL_MINT {
        u128::from(base_network_fee_lamports)
            .saturating_add(u128::from(priority_fee_lamports))
            .saturating_add(u128::from(jito_tip_lamports))
    } else {
        return None;
    };
    Some(RouteEvaluation {
        borrow_mint: borrow_mint.clone(),
        borrow_symbol: if borrow_mint == WSOL_MINT {
            "SOL"
        } else {
            "TOKEN"
        }
        .to_string(),
        borrow_decimals: verification.borrow_decimals,
        leg1_pool: first.pool_address.clone(),
        leg1_kind: first.pool_kind.clone(),
        leg2_pool: last.pool_address.clone(),
        leg2_kind: last.pool_kind.clone(),
        optimal_loan_raw: verification.optimal_loan_raw,
        optimal_loan_human: verification.optimal_loan_raw as f64 / scale,
        leg1_out_raw: first.net_output_raw,
        leg1_fee_raw: first.swap_fee_raw,
        leg1_fee_rate_bps: first.fee_rate_bps,
        leg1_bins_crossed: first.bins_crossed,
        leg2_out_raw: last.net_output_raw,
        leg2_fee_raw: last.swap_fee_raw,
        leg2_fee_rate_bps: last.fee_rate_bps,
        leg2_bins_crossed: last.bins_crossed,
        kamino_flash_fee_raw: verification.kamino_flash_fee_raw,
        kamino_flash_fee_sf,
        base_network_fee_lamports,
        priority_fee_lamports,
        jito_tip_lamports,
        network_costs_in_borrow_raw,
        gross_profit_raw: verification.gross_profit_raw,
        net_profit_raw: verification.net_profit_raw,
        net_profit_human: verification.net_profit_raw as f64 / scale,
        expected_net_raw: None,
        success_probability_bps: None,
        failure_cost_borrow_raw: None,
        profitable: verification.profitable,
        search_evaluations: verification.search_evaluations,
        max_reachable_loan_raw: verification.max_reachable_loan_raw,
        max_reachable_loan_human: verification.max_reachable_loan_raw as f64 / scale,
        liquidity_curve: Vec::new(),
        quote_error: verification.quote_error.clone(),
        note: verification.note.clone(),
    })
}

#[cfg(test)]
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

/// Adapter from a decoded live pool to the shared exact-route optimizer contract.
struct LivePoolExactRoute<'a> {
    pool: &'a LivePool,
    input_mint: &'a str,
    now_ts: i64,
}

impl arbitrage_lab::ExactRoute for LivePoolExactRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let (out, _, _, _) = self
            .pool
            .quote(self.input_mint, amount_in_raw, self.now_ts)
            .ok()?;
        (out > 0).then_some(out)
    }

    fn boundary_inputs(&self) -> Vec<u128> {
        match self.pool {
            LivePool::Dlmm { pair, bins, .. } => {
                let swap_for_y = self.input_mint == pair.token_x_mint;
                arbitrage_lab::venues::dlmm_forward_boundaries(
                    &pair.params,
                    bins,
                    swap_for_y,
                    self.now_ts,
                )
            }
            LivePool::DammV2 { pool } => {
                if !pool.token_a_t22_fetched || !pool.token_b_t22_fetched {
                    return Vec::new();
                }
                let a_to_b = if self.input_mint == pool.token_a_mint {
                    true
                } else if self.input_mint == pool.token_b_mint {
                    false
                } else {
                    return Vec::new();
                };
                let current_point = if pool.activation_type == 1 {
                    match u64::try_from(self.now_ts) {
                        Ok(point) => point,
                        Err(_) => return Vec::new(),
                    }
                } else if pool.base_fee_mode == 2 {
                    0
                } else {
                    // Slot-based schedulers cannot be reconstructed from a
                    // timestamp. The exact quote also rejects these states.
                    return Vec::new();
                };
                let state = arbitrage_lab::venues::DammV2State {
                    liquidity: pool.liquidity,
                    sqrt_price: pool.sqrt_price,
                    sqrt_min_price: pool.sqrt_min_price,
                    sqrt_max_price: pool.sqrt_max_price,
                    cliff_fee_numerator: pool.cliff_fee_numerator,
                    dynamic_fee_initialized: pool.dynamic_fee_initialized,
                    variable_fee_control: pool.variable_fee_control,
                    bin_step: pool.bin_step,
                    volatility_accumulator: pool.volatility_accumulator,
                    collect_fee_mode: pool.collect_fee_mode,
                    fee_version: pool.fee_version,
                    base_fee_mode: pool.base_fee_mode,
                    reduction_factor: pool.base_reduction_factor,
                    period_frequency: pool.period_frequency,
                    number_of_period: pool.number_of_period,
                    sqrt_price_step_bps: pool.sqrt_price_step_bps,
                    scheduler_expiration_duration: pool.scheduler_expiration_duration,
                    activation_point: pool.activation_point,
                    init_sqrt_price: pool.init_sqrt_price,
                    max_volatility_accumulator: pool.max_volatility_accumulator,
                    dyn_filter_period: pool.filter_period,
                    dyn_decay_period: pool.decay_period,
                    dyn_reduction_factor: pool.reduction_factor,
                    dyn_last_update_timestamp: pool.last_update_timestamp,
                    bin_step_u128: pool.bin_step_u128,
                    sqrt_price_reference: pool.sqrt_price_reference,
                    volatility_reference: pool.volatility_reference,
                    token_in_t22_fee_bps: if a_to_b {
                        pool.token_a_t22.0
                    } else {
                        pool.token_b_t22.0
                    },
                    token_in_t22_max_fee_raw: Some(if a_to_b {
                        pool.token_a_t22.1
                    } else {
                        pool.token_b_t22.1
                    }),
                    token_out_t22_fee_bps: if a_to_b {
                        pool.token_b_t22.0
                    } else {
                        pool.token_a_t22.0
                    },
                    token_out_t22_max_fee_raw: Some(if a_to_b {
                        pool.token_b_t22.1
                    } else {
                        pool.token_a_t22.1
                    }),
                };
                let route = arbitrage_lab::venues::DammV2Route {
                    state,
                    a_to_b,
                    current_point,
                    now_ts: self.now_ts,
                };
                arbitrage_lab::ExactRoute::boundary_inputs(&route)
            }
            LivePool::RaydiumClmm {
                pool,
                trade_fee_rate_1e6,
                token_0_t22,
                token_1_t22,
                ticks,
                ticks_complete,
            } => {
                let zero_for_one = if self.input_mint == pool.token_mint_0 {
                    true
                } else if self.input_mint == pool.token_mint_1 {
                    false
                } else {
                    return Vec::new();
                };
                let (input_terms, output_terms) = if zero_for_one {
                    (*token_0_t22, *token_1_t22)
                } else {
                    (*token_1_t22, *token_0_t22)
                };
                let route = arbitrage_lab::venues::RaydiumClmmMultiTickRoute {
                    liquidity: pool.liquidity,
                    sqrt_price_x64: pool.sqrt_price_x64,
                    trade_fee_rate_1e6: *trade_fee_rate_1e6,
                    tick_spacing: pool.tick_spacing,
                    zero_for_one,
                    ticks: ticks.clone(),
                    dynamic_fee: clmm_dynamic_fee_params(pool.dynamic_fee_info),
                    fee_on: pool.fee_on,
                    complete: *ticks_complete,
                    token_in_t22_fee_bps: input_terms.0,
                    token_in_t22_max_fee_raw: Some(input_terms.1),
                    token_out_t22_fee_bps: output_terms.0,
                    token_out_t22_max_fee_raw: Some(output_terms.1),
                    tick_current: pool.tick_current,
                    now_ts: self.now_ts,
                };
                arbitrage_lab::ExactRoute::boundary_inputs(&route)
            }
            _ => Vec::new(),
        }
    }

    fn constant_product_leg(&self) -> Option<arbitrage_lab::closed_form::ConstantProductLeg> {
        match self.pool {
            LivePool::RaydiumCpmm {
                pool,
                config,
                vault_0_raw,
                vault_1_raw,
                token_0_t22,
                token_1_t22,
            } => {
                let input_is_0 = if self.input_mint == pool.token_0_mint {
                    true
                } else if self.input_mint == pool.token_1_mint {
                    false
                } else {
                    return None;
                };
                let (input_terms, output_terms) = if input_is_0 {
                    (*token_0_t22, *token_1_t22)
                } else {
                    (*token_1_t22, *token_0_t22)
                };
                let creator_on_input = if !pool.enable_creator_fee {
                    true
                } else {
                    match pool.creator_fee_on {
                        0 => true,
                        1 => input_is_0,
                        2 => !input_is_0,
                        _ => return None,
                    }
                };
                let state = arbitrage_lab::venues::CpmmNetState {
                    raw_vault_in: if input_is_0 {
                        *vault_0_raw
                    } else {
                        *vault_1_raw
                    },
                    raw_vault_out: if input_is_0 {
                        *vault_1_raw
                    } else {
                        *vault_0_raw
                    },
                    pending_protocol_fee_in: u128::from(if input_is_0 {
                        pool.protocol_fees_token_0
                    } else {
                        pool.protocol_fees_token_1
                    }),
                    pending_fund_fee_in: u128::from(if input_is_0 {
                        pool.fund_fees_token_0
                    } else {
                        pool.fund_fees_token_1
                    }),
                    pending_creator_fee_in: u128::from(if input_is_0 {
                        pool.creator_fees_token_0
                    } else {
                        pool.creator_fees_token_1
                    }),
                    pending_protocol_fee_out: u128::from(if input_is_0 {
                        pool.protocol_fees_token_1
                    } else {
                        pool.protocol_fees_token_0
                    }),
                    pending_fund_fee_out: u128::from(if input_is_0 {
                        pool.fund_fees_token_1
                    } else {
                        pool.fund_fees_token_0
                    }),
                    pending_creator_fee_out: u128::from(if input_is_0 {
                        pool.creator_fees_token_1
                    } else {
                        pool.creator_fees_token_0
                    }),
                    trade_fee_rate: u128::from(config.trade_fee_rate),
                    protocol_fee_rate: u128::from(config.protocol_fee_rate),
                    fund_fee_rate: u128::from(config.fund_fee_rate),
                    token_in_t22_fee_bps: input_terms.0,
                    token_out_t22_fee_bps: output_terms.0,
                    token_in_t22_max_fee_raw: Some(input_terms.1),
                    token_out_t22_max_fee_raw: Some(output_terms.1),
                    creator_fee_rate: if pool.enable_creator_fee {
                        u128::from(config.creator_fee_rate)
                    } else {
                        0
                    },
                    creator_on_input,
                };
                let route = arbitrage_lab::venues::RaydiumCpmmRoute { state };
                arbitrage_lab::ExactRoute::constant_product_leg(&route)
            }
            LivePool::RaydiumAmmV4 {
                pool,
                vault_coin_raw,
                vault_pc_raw,
            } => {
                let coin_to_pc = if self.input_mint == pool.coin_mint {
                    true
                } else if self.input_mint == pool.pc_mint {
                    false
                } else {
                    return None;
                };
                let route = arbitrage_lab::venues::RaydiumAmmV4Route {
                    state: arbitrage_lab::venues::AmmV4State {
                        reserve_coin_net: vault_coin_raw
                            .saturating_sub(u128::from(pool.need_take_pnl_coin)),
                        reserve_pc_net: vault_pc_raw
                            .saturating_sub(u128::from(pool.need_take_pnl_pc)),
                        swap_fee_numerator: pool.swap_fee_numerator,
                        swap_fee_denominator: pool.swap_fee_denominator,
                    },
                    coin_to_pc,
                };
                arbitrage_lab::ExactRoute::constant_product_leg(&route)
            }
            _ => None,
        }
    }
}

/// Applies an explicitly external input-denominated transfer cost to the
/// final borrow-token output so the pure optimizer sees the same objective
/// as the authoritative CostLedger without double-counting it there.
struct ExternalCostExactRoute<'a> {
    inner: &'a dyn arbitrage_lab::ExactRoute,
    fee_bps: u64,
}

impl arbitrage_lab::ExactRoute for ExternalCostExactRoute<'_> {
    fn final_out(&self, amount_in_raw: u128) -> Option<u128> {
        let out = self.inner.final_out(amount_in_raw)?;
        let fee = amount_in_raw
            .checked_mul(u128::from(self.fee_bps))?
            .div_ceil(10_000);
        out.checked_sub(fee).filter(|value| *value > 0)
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

/// Exact multi-hop on-chain verifier for any 2-hop / 3-hop / 4-hop candidate cycle.
/// - Runs exact `u128` bin-by-bin quotes for every hop using live decoded `LbPair` + `BinArray` state.
/// - Builds a unified `CostLedger` converting all costs into the borrow asset unit (no double-counting).
/// - Discovers actual reachable liquidity, then delegates size selection to the shared
///   exact-in optimizer: log-span-balanced probes, exact protocol boundaries, and
///   multi-peak refinement for piecewise venues/Jito objectives. A narrowly gated
///   proportional-CPMM path may use discrete Golden Section when its objective is smooth.
pub fn verify_multi_hop_cycle(
    cycle_tokens: &[String],
    cycle_pools: &[LivePool],
    api_estimated_spread_bps: f64,
    borrow_decimals: u8,
    fees: &FeeInputs,
    now_ts: i64,
) -> MultiHopVerification {
    let hops = cycle_pools.len();
    let borrow_mint = cycle_tokens.first().cloned().unwrap_or_default();
    let empty_ledger = CostLedger::build(&borrow_mint, borrow_decimals, vec![]);
    let closes_in_wsol = cycle_tokens.first().map(String::as_str) == Some(WSOL_MINT)
        && cycle_tokens.last().map(String::as_str) == Some(WSOL_MINT);
    if hops < 2 || cycle_tokens.len() != hops + 1 || !closes_in_wsol {
        return MultiHopVerification {
            cycle_tokens: cycle_tokens.to_vec(),
            cycle_pools: cycle_pools
                .iter()
                .map(|p| p.address().to_string())
                .collect(),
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
            note: "invalid cycle: must contain 2+ hops and start/end in canonical WSOL mint"
                .to_string(),
        };
    }

    let scale = 10u128.pow(u32::from(borrow_decimals));
    // Viability floor: 1 raw unit (1 lamport for WSOL = 1e-9 SOL). Full
    // 9-decimal search granularity — the probe machinery already guards
    // against dust collapse by sizing UP on zero-output/fee errors.
    let min_loan = fees.min_loan_lamports.max(1);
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
            let (out, fee, rate_1e9, bins) =
                cycle_pools[i].quote(in_mint, in_amt, now_ts).map_err(|e| {
                    format!(
                        "hop {i} pool {} input_mint {in_mint}: {e}",
                        cycle_pools[i].address()
                    )
                })?;
            if out == 0 {
                return Err(format!(
                    "hop {i} produced zero output; route is not executable at this size"
                ));
            }
            // Fee denomination follows the venue collect-fee direction
            // (DLMM OnlyY / DAMM output modes / PumpSwap quote mint): only a
            // first-hop fee actually denominated in the borrow mint counts
            // as converted; later hop fees remain informational in their
            // own mint because they are embedded in quote output.
            let fee_mint = cycle_pools[i].fee_unit_mint(in_mint, out_mint);
            let fee_in_borrow = if i == 0 && fee_mint == *borrow_mint {
                Some(fee)
            } else {
                None
            };
            hop_traces.push(HopTrace {
                hop_index: i,
                pool_address: cycle_pools[i].address().to_string(),
                pool_kind: cycle_pools[i].kind().to_string(),
                input_mint: in_mint.clone(),
                output_mint: out_mint.clone(),
                input_amount_raw: in_amt,
                net_output_raw: out,
                swap_fee_raw: fee,
                fee_unit_mint: fee_mint.clone(),
                fee_rate_bps: rate_1e9 as f64 / 100_000.0,
                already_deducted_in_quote: true,
                bins_crossed: bins,
            });
            let inferred_dec = if fee_mint == WSOL_MINT {
                Some(9)
            } else if fee_mint == crate::decode::USDC_MINT
                || fee_mint == "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"
            {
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
                raw_unit_mint: fee_mint.clone(),
                raw_decimals: inferred_dec,
                converted_borrow_raw: fee_in_borrow,
                // IMPORTANT: venue quotes ALREADY deduct swap fee from `out`!
                already_deducted_in_quote: true,
            });
            amt = out;
            hop_fees.push(fee);
            hop_fee_mints.push(fee_mint);
            hop_bins.push(bins);
        }

        // Flash loan ALWAYS (locked): fee is charged even when wallet inventory
        // would cover the loan; wallet size no longer selects the capital source.
        let flash_fee =
            kamino_flash_loan_fee(loan, fees.kamino_flash_fee_sf).map_err(|e| e.to_string())?;
        // Always record the flash fee explicitly — including a proven zero
        // (e.g. Devnet `flash_loan_fee_sf = 0`) — so the ledger never
        // silently omits a cost component that was merely not charged.
        ledger_entries.push(CostEntry {
            category: "kamino_flash_fee".to_string(),
            raw_amount: flash_fee,
            raw_unit_mint: borrow_mint.clone(),
            raw_decimals: Some(borrow_decimals),
            converted_borrow_raw: Some(flash_fee),
            already_deducted_in_quote: false,
        });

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
        ] {
            // Zero is recorded explicitly (converted Some(0) for WSOL): an
            // absent entry would be indistinguishable from an unknown cost.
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

        let mandatory_ledger =
            CostLedger::build(borrow_mint, borrow_decimals, ledger_entries.clone());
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
                converted_borrow_raw: fees.lamports_to_borrow_raw(
                    dyn_tip,
                    borrow_mint,
                    borrow_decimals,
                ),
                already_deducted_in_quote: false,
            });
        }

        let ledger = CostLedger::build(borrow_mint, borrow_decimals, ledger_entries);
        let net = gross - ledger.total_external_costs_borrow_raw as i128;
        Ok((
            amt,
            hop_fees,
            hop_fee_mints,
            hop_bins,
            hop_traces,
            ledger,
            flash_fee,
            gross,
            net,
        ))
    };

    // Multi-hop and two-leg routes now share the same sizing objective,
    // quote cache, hard evaluation budget, multi-peak subdivision and gates.
    // Search starts at one raw lamport; min_loan remains a viability/admission
    // gate, not an artificial liquidity-discovery floor.
    let live_legs: Vec<LivePoolExactRoute<'_>> = cycle_pools
        .iter()
        .enumerate()
        .map(|(i, pool)| LivePoolExactRoute {
            pool,
            input_mint: &cycle_tokens[i],
            now_ts,
        })
        .collect();
    let leg_refs: Vec<&dyn arbitrage_lab::ExactRoute> = live_legs
        .iter()
        .map(|leg| leg as &dyn arbitrage_lab::ExactRoute)
        .collect();
    let composed = arbitrage_lab::venues::MultiHopRoute { legs: leg_refs };
    let route = ExternalCostExactRoute {
        inner: &composed,
        fee_bps: fees.extra_token_2022_fee_bps,
    };

    let mandatory_lamports =
        fees.base_network_fee_lamports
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
        // Recoverable ATA rent is explicitly excluded from PnL.
        ata_borrow_raw: Some(0),
        jito: arbitrage_lab::JitoTerms {
            enabled: matches!(fees.execution_mode, ExecutionMode::Jito),
            min_tip_borrow_raw: u128::from(fees.min_jito_tip_lamports),
            tip_share_bps: u128::from(fees.tip_share_bps),
        },
        execution: if fees.success_probability_bps.is_some() || fees.failure_cost_lamports.is_some()
        {
            Some(arbitrage_lab::ExecutionExpectation {
                success_probability_bps: fees.success_probability_bps,
                failure_cost_borrow_raw: fees.failure_cost_lamports.and_then(|lamports| {
                    fees.lamports_to_borrow_raw(lamports, borrow_mint, borrow_decimals)
                }),
            })
        } else {
            None
        },
    };
    let pure_bounds = arbitrage_lab::BorrowBounds {
        lo_raw: 1,
        policy_cap_raw: u128::MAX,
        reserve_available_raw: Some(hi_cap),
        required_net_profit_raw: fees.required_net_profit_raw,
    };

    let sizing = arbitrage_lab::optimize_borrow(
        &route,
        &pure_bounds,
        &pure_costs,
        &arbitrage_lab::OptimizerConfig {
            max_evaluations: 1_024,
        },
    );

    let (evals, reachable_max, best, peaks_refined, probe_error) = match sizing {
        arbitrage_lab::SizingOutcome::Optimal(opt) => {
            // Re-run the selected size through the detailed authoritative
            // evaluator to construct HopTrace and CostLedger. This quote is
            // outside the optimizer''s cached evaluation count.
            let best = eval_cycle(opt.best_loan_raw).ok().map(
                |(out, hf, hfm, hb, ht, ledger, ff, gp, np)| {
                    (opt.best_loan_raw, out, hf, hfm, hb, ht, ledger, ff, gp, np)
                },
            );
            (
                opt.evaluations_used.saturating_add(1),
                opt.effective_hi_raw,
                best,
                0,
                None,
            )
        }
        arbitrage_lab::SizingOutcome::NoFeasibleQuote {
            evaluations_used,
            effective_hi_raw: _,
        } => (
            evaluations_used,
            0,
            None,
            0,
            eval_cycle(hi_cap).err().or_else(|| {
                Some("shared optimizer found no feasible exact quote within its budget".to_string())
            }),
        ),
        arbitrage_lab::SizingOutcome::UnknownCost { component } => (
            0,
            hi_cap,
            None,
            0,
            Some(format!("unknown cost component: {component} (fail-closed)")),
        ),
        arbitrage_lab::SizingOutcome::InvalidBounds { reason } => (
            0,
            hi_cap,
            None,
            0,
            Some(format!("invalid sizing bounds: {reason}")),
        ),
        arbitrage_lab::SizingOutcome::MissingReserve => (
            0,
            0,
            None,
            0,
            Some("missing Kamino reserve availability (fail-closed)".to_string()),
        ),
    };

    if let Some((loan, out, hf, hfm, hb, ht, ledger, ff, gp, np)) = best {
        // Diagnostic exact-quote size ladder. These probes reuse the same
        // decoded route state/snapshot and authoritative eval_cycle ledger;
        // they are reported separately and do not alter the optimizer winner
        // or its 256-evaluation search budget.
        let ladder_route = cycle_pools
            .iter()
            .map(|pool| pool.address().to_string())
            .collect::<Vec<_>>()
            .join("->");
        for probe_loan in [
            1_000u128,
            10_000,
            100_000,
            1_000_000,
            10_000_000,
            50_000_000,
            100_000_000,
            500_000_000,
            1_000_000_000,
            5_000_000_000,
            10_000_000_000,
        ] {
            if probe_loan > reachable_max || probe_loan > fees.kamino_available_raw {
                eprintln!(
                    "borrow-size-ladder: route={ladder_route} loan_raw={probe_loan} status=above_reachable_ceiling reachable_raw={reachable_max}"
                );
                continue;
            }
            match eval_cycle(probe_loan) {
                Ok((probe_out, _, _, _, _, probe_ledger, probe_flash, probe_gross, probe_net)) => {
                    let admissible = probe_ledger.complete
                        && probe_net > 0
                        && probe_loan >= min_loan
                        && u128::try_from(probe_net)
                            .is_ok_and(|value| value >= fees.required_net_profit_raw);
                    eprintln!(
                        "borrow-size-ladder: route={ladder_route} loan_raw={probe_loan} out_raw={probe_out} gross_raw={probe_gross} kamino_fee_raw={probe_flash} all_external_costs_raw={} net_raw={probe_net} ledger_complete={} admissible={admissible}",
                        probe_ledger.total_external_costs_borrow_raw,
                        probe_ledger.complete
                    );
                }
                Err(error) => eprintln!(
                    "borrow-size-ladder: route={ladder_route} loan_raw={probe_loan} status=quote_failed error={error}"
                ),
            }
        }
        let denom = scale as f64;
        let net_costs_excl_flash = ledger.total_external_costs_borrow_raw.saturating_sub(ff);
        // The configured min_loan_lamports is an admission floor: a below-floor quote is fully
        // verified and reported (reachable ceiling + net), but never admitted as profitable.
        let required_profit_met = i128::try_from(fees.required_net_profit_raw)
            .map(|required| np >= required)
            .unwrap_or(false);
        let profitable = ledger.complete && np > 0 && required_profit_met && loan >= min_loan;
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
            cycle_pools: cycle_pools
                .iter()
                .map(|p| p.address().to_string())
                .collect(),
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
                "LOCALLY QUOTED POSITIVE MULTI-HOP CYCLE (on-chain state, unsimulated, read-only)"
                    .to_string()
            } else if loan < min_loan && reachable_max < min_loan {
                format!(
                    "NO_PROFITABLE_BORROW_SIZE: on-chain quote reachable only below viable-loan floor (best loan {loan} < floor {min_loan}); reachable ceiling {reachable_max} reported, net computed but below viability gate"
                )
            } else if loan < min_loan {
                format!(
                    "NO_PROFITABLE_BORROW_SIZE: best (least-loss) loan {loan} below viable-loan floor {min_loan} although reachable ceiling {reachable_max} is above the floor; no size at/above the floor was profitable (least-loss diagnostic is not a winner)"
                )
            } else if gp <= 0 {
                format!(
                    "NO_PROFITABLE_BORROW_SIZE: negative exact-quote spread after pool fees; optimal_loan {loan} minimizes loss (integer floor quantization) — NOT liquidity ceiling {reachable_max}"
                )
            } else {
                "NO_PROFITABLE_BORROW_SIZE: on-chain bin-by-bin quote rejected after unified CostLedger + slippage"
                    .to_string()
            },
        }
    } else {
        MultiHopVerification {
            cycle_tokens: cycle_tokens.to_vec(),
            cycle_pools: cycle_pools
                .iter()
                .map(|p| p.address().to_string())
                .collect(),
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
                    fees.base_network_fee_lamports
                        .saturating_add(match fees.execution_mode {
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
            quote_error: probe_error.clone(),
            profitable: false,
            note: format!(
                "quote failed at every probed size (down to dust floor): {}",
                probe_error.as_deref().unwrap_or("unknown quote error")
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
            pair.params
                .last_update_timestamp
                .saturating_add(i64::from(pair.params.filter_period)),
            pair.params
                .last_update_timestamp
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
    let fixed_lamports = fees
        .base_network_fee_lamports
        .saturating_add(match fees.execution_mode {
            ExecutionMode::Jito => fees.min_cu_fee_lamports,
            ExecutionMode::Rpc => fees.priority_fee_lamports,
        });
    let threshold_net = i128::from(fees.min_jito_tip_lamports).max(2 * i128::from(fixed_lamports));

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

struct PureOutcomeSummary {
    evals: usize,
    reachable_max: u128,
    best: Option<EvalPoint>,
    expected_net_raw: Option<i128>,
    success_probability_bps: Option<u128>,
    failure_cost_borrow_raw: Option<u128>,
    sizing_profitable: bool,
    probe_error: Option<String>,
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
        return Err(
            "route must borrow WSOL and stay within live Kamino reserve liquidity".to_string(),
        );
    }
    let (leg1_out, leg1_fee, leg1_rate, leg1_bins) =
        leg1.quote(borrow_mint, loan_raw, now_ts).map_err(|e| {
            format!(
                "hop 0 pool {} input_mint {borrow_mint}: {e}",
                leg1.address()
            )
        })?;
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
    let mandatory_lamports =
        fees.base_network_fee_lamports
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
        ExecutionMode::Jito => compute_profit_share_jito_tip(
            pre_tip_profit,
            fees.min_jito_tip_lamports,
            fees.tip_share_bps,
        ),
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
    let symbol = if borrow_mint == WSOL_MINT {
        "SOL"
    } else {
        "UNSUPPORTED"
    };
    let scale = 10u128.pow(u32::from(borrow_decimals));
    // Viability floor: 1 raw unit (1 lamport). Full 9-decimal granularity; the
    // pure optimizer's probe machinery sizes up/down to find the quote-valid
    // interval and the reachable ceiling is always reported.
    let min_loan = fees.min_loan_lamports.max(1);
    let hard_max = fees.kamino_available_raw;

    // Two-leg and N-hop paths use the same route composition and exact
    // optimizer contract. Later-leg boundaries are inverted through the
    // exact prefix by MultiHopRoute rather than being ignored.
    let live_legs: Vec<LivePoolExactRoute<'_>> = vec![
        LivePoolExactRoute {
            pool: leg1,
            input_mint: borrow_mint,
            now_ts,
        },
        LivePoolExactRoute {
            pool: leg2,
            input_mint: mid_mint,
            now_ts,
        },
    ];
    let leg_refs: Vec<&dyn arbitrage_lab::ExactRoute> = live_legs
        .iter()
        .map(|leg| leg as &dyn arbitrage_lab::ExactRoute)
        .collect();
    let composed = arbitrage_lab::venues::MultiHopRoute { legs: leg_refs };
    let two_leg = ExternalCostExactRoute {
        inner: &composed,
        fee_bps: fees.extra_token_2022_fee_bps,
    };

    let mandatory_lamports =
        fees.base_network_fee_lamports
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
        // ATA rent is recoverable; explicitly zero PnL cost, not an unknown input.
        ata_borrow_raw: Some(0),
        jito: arbitrage_lab::JitoTerms {
            enabled: matches!(fees.execution_mode, ExecutionMode::Jito),
            min_tip_borrow_raw: u128::from(fees.min_jito_tip_lamports),
            tip_share_bps: u128::from(fees.tip_share_bps),
        },
        execution: if fees.success_probability_bps.is_some() || fees.failure_cost_lamports.is_some()
        {
            Some(arbitrage_lab::ExecutionExpectation {
                success_probability_bps: fees.success_probability_bps,
                failure_cost_borrow_raw: fees
                    .failure_cost_lamports
                    .and_then(|l| fees.lamports_to_borrow_raw(l, borrow_mint, borrow_decimals)),
            })
        } else {
            None
        },
    };
    let pure_bounds = arbitrage_lab::BorrowBounds {
        // Search the full quote-valid range; min_loan is applied as a
        // viability gate after sizing, identically to multi-hop.
        lo_raw: 1,
        policy_cap_raw: u128::MAX,
        reserve_available_raw: Some(hard_max),
        required_net_profit_raw: fees.required_net_profit_raw,
    };
    let pure_outcome = arbitrage_lab::optimize_borrow(
        &two_leg,
        &pure_bounds,
        &pure_costs,
        &arbitrage_lab::OptimizerConfig {
            max_evaluations: 1_024,
        },
    );
    let outcome_summary = match &pure_outcome {
        arbitrage_lab::SizingOutcome::Optimal(opt) => {
            let best = evaluate_once(
                leg1,
                leg2,
                borrow_mint,
                mid_mint,
                opt.best_loan_raw,
                fees,
                now_ts,
            )
            .ok();
            let probe_error = if best.is_none() {
                Some(
                    "pure optimizer best size failed live re-evaluation (snapshot drift)"
                        .to_string(),
                )
            } else {
                None
            };
            PureOutcomeSummary {
                evals: opt.evaluations_used,
                reachable_max: opt.effective_hi_raw,
                best,
                expected_net_raw: opt.expected_net_raw,
                success_probability_bps: opt.success_probability_bps,
                failure_cost_borrow_raw: opt.failure_cost_borrow_raw,
                sizing_profitable: opt.profitable,
                probe_error,
            }
        }
        arbitrage_lab::SizingOutcome::NoFeasibleQuote {
            evaluations_used,
            effective_hi_raw,
        } => PureOutcomeSummary {
            evals: *evaluations_used,
            reachable_max: effective_hi_raw.unwrap_or(hard_max),
            best: None,
            expected_net_raw: None,
            success_probability_bps: None,
            failure_cost_borrow_raw: None,
            sizing_profitable: false,
            probe_error: Some(
                "no feasible quote within evaluation budget at any probed size".to_string(),
            ),
        },
        arbitrage_lab::SizingOutcome::UnknownCost { component } => PureOutcomeSummary {
            evals: 0,
            reachable_max: hard_max,
            best: None,
            expected_net_raw: None,
            success_probability_bps: None,
            failure_cost_borrow_raw: None,
            sizing_profitable: false,
            probe_error: Some(format!("unknown cost component: {component} (fail-closed)")),
        },
        arbitrage_lab::SizingOutcome::InvalidBounds { reason } => PureOutcomeSummary {
            evals: 0,
            reachable_max: hard_max,
            best: None,
            expected_net_raw: None,
            success_probability_bps: None,
            failure_cost_borrow_raw: None,
            sizing_profitable: false,
            probe_error: Some(format!("invalid sizing bounds: {reason}")),
        },
        arbitrage_lab::SizingOutcome::MissingReserve => PureOutcomeSummary {
            evals: 0,
            reachable_max: hard_max,
            best: None,
            expected_net_raw: None,
            success_probability_bps: None,
            failure_cost_borrow_raw: None,
            sizing_profitable: false,
            probe_error: Some("missing Kamino reserve availability (fail-closed)".to_string()),
        },
    };
    let PureOutcomeSummary {
        evals,
        reachable_max,
        best,
        expected_net_raw,
        success_probability_bps,
        failure_cost_borrow_raw,
        sizing_profitable,
        probe_error,
    } = outcome_summary;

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
            } else if cur_best.loan < min_loan && reachable_max < min_loan {
                format!(
                    "NO_PROFITABLE_BORROW_SIZE: on-chain quote reachable only below viable-loan floor (best loan {} < floor {min_loan}); reachable ceiling {reachable_max} reported",
                    cur_best.loan
                )
            } else if cur_best.loan < min_loan {
                format!(
                    "NO_PROFITABLE_BORROW_SIZE: best (least-loss) loan {} below viable-loan floor {min_loan} although reachable ceiling {reachable_max} is above the floor; no size at/above the floor was profitable (least-loss diagnostic is not a winner)",
                    cur_best.loan
                )
            } else {
                "NO_PROFITABLE_BORROW_SIZE: no positive arbitrage spread after all live fees"
                    .to_string()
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
                    fees.base_network_fee_lamports
                        .saturating_add(match fees.execution_mode {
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
                    processed_order_remaining_amount: 0,
                    limit_order_ask_side: false,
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
                    collect_fee_mode: 0,
                },
                token_x_mint: token_x.to_string(),
                token_y_mint: token_y.to_string(),
                reserve_x: "rx".to_string(),
                reserve_y: "ry".to_string(),
                oracle: "oracle".to_string(),
                status: 0,
                pair_type: 0,
                activation_type: 0,
                pre_activation_swap_address: "11111111111111111111111111111111".to_string(),
                activation_point: 0,
                pre_activation_duration: 0,
                bin_array_bitmap: [0u64; 16],
                populated_bin_array_indices: vec![],
                bitmap_extension_loaded: false,
            },
            bins,
            bin_prices_q64: prices,
            bin_array_addresses: vec![],
            token_x_t22: (0, u128::MAX),
            token_y_t22: (0, u128::MAX),
        }
    }

    #[test]
    fn dlmm_profile_reports_each_loaded_bin_and_separates_limit_order_sides() {
        let mut pool = make_dlmm_pool(
            "11111111111111111111111111111111",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100, 200, 1u128 << 64)],
            1,
            25,
        );
        let LivePool::Dlmm { bins, .. } = &mut pool else {
            panic!("expected DLMM pool");
        };
        for id in 0..70 {
            bins.entry(id).or_insert(BinState {
                bin_id: id,
                amount_x: 0,
                amount_y: 0,
                liquidity_supply: 0,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            });
        }
        if let Some(bin) = bins.get_mut(&1) {
            bin.open_order_amount = 30;
            bin.processed_order_remaining_amount = 20;
            bin.limit_order_ask_side = false;
        }
        if let Some(bin) = bins.get_mut(&2) {
            bin.open_order_amount = 15;
            bin.processed_order_remaining_amount = 5;
            bin.limit_order_ask_side = true;
        }
        let decimals = BTreeMap::from([(SOL_MINT.to_string(), 9), (USDC_MINT.to_string(), 6)]);
        let profile = pool
            .dlmm_liquidity_profile(123, true, true, &BTreeMap::new(), &decimals)
            .expect("DLMM profile");
        assert_eq!(profile.loaded_bin_count, 70);
        assert_eq!(profile.bins.len(), 70);
        assert_eq!(profile.non_empty_bins, 3);
        assert_eq!(profile.empty_loaded_bins, 67);
        assert_eq!(profile.total_limit_order_y_raw, 50);
        assert_eq!(profile.total_limit_order_x_raw, 20);
        assert_eq!(profile.bins[0].bin_id, 0);
        assert_eq!(profile.bins[0].bin_step_bps, 25);
        assert_eq!(profile.bins[0].price_y_per_x_human, Some(1_000.0));
        assert!(profile.bins[0].bin_array_account.is_some());
        assert_eq!(
            profile.bins[1].limit_order_side.as_deref(),
            Some("bid_x_to_y")
        );
        assert_eq!(profile.bins[1].x_to_y_limit_order_output_raw, 50);
        assert_eq!(
            profile.bins[2].limit_order_side.as_deref(),
            Some("ask_y_to_x")
        );
        assert_eq!(profile.bins[2].y_to_x_limit_order_output_raw, 20);
        assert_eq!(profile.bins[0].liquidity_supply_shares, 300);
        let serialized = serde_json::to_value(&profile).expect("serialize profile");
        assert_eq!(serialized["bins"].as_array().map(Vec::len), Some(70));
        assert_eq!(serialized["bins"][1]["limit_order_side"], "bid_x_to_y");
        assert_eq!(serialized["bins"][2]["limit_order_side"], "ask_y_to_x");
    }

    #[test]
    fn token_2022_transfer_fee_rounds_up_and_respects_maximum() {
        assert_eq!(transfer_fee_raw(10_000, (100, 1_000)), 100);
        assert_eq!(transfer_fee_raw(10_001, (100, 50)), 50);
        assert_eq!(transfer_fee_raw(10_000, (0, u128::MAX)), 0);
    }

    #[test]
    fn limit_order_quote_skips_bitmap_proven_empty_arrays() {
        let mut pool = make_dlmm_pool("sparse", SOL_MINT, USDC_MINT, 0, &[], 1, 100);
        let LivePool::Dlmm { pair, .. } = &mut pool else {
            panic!("expected DLMM pool");
        };
        pair.params.limit_order_mode = true;
        pair.bitmap_extension_loaded = true;
        pair.populated_bin_array_indices = vec![2];

        let mut bins = BTreeMap::new();
        for bin_id in 140..210 {
            bins.insert(
                bin_id,
                BinState {
                    bin_id,
                    amount_x: if bin_id == 140 { 1_000_000 } else { 0 },
                    amount_y: 0,
                    liquidity_supply: if bin_id == 140 { 1_000_000 } else { 0 },
                    open_order_amount: 0,
                    processed_order_remaining_amount: 0,
                    limit_order_ask_side: false,
                },
            );
        }

        let quote = quote_dlmm_limit_orders_with_bitmap_coverage(
            pair,
            &bins,
            100,
            false,
            1_000,
            (0, u128::MAX),
            (0, u128::MAX),
        )
        .expect("bitmap-proven empty arrays between active bin and array 2 are skipped");
        assert_eq!(quote.amount_left_raw, 0);
        assert!(quote.output_after_transfer_fee_raw > 0);
    }

    #[test]
    fn limit_order_quote_rejects_missing_bitmap_populated_array() {
        let mut pool = make_dlmm_pool("missing", SOL_MINT, USDC_MINT, 0, &[], 1, 100);
        let LivePool::Dlmm { pair, .. } = &mut pool else {
            panic!("expected DLMM pool");
        };
        pair.params.limit_order_mode = true;
        pair.bitmap_extension_loaded = true;
        pair.populated_bin_array_indices = vec![1];

        let error = quote_dlmm_limit_orders_with_bitmap_coverage(
            pair,
            &BTreeMap::new(),
            100,
            false,
            1_000,
            (0, u128::MAX),
            (0, u128::MAX),
        )
        .expect_err("a bitmap-populated array without account data must fail closed");
        assert!(error.contains("additional populated BinArrays"));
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
            extra_token_2022_fee_bps: 0,
            success_probability_bps: None,
            failure_cost_lamports: None,
            required_net_profit_raw: 1,
        }
    }

    #[test]
    fn rejects_non_wsol_anchored_cycle() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool(
            "p1",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 1_000_000, 1_000_000, q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "p2",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 1_000_000, 1_000_000, q64)],
            1,
            1,
        );
        let tokens = vec![
            USDC_MINT.to_string(),
            SOL_MINT.to_string(),
            USDC_MINT.to_string(),
        ];
        let result =
            verify_multi_hop_cycle(&tokens, &[p1, p2], 100.0, 6, &base_fees(10_000_000), 1_000);
        assert!(!result.onchain_verified);
        assert!(result.note.contains("WSOL"));
    }

    #[test]
    fn zero_output_intermediate_hop_is_not_marked_verified() {
        let tiny_price_q64 = 1u128;
        let p1 = make_dlmm_pool(
            "zero_1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 1_000_000, 1_000_000, tiny_price_q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "zero_2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 1_000_000, 1_000_000, tiny_price_q64)],
            1,
            1,
        );
        let tokens = vec![
            WSOL_MINT.to_string(),
            USDC_MINT.to_string(),
            WSOL_MINT.to_string(),
        ];
        let result =
            verify_multi_hop_cycle(&tokens, &[p1, p2], 100.0, 9, &base_fees(10_000_000), 1_000);
        assert!(!result.onchain_verified);
        assert!(!result.profitable);
    }
    #[test]
    fn two_leg_optimizer_never_exceeds_live_reserve_liquidity() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool(
            "cap_a",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 1_000_000_000, 1_000_000_000, q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "cap_b",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 1_000_000_000, 1_000_000_000, q64)],
            1,
            1,
        );
        let result = optimize_route(&p1, &p2, SOL_MINT, USDC_MINT, 9, &base_fees(500), 1_000);
        // The search may identify a feasible below-floor size, but it
        // must never exceed Kamino's live reserve and must not be admitted.
        assert!(result.optimal_loan_raw > 0 && result.optimal_loan_raw <= 500);
        assert!(result.max_reachable_loan_raw <= 500);
        assert!(!result.profitable);
    }
    /// AMMv4 swap gate mirrors program `swap_permission()` + WaitingTrade
    /// open-time rule (processor.rs swap_base_in, verified Part 2): only
    /// Initialized(1)/SwapOnly(6) always swap; WaitingTrade(7) only at/after
    /// pool_open_time; everything else (incl. unknown) fails closed.
    #[test]
    fn amm_v4_quote_enforces_status_and_open_time_gate() {
        let mk = |status: u64, open_time: u64| LivePool::RaydiumAmmV4 {
            pool: crate::raydium::DecodedRaydiumAmmV4Pool {
                address: "amm4pool".to_string(),
                coin_vault: "coin_vault".to_string(),
                pc_vault: "pc_vault".to_string(),
                coin_mint: SOL_MINT.to_string(),
                pc_mint: USDC_MINT.to_string(),
                swap_fee_numerator: 25,
                swap_fee_denominator: 10_000,
                need_take_pnl_coin: 0,
                need_take_pnl_pc: 0,
                status,
                pool_open_time: open_time,
            },
            vault_coin_raw: 1_000_000_000,
            vault_pc_raw: 1_000_000_000_000,
        };
        let now = 2_000_000_000i64;
        assert!(mk(1, 0).quote(SOL_MINT, 1_000_000, now).is_ok());
        assert!(mk(6, 0).quote(SOL_MINT, 1_000_000, now).is_ok());
        assert!(mk(7, 1_000_000_000).quote(SOL_MINT, 1_000_000, now).is_ok());
        assert!(mk(7, 3_000_000_000)
            .quote(SOL_MINT, 1_000_000, now)
            .is_err());
        for st in [0u64, 2, 3, 4, 5, 99] {
            assert!(
                mk(st, 0).quote(SOL_MINT, 1_000_000, now).is_err(),
                "status {st} must fail closed"
            );
        }
    }

    /// DLMM fee unit follows collect_fee_mode (OnlyY charges X->Y on Y
    /// output). Restored in Part 2 after a concurrent refactor inlined the
    /// input mint unconditionally.
    #[test]
    fn dlmm_fee_unit_mint_follows_collect_fee_mode() {
        let q64 = 1u128 << 64;
        let mut pool = make_dlmm_pool(
            "feeunit",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 1_000_000_000, 1_000_000_000, q64)],
            1,
            1,
        );
        if let LivePool::Dlmm { pair, .. } = &mut pool {
            pair.params.collect_fee_mode = 1; // OnlyY
        } else {
            unreachable!()
        }
        assert_eq!(pool.fee_unit_mint(SOL_MINT, USDC_MINT), USDC_MINT);
        assert_eq!(pool.fee_unit_mint(USDC_MINT, SOL_MINT), USDC_MINT);
        if let LivePool::Dlmm { pair, .. } = &mut pool {
            pair.params.collect_fee_mode = 0;
        }
        assert_eq!(pool.fee_unit_mint(SOL_MINT, USDC_MINT), SOL_MINT);
        assert_eq!(pool.fee_unit_mint(USDC_MINT, SOL_MINT), USDC_MINT);
    }

    #[test]
    fn pump_swap_live_quote_matches_pure_route() {
        let pool = LivePool::PumpSwap {
            pool: crate::raydium::DecodedPumpPool {
                address: "pumppool".to_string(),
                creator: "creator".to_string(),
                base_mint: SOL_MINT.to_string(),
                quote_mint: USDC_MINT.to_string(),
                pool_base_token_account: "vb".to_string(),
                pool_quote_token_account: "vq".to_string(),
                coin_creator: "11111111111111111111111111111111".to_string(),
                creator_fee_bps: 0,
                is_mayhem_mode: false,
            },
            vault_base_raw: 1_000_000,
            vault_quote_raw: 4_000_000_000,
            fees: crate::raydium::PumpFees {
                lp_fee_bps: 100,
                protocol_fee_bps: 50,
                creator_fee_bps: 0,
            },
            token_base_t22: (0, u128::MAX),
            token_quote_t22: (0, u128::MAX),
            global_config: "gc".to_string(),
            fee_config: "fc".to_string(),
            protocol_fee_recipient: "recip".to_string(),
        };
        // sell base->quote at 4000 quote/base: raw=floor(4e9*10000/1010000)=39603960
        // fees=ceil(39603960*1%)+ceil(39603960*0.5%)=396040+198020=594060 -> 39009900
        let (out, _fee, _rate, _) = pool.quote(SOL_MINT, 10_000, 1_000).expect("sell quote");
        assert_eq!(out, 39_009_900);
        // fee unit is quote mint (USDC here) in both directions.
        assert_eq!(pool.fee_unit_mint(SOL_MINT, USDC_MINT), USDC_MINT);
        assert_eq!(pool.fee_unit_mint(USDC_MINT, SOL_MINT), USDC_MINT);
        assert_eq!(pool.token_pair(), (SOL_MINT, USDC_MINT));
    }

    #[test]
    fn wsol_network_cost_conversion_is_exact_and_rejects_other_mints() {
        let fees = base_fees(10_000_000);
        assert_eq!(
            fees.lamports_to_borrow_raw(5_000, WSOL_MINT, 9),
            Some(5_000)
        );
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
        let tokens = vec![
            SOL_MINT.to_string(),
            USDC_MINT.to_string(),
            SOL_MINT.to_string(),
        ];
        let fees_no_t22 = base_fees(100_000_000_000);
        let res_no_t22 = verify_multi_hop_cycle(
            &tokens,
            &[p1.clone(), p2.clone()],
            200.0,
            9,
            &fees_no_t22,
            1_000,
        );
        assert!(res_no_t22.onchain_verified);
        assert!(res_no_t22.cost_ledger.complete);
        assert!(res_no_t22.profitable);
        // Shared optimizer hard budget (256) plus one authoritative
        // post-selection re-quote for HopTrace/CostLedger.
        assert!(res_no_t22.search_evaluations <= 1_025);
        assert!(res_no_t22.search_evaluations > 0);
        assert!(res_no_t22.hop_bins_crossed.iter().any(|&b| b >= 1));

        // A positive quote must still fail admission when it misses the
        // configured minimum-profit policy threshold.
        let mut high_threshold_fees = fees_no_t22.clone();
        high_threshold_fees.required_net_profit_raw = u128::MAX;
        let below_policy_gate = verify_multi_hop_cycle(
            &tokens,
            &[p1.clone(), p2.clone()],
            200.0,
            9,
            &high_threshold_fees,
            1_000,
        );
        assert!(below_policy_gate.onchain_verified);
        assert!(below_policy_gate.net_profit_raw > 0);
        assert!(!below_policy_gate.profitable);
        assert_eq!(
            below_policy_gate.rejection_bucket,
            RejectionBucket::SubCostSpread
        );

        let mut fees_with_t22 = base_fees(100_000_000_000);
        fees_with_t22.extra_token_2022_fee_bps = 500; // 5% external transfer fee kills the 2% arb
        let res_with_t22 =
            verify_multi_hop_cycle(&tokens, &[p1, p2], 200.0, 9, &fees_with_t22, 1_000);
        assert!(res_with_t22.onchain_verified);
        assert!(!res_with_t22.profitable);
        assert!(res_with_t22.net_profit_raw < res_no_t22.net_profit_raw);
    }

    #[test]
    fn find_promising_peak_indices_detects_multimodal_curve() {
        let samples = vec![
            (10, -5),
            (20, 10), // local peak 1
            (30, 2),
            (40, 25), // local peak 2 (global max)
            (50, -3),
            (60, 15), // local peak 3
            (70, -10),
        ];
        let peaks = find_promising_peak_indices(&samples, 3);
        assert_eq!(peaks, vec![3, 5, 1]);
    }

    #[test]
    fn rest_api_spread_cannot_override_exact_net_profit_ranking() {
        let q64 = 1u128 << 64;
        // Cycle A: profitable on-chain, tiny fake REST API spread (1 bps)
        let p_a1 = make_dlmm_pool(
            "pa1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, q64)],
            1,
            1,
        );
        let p_a2 = make_dlmm_pool(
            "pa2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 102) / 100)],
            1,
            1,
        );
        // Cycle B: losing on-chain, huge fake REST API spread (500 bps!)
        let p_b1 = make_dlmm_pool(
            "pb1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, q64)],
            1,
            1,
        );
        let p_b2 = make_dlmm_pool(
            "pb2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 98) / 100)],
            1,
            1,
        );
        let tokens = vec![
            SOL_MINT.to_string(),
            USDC_MINT.to_string(),
            SOL_MINT.to_string(),
        ];
        let fees = base_fees(100_000_000_000);

        let a = verify_multi_hop_cycle(&tokens, &[p_a1, p_a2], 1.0, 9, &fees, 1_000);
        let b = verify_multi_hop_cycle(&tokens, &[p_b1, p_b2], 500.0, 9, &fees, 1_000);
        assert!(a.profitable);
        assert!(!b.profitable);

        // Verify protocol-specific fee attribution (NOT hardcoded meteora_swap_fee)
        assert!(a
            .cost_ledger
            .entries
            .iter()
            .any(|e| e.category == "dlmm_swap_fee_hop_0"));
        assert!(a
            .cost_ledger
            .entries
            .iter()
            .any(|e| e.category == "dlmm_swap_fee_hop_1"));

        let mut list = vec![b, a];
        sort_verifications_by_exact_net_profit(&mut list);
        assert_eq!(list[0].cycle_pools[0], "pa1"); // exact net profit wins over fake 500 bps REST spread!
    }

    #[test]
    fn rejects_unclosed_cycle_and_insufficient_kamino_liquidity() {
        let q64 = 1u128 << 64;
        let p1 = make_dlmm_pool(
            "p1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "p2",
            USDC_MINT,
            "OTHER",
            0,
            &[(0, 100_000_000_000, 100_000_000_000, q64)],
            1,
            1,
        );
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
        assert!(
            starved.onchain_verified,
            "a valid sub-floor quote must remain observable"
        );
        assert!(starved.optimal_loan_raw > 0 && starved.optimal_loan_raw <= 500);
        assert_eq!(starved.max_reachable_loan_raw, 500);
        assert!(starved.note.contains("below viable-loan floor"));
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
        let tokens = vec![
            WSOL_MINT.to_string(),
            USDC_MINT.to_string(),
            WSOL_MINT.to_string(),
        ];
        let fees = base_fees(100_000_000_000);
        let pools = vec![p1, p2];

        let ver_now = verify_multi_hop_cycle(&tokens, &pools, 200.0, 9, &fees, 1_010);
        assert!(ver_now.onchain_verified, "note={}", ver_now.note);
        assert!(
            ver_now.gross_profit_raw > 0,
            "gross={}",
            ver_now.gross_profit_raw
        );
        assert!(
            ver_now.net_profit_raw <= 0,
            "net={}",
            ver_now.net_profit_raw
        );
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
        assert_eq!(
            compute_profit_share_jito_tip(100_000, 10_000, 6_500),
            65_000
        );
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
        let tokens = vec![
            WSOL_MINT.to_string(),
            USDC_MINT.to_string(),
            WSOL_MINT.to_string(),
        ];
        let res = verify_multi_hop_cycle(
            &tokens,
            &[p1, p2],
            100.0,
            9,
            &base_fees(100_000_000_000),
            1_000,
        );
        assert!(!res.onchain_verified);
        assert!(!res.profitable);
        assert_eq!(res.optimal_loan_raw, 0);
        assert_eq!(res.max_reachable_loan_raw, 0);
        assert_eq!(res.rejection_bucket, RejectionBucket::InsufficientLiquidity);
        let err = res.quote_error.expect("quote_error must propagate");
        assert!(
            err.contains("hop 0"),
            "error must name the failing hop: {err}"
        );
        assert!(
            err.contains("empty_1"),
            "error must name the failing pool: {err}"
        );
        // 1 probe at floor + down-halving to dust (10_000_000 -> ... -> 1250 ≈ 13)
        // — far below the old 1 + 49 burned above-cap evaluations for EVERY size.
        assert!(
            res.search_evaluations < 40,
            "evals={}",
            res.search_evaluations
        );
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
        let tokens = vec![
            WSOL_MINT.to_string(),
            USDC_MINT.to_string(),
            WSOL_MINT.to_string(),
        ];
        let mut fees = base_fees(100_000_000_000);
        fees.wallet_wsol_lamports = 100_000_000_000; // wallet covers everything...
        let res =
            verify_multi_hop_cycle(&tokens, &[p1.clone(), p2.clone()], 200.0, 9, &fees, 1_000);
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
    fn one_lamport_floor_admits_sub_cent_profits_with_full_9_decimal_precision() {
        let q64 = 1u128 << 64;
        // Liquidity ceiling 5_000_000 lamports (0.005 SOL) with a 5% spread:
        // genuinely profitable (gross ~250k lamports) but entirely below the
        // old 0.01 SOL dust floor. With floor=1 lamport (1e-9 SOL) the
        // 9-decimal search must admit it, optimize net, and mark it PROFITABLE.
        let p1 = make_dlmm_pool(
            "p_micro_1",
            SOL_MINT,
            USDC_MINT,
            0,
            &[(0, 100_000_000_000, 5_000_000, q64)],
            1,
            1,
        );
        let p2 = make_dlmm_pool(
            "p_micro_2",
            USDC_MINT,
            SOL_MINT,
            0,
            &[(0, 100_000_000_000, 100_000_000_000, (q64 * 105) / 100)],
            1,
            1,
        );
        let tokens = vec![
            WSOL_MINT.to_string(),
            USDC_MINT.to_string(),
            WSOL_MINT.to_string(),
        ];
        let mut fees = base_fees(100_000_000_000);
        fees.min_loan_lamports = 1; // full 9-decimal search floor
        let res = verify_multi_hop_cycle(&tokens, &[p1, p2], 200.0, 9, &fees, 1_000);
        assert!(res.onchain_verified, "note={}", res.note);
        assert!(res.quote_error.is_none(), "{:?}", res.quote_error);
        // The optimizer must find a positive-net loan under the 0.01 SOL mark.
        assert!(
            res.optimal_loan_raw > 0 && res.optimal_loan_raw < 10_000_000,
            "optimal_loan_raw={}",
            res.optimal_loan_raw
        );
        assert!(res.net_profit_raw > 0, "net={}", res.net_profit_raw);
        // A positive net below the old dust floor is now PROFITABLE, not gated.
        assert!(res.profitable, "note={}", res.note);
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
        let (out, _fee, _rate, crossed) =
            p1.quote(SOL_MINT, 50_000_000, 1_000).expect("jump quote");
        assert!(
            out > 1_000_000,
            "must consume bin -3 after jumping the gap, out={out}"
        );
        assert_eq!(crossed, 2);
    }

    #[test]
    fn quote_walker_fails_closed_on_populated_but_unfetched_bin_array() {
        let q64 = 1u128 << 64;
        let mut p1 = make_dlmm_pool(
            "gap_populated",
            SOL_MINT,
            USDC_MINT,
            0,
            &[
                (0, 0, 1_000_000, q64),
                (-71, 0, 100_000_000_000, (q64 * 99) / 100),
            ],
            1,
            1,
        );
        if let LivePool::Dlmm { pair, .. } = &mut p1 {
            // Bitmap marks array -1 populated, but only bins 0 and -71 were
            // fetched: the walker must NOT jump over array -1 to bin -71.
            pair.populated_bin_array_indices = vec![-1, 0];
            pair.bitmap_extension_loaded = true;
        }
        let err = p1
            .quote(SOL_MINT, 50_000_000, 1_000)
            .expect_err("populated-but-unfetched array must fail closed");
        assert!(
            err.contains("populated BinArray -1"),
            "error must name the missing array: {err}"
        );
    }

    #[test]
    fn quote_walker_jumps_only_over_bitmap_proven_unpopulated_arrays() {
        let q64 = 1u128 << 64;
        let mut p1 = make_dlmm_pool(
            "gap_proven",
            SOL_MINT,
            USDC_MINT,
            0,
            &[
                (0, 0, 1_000_000, q64),
                (-71, 0, 100_000_000_000, (q64 * 99) / 100),
            ],
            1,
            1,
        );
        if let LivePool::Dlmm { pair, .. } = &mut p1 {
            // Array -1 is bitmap-unpopulated; array -2 (bin -71) is fetched.
            pair.populated_bin_array_indices = vec![-2, 0];
            pair.bitmap_extension_loaded = true;
        }
        let (out, _fee, _rate, crossed) = p1
            .quote(SOL_MINT, 50_000_000, 1_000)
            .expect("proven-unpopulated gap must be jumped");
        assert!(out > 1_000_000, "must consume bin -71, out={out}");
        assert_eq!(crossed, 2);
    }

    #[test]
    fn quote_walker_fails_closed_when_bitmap_extension_coverage_missing() {
        let q64 = 1u128 << 64;
        // Active bin is the last bin of array 512 (outside the inline
        // bitmap): continuing past it requires BinArrayBitmapExtension
        // coverage, which this fixture has not loaded.
        let p1 = make_dlmm_pool(
            "ext_gap",
            SOL_MINT,
            USDC_MINT,
            35_909,
            &[(35_909, 100_000_000, 0, q64)],
            1,
            1,
        );
        let err = p1
            .quote(USDC_MINT, 200_000_000, 1_000)
            .expect_err("extension-dependent traversal must fail closed");
        assert!(
            err.contains("BitmapExtension not loaded"),
            "error must name the missing extension coverage: {err}"
        );
    }

    #[test]
    fn live_raydium_cpmm_adapter_exposes_exact_model_analytical_leg() {
        let pool = LivePool::RaydiumCpmm {
            pool: crate::raydium::DecodedRaydiumCpmmPool {
                address: "pool".to_string(),
                amm_config: "config".to_string(),
                token_0_vault: "vault0".to_string(),
                token_1_vault: "vault1".to_string(),
                token_0_mint: "MINT0".to_string(),
                token_1_mint: "MINT1".to_string(),
                token_0_program: "token-program".to_string(),
                token_1_program: "token-program".to_string(),
                observation_key: "observation".to_string(),
                protocol_fees_token_0: 0,
                protocol_fees_token_1: 0,
                fund_fees_token_0: 0,
                fund_fees_token_1: 0,
                creator_fees_token_0: 0,
                creator_fees_token_1: 0,
                creator_fee_on: 0,
                enable_creator_fee: false,
            },
            config: crate::raydium::DecodedCpmmAmmConfig {
                index: 0,
                disable_create_pool: false,
                trade_fee_rate: 2_500,
                protocol_fee_rate: 0,
                fund_fee_rate: 0,
                creator_fee_rate: 0,
                creator_fee_share_rate: 0,
            },
            vault_0_raw: 1_000_000,
            vault_1_raw: 2_000_000,
            token_0_t22: (0, u128::MAX),
            token_1_t22: (0, u128::MAX),
        };
        let route = LivePoolExactRoute {
            pool: &pool,
            input_mint: "MINT0",
            now_ts: 0,
        };
        let leg = arbitrage_lab::ExactRoute::constant_product_leg(&route)
            .expect("uncapped proportional CPMM fees should expose an analytical seed");
        assert_eq!(leg.reserve_in, 1_000_000);
        assert_eq!(leg.reserve_out, 2_000_000);
        assert_eq!(leg.input_fee_numerator, 2_500);
        assert_eq!(leg.output_fee_numerator, 0);
        assert_eq!(leg.fee_denominator, 1_000_000);
    }
}

//! Multi-bin DLMM (`lb_clmm`) exact-in quote engine — integer-only Rust.
//!
//! Formulas from `Solana-DeFi-Knowledge/02-METEORA/dlmm-formulas.md`
//! (retrieved 2026-12-10) and account/bin layout from `dlmm-accounts.md`.
//! All numeric constants are `UNVERIFIED_VERSION_SENSITIVE`: differential-test
//! against pinned `@meteora-ag/dlmm@1.9.17` / `dlmm-sdk@60a7606…` before use.
//!
//! Intentional simplifications for this teaching lab (`DERIVED_FORMULA`):
//! - Limit-order liquidity inside a bin is represented by `open_order_amount`
//!   and split with `LIMIT_ORDER_FEE_SHARE` only when `limit_order_mode` is true.
//! - Liquidity-mining reward checkpoints packed into bin fields are NOT decoded.
//! - Bin size per step is resolved by a bounded integer binary search over the
//!   documented per-bin exact-in formula (no `f64`, no closed-form CP assumption).

use std::collections::BTreeMap;
use std::fmt;

use crate::math::{
    bin_price_q64, dlmm_fee_amount, dlmm_fee_split, dlmm_swap_in_bin, dlmm_total_fee_rate,
    FeeSplit, DLMM_MAX_FEE_RATE,
};
use crate::policy::{ceil_div_u128, EvidenceLabel};

pub const MAX_BIN_PER_ARRAY: i64 = 70; // 04-REFERENCES/dlmm.md:9136-9139, 02-METEORA/dlmm-accounts.md:136
pub const BIN_ARRAY_BITMAP_SIZE: i64 = 512; // inline bitmap covers -512..=511 (dlmm.md:9081-9084)
pub const INLINE_BITMAP_MIN_INDEX: i64 = -BIN_ARRAY_BITMAP_SIZE;
pub const INLINE_BITMAP_MAX_INDEX: i64 = BIN_ARRAY_BITMAP_SIZE - 1;
pub const MAX_QUOTE_BINS: usize = 1_400; // dynamic position bound (dlmm-pro-what-is.md:120)
pub const BASIS_POINTS: u128 = 10_000;
pub const BITMAP_EXTENSION_ERROR_CODE: u32 = 6036; // BitmapExtensionAccountIsNotProvided (dlmm.md)

/// `floor(bin_id / 70)` with negative-remainder adjustment.
/// Source: `02-METEORA/dlmm-accounts.md:143`, `dlmm-rust-library.md:132-134`.
pub fn bin_array_index(bin_id: i32) -> i64 {
    let b = i64::from(bin_id);
    if b >= 0 {
        b / MAX_BIN_PER_ARRAY
    } else {
        (b - (MAX_BIN_PER_ARRAY - 1)) / MAX_BIN_PER_ARRAY
    }
}

/// Index of `bin_id` inside its `BinArray` (0..=69).
pub fn bin_offset_in_array(bin_id: i32) -> usize {
    (i64::from(bin_id) - bin_array_index(bin_id) * MAX_BIN_PER_ARRAY) as usize
}

/// Traversal beyond the inline bitmap requires `BinArrayBitmapExtension` (PDA `["bitmap", lb_pair]`).
/// Missing it makes the program return error 6036 (`BitmapExtensionAccountIsNotProvided`).
pub fn requires_bitmap_extension(array_index: i64) -> bool {
    !(INLINE_BITMAP_MIN_INDEX..=INLINE_BITMAP_MAX_INDEX).contains(&array_index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DlmmError {
    InvalidBinStep,
    ZeroPrice,
    Overflow,
    TooManyBins,
    InvalidFeeParameters,
    IncompleteState,
}

impl fmt::Display for DlmmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidBinStep => "bin_step outside (0, 400] bps",
            Self::ZeroPrice => "bin price rounded to zero",
            Self::Overflow => "checked integer overflow",
            Self::TooManyBins => "swap exceeded max quoted bins",
            Self::InvalidFeeParameters => "invalid fee/reduction parameters",
            Self::IncompleteState => "missing bin array: IncompleteState (never zero liquidity)",
        };
        f.write_str(text)
    }
}

impl std::error::Error for DlmmError {}

/// `LbPair` fee + volatility state needed for exact-in quoting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LbPairParams {
    pub active_id: i32,
    pub bin_step_bps: u32,
    pub base_factor: u128,
    pub base_fee_power_factor: u8,
    pub filter_period: u32,
    pub decay_period: u32,
    pub reduction_factor: u128,
    pub variable_fee_control: u128,
    pub max_volatility_accumulator: u128,
    pub volatility_accumulator: u128,
    pub volatility_reference: u128,
    pub index_reference: i32,
    pub last_update_timestamp: i64,
    /// Read LIVE from `LbPair.parameters.protocol_share` (u16 bps, max 2500).
    /// IDL creation default is 500 bps while fee docs cite 1000 bps (standard)
    /// and 2000 bps (launch): NEVER hard-code a protocol share.
    pub protocol_share_bps: u16,
    pub has_referral: bool,
    /// `function_type == 2` (limit order) vs `1` (liquidity mining).
    pub limit_order_mode: bool,
    /// `collect_fee_mode`: classic 0 = InputOnly (fee on input), 1 = OnlyY.
    /// Runtime direction is confirmed by `Swap2Evt.fees_on_input` / `fees_on_token_x`.
    pub fee_on_input: bool,
}

impl LbPairParams {
    /// `base_fee_rate = base_factor * bin_step * 10 * 10^base_fee_power_factor`
    /// in 1e9 precision (`dlmm-formulas.md:74-82`).
    pub fn base_fee_rate(&self) -> Result<u128, DlmmError> {
        if self.base_fee_power_factor > 9 {
            return Err(DlmmError::InvalidFeeParameters);
        }
        let power = 10u128.pow(u32::from(self.base_fee_power_factor));
        self.base_factor
            .checked_mul(u128::from(self.bin_step_bps))
            .and_then(|v| v.checked_mul(10))
            .and_then(|v| v.checked_mul(power))
            .ok_or(DlmmError::Overflow)
    }

    /// Update volatility reference/accumulator using elapsed time
    /// (`dlmm-formulas.md:97-111`). Returns the new accumulator.
    pub fn updated_volatility(&self, now: i64) -> u128 {
        let elapsed = now.saturating_sub(self.last_update_timestamp).max(0) as u64;
        let reference = if elapsed < u64::from(self.filter_period) {
            self.volatility_reference
        } else if elapsed < u64::from(self.decay_period) {
            self.volatility_accumulator * self.reduction_factor / BASIS_POINTS
        } else {
            0
        };
        let distance = i64::from(self.index_reference).abs_diff(i64::from(self.active_id)) as u128;
        (reference + distance * BASIS_POINTS).min(self.max_volatility_accumulator)
    }
}

/// Per-bin liquidity snapshot (`Bin` subset from `dlmm-accounts.md:229-247`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinState {
    pub bin_id: i32,
    pub amount_x: u128,
    pub amount_y: u128,
    pub liquidity_supply: u128,
    /// Resting limit-order amount in this bin (0 for liquidity-mining pools).
    pub open_order_amount: u128,
}

/// Result of a multi-bin exact-in quote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlmmQuote {
    pub consumed_input_raw: u128,
    pub amount_left_raw: u128,
    pub input_transfer_fee_raw: u128,
    pub output_before_transfer_fee_raw: u128,
    pub output_transfer_fee_raw: u128,
    pub output_after_transfer_fee_raw: u128,
    pub total_fee_raw: u128,
    pub total_fee_rate: u128,
    pub fee_split: FeeSplit,
    pub bins_crossed: usize,
    pub end_active_id: i32,
    pub visited_bin_ids: Vec<i32>,
    pub volatility_accumulator: u128,
    pub evidence_label: EvidenceLabel,
}

fn bps_fee(amount: u128, bps: u16) -> Result<u128, DlmmError> {
    if bps == 0 {
        return Ok(0);
    }
    let numerator = amount
        .checked_mul(u128::from(bps))
        .ok_or(DlmmError::Overflow)?;
    Ok(ceil_div_u128(numerator, BASIS_POINTS))
}

/// Quote an exact-in swap walking consecutive bins from `active_id`.
///
/// `swap_for_y = true` means X -> Y (active bin decreases); false means Y -> X
/// (active bin increases). Transfer fees are Token-2022 mint-level fees and are
/// kept separate from pool trading fees (`PROTOCOL-QUOTE-MATH.md:53,75`).
#[allow(clippy::too_many_arguments)]
pub fn quote_exact_in(
    params: &LbPairParams,
    bins: &BTreeMap<i32, BinState>,
    amount_in_raw: u128,
    swap_for_y: bool,
    now: i64,
    max_bins: usize,
    transfer_fee_in_bps: u16,
    transfer_fee_out_bps: u16,
) -> Result<DlmmQuote, DlmmError> {
    if !(1..=400).contains(&params.bin_step_bps) || params.protocol_share_bps > 2_500 {
        return Err(DlmmError::InvalidBinStep);
    }
    let max_bins = max_bins.min(MAX_QUOTE_BINS);
    let input_fee = bps_fee(amount_in_raw, transfer_fee_in_bps)?;
    let mut remaining = amount_in_raw.saturating_sub(input_fee);
    let mut volatility = params.updated_volatility(now);
    let base_fee = params.base_fee_rate()?;

    let mut local_bins = bins.clone();
    let mut active_id = params.active_id;
    let direction: i32 = if swap_for_y { -1 } else { 1 };
    let mut consumed = 0u128;
    let mut out_before = 0u128;
    let mut total_pool_fee = 0u128;
    let mut total_rate = 0u128;
    let mut split = FeeSplit {
        mm_lp_fee: 0,
        limit_order_maker_fee: 0,
        protocol_treasury_fee: 0,
        host_fee: 0,
    };
    let mut visited = Vec::new();

    for _ in 0..max_bins {
        if remaining == 0 {
            break;
        }
        let bin_id = active_id;
        let price = bin_price_q64(bin_id, params.bin_step_bps).map_err(|_| DlmmError::ZeroPrice)?;
        if price == 0 {
            return Err(DlmmError::ZeroPrice);
        }
        let Some(bin) = local_bins.get_mut(&bin_id) else {
            // Missing bin array = IncompleteState, NEVER zero liquidity.
            return Err(DlmmError::IncompleteState);
        };
        let available_out = if swap_for_y {
            bin.amount_y
        } else {
            bin.amount_x
        };
        let order_available = if params.limit_order_mode {
            bin.open_order_amount.min(available_out)
        } else {
            0
        };
        if available_out == 0 {
            active_id = active_id.saturating_add(direction);
            continue;
        }

        let rate = dlmm_total_fee_rate(
            base_fee,
            volatility,
            u128::from(params.bin_step_bps),
            params.variable_fee_control,
            DLMM_MAX_FEE_RATE,
        )
        .map_err(|_| DlmmError::Overflow)?;
        total_rate = rate;

        let step_out = |input: u128| -> Result<u128, DlmmError> {
            if params.fee_on_input {
                let fee = dlmm_fee_amount(input, rate, true).map_err(|_| DlmmError::Overflow)?;
                dlmm_swap_in_bin(input.saturating_sub(fee), price, swap_for_y)
                    .map_err(|_| DlmmError::Overflow)
            } else {
                let gross =
                    dlmm_swap_in_bin(input, price, swap_for_y).map_err(|_| DlmmError::Overflow)?;
                let fee = dlmm_fee_amount(gross, rate, false).map_err(|_| DlmmError::Overflow)?;
                Ok(gross.saturating_sub(fee))
            }
        };

        // Bounded integer search for the input that exactly fills this bin's
        // available output (monotonic per-bin formula, no float math).
        let (step_in, step_out_amount) = if step_out(remaining)? <= available_out {
            (remaining, step_out(remaining)?)
        } else {
            let mut lo = 0u128;
            let mut hi = remaining;
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if step_out(mid)? <= available_out {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            if lo == 0 {
                active_id = active_id.saturating_add(direction);
                continue;
            }
            (lo, step_out(lo)?)
        };

        // Split step output between MM liquidity and resting limit orders.
        let lo_share = if params.limit_order_mode && order_available > 0 {
            (step_out_amount * order_available) / available_out
        } else {
            0
        };
        let mm_share = step_out_amount - lo_share;
        let step_fee = if params.fee_on_input {
            dlmm_fee_amount(step_in, rate, true).map_err(|_| DlmmError::Overflow)?
        } else {
            dlmm_fee_amount(step_out_amount, rate, false).map_err(|_| DlmmError::Overflow)?
        };
        let fee_mm = step_fee * mm_share / step_out_amount.max(1);
        let fee_lo = step_fee - fee_mm;
        let step_split = dlmm_fee_split(
            step_fee,
            u128::from(params.protocol_share_bps),
            params.has_referral,
            fee_lo,
        )
        .map_err(|_| DlmmError::InvalidFeeParameters)?;
        split.mm_lp_fee += step_split.mm_lp_fee;
        split.limit_order_maker_fee += step_split.limit_order_maker_fee;
        split.protocol_treasury_fee += step_split.protocol_treasury_fee;
        split.host_fee += step_split.host_fee;

        // Update local bin balances.
        if swap_for_y {
            bin.amount_x = bin.amount_x.saturating_add(step_in);
            bin.amount_y = bin.amount_y.saturating_sub(step_out_amount);
        } else {
            bin.amount_y = bin.amount_y.saturating_add(step_in);
            bin.amount_x = bin.amount_x.saturating_sub(step_out_amount);
        }
        bin.open_order_amount = bin.open_order_amount.saturating_sub(lo_share);

        consumed = consumed.saturating_add(step_in);
        out_before = out_before.saturating_add(step_out_amount);
        total_pool_fee = total_pool_fee.saturating_add(step_fee);
        remaining = remaining.saturating_sub(step_in);
        visited.push(bin_id);

        if remaining > 0 {
            // Crossing the active bin moves volatility accumulator per
            // `dlmm-formulas.md:97-102` (distance factor 10,000 bps per bin).
            volatility =
                (volatility.saturating_add(BASIS_POINTS)).min(params.max_volatility_accumulator);
            active_id = active_id.saturating_add(direction);
        }
    }

    let out_fee = bps_fee(out_before, transfer_fee_out_bps)?;
    Ok(DlmmQuote {
        consumed_input_raw: consumed,
        amount_left_raw: remaining,
        input_transfer_fee_raw: input_fee,
        output_before_transfer_fee_raw: out_before,
        output_transfer_fee_raw: out_fee,
        output_after_transfer_fee_raw: out_before.saturating_sub(out_fee),
        total_fee_raw: total_pool_fee,
        total_fee_rate: total_rate,
        fee_split: split,
        bins_crossed: visited.len(),
        end_active_id: active_id,
        visited_bin_ids: visited,
        volatility_accumulator: volatility,
        evidence_label: EvidenceLabel::DerivedFormula,
    })
}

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
use crate::policy::EvidenceLabel;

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
    /// `collect_fee_mode`: classic 0 = InputOnly, 1 = OnlyY.
    /// The fee side is DIRECTION-dependent for OnlyY (fee taken in token
    /// Y: on input when Y is input, on output when Y is output) — see
    /// `fee_on_input_for`. Stored raw byte (0/1 validated at decode).
    pub collect_fee_mode: u8,
}

impl LbPairParams {
    /// Whether the trading fee is charged on the swap input for this
    /// direction (cp-amm/dlmm-sdk `LbPair::fee_on_input(swap_for_y)`):
    /// InputOnly(0) => always input; OnlyY(1) => input iff Y is the
    /// input token (`!swap_for_y`); unknown mode => input (SDK default
    /// on failed enum conversion).
    pub fn fee_on_input_for(&self, swap_for_y: bool) -> bool {
        match self.collect_fee_mode {
            1 => !swap_for_y,
            _ => true,
        }
    }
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

    /// Decay the volatility reference by elapsed time
    /// (`dlmm-formulas.md:103-111`): fresh inside `filter_period`,
    /// reduced by `reduction_factor` inside `decay_period`, else 0.
    fn elapsed_seconds(&self, now: i64) -> Result<u64, DlmmError> {
        let elapsed = now.checked_sub(self.last_update_timestamp).ok_or(DlmmError::Overflow)?;
        Ok(elapsed.max(0) as u64)
    }

    /// Decay volatility using checked arithmetic; malformed/extreme state rejects the quote.
    pub fn decayed_volatility_reference(&self, now: i64) -> Result<u128, DlmmError> {
        let elapsed = self.elapsed_seconds(now)?;
        if elapsed < u64::from(self.filter_period) {
            Ok(self.volatility_reference)
        } else if elapsed < u64::from(self.decay_period) {
            self.volatility_accumulator.checked_mul(self.reduction_factor)
                .ok_or(DlmmError::Overflow).map(|v| v / BASIS_POINTS)
        } else { Ok(0) }
    }

    /// Recompute the per-bin accumulator from the decayed reference and reference-bin distance.
    pub fn volatility_at(&self, now: i64, bin_id: i32) -> Result<u128, DlmmError> {
        let elapsed = self.elapsed_seconds(now)?;
        let ref_bin = if elapsed >= u64::from(self.filter_period) { self.active_id } else { self.index_reference };
        let distance = i64::from(ref_bin).abs_diff(i64::from(bin_id)) as u128;
        let distance_fee = distance.checked_mul(BASIS_POINTS).ok_or(DlmmError::Overflow)?;
        self.decayed_volatility_reference(now)?.checked_add(distance_fee)
            .ok_or(DlmmError::Overflow).map(|v| v.min(self.max_volatility_accumulator))
    }

    /// Updated accumulator at the snapshot's active bin.
    pub fn updated_volatility(&self, now: i64) -> Result<u128, DlmmError> {
        self.volatility_at(now, self.active_id)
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
    /// Remaining amount of the currently-processing limit-order cohort
    /// (Bin offset 128). Filled AFTER MM, BEFORE open orders.
    pub processed_order_remaining_amount: u128,
    /// `limit_order_ask_side` flag (Bin offset 140): ask-side orders fill
    /// on Y->X swaps, bid-side on X->Y swaps.
    pub limit_order_ask_side: bool,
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

fn mul_u128_to_u256(a: u128, b: u128) -> (u128, u128) {
    let a_lo = a & 0xffff_ffff_ffff_ffff;
    let a_hi = a >> 64;
    let b_lo = b & 0xffff_ffff_ffff_ffff;
    let b_hi = b >> 64;
    let p0 = a_lo * b_lo;
    let p1 = a_lo * b_hi;
    let p2 = a_hi * b_lo;
    let p3 = a_hi * b_hi;
    let mid = (p0 >> 64) + (p1 & 0xffff_ffff_ffff_ffff) + (p2 & 0xffff_ffff_ffff_ffff);
    let lo = (p0 & 0xffff_ffff_ffff_ffff) + ((mid & 0xffff_ffff_ffff_ffff) << 64);
    let hi = p3 + (p1 >> 64) + (p2 >> 64) + (mid >> 64);
    (hi, lo)
}

fn div_u256_by_u128(hi: u128, lo: u128, d: u128) -> Option<u128> {
    if d == 0 || hi >= d {
        return None;
    }
    let mut rem = hi;
    let mut q = 0u128;
    for i in (0..128).rev() {
        let bit = (lo >> i) & 1;
        let carry = rem >> 127;
        rem = (rem << 1) | bit;
        if carry != 0 || rem >= d {
            rem = rem.wrapping_sub(d);
            q |= 1u128 << i;
        }
    }
    Some(q)
}

/// `ceil(a * b / d)` overflow-safe in U256 (SDK `Rounding::Up` inverse
/// pricing for full-layer consumption).
fn mul_div_ceil_u128(a: u128, b: u128, d: u128) -> Option<u128> {
    if d == 0 {
        return None;
    }
    let (hi, lo) = mul_u128_to_u256(a, b);
    let (lo2, carry) = lo.overflowing_add(d - 1);
    let hi2 = hi.saturating_add(u128::from(carry));
    if carry && hi2 == hi {
        return None;
    }
    div_u256_by_u128(hi2, lo2, d)
}

fn bps_fee(amount: u128, terms: (u128, Option<u128>)) -> Result<u128, DlmmError> {
    crate::math::capped_t22_fee(amount, terms.0, terms.1).ok_or(DlmmError::Overflow)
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
    transfer_fee_in: (u128, Option<u128>),
    transfer_fee_out: (u128, Option<u128>),
) -> Result<DlmmQuote, DlmmError> {
    let fee_on_input = params.fee_on_input_for(swap_for_y);
    if !(1..=400).contains(&params.bin_step_bps) || params.protocol_share_bps > 2_500 {
        return Err(DlmmError::InvalidBinStep);
    }
    let max_bins = max_bins.min(MAX_QUOTE_BINS);
    let input_fee = bps_fee(amount_in_raw, transfer_fee_in)?;
    let mut remaining = amount_in_raw.checked_sub(input_fee).ok_or(DlmmError::Overflow)?;
    let mut volatility = params.updated_volatility(now)?;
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
        let Some(bin) = local_bins.get_mut(&bin_id) else {
            // Missing bin array = IncompleteState, NEVER zero liquidity.
            return Err(DlmmError::IncompleteState);
        };
        let mm_avail = if swap_for_y {
            bin.amount_y
        } else {
            bin.amount_x
        };
        let (open_amt, proc_amt) = if params.limit_order_mode
            && ((swap_for_y && !bin.limit_order_ask_side)
                || (!swap_for_y && bin.limit_order_ask_side))
        {
            (bin.open_order_amount, bin.processed_order_remaining_amount)
        } else {
            (0, 0)
        };
        let total_avail = mm_avail
            .checked_add(proc_amt)
            .and_then(|v| v.checked_add(open_amt))
            .ok_or(DlmmError::Overflow)?;
        if total_avail == 0 {
            // Empty bin: advance WITHOUT pricing it (on-chain traversal
            // skips empty bins without a price computation). The advance
            // itself fails closed on i32 boundary overflow.
            active_id = active_id.checked_add(direction).ok_or(DlmmError::Overflow)?;
            continue;
        }
        let price = bin_price_q64(bin_id, params.bin_step_bps).map_err(|_| DlmmError::ZeroPrice)?;
        if price == 0 {
            return Err(DlmmError::ZeroPrice);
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

        // SDK per-bin fee flow (commons swap_exact_in_quote_at_bin):
        // fee-on-input is first taken on the gross remaining at this bin;
        // fills consume the EXCLUDED amount layer by layer
        // (MM -> processed -> open); on exhaustion the fee is recomputed
        // on consumed excluded (gross-up). Fee-on-output is computed on
        // the bin's raw output (ceil, included style).
        let fee_full = if fee_on_input {
            dlmm_fee_amount(remaining, rate, true).map_err(|_| DlmmError::Overflow)?
        } else {
            0
        };
        let excl_start = remaining.checked_sub(fee_full).ok_or(DlmmError::Overflow)?;
        let mut layer_left = excl_start;
        let mut consumed_excl: u128 = 0;
        let mut out_raw: u128 = 0;
        let mut mm_consumed_excl: u128 = 0;
        let mut mm_out: u128 = 0;
        let mut proc_out: u128 = 0;
        let mut open_out: u128 = 0;
        for (layer_idx, cap) in [mm_avail, proc_amt, open_amt].into_iter().enumerate() {
            if layer_left == 0 || cap == 0 {
                continue;
            }
            let max_in = if swap_for_y {
                mul_div_ceil_u128(cap, 1u128 << 64, price)
            } else {
                mul_div_ceil_u128(cap, price, 1u128 << 64)
            }
            .ok_or(DlmmError::Overflow)?;
            let (used, out) = if layer_left >= max_in {
                (max_in, cap)
            } else {
                (
                    layer_left,
                    dlmm_swap_in_bin(layer_left, price, swap_for_y)
                        .map_err(|_| DlmmError::Overflow)?,
                )
            };
            consumed_excl = consumed_excl.checked_add(used).ok_or(DlmmError::Overflow)?;
            out_raw = out_raw.checked_add(out).ok_or(DlmmError::Overflow)?;
            layer_left -= used;
            match layer_idx {
                0 => {
                    mm_consumed_excl = used;
                    mm_out = out;
                }
                1 => proc_out = out,
                _ => open_out = out,
            }
        }
        if consumed_excl == 0 {
            active_id = active_id.checked_add(direction).ok_or(DlmmError::Overflow)?;
            continue;
        }
        let exhausted = layer_left > 0;
        let trading_fee = if fee_on_input {
            if exhausted {
                dlmm_fee_amount(consumed_excl, rate, false).map_err(|_| DlmmError::Overflow)?
            } else {
                fee_full
            }
        } else {
            dlmm_fee_amount(out_raw, rate, true).map_err(|_| DlmmError::Overflow)?
        };
        let gross_consumed = if fee_on_input {
            if exhausted {
                consumed_excl
                    .checked_add(trading_fee)
                    .ok_or(DlmmError::Overflow)?
            } else {
                remaining
            }
        } else {
            consumed_excl
        };
        let out_net = if fee_on_input {
            out_raw
        } else {
            out_raw
                .checked_sub(trading_fee)
                .ok_or(DlmmError::Overflow)?
        };
        let has_lo_out = out_raw > mm_out;
        let step_split = dlmm_fee_split(
            trading_fee,
            u128::from(params.protocol_share_bps),
            params.has_referral,
            mm_consumed_excl,
            consumed_excl,
            has_lo_out,
        )
        .map_err(|_| DlmmError::InvalidFeeParameters)?;
        split.mm_lp_fee = split.mm_lp_fee.checked_add(step_split.mm_lp_fee).ok_or(DlmmError::Overflow)?;
        split.limit_order_maker_fee = split.limit_order_maker_fee.checked_add(step_split.limit_order_maker_fee).ok_or(DlmmError::Overflow)?;
        split.protocol_treasury_fee = split.protocol_treasury_fee.checked_add(step_split.protocol_treasury_fee).ok_or(DlmmError::Overflow)?;
        split.host_fee = split.host_fee.checked_add(step_split.host_fee).ok_or(DlmmError::Overflow)?;

        // Update local bin balances (quote-scoped clone).
        if swap_for_y {
            bin.amount_x = bin.amount_x.checked_add(gross_consumed).ok_or(DlmmError::Overflow)?;
            bin.amount_y = bin.amount_y.checked_sub(mm_out).ok_or(DlmmError::Overflow)?;
        } else {
            bin.amount_y = bin.amount_y.checked_add(gross_consumed).ok_or(DlmmError::Overflow)?;
            bin.amount_x = bin.amount_x.checked_sub(mm_out).ok_or(DlmmError::Overflow)?;
        }
        bin.open_order_amount = bin.open_order_amount.checked_sub(open_out).ok_or(DlmmError::Overflow)?;
        bin.processed_order_remaining_amount = bin.processed_order_remaining_amount.checked_sub(proc_out).ok_or(DlmmError::Overflow)?;

        consumed = consumed.checked_add(gross_consumed).ok_or(DlmmError::Overflow)?;
        out_before = out_before.checked_add(out_net).ok_or(DlmmError::Overflow)?;
        total_pool_fee = total_pool_fee.checked_add(trading_fee).ok_or(DlmmError::Overflow)?;
        remaining = remaining
            .checked_sub(gross_consumed)
            .ok_or(DlmmError::Overflow)?;
        visited.push(bin_id);

        if remaining > 0 {
            active_id = active_id.checked_add(direction).ok_or(DlmmError::Overflow)?;
            // Program recomputes the accumulator from the DECAYED
            // reference and the new bin's distance to `index_reference`
            // on every crossing (`dlmm-formulas.md:97-102`) — walking
            // toward the reference decreases it.
            volatility = params.volatility_at(now, active_id)?;
        }
    }

    let out_fee = bps_fee(out_before, transfer_fee_out)?;
    Ok(DlmmQuote {
        consumed_input_raw: consumed,
        amount_left_raw: remaining,
        input_transfer_fee_raw: input_fee,
        output_before_transfer_fee_raw: out_before,
        output_transfer_fee_raw: out_fee,
        output_after_transfer_fee_raw: out_before.checked_sub(out_fee).ok_or(DlmmError::Overflow)?,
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


#[cfg(test)]
mod checked_arithmetic_tests {
    use super::*;

    fn params(active_id: i32) -> LbPairParams {
        LbPairParams {
            active_id,
            bin_step_bps: 1,
            base_factor: 0,
            base_fee_power_factor: 0,
            filter_period: 0,
            decay_period: 0,
            reduction_factor: 0,
            variable_fee_control: 0,
            max_volatility_accumulator: 0,
            volatility_accumulator: 0,
            volatility_reference: 0,
            index_reference: active_id,
            last_update_timestamp: 0,
            protocol_share_bps: 0,
            has_referral: false,
            limit_order_mode: false,
            collect_fee_mode: 0,
        }
    }

    #[test]
    fn bin_walk_index_overflow_fails_closed() {
        let active_id = i32::MAX;
        let bin = BinState {
            bin_id: active_id,
            amount_x: 0,
            amount_y: 0,
            liquidity_supply: 0,
            open_order_amount: 0,
            processed_order_remaining_amount: 0,
            limit_order_ask_side: false,
        };
        let bins = BTreeMap::from([(active_id, bin)]);
        assert_eq!(
            quote_exact_in(&params(active_id), &bins, 1, false, 0, 2, (0, None), (0, None)),
            Err(DlmmError::Overflow),
            "walking beyond i32::MAX must reject the quote, not saturate and revisit the terminal bin"
        );
    }
}


#[cfg(test)]
mod volatility_checked_tests {
    use super::*;

    fn sample() -> LbPairParams {
        LbPairParams { active_id: 0, bin_step_bps: 1, base_factor: 1, base_fee_power_factor: 0,
            filter_period: 10, decay_period: 20, reduction_factor: 10_000,
            variable_fee_control: 1, max_volatility_accumulator: u128::MAX,
            volatility_accumulator: 1, volatility_reference: 1, index_reference: 0,
            last_update_timestamp: 0, protocol_share_bps: 500, has_referral: false,
            limit_order_mode: false, collect_fee_mode: 0 }
    }

    #[test]
    fn volatility_decay_overflow_rejects_instead_of_wrapping() {
        let mut p = sample(); p.volatility_accumulator = u128::MAX; p.reduction_factor = 2;
        assert_eq!(p.decayed_volatility_reference(15), Err(DlmmError::Overflow));
    }

    #[test]
    fn volatility_distance_overflow_rejects() {
        let mut p = sample(); p.volatility_reference = u128::MAX; p.index_reference = 0;
        assert_eq!(p.volatility_at(0, i32::MAX), Err(DlmmError::Overflow));
    }

    #[test]
    fn negative_elapsed_time_is_clamped_to_zero() {
        let p = sample();
        assert_eq!(p.decayed_volatility_reference(-1), Ok(p.volatility_reference));
    }
}

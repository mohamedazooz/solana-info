//! Integer-only protocol math derived from captured Meteora/Kamino docs.
//!
//! No `f32`/`f64` anywhere. All quote outputs round down and required inputs
//! round up, favoring the pool (`OFFICIAL_DOCUMENTED`, `dlmm-formulas.md`).
//!
//! Version sensitivity: captures were retrieved 2026-12-10 while npm latest
//! packages on 2026-12-23 are newer. Production quotes MUST use the pinned
//! official SDK / Rust commons and differential-test on a same-slot snapshot.

use std::fmt;

use crate::policy::{ceil_div_u128, EvidenceLabel};

pub const FEE_DENOMINATOR: u128 = 1_000_000_000; // dlmm-formulas.md:30
pub const DLMM_MAX_FEE_RATE: u128 = 100_000_000; // dlmm-formulas.md:31 (10%)
pub const DLMM_PRO_MAX_FEE_NUMERATOR: u128 = 990_000_000; // dlmm-pro-what-is.md:135 (99%)
pub const HOST_FEE_BPS: u128 = 2_000; // dlmm-formulas.md:171
pub const LIMIT_ORDER_FEE_SHARE: u128 = 5_000; // dlmm-formulas.md:212
pub const PROTOCOL_SHARE_BPS_STANDARD: u128 = 1_000; // dlmm-formulas.md:156
pub const PROTOCOL_SHARE_BPS_LAUNCH: u128 = 2_000; // dlmm-formulas.md:157
pub const VARIABLE_FEE_DENOMINATOR: u128 = 100_000_000_000; // dlmm-formulas.md:86
pub const MAX_PRICE_EXPONENT: u32 = 10_000; // lab safety bound
pub const KAMINO_FLASH_FEE_SCALE: u128 = 1 << 60; // U68F60, audit:73-81
pub const Q64: u128 = 1 << 64;

/// Token-2022 transfer fee with epoch-selected terms:
/// `fee = min(ceil(amount * bps / 10_000), maximum_fee)`, 0 when
/// `bps == 0`. SOURCE_CODE_VERIFIED against spl-token-2022-interface
/// 3.1.1 `TransferFee::calculate_fee`. `None` max = uncapped (legacy
/// callers); `None` return = arithmetic overflow (fail closed).
pub fn capped_t22_fee(amount: u128, fee_bps: u128, max_fee_raw: Option<u128>) -> Option<u128> {
    if fee_bps == 0 {
        return Some(0);
    }
    let raw = ceil_div_u128(amount.checked_mul(fee_bps)?, 10_000);
    Some(match max_fee_raw {
        Some(cap) => raw.min(cap),
        None => raw,
    })
}

/// Gross amount that yields `net` after a Token-2022 transfer fee
/// (SDK `TransferFee::calculate_pre_fee_amount`): closed-form ceiling
/// inverse below the cap, constant `net + maximum_fee` once the cap
/// binds; 100% bps uses the maximum fee. `None` = unrepresentable.
pub fn t22_gross_up_amount(net: u128, fee_bps: u128, max_fee_raw: Option<u128>) -> Option<u128> {
    if fee_bps == 0 {
        return Some(net);
    }
    if fee_bps >= 10_000 {
        return max_fee_raw.and_then(|m| net.checked_add(m));
    }
    let raw = ceil_div_u128(net.checked_mul(10_000)?, 10_000 - fee_bps);
    match max_fee_raw {
        Some(cap) => {
            if raw.checked_sub(net)? >= cap {
                net.checked_add(cap)
            } else {
                Some(raw)
            }
        }
        None => Some(raw),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathError {
    Overflow,
    InvalidRange,
    DenominatorZero,
    FlashLoanDisabled,
    BorrowTooSmall,
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Overflow => "checked integer overflow",
            Self::InvalidRange => "parameter outside captured protocol range",
            Self::DenominatorZero => "denominator is zero",
            Self::FlashLoanDisabled => "Kamino flash loan disabled (u64::MAX sentinel)",
            Self::BorrowTooSmall => "flash fee >= principal (BorrowTooSmall)",
        };
        f.write_str(text)
    }
}

impl std::error::Error for MathError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeeSplit {
    pub mm_lp_fee: u128,
    pub limit_order_maker_fee: u128,
    pub protocol_treasury_fee: u128,
    pub host_fee: u128,
}

/// Evidence label for each formula group.
pub fn evidence_for(formula: &str) -> EvidenceLabel {
    match formula {
        "kamino_flash_fee" => EvidenceLabel::SourceCodeVerified,
        "dlmm_pro_sqrt_price" => EvidenceLabel::DerivedFormula,
        _ => EvidenceLabel::OfficialDocumented,
    }
}

/// Floor((1 + bin_step/10000)^bin_id * 2^64) via iterative Q64.64 fixed-point.
/// Source: `02-METEORA/dlmm-formulas.md:34-43`.
pub fn bin_price_q64(bin_id: i32, bin_step_bps: u32) -> Result<u128, MathError> {
    if bin_step_bps == 0 || bin_step_bps > 400 || bin_id.unsigned_abs() > MAX_PRICE_EXPONENT {
        return Err(MathError::InvalidRange);
    }
    let mut price = Q64;
    let steps = bin_id.unsigned_abs();
    for _ in 0..steps {
        price = if bin_id >= 0 {
            price
                .checked_mul(u128::from(10_000 + bin_step_bps))
                .ok_or(MathError::Overflow)?
                / 10_000
        } else {
            price.checked_mul(10_000).ok_or(MathError::Overflow)?
                / u128::from(10_000 + bin_step_bps)
        };
        if price == 0 {
            return Ok(0);
        }
    }
    Ok(price)
}

/// Exact-in output inside one fixed-price DLMM bin (floor rounding).
/// `swap_for_y=true` means X -> Y (`floor(in_X * P)`); else Y -> X (`floor(in_Y / P)`).
/// Source: `02-METEORA/dlmm-formulas.md:59-65`.
pub fn dlmm_swap_in_bin(
    amount_in: u128,
    price_q64: u128,
    swap_for_y: bool,
) -> Result<u128, MathError> {
    if price_q64 == 0 {
        return Err(MathError::DenominatorZero);
    }
    if swap_for_y {
        Ok(amount_in
            .checked_mul(price_q64)
            .ok_or(MathError::Overflow)?
            >> 64)
    } else {
        let scaled = amount_in.checked_shl(64).ok_or(MathError::Overflow)?;
        Ok(scaled / price_q64)
    }
}

/// `ceil(control * (volatility_accumulator * bin_step)^2 / 1e11)`.
/// Source: `02-METEORA/dlmm-formulas.md:84-96`.
pub fn dlmm_variable_fee_rate(
    volatility_accumulator: u128,
    bin_step_bps: u128,
    variable_fee_control: u128,
) -> Result<u128, MathError> {
    if variable_fee_control == 0 {
        return Ok(0);
    }
    let product = volatility_accumulator
        .checked_mul(bin_step_bps)
        .ok_or(MathError::Overflow)?;
    let square = product.checked_mul(product).ok_or(MathError::Overflow)?;
    let numerator = variable_fee_control
        .checked_mul(square)
        .ok_or(MathError::Overflow)?;
    Ok(ceil_div_u128(numerator, VARIABLE_FEE_DENOMINATOR))
}

/// `min(base_fee_rate + variable_fee_rate, MAX_FEE_RATE)` in 1e9 precision.
/// Source: `02-METEORA/dlmm-formulas.md:67-70`.
pub fn dlmm_total_fee_rate(
    base_fee_rate: u128,
    volatility_accumulator: u128,
    bin_step_bps: u128,
    variable_fee_control: u128,
    max_fee_rate: u128,
) -> Result<u128, MathError> {
    let variable =
        dlmm_variable_fee_rate(volatility_accumulator, bin_step_bps, variable_fee_control)?;
    Ok(base_fee_rate.saturating_add(variable).min(max_fee_rate))
}

/// Fee amount with explicit gross/net semantics.
/// `fee_included=true`: `ceil(amount_with_fee * rate / 1e9)`;
/// `fee_included=false`: `ceil(amount_excluding_fee * rate / (1e9 - rate))`.
/// Source: `02-METEORA/dlmm-formulas.md:113-135`.
pub fn dlmm_fee_amount(
    amount: u128,
    total_fee_rate: u128,
    fee_included: bool,
) -> Result<u128, MathError> {
    if total_fee_rate >= FEE_DENOMINATOR {
        return Err(MathError::InvalidRange);
    }
    let numerator = amount
        .checked_mul(total_fee_rate)
        .ok_or(MathError::Overflow)?;
    let denominator = if fee_included {
        FEE_DENOMINATOR
    } else {
        FEE_DENOMINATOR - total_fee_rate
    };
    Ok(ceil_div_u128(numerator, denominator))
}

/// Split trading fee into LP / limit-order maker / protocol treasury / host.
/// SDK semantics (dlmm-sdk commons `split_fee`): the MM share of the fee
/// is `ceil(trading_fee * mm_amount_in / total_amount_in)` over EXCLUDED
/// (post-input-fee) consumed amounts; the remainder is the limit-order
/// slice, of which the maker keeps `LIMIT_ORDER_FEE_SHARE` (50%) only
/// when a limit order actually filled (`has_limit_order_out`), else the
/// protocol takes it all. Host carve follows dlmm-formulas.md:137-259.
/// Source: `02-METEORA/dlmm-formulas.md:137-259` + dlmm-sdk commons quote.rs.
pub fn dlmm_fee_split(
    trading_fee: u128,
    protocol_share_bps: u128,
    has_referral: bool,
    mm_amount_in: u128,
    total_amount_in: u128,
    has_limit_order_out: bool,
) -> Result<FeeSplit, MathError> {
    if protocol_share_bps > 2_500 {
        return Err(MathError::InvalidRange);
    }
    if total_amount_in == 0 {
        // Nothing filled: protocol takes the whole fee (SDK split_fee).
        return Ok(FeeSplit {
            mm_lp_fee: 0,
            limit_order_maker_fee: 0,
            protocol_treasury_fee: trading_fee,
            host_fee: 0,
        });
    }
    let mm_fee = ceil_div_u128(
        trading_fee
            .checked_mul(mm_amount_in)
            .ok_or(MathError::Overflow)?,
        total_amount_in,
    );
    let lo_total = trading_fee - mm_fee;
    let lo_maker = if has_limit_order_out {
        lo_total * LIMIT_ORDER_FEE_SHARE / 10_000
    } else {
        0
    };
    let mm_protocol = mm_fee * protocol_share_bps / 10_000;
    let lo_protocol = lo_total - lo_maker;
    let lo_host_cap =
        ((lo_total * protocol_share_bps / 10_000) * HOST_FEE_BPS / 10_000).min(lo_protocol);
    let host = if has_referral {
        (mm_protocol * HOST_FEE_BPS / 10_000) + lo_host_cap
    } else {
        0
    };
    let protocol_treasury_fee = mm_protocol + lo_protocol - host;
    let mm_lp = mm_fee - mm_protocol;
    debug_assert_eq!(mm_lp + lo_maker + protocol_treasury_fee + host, trading_fee);
    Ok(FeeSplit {
        mm_lp_fee: mm_lp,
        limit_order_maker_fee: lo_maker,
        protocol_treasury_fee,
        host_fee: host,
    })
}

/// `floor(sqrt(1.0001^tick_id) * 2^64)` for DLMM Pro tick math.
/// Source: `02-METEORA/dlmm-pro-formulas.md:21-26`; derived lab helper.
/// Production quotes must use `dlmm-pro-commons` (43 passing LiteSVM tests).
pub fn dlmm_pro_sqrt_price_q64(tick_id: i32) -> Result<u128, MathError> {
    if tick_id.unsigned_abs() > MAX_PRICE_EXPONENT {
        return Err(MathError::InvalidRange);
    }
    // sqrt(1.0001) in Q64.64, derived by integer isqrt on a scaled radicand.
    const S: u128 = 10_000_000_000_000_000; // 1e16
    let radicand = (10_001u128 * S * S) / 10_000; // ~1.0001e32, fits u128
    let sqrt_base_q64 = (isqrt_u128(radicand) * Q64) / S;
    // Apply multiplicative deltas so intermediate products never reach 2^128.
    let delta_up = sqrt_base_q64 - Q64;
    let inv_sqrt_base_q64 = Q64 - (Q64 * delta_up) / sqrt_base_q64;
    let delta_down = Q64 - inv_sqrt_base_q64;

    let mut price = Q64;
    let steps = tick_id.unsigned_abs();
    for _ in 0..steps {
        price = if tick_id >= 0 {
            price + (price.checked_mul(delta_up).ok_or(MathError::Overflow)? / Q64)
        } else {
            price.saturating_sub(price.checked_mul(delta_down).ok_or(MathError::Overflow)? / Q64)
        };
        if price == 0 {
            return Ok(0);
        }
    }
    Ok(price)
}

fn isqrt_u128(value: u128) -> u128 {
    if value == 0 {
        return 0;
    }
    let mut x = 1u128 << ((129 - value.leading_zeros()) / 2);
    loop {
        let y = x / 2 + value / (2 * x);
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Mirror pinned KLend exclusive origination fee (U68F60, half-away-from-zero).
/// Source: `03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md:73-81`.
pub fn kamino_flash_loan_fee(
    principal_raw: u128,
    flash_loan_fee_sf: u64,
) -> Result<u128, MathError> {
    if flash_loan_fee_sf == u64::MAX {
        return Err(MathError::FlashLoanDisabled);
    }
    if principal_raw == 0 || flash_loan_fee_sf == 0 {
        return Ok(0);
    }
    let numerator = principal_raw
        .checked_mul(u128::from(flash_loan_fee_sf))
        .and_then(|v| v.checked_add(KAMINO_FLASH_FEE_SCALE / 2))
        .ok_or(MathError::Overflow)?;
    let fee = (numerator >> 60).max(1);
    if fee >= principal_raw {
        return Err(MathError::BorrowTooSmall);
    }
    Ok(fee)
}

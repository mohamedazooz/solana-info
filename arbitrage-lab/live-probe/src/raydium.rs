//! Exact-in integer quote math and instruction constants for Raydium CPMM and CLMM.
//! Grounded in `knowledge/raydium/products/{cpmm,clmm}/math.md` and `reference/program-addresses.md`.

#![allow(dead_code)]

pub const RAYDIUM_CPMM_PROGRAM: &str = "CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C";
pub const RAYDIUM_CLMM_PROGRAM: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";

pub const RAYDIUM_CPMM_SWAP_BASE_INPUT_DISC: [u8; 8] = [143, 190, 90, 218, 196, 30, 51, 222];
pub const RAYDIUM_CLMM_SWAP_V2_DISC: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];

pub const CPMM_FEE_RATE_DENOMINATOR: u128 = 1_000_000;
pub const CLMM_MAX_DYNAMIC_FEE_BPS: u128 = 1_000; // 10% clamp

/// Raydium CPMM net-vault state (subtract accrued protocol/fund/creator fees BEFORE quoting).
#[derive(Debug, Clone)]
pub struct CpmmNetState {
    pub raw_vault_in: u128,
    pub raw_vault_out: u128,
    pub pending_protocol_fee_in: u128,
    pub pending_fund_fee_in: u128,
    pub pending_creator_fee_in: u128,
    pub pending_protocol_fee_out: u128,
    pub pending_fund_fee_out: u128,
    pub pending_creator_fee_out: u128,
    pub trade_fee_rate: u128, // out of 1_000_000
    pub protocol_fee_rate: u128,
    pub fund_fee_rate: u128,
    pub token_in_t22_fee_bps: u128,
    pub token_out_t22_fee_bps: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpmmQuote {
    pub amount_in_gross: u128,
    pub transfer_fee_in: u128,
    pub trade_fee: u128,
    pub protocol_fee: u128,
    pub fund_fee: u128,
    pub amount_out_before_t22: u128,
    pub transfer_fee_out: u128,
    pub net_amount_out: u128,
}

fn ceil_div(num: u128, den: u128) -> Result<u128, String> {
    if den == 0 {
        return Err("division by zero".to_string());
    }
    Ok(num.div_ceil(den))
}

/// Exact integer Raydium CPMM `swap_base_input` quote using **net** vault balances.
/// - Token-2022 transfer fee is deducted BEFORE curve/trade fee on input, and AFTER curve output on output.
/// - `trade_fee` rounds UP; `protocol_fee` / `fund_fee` sub-splits round DOWN.
pub fn quote_cpmm_base_input(state: &CpmmNetState, amount_in: u128) -> Result<CpmmQuote, String> {
    if amount_in == 0 {
        return Ok(CpmmQuote {
            amount_in_gross: 0,
            transfer_fee_in: 0,
            trade_fee: 0,
            protocol_fee: 0,
            fund_fee: 0,
            amount_out_before_t22: 0,
            transfer_fee_out: 0,
            net_amount_out: 0,
        });
    }
    if state.trade_fee_rate >= CPMM_FEE_RATE_DENOMINATOR {
        return Err("CPMM trade fee rate >= 100%".to_string());
    }
    let net_in_reserve = state
        .raw_vault_in
        .saturating_sub(state.pending_protocol_fee_in)
        .saturating_sub(state.pending_fund_fee_in)
        .saturating_sub(state.pending_creator_fee_in);
    let net_out_reserve = state
        .raw_vault_out
        .saturating_sub(state.pending_protocol_fee_out)
        .saturating_sub(state.pending_fund_fee_out)
        .saturating_sub(state.pending_creator_fee_out);
    if net_in_reserve == 0 || net_out_reserve == 0 {
        return Err("CPMM zero net reserve".to_string());
    }

    let transfer_fee_in = if state.token_in_t22_fee_bps > 0 {
        ceil_div(amount_in.saturating_mul(state.token_in_t22_fee_bps), 10_000)?
    } else {
        0
    };
    let actual_in = amount_in.saturating_sub(transfer_fee_in);

    // trade_fee rounds UP
    let trade_fee = ceil_div(
        actual_in.saturating_mul(state.trade_fee_rate),
        CPMM_FEE_RATE_DENOMINATOR,
    )?;
    // sub-splits round DOWN
    let protocol_fee = trade_fee
        .saturating_mul(state.protocol_fee_rate)
        / CPMM_FEE_RATE_DENOMINATOR;
    let fund_fee = trade_fee
        .saturating_mul(state.fund_fee_rate)
        / CPMM_FEE_RATE_DENOMINATOR;

    let net_in = actual_in.saturating_sub(trade_fee);
    let denom = net_in_reserve
        .checked_add(net_in)
        .ok_or_else(|| "CPMM denom overflow".to_string())?;
    let amount_out_before_t22 = net_in
        .checked_mul(net_out_reserve)
        .ok_or_else(|| "CPMM numerator overflow".to_string())?
        / denom;

    let transfer_fee_out = if state.token_out_t22_fee_bps > 0 {
        ceil_div(
            amount_out_before_t22.saturating_mul(state.token_out_t22_fee_bps),
            10_000,
        )?
    } else {
        0
    };
    let net_amount_out = amount_out_before_t22.saturating_sub(transfer_fee_out);

    Ok(CpmmQuote {
        amount_in_gross: amount_in,
        transfer_fee_in,
        trade_fee,
        protocol_fee,
        fund_fee,
        amount_out_before_t22,
        transfer_fee_out,
        net_amount_out,
    })
}

/// Raydium CLMM parabolic dynamic fee surcharge (out of `1_000_000`):
/// `dynamic_fee_control * (vol_acc * tick_spacing)^2 / (100_000 * 10_000^2)`, clamped at 10%.
pub fn clmm_dynamic_fee_rate(
    dynamic_fee_control: u128,
    vol_acc: u128,
    tick_spacing: u128,
) -> u128 {
    if dynamic_fee_control == 0 || vol_acc == 0 || tick_spacing == 0 {
        return 0;
    }
    let prod = vol_acc.saturating_mul(tick_spacing);
    let sq = prod.saturating_mul(prod);
    let den: u128 = 100_000u128 * 10_000u128 * 10_000u128;
    let fee = dynamic_fee_control.saturating_mul(sq).div_ceil(den);
    let max_fee = (CPMM_FEE_RATE_DENOMINATOR * CLMM_MAX_DYNAMIC_FEE_BPS) / 10_000; // 100_000 (10%)
    fee.min(max_fee)
}

fn read_pubkey(data: &[u8], off: usize) -> Result<String, String> {
    let s = data.get(off..off + 32).ok_or_else(|| format!("oob pubkey @ {off}"))?;
    Ok(bs58::encode(s).into_string())
}

fn read_u8(data: &[u8], off: usize) -> Result<u8, String> {
    data.get(off).copied().ok_or_else(|| format!("oob u8 @ {off}"))
}

fn read_u16(data: &[u8], off: usize) -> Result<u16, String> {
    let s = data.get(off..off + 2).ok_or_else(|| format!("oob u16 @ {off}"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(data: &[u8], off: usize) -> Result<u32, String> {
    let s = data.get(off..off + 4).ok_or_else(|| format!("oob u32 @ {off}"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(data: &[u8], off: usize) -> Result<i32, String> {
    let s = data.get(off..off + 4).ok_or_else(|| format!("oob i32 @ {off}"))?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64(data: &[u8], off: usize) -> Result<u64, String> {
    let s = data.get(off..off + 8).ok_or_else(|| format!("oob u64 @ {off}"))?;
    let mut b = [0u8; 8];
    b.copy_from_slice(s);
    Ok(u64::from_le_bytes(b))
}

fn read_u128(data: &[u8], off: usize) -> Result<u128, String> {
    let s = data.get(off..off + 16).ok_or_else(|| format!("oob u128 @ {off}"))?;
    let mut b = [0u8; 16];
    b.copy_from_slice(s);
    Ok(u128::from_le_bytes(b))
}

/// Verified Raydium CLMM `PoolState` (from `knowledge/raydium/products/clmm/accounts.md` & `raydium-clmm`).
#[derive(Debug, Clone)]
pub struct DecodedRaydiumClmmPool {
    pub address: String,
    pub amm_config: String,
    pub token_mint_0: String,
    pub token_mint_1: String,
    pub token_vault_0: String,
    pub token_vault_1: String,
    pub observation_key: String,
    pub mint_decimals_0: u8,
    pub mint_decimals_1: u8,
    pub tick_spacing: u16,
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub tick_current: i32,
}

/// Decode Raydium CLMM `PoolState` using exact packed offsets (after 8-byte Anchor discriminator).
pub fn decode_raydium_clmm_pool(address: &str, data: &[u8]) -> Result<DecodedRaydiumClmmPool, String> {
    if data.len() < 273 {
        return Err(format!("CLMM PoolState too short: {} bytes", data.len()));
    }
    Ok(DecodedRaydiumClmmPool {
        address: address.to_string(),
        amm_config: read_pubkey(data, 9)?,
        token_mint_0: read_pubkey(data, 73)?,
        token_mint_1: read_pubkey(data, 105)?,
        token_vault_0: read_pubkey(data, 137)?,
        token_vault_1: read_pubkey(data, 169)?,
        observation_key: read_pubkey(data, 201)?,
        mint_decimals_0: read_u8(data, 233)?,
        mint_decimals_1: read_u8(data, 234)?,
        tick_spacing: read_u16(data, 235)?,
        liquidity: read_u128(data, 237)?,
        sqrt_price_x64: read_u128(data, 253)?,
        tick_current: read_i32(data, 269)?,
    })
}

/// Decode `trade_fee_rate` (out of `1_000_000`) from Raydium CLMM `AmmConfig`.
pub fn decode_raydium_clmm_trade_fee_rate(data: &[u8]) -> Result<u32, String> {
    if data.len() < 51 {
        return Err(format!("CLMM AmmConfig too short: {} bytes", data.len()));
    }
    read_u32(data, 47)
}

/// Exact integer single-step CLMM quote within the active tick range (using `PoolState.liquidity` & `sqrt_price_x64`).
/// Returns `(amount_out, fee_in_raw, fee_rate_1e9)`.
pub fn quote_clmm_active_range_exact_in(
    pool: &DecodedRaydiumClmmPool,
    trade_fee_rate_1e6: u32,
    amount_in: u128,
    zero_for_one: bool,
) -> Result<(u128, u128, u128), String> {
    if pool.liquidity == 0 || pool.sqrt_price_x64 == 0 {
        return Err("CLMM zero liquidity or sqrt_price_x64".to_string());
    }
    let fee_rate_1e6 = u128::from(trade_fee_rate_1e6);
    if fee_rate_1e6 >= CPMM_FEE_RATE_DENOMINATOR {
        return Err("CLMM fee rate >= 100%".to_string());
    }
    let fee_in = ceil_div(amount_in.saturating_mul(fee_rate_1e6), CPMM_FEE_RATE_DENOMINATOR)?;
    let net_in = amount_in.saturating_sub(fee_in);
    let fee_rate_1e9 = fee_rate_1e6.saturating_mul(1_000);
    if net_in == 0 {
        return Ok((0, fee_in, fee_rate_1e9));
    }
    let l = pool.liquidity;
    let sp = pool.sqrt_price_x64;
    let out = if zero_for_one {
        // 0 -> 1: next_sp = L * sp / (L + net_in * sp / 2^64), out = L * (sp - next_sp) / 2^64
        let delta_denom = crate::decode::mul_shift_r64_pub(net_in, sp)?;
        let denom = l.checked_add(delta_denom).ok_or("CLMM denom overflow")?;
        let next_sp = crate::decode::mul_div_u128_pub(l, sp, denom)?;
        if next_sp >= sp {
            0
        } else {
            crate::decode::mul_shift_r64_pub(l, sp - next_sp)?
        }
    } else {
        // 1 -> 0: next_sp = sp + net_in * 2^64 / L, out = L * (next_sp - sp) * 2^64 / (sp * next_sp)
        let delta_sp = crate::decode::shift_l64_div_pub(net_in, l)?;
        let next_sp = sp.checked_add(delta_sp).ok_or("CLMM next_sp overflow")?;
        if next_sp <= sp {
            0
        } else {
            let step1 = crate::decode::mul_div_u128_pub(l, next_sp - sp, sp)?;
            crate::decode::shift_l64_div_pub(step1, next_sp)?
        }
    };
    Ok((out, fee_in, fee_rate_1e9))
}

/// Verified Raydium CPMM `PoolState` prefix (from `knowledge/raydium/products/cpmm/accounts.md` & `raydium-cp-swap`).
#[derive(Debug, Clone)]
pub struct DecodedRaydiumCpmmPool {
    pub address: String,
    pub amm_config: String,
    pub token_0_vault: String,
    pub token_1_vault: String,
    pub token_0_mint: String,
    pub token_1_mint: String,
    pub protocol_fees_token_0: u64,
    pub protocol_fees_token_1: u64,
    pub fund_fees_token_0: u64,
    pub fund_fees_token_1: u64,
}

pub fn decode_raydium_cpmm_pool(address: &str, data: &[u8]) -> Result<DecodedRaydiumCpmmPool, String> {
    if data.len() < 373 {
        return Err(format!("CPMM PoolState too short: {} bytes", data.len()));
    }
    Ok(DecodedRaydiumCpmmPool {
        address: address.to_string(),
        amm_config: read_pubkey(data, 8)?,
        token_0_vault: read_pubkey(data, 72)?,
        token_1_vault: read_pubkey(data, 104)?,
        token_0_mint: read_pubkey(data, 168)?,
        token_1_mint: read_pubkey(data, 200)?,
        protocol_fees_token_0: read_u64(data, 341)?,
        protocol_fees_token_1: read_u64(data, 349)?,
        fund_fees_token_0: read_u64(data, 357)?,
        fund_fees_token_1: read_u64(data, 365)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpmm_uses_net_vault_balances_and_t22_fees_in_order() {
        let state = CpmmNetState {
            raw_vault_in: 1_010_000,
            raw_vault_out: 2_020_000,
            pending_protocol_fee_in: 5_000,
            pending_fund_fee_in: 3_000,
            pending_creator_fee_in: 2_000, // net_in_reserve = 1_000_000
            pending_protocol_fee_out: 10_000,
            pending_fund_fee_out: 5_000,
            pending_creator_fee_out: 5_000, // net_out_reserve = 2_000_000
            trade_fee_rate: 2_500,          // 25 bps
            protocol_fee_rate: 120_000,     // 12% of trade fee
            fund_fee_rate: 40_000,          // 4% of trade fee
            token_in_t22_fee_bps: 100,      // 1%
            token_out_t22_fee_bps: 50,      // 0.5%
        };
        let q = quote_cpmm_base_input(&state, 100_000).expect("cpmm quote");
        assert_eq!(q.transfer_fee_in, 1_000);
        // actual_in = 99_000, trade_fee = ceil(99_000 * 2500 / 1_000_000) = 248
        assert_eq!(q.trade_fee, 248);
        assert_eq!(q.protocol_fee, (248 * 120_000) / 1_000_000);
        assert_eq!(q.fund_fee, (248 * 40_000) / 1_000_000);
        assert!(q.net_amount_out < q.amount_out_before_t22);
        assert!(q.net_amount_out > 0);
    }

    #[test]
    fn clmm_dynamic_fee_is_parabolic_and_clamped_at_10_pct() {
        assert_eq!(clmm_dynamic_fee_rate(0, 1000, 10), 0);
        let low = clmm_dynamic_fee_rate(100_000, 10_000, 10);
        let high = clmm_dynamic_fee_rate(100_000, 20_000, 10);
        assert!(low >= 10);
        assert!(high >= low * 3); // parabolic (~4x)
        let clamped = clmm_dynamic_fee_rate(u128::MAX / 2, 100_000, 100);
        assert_eq!(clamped, 100_000); // 10% of 1_000_000
    }
}

//! Exact-in integer quote math and instruction constants for Raydium CPMM and CLMM.
//! Grounded in `knowledge/raydium/products/{cpmm,clmm}/math.md` and `reference/program-addresses.md`.

#![allow(dead_code)]

pub const RAYDIUM_CPMM_PROGRAM: &str = "CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C";
pub const RAYDIUM_CLMM_PROGRAM: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";
/// Raydium AMM v4 program (knowledge/raydium/reference/program-addresses.md).
pub const RAYDIUM_AMM_V4_PROGRAM: &str = "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8";

pub const RAYDIUM_CPMM_SWAP_BASE_INPUT_DISC: [u8; 8] = [143, 190, 90, 218, 196, 30, 51, 222];
pub const RAYDIUM_CLMM_SWAP_V2_DISC: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];

pub const CPMM_FEE_RATE_DENOMINATOR: u128 = 1_000_000;
pub const CLMM_MAX_DYNAMIC_FEE_BPS: u128 = 1_000; // 10% clamp

// NOTE (direction audit 2026-12-24): the duplicate CPMM quote that used
// to live here was REMOVED. Single source of truth is
// `arbitrage_lab::venues::quote_cpmm_base_input` (checked arithmetic,
// creator-fee side handling, Token-2022 caps). The deleted copy used
// saturating arithmetic and diverged silently — do not reintroduce it.

/// Raydium CLMM TickMath: exact Q64.64 sqrt(1.0001^tick), matching
/// raydium-clmm/programs/amm/src/libraries/tick_math.rs.
/// Kept separate from Meteora DLMM's bounded tick helper.
pub const RAYDIUM_MIN_TICK: i32 = -443_636;
pub const RAYDIUM_MAX_TICK: i32 = 443_636;
pub const RAYDIUM_MIN_SQRT_PRICE_X64: u128 = 4_295_048_016;
pub const RAYDIUM_MAX_SQRT_PRICE_X64: u128 = 79_226_673_521_066_979_257_578_248_091;

fn raydium_mul_shift_64(value: u128, factor: u64) -> Option<u128> {
    // factor is a Q64.64 multiplier whose high limb is zero. Split
    // value into limbs so the 192-bit product is evaluated exactly.
    let high = (value >> 64).checked_mul(u128::from(factor))?;
    let low = u128::from(value as u64).checked_mul(u128::from(factor))?;
    high.checked_add(low >> 64)
}

pub fn sqrt_price_x64_at_tick(tick: i32) -> Result<u128, String> {
    if !(RAYDIUM_MIN_TICK..=RAYDIUM_MAX_TICK).contains(&tick) {
        return Err(format!(
            "Raydium tick {tick} outside [{RAYDIUM_MIN_TICK}, {RAYDIUM_MAX_TICK}]"
        ));
    }
    const FACTORS: [u64; 19] = [
        0xfffc_b933_bd6f_b800,
        0xfff9_7272_373d_4000,
        0xfff2_e50f_5f65_7000,
        0xffe5_caca_7e10_f000,
        0xffcb_9843_d60f_7000,
        0xff97_3b41_fa98_e800,
        0xff2e_a164_66c9_b000,
        0xfe5d_ee04_6a9a_3800,
        0xfcbe_86c7_900b_b000,
        0xf987_a725_3ac6_5800,
        0xf339_2b08_22bb_6000,
        0xe715_9475_a2ca_f000,
        0xd097_f3bd_fd2f_2000,
        0xa9f7_4646_2d9f_8000,
        0x70d8_69a1_56f3_1c00,
        0x31be_135f_97ed_3200,
        0x09aa_508b_5b85_a500,
        0x005d_6af8_dedc_582c,
        0x0000_2216_e584_f5fa,
    ];
    let abs_tick = tick.unsigned_abs();
    let mut ratio = if abs_tick & 1 != 0 {
        u128::from(FACTORS[0])
    } else {
        1u128 << 64
    };
    for (bit, factor) in FACTORS.iter().enumerate().skip(1) {
        if abs_tick & (1u32 << bit) != 0 {
            ratio = raydium_mul_shift_64(ratio, *factor)
                .ok_or_else(|| format!("Raydium TickMath overflow at bit {bit}"))?;
        }
    }
    if tick > 0 {
        ratio = u128::MAX / ratio;
    }
    if !(RAYDIUM_MIN_SQRT_PRICE_X64..=RAYDIUM_MAX_SQRT_PRICE_X64).contains(&ratio) {
        return Err(format!(
            "Raydium sqrt price {ratio} outside protocol bounds"
        ));
    }
    Ok(ratio)
}

fn ceil_div(num: u128, den: u128) -> Result<u128, String> {
    if den == 0 {
        return Err("division by zero".to_string());
    }
    Ok(num.div_ceil(den))
}

/// Raydium CLMM parabolic dynamic fee surcharge (out of `1_000_000`):
/// `dynamic_fee_control * (vol_acc * tick_spacing)^2 / (100_000 * 10_000^2)`, clamped at 10%.
pub fn clmm_dynamic_fee_rate(dynamic_fee_control: u128, vol_acc: u128, tick_spacing: u128) -> u128 {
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
    let s = data
        .get(off..off + 32)
        .ok_or_else(|| format!("oob pubkey @ {off}"))?;
    Ok(bs58::encode(s).into_string())
}

fn read_u8(data: &[u8], off: usize) -> Result<u8, String> {
    data.get(off)
        .copied()
        .ok_or_else(|| format!("oob u8 @ {off}"))
}

fn read_u16(data: &[u8], off: usize) -> Result<u16, String> {
    let s = data
        .get(off..off + 2)
        .ok_or_else(|| format!("oob u16 @ {off}"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(data: &[u8], off: usize) -> Result<u32, String> {
    let s = data
        .get(off..off + 4)
        .ok_or_else(|| format!("oob u32 @ {off}"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(data: &[u8], off: usize) -> Result<i32, String> {
    let s = data
        .get(off..off + 4)
        .ok_or_else(|| format!("oob i32 @ {off}"))?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64(data: &[u8], off: usize) -> Result<u64, String> {
    let s = data
        .get(off..off + 8)
        .ok_or_else(|| format!("oob u64 @ {off}"))?;
    let mut b = [0u8; 8];
    b.copy_from_slice(s);
    Ok(u64::from_le_bytes(b))
}

fn read_u128(data: &[u8], off: usize) -> Result<u128, String> {
    let s = data
        .get(off..off + 16)
        .ok_or_else(|| format!("oob u128 @ {off}"))?;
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
    /// `CollectFeeOn` byte at PoolState offset 390 (with disc):
    /// 0=FromInput, 1=Token0Only, 2=Token1Only. 0 when account too short.
    pub fee_on: u8,
    /// Embedded `DynamicFeeInfo` at PoolState offset 1096 (with disc);
    /// `None` when the account is too short to contain it.
    pub dynamic_fee_info: Option<DecodedClmmDynamicFee>,
}

/// Embedded CLMM `DynamicFeeInfo` (80B): calibration (5 fields) + runtime
/// state (4 fields) + padding. Offset in PoolState (with 8B disc) = 1096,
/// derived by struct summation anchored on RewardInfo=169B
/// (knowledge/raydium/products/clmm/accounts.md + fees.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedClmmDynamicFee {
    pub filter_period: u16,
    pub decay_period: u16,
    pub reduction_factor: u16,
    pub dynamic_fee_control: u32,
    pub max_volatility_accumulator: u32,
    pub tick_spacing_index_reference: i32,
    pub volatility_reference: u32,
    pub volatility_accumulator: u32,
    pub last_update_timestamp: u64,
}

pub const CLMM_DYNAMIC_FEE_INFO_OFFSET: usize = 1096;

pub fn decode_clmm_dynamic_fee_info(data: &[u8]) -> Option<DecodedClmmDynamicFee> {
    let o = CLMM_DYNAMIC_FEE_INFO_OFFSET;
    if data.len() < o + 34 {
        return None;
    }
    Some(DecodedClmmDynamicFee {
        filter_period: read_u16(data, o).ok()?,
        decay_period: read_u16(data, o + 2).ok()?,
        reduction_factor: read_u16(data, o + 4).ok()?,
        dynamic_fee_control: read_u32(data, o + 6).ok()?,
        max_volatility_accumulator: read_u32(data, o + 10).ok()?,
        tick_spacing_index_reference: read_i32(data, o + 14).ok()?,
        volatility_reference: read_u32(data, o + 18).ok()?,
        volatility_accumulator: read_u32(data, o + 22).ok()?,
        last_update_timestamp: read_u64(data, o + 26).ok()?,
    })
}

/// Effective volatility accumulator at `now_ts` per the documented decay
/// rule (knowledge/raydium/products/clmm/math.md "Accumulator update"):
/// dt > decay => ref 0; filter < dt <= decay => acc*reduction/10000;
/// else previous reference. Then + |t_ref - floor(tick/spacing)| * 10000,
/// capped at max_volatility_accumulator.
pub fn clmm_effective_volatility(
    info: &DecodedClmmDynamicFee,
    tick_current: i32,
    tick_spacing: u16,
    now_ts: i64,
) -> u128 {
    if info.dynamic_fee_control == 0 {
        return 0;
    }
    let last_update_timestamp = match i64::try_from(info.last_update_timestamp) {
        Ok(timestamp) => timestamp,
        Err(_) => return u128::from(info.max_volatility_accumulator),
    };
    let dt = now_ts.saturating_sub(last_update_timestamp).max(0) as u64;
    if dt >= u64::from(info.decay_period) {
        // Program `update_reference` resets BOTH the volatility reference
        // and the tick-spacing reference (to the current spacing index)
        // once the decay window has passed, so the effective accumulator
        // at swap start is 0 — the stale stored index distance must not
        // be added back. (The live multi-tick walk applies the same reset
        // in the pure route's `dynamic_reference`.)
        return 0;
    }
    let spacing = i32::from(tick_spacing.max(1));
    let t_now = tick_current.div_euclid(spacing);
    let (vol_ref, reference_index) = if dt >= u64::from(info.filter_period) {
        (
            u128::from(info.volatility_accumulator) * u128::from(info.reduction_factor) / 10_000,
            t_now,
        )
    } else {
        (
            u128::from(info.volatility_reference),
            info.tick_spacing_index_reference,
        )
    };
    let dist = reference_index.abs_diff(t_now) as u128;
    vol_ref
        .saturating_add(dist.saturating_mul(10_000))
        .min(u128::from(info.max_volatility_accumulator))
}

/// Decode Raydium CLMM `PoolState` using exact packed offsets (after 8-byte Anchor discriminator).
pub fn decode_raydium_clmm_pool(
    address: &str,
    data: &[u8],
) -> Result<DecodedRaydiumClmmPool, String> {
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
        fee_on: data.get(390).copied().unwrap_or(0),
        dynamic_fee_info: decode_clmm_dynamic_fee_info(data),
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
    let fee_in = ceil_div(
        amount_in.saturating_mul(fee_rate_1e6),
        CPMM_FEE_RATE_DENOMINATOR,
    )?;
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
/// Layout (638B): disc@0, amm_config@8, pool_creator@40, token_0_vault@72,
/// token_1_vault@104, lp_mint@136, token_0_mint@168, token_1_mint@200,
/// token_0_program@232, token_1_program@264, observation_key@296,
/// auth_bump@328, status@329, ..., protocol_fees@341/349, fund_fees@357/365,
/// open_time@373, recent_epoch@381, creator_fee_on@389, enable_creator_fee@390,
/// creator_fees@397/405.
#[derive(Debug, Clone)]
pub struct DecodedRaydiumCpmmPool {
    pub address: String,
    pub amm_config: String,
    pub token_0_vault: String,
    pub token_1_vault: String,
    pub token_0_mint: String,
    pub token_1_mint: String,
    pub token_0_program: String,
    pub token_1_program: String,
    pub observation_key: String,
    pub protocol_fees_token_0: u64,
    pub protocol_fees_token_1: u64,
    pub fund_fees_token_0: u64,
    pub fund_fees_token_1: u64,
    pub creator_fees_token_0: u64,
    pub creator_fees_token_1: u64,
    /// 0=BothToken, 1=OnlyToken0, 2=OnlyToken1.
    pub creator_fee_on: u8,
    pub enable_creator_fee: bool,
}

pub fn decode_raydium_cpmm_pool(
    address: &str,
    data: &[u8],
) -> Result<DecodedRaydiumCpmmPool, String> {
    if data.len() < 413 {
        return Err(format!("CPMM PoolState too short: {} bytes", data.len()));
    }
    Ok(DecodedRaydiumCpmmPool {
        address: address.to_string(),
        amm_config: read_pubkey(data, 8)?,
        token_0_vault: read_pubkey(data, 72)?,
        token_1_vault: read_pubkey(data, 104)?,
        token_0_mint: read_pubkey(data, 168)?,
        token_1_mint: read_pubkey(data, 200)?,
        token_0_program: read_pubkey(data, 232)?,
        token_1_program: read_pubkey(data, 264)?,
        observation_key: read_pubkey(data, 296)?,
        protocol_fees_token_0: read_u64(data, 341)?,
        protocol_fees_token_1: read_u64(data, 349)?,
        fund_fees_token_0: read_u64(data, 357)?,
        fund_fees_token_1: read_u64(data, 365)?,
        creator_fees_token_0: read_u64(data, 397)?,
        creator_fees_token_1: read_u64(data, 405)?,
        creator_fee_on: read_u8(data, 389)?,
        enable_creator_fee: read_u8(data, 390)? != 0,
    })
}

/// Raydium AMM v4 `AmmInfo` fields needed for quoting (packed, no Anchor
/// discriminator; offsets derived by struct summation from
/// knowledge/raydium/products/amm-v4/accounts.md and EMPIRICALLY VERIFIED
/// 2026-12-24 against live pool 58oQChx4yWmvKdwLLZzBi4ChoCc2fqCUWBkwMihLYQo2
/// (len 752, swap_fee 25/10000, coin_mint=SOL@400, pc_mint=USDC@432)):
/// swap_fee_numerator@176, swap_fee_denominator@184 (Fees block after
/// 16 status u64s + min_separate/trade/pnl pairs),
/// need_take_pnl_coin@192, need_take_pnl_pc@200 (StateData start),
/// coin_vault@336, pc_vault@368, coin_vault_mint@400, pc_vault_mint@432.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedRaydiumAmmV4Pool {
    pub address: String,
    pub coin_vault: String,
    pub pc_vault: String,
    pub coin_mint: String,
    pub pc_mint: String,
    pub swap_fee_numerator: u64,
    pub swap_fee_denominator: u64,
    pub need_take_pnl_coin: u64,
    pub need_take_pnl_pc: u64,
    /// `AmmInfo.status` (u64 enum @0): swap allowed at 1 (Enable),
    /// 6 (SwapOnly), and 7 (EnableAfterOpenTime, once open_time reached).
    pub status: u64,
    /// `StateData.pool_open_time` (@224, unix seconds).
    pub pool_open_time: u64,
}

pub fn decode_raydium_amm_v4_pool(
    address: &str,
    data: &[u8],
) -> Result<DecodedRaydiumAmmV4Pool, String> {
    if data.len() < 464 {
        return Err(format!("AMM v4 AmmInfo too short: {} bytes", data.len()));
    }
    let coin_mint = read_pubkey(data, 400)?;
    let pc_mint = read_pubkey(data, 432)?;
    if coin_mint == "11111111111111111111111111111111"
        || pc_mint == "11111111111111111111111111111111"
        || coin_mint == pc_mint
    {
        return Err("AMM v4 AmmInfo mint sanity failed (offset drift?)".to_string());
    }
    Ok(DecodedRaydiumAmmV4Pool {
        address: address.to_string(),
        coin_vault: read_pubkey(data, 336)?,
        pc_vault: read_pubkey(data, 368)?,
        coin_mint,
        pc_mint,
        swap_fee_numerator: read_u64(data, 176)?,
        swap_fee_denominator: read_u64(data, 184)?,
        need_take_pnl_coin: read_u64(data, 192)?,
        need_take_pnl_pc: read_u64(data, 200)?,
        status: read_u64(data, 0)?,
        pool_open_time: read_u64(data, 224)?,
    })
}

/// PumpSwap (pump.fun AMM) program + fee program (official IDL pump_amm.json,
/// pump-fun/pump-public-docs, verified 2026-12-24).
pub const PUMP_SWAP_PROGRAM: &str = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA";
pub const PUMP_FEE_PROGRAM: &str = "pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ";
pub const PUMP_FUN_PROGRAM: &str = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P";
pub const PUMP_POOL_DISC: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const PUMP_GLOBAL_CONFIG_DISC: [u8; 8] = [149, 8, 156, 202, 160, 252, 176, 217];
pub const PUMP_FEE_CONFIG_DISC: [u8; 8] = [143, 52, 146, 187, 219, 123, 76, 155];

/// Decoded PumpSwap `Pool` account (287B packed after Anchor disc):
/// base_mint@43, quote_mint@75, pool_base_token_account@139,
/// pool_quote_token_account@171, coin_creator@211, creator_fee_bps@261.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPumpPool {
    pub address: String,
    pub creator: String,
    pub base_mint: String,
    pub quote_mint: String,
    pub pool_base_token_account: String,
    pub pool_quote_token_account: String,
    pub coin_creator: String,
    pub creator_fee_bps: u64,
    pub is_mayhem_mode: bool,
}

pub fn decode_pump_pool(address: &str, data: &[u8]) -> Result<DecodedPumpPool, String> {
    if data.len() < 287 {
        return Err(format!("PumpSwap Pool too short: {} bytes", data.len()));
    }
    if data[0..8] != PUMP_POOL_DISC {
        return Err("PumpSwap Pool discriminator mismatch".to_string());
    }
    let base_mint = read_pubkey(data, 43)?;
    let quote_mint = read_pubkey(data, 75)?;
    if base_mint == "11111111111111111111111111111111"
        || quote_mint == "11111111111111111111111111111111"
        || base_mint == quote_mint
    {
        return Err("PumpSwap Pool mint sanity failed".to_string());
    }
    Ok(DecodedPumpPool {
        address: address.to_string(),
        creator: read_pubkey(data, 11)?,
        base_mint,
        quote_mint,
        pool_base_token_account: read_pubkey(data, 139)?,
        pool_quote_token_account: read_pubkey(data, 171)?,
        coin_creator: read_pubkey(data, 211)?,
        creator_fee_bps: read_u64(data, 261)?,
        is_mayhem_mode: data[243] != 0,
    })
}

/// Decoded PumpSwap `GlobalConfig`: lp_fee@40, protocol_fee@48,
/// coin_creator_fee@313, protocol_fee_recipients[8]@57.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPumpGlobalConfig {
    pub lp_fee_bps: u64,
    pub protocol_fee_bps: u64,
    pub coin_creator_fee_bps: u64,
    pub protocol_fee_recipients: Vec<String>,
}

pub fn decode_pump_global_config(data: &[u8]) -> Result<DecodedPumpGlobalConfig, String> {
    if data.len() < 321 {
        return Err(format!(
            "PumpSwap GlobalConfig too short: {} bytes",
            data.len()
        ));
    }
    if data[0..8] != PUMP_GLOBAL_CONFIG_DISC {
        return Err("PumpSwap GlobalConfig discriminator mismatch".to_string());
    }
    let mut recipients = Vec::with_capacity(8);
    for i in 0..8 {
        recipients.push(read_pubkey(data, 57 + i * 32)?);
    }
    Ok(DecodedPumpGlobalConfig {
        lp_fee_bps: read_u64(data, 40)?,
        protocol_fee_bps: read_u64(data, 48)?,
        coin_creator_fee_bps: read_u64(data, 313)?,
        protocol_fee_recipients: recipients,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PumpFees {
    pub lp_fee_bps: u64,
    pub protocol_fee_bps: u64,
    pub creator_fee_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PumpFeeTier {
    pub market_cap_lamports_threshold: u128,
    pub fees: PumpFees,
}

/// Decoded fee-program `FeeConfig` (account under PUMP_FEE_PROGRAM):
/// bump@8, admin@9, flat_fees@41 (3x u64), fee_tiers vec@65
/// (u32 len, each: threshold u128 + 3x u64 fees = 40B).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPumpFeeConfig {
    pub flat_fees: PumpFees,
    pub fee_tiers: Vec<PumpFeeTier>,
}

fn read_pump_fees(data: &[u8], off: usize) -> Result<PumpFees, String> {
    Ok(PumpFees {
        lp_fee_bps: read_u64(data, off)?,
        protocol_fee_bps: read_u64(data, off + 8)?,
        creator_fee_bps: read_u64(data, off + 16)?,
    })
}

pub fn decode_pump_fee_config(data: &[u8]) -> Result<DecodedPumpFeeConfig, String> {
    if data.len() < 69 {
        return Err(format!(
            "PumpSwap FeeConfig too short: {} bytes",
            data.len()
        ));
    }
    if data[0..8] != PUMP_FEE_CONFIG_DISC {
        return Err("PumpSwap FeeConfig discriminator mismatch".to_string());
    }
    let flat_fees = read_pump_fees(data, 41)?;
    let tier_len = u32::from_le_bytes(
        data[65..69]
            .try_into()
            .map_err(|_| "fee_tiers len".to_string())?,
    ) as usize;
    let mut fee_tiers = Vec::with_capacity(tier_len.min(64));
    let mut off = 69usize;
    for _ in 0..tier_len {
        let end = off
            .checked_add(40)
            .ok_or_else(|| "fee tier overflow".to_string())?;
        if end > data.len() {
            return Err("PumpSwap FeeTier exceeds account data".to_string());
        }
        let threshold = u128::from_le_bytes(
            data[off..off + 16]
                .try_into()
                .map_err(|_| "fee tier threshold".to_string())?,
        );
        fee_tiers.push(PumpFeeTier {
            market_cap_lamports_threshold: threshold,
            fees: read_pump_fees(data, off + 16)?,
        });
        off = end;
    }
    Ok(DecodedPumpFeeConfig {
        flat_fees,
        fee_tiers,
    })
}

/// Mirror SDK `getFees`/`calculateFeeTier`: canonical pump pools
/// (creator == pool-authority PDA of the base mint) use market-cap tiers,
/// all other pools use flat fees. Market cap = quoteRes * baseSupply /
/// baseRes (floor), in quote-mint lamports.
pub fn pump_select_fees(
    fc: &DecodedPumpFeeConfig,
    is_pump_pool: bool,
    market_cap_lamports: u128,
) -> PumpFees {
    if !is_pump_pool || fc.fee_tiers.is_empty() {
        return fc.flat_fees;
    }
    let first = &fc.fee_tiers[0];
    if market_cap_lamports < first.market_cap_lamports_threshold {
        return first.fees;
    }
    for tier in fc.fee_tiers.iter().rev() {
        if market_cap_lamports >= tier.market_cap_lamports_threshold {
            return tier.fees;
        }
    }
    first.fees
}

fn pump_pda(seeds: &[&[u8]], program: &str) -> Option<String> {
    let prog = bs58::decode(program).into_vec().ok()?;
    if prog.len() != 32 {
        return None;
    }
    let mut prog_arr = [0u8; 32];
    prog_arr.copy_from_slice(&prog);
    crate::decode::find_program_address(seeds, &prog_arr)
        .ok()
        .map(|(pda, _)| bs58::encode(pda).into_string())
}

/// `pumpPoolAuthorityPda(baseMint)` = PDA ["pool-authority", baseMint]
/// under the pump.fun bonding-curve program (SDK pda.ts).
pub fn pump_pool_authority_pda(base_mint: &str) -> Option<String> {
    let mint = bs58::decode(base_mint).into_vec().ok()?;
    if mint.len() != 32 {
        return None;
    }
    pump_pda(&[b"pool-authority", &mint], PUMP_FUN_PROGRAM)
}

pub fn pump_global_config_pda() -> Option<String> {
    pump_pda(&[b"global_config"], PUMP_SWAP_PROGRAM)
}

pub fn pump_fee_config_pda() -> Option<String> {
    let amm = bs58::decode(PUMP_SWAP_PROGRAM).into_vec().ok()?;
    pump_pda(&[b"fee_config", &amm], PUMP_FEE_PROGRAM)
}

/// Orca Whirlpools program (orca-so/whirlpools generated types, verified
/// 2026-12-24). PURE SLICE ONLY: decode here is not wired into LivePool,
/// discovery, or tx building (see venues.rs OrcaWhirlpoolRoute docs).
pub const ORCA_WHIRLPOOL_PROGRAM: &str = "whirlKpTjcdePnAnSSy1PFX5fhNPB9SypGWBYMqGs";
pub const ORCA_WHIRLPOOL_DISC: [u8; 8] = [63, 149, 209, 12, 225, 128, 99, 9];
pub const ORCA_FIXED_TICK_ARRAY_DISC: [u8; 8] = [69, 97, 189, 190, 110, 7, 66, 187];
pub const ORCA_TICK_SIZE: usize = 113;
pub const ORCA_TICKS_PER_ARRAY: usize = 88;

/// Decoded Orca `Whirlpool` state (Borsh packed, generated layout):
/// tick_spacing u16@41, fee_rate u16@45 (millionths), liquidity u128@49,
/// sqrt_price u128@65, tick_current_index i32@81, token_mint_a@101,
/// token_vault_a@133, token_mint_b@181, token_vault_b@213.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedOrcaWhirlpool {
    pub address: String,
    pub tick_spacing: u16,
    pub fee_rate_millionths: u16,
    pub liquidity: u128,
    pub sqrt_price_x64: u128,
    pub tick_current_index: i32,
    pub token_mint_a: String,
    pub token_vault_a: String,
    pub token_mint_b: String,
    pub token_vault_b: String,
}

pub fn decode_orca_whirlpool(address: &str, data: &[u8]) -> Result<DecodedOrcaWhirlpool, String> {
    if data.len() < 261 {
        return Err(format!("Orca Whirlpool too short: {} bytes", data.len()));
    }
    if data[0..8] != ORCA_WHIRLPOOL_DISC {
        return Err("Orca Whirlpool discriminator mismatch".to_string());
    }
    let read_u128 = |off: usize| -> Result<u128, String> {
        data.get(off..off + 16)
            .map(|s| u128::from_le_bytes(s.try_into().expect("u128 slice")))
            .ok_or_else(|| format!("oob u128 @ {off}"))
    };
    let token_mint_a = read_pubkey(data, 101)?;
    let token_mint_b = read_pubkey(data, 181)?;
    if token_mint_a == "11111111111111111111111111111111"
        || token_mint_b == "11111111111111111111111111111111"
        || token_mint_a == token_mint_b
    {
        return Err("Orca Whirlpool mint sanity failed".to_string());
    }
    Ok(DecodedOrcaWhirlpool {
        address: address.to_string(),
        tick_spacing: read_u16(data, 41)?,
        fee_rate_millionths: read_u16(data, 45)?,
        liquidity: read_u128(49)?,
        sqrt_price_x64: read_u128(65)?,
        tick_current_index: i32::from_le_bytes(
            data[81..85]
                .try_into()
                .map_err(|_| "tick_current_index".to_string())?,
        ),
        token_mint_a,
        token_vault_a: read_pubkey(data, 133)?,
        token_mint_b,
        token_vault_b: read_pubkey(data, 213)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedOrcaTick {
    pub tick_index: i32,
    pub liquidity_net: i128,
    pub liquidity_gross: u128,
}

/// Decode an initialized subset of a FixedTickArray: disc@0,
/// start_tick_index i32@8, ticks[88]@12 (113B each: initialized bool@+0,
/// liquidity_net i128@+1, liquidity_gross u128@+17). Only ticks with
/// liquidity_gross > 0 or liquidity_net != 0 are returned (initialized).
pub fn decode_orca_fixed_tick_array(data: &[u8]) -> Result<(i32, Vec<DecodedOrcaTick>), String> {
    let expected_len = 12 + ORCA_TICKS_PER_ARRAY * ORCA_TICK_SIZE + 32;
    if data.len() < expected_len {
        return Err(format!(
            "Orca FixedTickArray too short: {} < {expected_len}",
            data.len()
        ));
    }
    if data[0..8] != ORCA_FIXED_TICK_ARRAY_DISC {
        return Err("Orca FixedTickArray discriminator mismatch".to_string());
    }
    let start = i32::from_le_bytes(
        data[8..12]
            .try_into()
            .map_err(|_| "start_tick_index".to_string())?,
    );
    let mut out = Vec::new();
    for i in 0..ORCA_TICKS_PER_ARRAY {
        let base = 12 + i * ORCA_TICK_SIZE;
        let net = i128::from_le_bytes(
            data[base + 1..base + 17]
                .try_into()
                .map_err(|_| "tick liquidity_net".to_string())?,
        );
        let gross = u128::from_le_bytes(
            data[base + 17..base + 33]
                .try_into()
                .map_err(|_| "tick liquidity_gross".to_string())?,
        );
        if gross > 0 || net != 0 {
            out.push(DecodedOrcaTick {
                tick_index: start + i as i32,
                liquidity_net: net,
                liquidity_gross: gross,
            });
        }
    }
    Ok((start, out))
}

/// Raydium CPMM `AmmConfig` (236B account): disc@0, bump@8,
/// disable_create_pool@9, index u16@10, trade_fee_rate u64@12,
/// protocol_fee_rate u64@20, fund_fee_rate u64@28, create_pool_fee u64@36,
/// protocol_owner@44, fund_owner@76, creator_fee_rate u64@108,
/// creator_fee_share_rate u64@116 (carved from former padding[0] 2026-09-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedCpmmAmmConfig {
    pub index: u16,
    pub disable_create_pool: bool,
    pub trade_fee_rate: u64,
    pub protocol_fee_rate: u64,
    pub fund_fee_rate: u64,
    pub creator_fee_rate: u64,
    pub creator_fee_share_rate: u64,
}

pub fn decode_cpmm_amm_config(data: &[u8]) -> Result<DecodedCpmmAmmConfig, String> {
    if data.len() < 124 {
        return Err(format!("CPMM AmmConfig too short: {} bytes", data.len()));
    }
    Ok(DecodedCpmmAmmConfig {
        index: read_u16(data, 10)?,
        disable_create_pool: read_u8(data, 9)? != 0,
        trade_fee_rate: read_u64(data, 12)?,
        protocol_fee_rate: read_u64(data, 20)?,
        fund_fee_rate: read_u64(data, 28)?,
        creator_fee_rate: read_u64(data, 108)?,
        creator_fee_share_rate: read_u64(data, 116)?,
    })
}

/// SPL/Token-2022 token-account raw amount (`amount` u64 LE at offset 64).
pub fn decode_token_account_amount(data: &[u8]) -> Result<u128, String> {
    Ok(u128::from(read_u64(data, 64)?))
}

fn read_i128(data: &[u8], off: usize) -> Result<i128, String> {
    let s = data
        .get(off..off + 16)
        .ok_or_else(|| format!("oob i128 @ {off}"))?;
    let mut b = [0u8; 16];
    b.copy_from_slice(s);
    Ok(i128::from_le_bytes(b))
}

/// One initialized tick inside a CLMM `TickArrayState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTickBoundary {
    pub tick_index: i32,
    pub liquidity_net: i128,
    pub liquidity_gross: u128,
    /// `orders_amount` (offset 124) — total limit-order input in cohort.
    pub orders_amount: u64,
    /// `part_filled_orders_remaining` (offset 132).
    pub part_filled_orders_remaining: u64,
}

pub const TICK_ARRAY_SIZE: usize = 60;
pub const TICK_STATE_BYTES: usize = 168;

/// Decode initialized tick boundaries from a `TickArrayState` account
/// (10240B): disc@0, pool_id@8, start_tick_index@40, ticks@44 (168B each:
/// tick@0 i32, liquidity_net@4 i128, liquidity_gross@20 u128).
pub fn decode_tick_array_boundaries(data: &[u8]) -> Result<Vec<DecodedTickBoundary>, String> {
    let need = 44 + TICK_ARRAY_SIZE * TICK_STATE_BYTES;
    if data.len() < need {
        return Err(format!(
            "CLMM TickArrayState too short: {} bytes",
            data.len()
        ));
    }
    let mut out = Vec::new();
    for j in 0..TICK_ARRAY_SIZE {
        let base = 44 + j * TICK_STATE_BYTES;
        let tick_index = read_i32(data, base)?;
        let liquidity_net = read_i128(data, base + 4)?;
        let liquidity_gross = read_u128(data, base + 20)?;
        let orders_amount = read_u64(data, base + 124)?;
        let part_filled_orders_remaining = read_u64(data, base + 132)?;
        if liquidity_gross != 0
            || liquidity_net != 0
            || orders_amount != 0
            || part_filled_orders_remaining != 0
        {
            out.push(DecodedTickBoundary {
                tick_index,
                liquidity_net,
                liquidity_gross,
                orders_amount,
                part_filled_orders_remaining,
            });
        }
    }
    Ok(out)
}

/// `start_tick_index` of the tick array containing `tick`:
/// `floor(tick / (60 * tick_spacing)) * (60 * tick_spacing)`.
pub fn tick_array_start_index(tick: i32, tick_spacing: u16) -> i32 {
    let span = 60i64 * i64::from(tick_spacing.max(1));
    let q = tick.div_euclid(span as i32);
    q.saturating_mul(span as i32)
}

/// TickArray PDA: seeds `["tick_array", pool_state, start_tick_index BE]`
/// under the Raydium CLMM program.
pub fn derive_tick_array_pda(pool_state: &str, start_tick_index: i32) -> Result<String, String> {
    let pool_bytes = bs58::decode(pool_state)
        .into_vec()
        .map_err(|e| format!("pool_state bs58: {e}"))?;
    if pool_bytes.len() != 32 {
        return Err("pool_state must decode to 32 bytes".to_string());
    }
    let prog_bytes = bs58::decode(RAYDIUM_CLMM_PROGRAM)
        .into_vec()
        .map_err(|e| format!("clmm program bs58: {e}"))?;
    let mut prog = [0u8; 32];
    prog.copy_from_slice(&prog_bytes);
    let (pda, _bump) = crate::decode::find_program_address(
        &[b"tick_array", &pool_bytes, &start_tick_index.to_be_bytes()],
        &prog,
    )?;
    Ok(bs58::encode(pda).into_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raydium_tick_math_matches_protocol_bounds_and_supports_live_negative_ticks() {
        assert_eq!(sqrt_price_x64_at_tick(0).expect("tick zero"), 1u128 << 64);
        assert_eq!(
            sqrt_price_x64_at_tick(RAYDIUM_MIN_TICK).expect("min tick"),
            RAYDIUM_MIN_SQRT_PRICE_X64
        );
        assert_eq!(
            sqrt_price_x64_at_tick(RAYDIUM_MAX_TICK).expect("max tick"),
            RAYDIUM_MAX_SQRT_PRICE_X64
        );
        let lower = sqrt_price_x64_at_tick(-27_938).expect("lower live tick");
        let current = sqrt_price_x64_at_tick(-27_937).expect("current live tick");
        let upper = sqrt_price_x64_at_tick(-27_936).expect("upper live tick");
        assert!(lower < current && current < upper);
        assert!(sqrt_price_x64_at_tick(RAYDIUM_MIN_TICK - 1).is_err());
        assert!(sqrt_price_x64_at_tick(RAYDIUM_MAX_TICK + 1).is_err());
    }

    #[test]
    fn cpmm_amm_config_offsets_decode() {
        let mut buf = vec![0u8; 236];
        buf[10..12].copy_from_slice(&7u16.to_le_bytes());
        buf[12..20].copy_from_slice(&2_500u64.to_le_bytes()); // trade
        buf[20..28].copy_from_slice(&300_000u64.to_le_bytes()); // protocol split
        buf[28..36].copy_from_slice(&100_000u64.to_le_bytes()); // fund split
        buf[108..116].copy_from_slice(&500u64.to_le_bytes()); // creator rate
        buf[116..124].copy_from_slice(&120_000u64.to_le_bytes()); // creator share
        let cfg = decode_cpmm_amm_config(&buf).expect("config");
        assert_eq!(cfg.index, 7);
        assert_eq!(cfg.trade_fee_rate, 2_500);
        assert_eq!(cfg.protocol_fee_rate, 300_000);
        assert_eq!(cfg.fund_fee_rate, 100_000);
        assert_eq!(cfg.creator_fee_rate, 500);
        assert_eq!(cfg.creator_fee_share_rate, 120_000);
        assert!(decode_cpmm_amm_config(&buf[..100]).is_err());
    }

    #[test]
    fn tick_array_boundaries_decode_and_pda_start_index() {
        let mut buf = vec![0u8; 10_240];
        // tick slot 3: tick=-60, net=+2_000_000, gross=2_000_000
        let base = 44 + 3 * 168;
        buf[base..base + 4].copy_from_slice(&(-60i32).to_le_bytes());
        buf[base + 4..base + 20].copy_from_slice(&2_000_000i128.to_le_bytes());
        buf[base + 20..base + 36].copy_from_slice(&2_000_000u128.to_le_bytes());
        // Limit-order-only tick slot 5 (no LP liquidity at all): orders
        // 700 in the fresh cohort + 300 remaining in the filling cohort.
        let base5 = 44 + 5 * 168;
        buf[base5..base5 + 4].copy_from_slice(&120i32.to_le_bytes());
        buf[base5 + 124..base5 + 132].copy_from_slice(&700u64.to_le_bytes());
        buf[base5 + 132..base5 + 140].copy_from_slice(&300u64.to_le_bytes());
        let ticks = decode_tick_array_boundaries(&buf).expect("ticks");
        assert_eq!(ticks.len(), 2, "LP tick + limit-order-only tick");
        assert_eq!(ticks[0].tick_index, -60);
        assert_eq!(ticks[0].liquidity_net, 2_000_000);
        assert_eq!(ticks[0].orders_amount, 0);
        assert_eq!(ticks[0].part_filled_orders_remaining, 0);
        assert_eq!(ticks[1].tick_index, 120);
        assert_eq!(ticks[1].orders_amount, 700);
        assert_eq!(ticks[1].part_filled_orders_remaining, 300);
        assert_eq!(tick_array_start_index(-61, 60), -3_600);
        assert_eq!(tick_array_start_index(0, 60), 0);
        assert_eq!(tick_array_start_index(3_601, 60), 3_600);
        let pda =
            derive_tick_array_pda("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK", 0).expect("pda");
        assert_eq!(pda.len(), 44);
    }

    #[test]
    fn clmm_dynamic_fee_info_offsets_and_effective_volatility() {
        let mut buf = vec![0u8; 1544];
        let o = CLMM_DYNAMIC_FEE_INFO_OFFSET;
        buf[o..o + 2].copy_from_slice(&60u16.to_le_bytes()); // filter
        buf[o + 2..o + 4].copy_from_slice(&3600u16.to_le_bytes()); // decay
        buf[o + 4..o + 6].copy_from_slice(&5000u16.to_le_bytes()); // reduction
        buf[o + 6..o + 10].copy_from_slice(&1000u32.to_le_bytes()); // control
        buf[o + 10..o + 14].copy_from_slice(&100_000u32.to_le_bytes()); // max vol
        buf[o + 14..o + 18].copy_from_slice(&10i32.to_le_bytes()); // t_ref
        buf[o + 18..o + 22].copy_from_slice(&20_000u32.to_le_bytes()); // vol_ref
        buf[o + 22..o + 26].copy_from_slice(&60_000u32.to_le_bytes()); // vol_acc
        buf[o + 26..o + 34].copy_from_slice(&1_000_000u64.to_le_bytes()); // ts
        let info = decode_clmm_dynamic_fee_info(&buf).expect("dynamic info");
        assert_eq!(info.filter_period, 60);
        assert_eq!(info.dynamic_fee_control, 1000);
        assert_eq!(info.tick_spacing_index_reference, 10);
        // Within filter window, tick moved 10 -> 12 spacing units:
        // vol = vol_ref(20000) + |10-12|*10000 = 40000.
        let v = clmm_effective_volatility(&info, 720, 60, 1_000_030);
        assert_eq!(v, 40_000);
        // At the filter boundary the accumulator is reduced and the spacing
        // reference resets to the current index (inclusive boundary).
        let at_filter = clmm_effective_volatility(&info, 720, 60, 1_000_000 + 60);
        assert_eq!(at_filter, 30_000);
        // At and beyond decay, update_reference resets volatility AND tick
        // reference to current, so effective volatility is 0.
        let v2 = clmm_effective_volatility(&info, 720, 60, 1_000_000 + 7200);
        assert_eq!(v2, 0);
        let at_decay = clmm_effective_volatility(&info, 720, 60, 1_000_000 + 3600);
        assert_eq!(at_decay, 0);
        // Between filter and decay, the reference remains at the current index.
        let v3 = clmm_effective_volatility(&info, 720, 60, 1_000_000 + 600);
        assert_eq!(v3, 30_000);
        assert!(decode_clmm_dynamic_fee_info(&buf[..100]).is_none());
    }

    #[test]
    fn amm_v4_offsets_decode_and_sanity() {
        let mut buf = vec![0u8; 752];
        buf[176..184].copy_from_slice(&25u64.to_le_bytes());
        buf[184..192].copy_from_slice(&10_000u64.to_le_bytes());
        buf[192..200].copy_from_slice(&111u64.to_le_bytes());
        buf[200..208].copy_from_slice(&222u64.to_le_bytes());
        let coin_vault = bs58::encode([7u8; 32]).into_string();
        let pc_vault = bs58::encode([8u8; 32]).into_string();
        let coin_mint = bs58::encode([9u8; 32]).into_string();
        let pc_mint = bs58::encode([10u8; 32]).into_string();
        for (off, s) in [
            (336usize, &coin_vault),
            (368, &pc_vault),
            (400, &coin_mint),
            (432, &pc_mint),
        ] {
            buf[off..off + 32].copy_from_slice(&bs58::decode(s).into_vec().expect("bs58"));
        }
        let pool = decode_raydium_amm_v4_pool("11111111111111111111111111111111", &buf)
            .expect("amm4 decode");
        assert_eq!(pool.swap_fee_numerator, 25);
        assert_eq!(pool.swap_fee_denominator, 10_000);
        assert_eq!(pool.need_take_pnl_coin, 111);
        assert_eq!(pool.coin_vault, coin_vault);
        assert_eq!(pool.pc_mint, pc_mint);
        assert!(decode_raydium_amm_v4_pool("x", &buf[..100]).is_err());
    }

    #[test]
    fn pump_swap_offsets_decode_and_fee_tier_selection() {
        // Pool (287B): disc + fields at IDL offsets.
        let mut buf = vec![0u8; 287];
        buf[0..8].copy_from_slice(&PUMP_POOL_DISC);
        let put = |buf: &mut [u8], off: usize, byte: u8| {
            buf[off..off + 32].copy_from_slice(&[byte; 32]);
        };
        put(&mut buf, 43, 1); // base_mint
        put(&mut buf, 75, 2); // quote_mint
        put(&mut buf, 139, 3);
        put(&mut buf, 171, 4);
        put(&mut buf, 211, 5);
        buf[261..269].copy_from_slice(&42u64.to_le_bytes());
        buf[243] = 1;
        let pool = decode_pump_pool("11111111111111111111111111111111", &buf).expect("pump pool");
        assert_eq!(pool.base_mint, bs58::encode([1u8; 32]).into_string());
        assert_eq!(pool.quote_mint, bs58::encode([2u8; 32]).into_string());
        assert_eq!(
            pool.pool_base_token_account,
            bs58::encode([3u8; 32]).into_string()
        );
        assert_eq!(pool.coin_creator, bs58::encode([5u8; 32]).into_string());
        assert_eq!(pool.creator_fee_bps, 42);
        assert!(pool.is_mayhem_mode);
        assert!(decode_pump_pool("x", &buf[..100]).is_err());
        // GlobalConfig: lp@40 proto@48 creator@313 recipients@57.
        let mut g = vec![0u8; 512];
        g[0..8].copy_from_slice(&PUMP_GLOBAL_CONFIG_DISC);
        g[40..48].copy_from_slice(&15u64.to_le_bytes());
        g[48..56].copy_from_slice(&10u64.to_le_bytes());
        g[313..321].copy_from_slice(&95u64.to_le_bytes());
        g[57..89].copy_from_slice(&[9u8; 32]);
        let gc = decode_pump_global_config(&g).expect("global config");
        assert_eq!(gc.lp_fee_bps, 15);
        assert_eq!(gc.protocol_fee_bps, 10);
        assert_eq!(gc.coin_creator_fee_bps, 95);
        assert_eq!(
            gc.protocol_fee_recipients[0],
            bs58::encode([9u8; 32]).into_string()
        );
        // FeeConfig: flat@41, tiers vec@65 (threshold u128 + 3xu64 each).
        let mut f = vec![0u8; 69 + 80];
        f[0..8].copy_from_slice(&PUMP_FEE_CONFIG_DISC);
        f[41..49].copy_from_slice(&20u64.to_le_bytes());
        f[49..57].copy_from_slice(&21u64.to_le_bytes());
        f[57..65].copy_from_slice(&22u64.to_le_bytes());
        f[65..69].copy_from_slice(&2u32.to_le_bytes());
        f[69..85].copy_from_slice(&1_000u128.to_le_bytes());
        f[85..93].copy_from_slice(&30u64.to_le_bytes());
        f[109..125].copy_from_slice(&5_000u128.to_le_bytes());
        f[125..133].copy_from_slice(&40u64.to_le_bytes());
        let fc = decode_pump_fee_config(&f).expect("fee config");
        assert_eq!(fc.flat_fees.lp_fee_bps, 20);
        assert_eq!(fc.fee_tiers.len(), 2);
        // Non-pump pools always flat; pump pools tier by market cap.
        assert_eq!(pump_select_fees(&fc, false, u128::MAX).lp_fee_bps, 20);
        assert_eq!(pump_select_fees(&fc, true, 500).lp_fee_bps, 30);
        assert_eq!(pump_select_fees(&fc, true, 1_000).lp_fee_bps, 30);
        assert_eq!(pump_select_fees(&fc, true, 6_000).lp_fee_bps, 40);
        assert!(decode_pump_fee_config(&f[..40]).is_err());
    }

    #[test]
    fn orca_whirlpool_and_tick_array_offsets_decode() {
        let mut buf = vec![0u8; 653];
        buf[0..8].copy_from_slice(&ORCA_WHIRLPOOL_DISC);
        buf[41..43].copy_from_slice(&60u16.to_le_bytes());
        buf[45..47].copy_from_slice(&3_000u16.to_le_bytes());
        buf[49..65].copy_from_slice(&123_456u128.to_le_bytes());
        buf[65..81].copy_from_slice(&((1u128 << 64) + 7).to_le_bytes());
        buf[81..85].copy_from_slice(&(-12i32).to_le_bytes());
        let mint_a = bs58::encode([1u8; 32]).into_string();
        let mint_b = bs58::encode([2u8; 32]).into_string();
        for (off, s) in [(101usize, &mint_a), (181, &mint_b)] {
            buf[off..off + 32].copy_from_slice(&bs58::decode(s).into_vec().expect("bs58"));
        }
        let w = decode_orca_whirlpool("11111111111111111111111111111111", &buf).expect("whirlpool");
        assert_eq!(w.tick_spacing, 60);
        assert_eq!(w.fee_rate_millionths, 3_000);
        assert_eq!(w.liquidity, 123_456);
        assert_eq!(w.sqrt_price_x64, (1u128 << 64) + 7);
        assert_eq!(w.tick_current_index, -12);
        assert_eq!(w.token_mint_a, mint_a);
        assert_eq!(w.token_mint_b, mint_b);
        assert!(decode_orca_whirlpool("x", &buf[..100]).is_err());
        // FixedTickArray: start@8, ticks@12 (113B: init@+0, net@+1 i128, gross@+17 u128).
        let mut ta = vec![0u8; 9988];
        ta[0..8].copy_from_slice(&ORCA_FIXED_TICK_ARRAY_DISC);
        ta[8..12].copy_from_slice(&(-264i32).to_le_bytes());
        let t1 = 12 + 3 * ORCA_TICK_SIZE;
        ta[t1] = 1;
        ta[t1 + 1..t1 + 17].copy_from_slice(&(-500i128).to_le_bytes());
        ta[t1 + 17..t1 + 33].copy_from_slice(&900u128.to_le_bytes());
        let (start, ticks) = decode_orca_fixed_tick_array(&ta).expect("tick array");
        assert_eq!(start, -264);
        assert_eq!(ticks.len(), 1);
        assert_eq!(ticks[0].tick_index, -261);
        assert_eq!(ticks[0].liquidity_net, -500);
        assert_eq!(ticks[0].liquidity_gross, 900);
        assert!(decode_orca_fixed_tick_array(&ta[..100]).is_err());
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

use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{BinState, LbPairParams, MAX_BIN_PER_ARRAY};
use arbitrage_lab::math::{dlmm_fee_amount, FEE_DENOMINATOR};
use curve25519_dalek::edwards::CompressedEdwardsY;
use sha2::{Digest, Sha256};

pub const DLMM_LB_PAIR_DISC: [u8; 8] = [33, 11, 49, 98, 181, 101, 177, 13];
pub const DLMM_BIN_ARRAY_DISC: [u8; 8] = [92, 142, 92, 220, 5, 148, 70, 181];
pub const DLMM_BIN_ARRAY_BITMAP_EXTENSION_DISC: [u8; 8] = [80, 111, 124, 113, 55, 237, 18, 5];
pub const DAMM_V2_POOL_DISC: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const TOKEN_2022_PROGRAM: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";
pub const SPL_TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

pub const SOL_MINT: &str = "So11111111111111111111111111111111111111112";
/// Canonical SPL mint used for WSOL flash borrowing and cycle closure.
pub const WSOL_MINT: &str = SOL_MINT;
pub const USDC_MINT: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
#[allow(dead_code)]
pub const KAMINO_MAIN_MARKET: &str = "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF";
pub const KAMINO_SOL_RESERVE_MAIN: &str = "d4A2prbA2whesmvHaL88BH6Ewn5N4bTSU2Ze8P6Bc4Q";

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DecodedLbPair {
    pub address: String,
    pub params: LbPairParams,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub reserve_x: String,
    pub reserve_y: String,
    pub oracle: String,
    pub status: u8,
    pub pair_type: u8,
    /// ActivationType: 0 = slot, 1 = Unix timestamp.
    pub activation_type: u8,
    /// Wallet permitted during the pre-activation window; read-only quotes
    /// never assume this probe is that wallet.
    pub pre_activation_swap_address: String,
    /// Zero means no activation point is configured.
    pub activation_point: u64,
    pub pre_activation_duration: u64,
    pub bin_array_bitmap: [u64; 16],
    /// Populated BinArray indexes decoded from the inline bitmap and, only
    /// when source/slot-consistent, its extension account.
    pub populated_bin_array_indices: Vec<i64>,
    pub bitmap_extension_loaded: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DecodedDammV2Pool {
    pub address: String,
    pub token_a_mint: String,
    pub token_b_mint: String,
    pub token_a_vault: String,
    pub token_b_vault: String,
    pub liquidity: u128,
    pub sqrt_min_price: u128,
    pub sqrt_max_price: u128,
    pub sqrt_price: u128,
    pub cliff_fee_numerator: u64,
    pub protocol_fee_percent: u8,
    pub dynamic_fee_initialized: bool,
    pub variable_fee_control: u32,
    pub max_volatility_accumulator: u32,
    pub bin_step: u16,
    pub filter_period: u16,
    pub decay_period: u16,
    pub reduction_factor: u16,
    pub last_update_timestamp: u64,
    pub volatility_accumulator: u128,
    pub volatility_reference: u128,
    pub pool_status: u8,
    pub collect_fee_mode: u8,
    /// Pool fee version @486: 0 => 50% cap, 1 => 99% cap (cp-amm constants).
    pub fee_version: u8,
    /// Activation point/type @472/@480 (0=slot, 1=timestamp).
    pub activation_point: u64,
    pub activation_type: u8,
    /// BaseFeeInfo mode byte @16 (within PoolFeesStruct@8 + data[8]):
    /// 0 TimeLinear, 1 TimeExponential, 2 RateLimiter, 3 MarketCapLinear,
    /// 4 MarketCapExponential.
    pub base_fee_mode: u8,
    pub base_reduction_factor: u64,
    pub period_frequency: u64,
    pub number_of_period: u16,
    pub sqrt_price_step_bps: u32,
    pub scheduler_expiration_duration: u32,
    /// DynamicFeeStruct runtime fields.
    pub bin_step_u128: u128,
    pub sqrt_price_reference: u128,
    /// PoolFeesStruct.init_sqrt_price @152 (market-cap scheduler).
    pub init_sqrt_price: u128,
    /// Epoch-selected Token-2022 terms `(bps, max_fee)` per mint.
    pub token_a_t22: (u128, u128),
    pub token_b_t22: (u128, u128),
    /// Whether `token_a_t22` was actually fetched from the mint account
    /// (owner-checked, epoch-selected) rather than left at the decode
    /// default `(0, u128::MAX)`. `false` at decode; the live builder sets
    /// it only when terms were obtained for BOTH mints, and the quote
    /// path fails closed when either flag is `false`.
    pub token_a_t22_fetched: bool,
    pub token_b_t22_fetched: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DecodedKaminoReserve {
    pub address: String,
    pub lending_market: String,
    pub mint_pubkey: String,
    pub supply_vault: String,
    pub fee_vault: String,
    pub token_program: String,
    pub available_amount: u64,
    pub mint_decimals: u8,
    pub flash_loan_fee_sf: u64,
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

fn read_i64(data: &[u8], off: usize) -> Result<i64, String> {
    let s = data
        .get(off..off + 8)
        .ok_or_else(|| format!("oob i64 @ {off}"))?;
    let mut b = [0u8; 8];
    b.copy_from_slice(s);
    Ok(i64::from_le_bytes(b))
}

fn read_u128(data: &[u8], off: usize) -> Result<u128, String> {
    let s = data
        .get(off..off + 16)
        .ok_or_else(|| format!("oob u128 @ {off}"))?;
    let mut b = [0u8; 16];
    b.copy_from_slice(s);
    Ok(u128::from_le_bytes(b))
}

fn read_pubkey(data: &[u8], off: usize) -> Result<String, String> {
    let s = data
        .get(off..off + 32)
        .ok_or_else(|| format!("oob pubkey @ {off}"))?;
    Ok(bs58::encode(s).into_string())
}

pub fn decode_lb_pair(address: &str, data: &[u8]) -> Result<DecodedLbPair, String> {
    if data.len() < 884 {
        return Err(format!("LbPair too short: {} bytes", data.len()));
    }
    if data[0..8] != DLMM_LB_PAIR_DISC {
        return Err(format!("LbPair discriminator mismatch for {address}"));
    }
    let base_factor = u128::from(read_u16(data, 8)?);
    let filter_period = u32::from(read_u16(data, 10)?);
    let decay_period = u32::from(read_u16(data, 12)?);
    let reduction_factor = u128::from(read_u16(data, 14)?);
    let variable_fee_control = u128::from(read_u32(data, 16)?);
    let max_volatility_accumulator = u128::from(read_u32(data, 20)?);
    let protocol_share_bps = read_u16(data, 32)?;
    let base_fee_power_factor = read_u8(data, 34)?;
    let function_type = read_u8(data, 35)?;
    let collect_fee_mode = read_u8(data, 36)?;

    let volatility_accumulator = u128::from(read_u32(data, 40)?);
    let volatility_reference = u128::from(read_u32(data, 44)?);
    let index_reference = read_i32(data, 48)?;
    let last_update_timestamp = read_i64(data, 56)?;

    let pair_type = read_u8(data, 75)?;
    let active_id = read_i32(data, 76)?;
    let bin_step_bps = u32::from(read_u16(data, 80)?);
    let status = read_u8(data, 82)?;
    let activation_type = read_u8(data, 86)?;
    let token_x_mint = read_pubkey(data, 88)?;
    let token_y_mint = read_pubkey(data, 120)?;
    let reserve_x = read_pubkey(data, 152)?;
    let reserve_y = read_pubkey(data, 184)?;
    let oracle = read_pubkey(data, 552)?;
    // These offsets are from the checked-in Meteora LbPair IDL:
    // pre_activation_swap_address @752, activation_point @816,
    // pre_activation_duration @824 (all offsets include the 8-byte Anchor disc).
    let pre_activation_swap_address = read_pubkey(data, 752)?;
    let activation_point = read_u64(data, 816)?;
    let pre_activation_duration = read_u64(data, 824)?;

    let mut bitmap = [0u64; 16];
    for (i, slot) in bitmap.iter_mut().enumerate() {
        *slot = read_u64(data, 584 + i * 8)?;
    }
    let mut populated_bin_array_indices = Vec::new();
    for (word_index, word) in bitmap.iter().copied().enumerate() {
        let mut remaining = word;
        while remaining != 0 {
            let bit = remaining.trailing_zeros() as usize;
            populated_bin_array_indices.push((word_index * 64 + bit) as i64 - 512);
            remaining &= remaining - 1;
        }
    }

    Ok(DecodedLbPair {
        address: address.to_string(),
        params: LbPairParams {
            active_id,
            bin_step_bps,
            base_factor,
            base_fee_power_factor,
            filter_period,
            decay_period,
            reduction_factor,
            variable_fee_control,
            max_volatility_accumulator,
            volatility_accumulator,
            volatility_reference,
            index_reference,
            last_update_timestamp,
            protocol_share_bps,
            has_referral: false,
            limit_order_mode: function_type == 2,
            // collect_fee_mode: 0 = InputOnly (default); 1 = OnlyY
            // (direction-dependent fee side via `fee_on_input_for`).
            collect_fee_mode,
        },
        token_x_mint,
        token_y_mint,
        reserve_x,
        reserve_y,
        oracle,
        status,
        pair_type,
        activation_type,
        pre_activation_swap_address,
        activation_point,
        pre_activation_duration,
        bin_array_bitmap: bitmap,
        populated_bin_array_indices,
        bitmap_extension_loaded: false,
    })
}

pub fn decode_bin_array(
    data: &[u8],
    out_bins: &mut BTreeMap<i32, BinState>,
    out_prices: &mut BTreeMap<i32, u128>,
) -> Result<i64, String> {
    if data.len() < 56 + 70 * 144 {
        return Err(format!("BinArray too short: {} bytes", data.len()));
    }
    if data[0..8] != DLMM_BIN_ARRAY_DISC {
        return Err("BinArray discriminator mismatch".to_string());
    }
    // Current account layout: discriminator, index, version (u8 + 7 pad),
    // lb_pair, then 70 Bin structs. New arrays use V2.
    let version = read_u8(data, 16)?;
    if version > 2 {
        return Err(format!("unsupported BinArray layout version: {version}"));
    }
    let array_index = read_i64(data, 8)?;
    let base_bin_raw = array_index
        .checked_mul(MAX_BIN_PER_ARRAY)
        .ok_or_else(|| "BinArray base bin overflow".to_string())?;
    let base_bin_id = i32::try_from(base_bin_raw)
        .map_err(|_| "BinArray base bin is outside i32 range".to_string())?;
    for i in 0..70usize {
        let off = 56 + i * 144;
        let amount_x = u128::from(read_u64(data, off)?);
        let amount_y = u128::from(read_u64(data, off + 8)?);
        let price_q64 = read_u128(data, off + 16)?;
        let liquidity_supply = read_u128(data, off + 32)?;
        let open_order_amount = u128::from(read_u64(data, off + 112)?);
        let processed_order_remaining_amount = u128::from(read_u64(data, off + 128)?);
        let limit_order_ask_side = read_u8(data, off + 140)? != 0;
        let bin_id = base_bin_id
            .checked_add(i as i32)
            .ok_or_else(|| "BinArray bin id overflow".to_string())?;
        out_bins.insert(
            bin_id,
            BinState {
                bin_id,
                amount_x,
                amount_y,
                liquidity_supply,
                open_order_amount,
                processed_order_remaining_amount,
                limit_order_ask_side,
            },
        );
        if price_q64 > 0 {
            out_prices.insert(bin_id, price_q64);
        }
    }
    Ok(array_index)
}

/// Decode a BinArray only when it is owned by the expected DLMM pair.
/// Decode into temporary maps first so a malformed/wrong-parent account can
/// never partially mutate a live pool's quote-eligible liquidity cache.
pub fn decode_bin_array_for_pair(
    expected_lb_pair: &str,
    data: &[u8],
    out_bins: &mut BTreeMap<i32, BinState>,
    out_prices: &mut BTreeMap<i32, u128>,
) -> Result<i64, String> {
    if data.len() < 56 + 70 * 144 {
        return Err(format!("BinArray too short: {} bytes", data.len()));
    }
    if data.get(0..8) != Some(DLMM_BIN_ARRAY_DISC.as_slice()) {
        return Err("BinArray discriminator mismatch".to_string());
    }
    // The version byte and its seven-byte alignment padding occupy 16..24.
    let actual_lb_pair = read_pubkey(data, 24)?;
    if actual_lb_pair != expected_lb_pair {
        return Err(format!(
            "BinArray parent mismatch: expected {expected_lb_pair}, got {actual_lb_pair}"
        ));
    }

    let mut decoded_bins = BTreeMap::new();
    let mut decoded_prices = BTreeMap::new();
    let array_index = decode_bin_array(data, &mut decoded_bins, &mut decoded_prices)?;
    out_bins.extend(decoded_bins);
    out_prices.extend(decoded_prices);
    Ok(array_index)
}

pub fn decode_damm_v2_pool(address: &str, data: &[u8]) -> Result<DecodedDammV2Pool, String> {
    if data.len() < 490 {
        return Err(format!("DAMM v2 Pool too short: {} bytes", data.len()));
    }
    if data[0..8] != DAMM_V2_POOL_DISC {
        return Err(format!("DAMM v2 Pool discriminator mismatch for {address}"));
    }
    let cliff_fee_numerator = read_u64(data, 8)?;
    let protocol_fee_percent = read_u8(data, 48)?;
    let dynamic_fee_initialized = read_u8(data, 56)? != 0;
    let max_volatility_accumulator = read_u32(data, 64)?;
    let variable_fee_control = read_u32(data, 68)?;
    let bin_step = read_u16(data, 72)?;
    let filter_period = read_u16(data, 74)?;
    let decay_period = read_u16(data, 76)?;
    let reduction_factor = read_u16(data, 78)?;
    let last_update_timestamp = read_u64(data, 80)?;
    let volatility_accumulator = read_u128(data, 120)?;
    let volatility_reference = read_u128(data, 136)?;

    let token_a_mint = read_pubkey(data, 168)?;
    let token_b_mint = read_pubkey(data, 200)?;
    let token_a_vault = read_pubkey(data, 232)?;
    let token_b_vault = read_pubkey(data, 264)?;
    let liquidity = read_u128(data, 360)?;
    let sqrt_min_price = read_u128(data, 424)?;
    let sqrt_max_price = read_u128(data, 440)?;
    let sqrt_price = read_u128(data, 456)?;
    let pool_status = read_u8(data, 481)?;
    let collect_fee_mode = read_u8(data, 484)?;
    let fee_version = read_u8(data, 486)?;
    let activation_point = read_u64(data, 472)?;
    let activation_type = read_u8(data, 480)?;
    let base_fee_mode = read_u8(data, 16)?;
    // Pod scheduler layouts share cliff@8/mode@16/number_of_period@22;
    // fields after that differ per mode (all within BaseFeeInfo 32B):
    // time: period_frequency u64@24, reduction u64@32;
    // marketcap: sqrt_price_step_bps u32@24, expiration u32@28, reduction u64@32.
    let number_of_period = read_u16(data, 22)?;
    let period_frequency = read_u64(data, 24)?;
    let sqrt_price_step_bps = read_u32(data, 24)?;
    let scheduler_expiration_duration = read_u32(data, 28)?;
    let base_reduction_factor = read_u64(data, 32)?;
    let bin_step_u128 = read_u128(data, 88)?;
    let sqrt_price_reference = read_u128(data, 104)?;
    let init_sqrt_price = read_u128(data, 152)?;

    Ok(DecodedDammV2Pool {
        address: address.to_string(),
        token_a_mint,
        token_b_mint,
        token_a_vault,
        token_b_vault,
        liquidity,
        sqrt_min_price,
        sqrt_max_price,
        sqrt_price,
        cliff_fee_numerator,
        protocol_fee_percent,
        dynamic_fee_initialized,
        variable_fee_control,
        max_volatility_accumulator,
        bin_step,
        filter_period,
        decay_period,
        reduction_factor,
        last_update_timestamp,
        volatility_accumulator,
        volatility_reference,
        pool_status,
        collect_fee_mode,
        fee_version,
        activation_point,
        activation_type,
        base_fee_mode,
        base_reduction_factor,
        period_frequency,
        number_of_period,
        sqrt_price_step_bps,
        scheduler_expiration_duration,
        bin_step_u128,
        sqrt_price_reference,
        init_sqrt_price,
        token_a_t22: (0, u128::MAX),
        token_b_t22: (0, u128::MAX),
        token_a_t22_fetched: false,
        token_b_t22_fetched: false,
    })
}

pub fn decode_kamino_reserve(address: &str, data: &[u8]) -> Result<DecodedKaminoReserve, String> {
    if data.len() < 4912 {
        return Err(format!("Kamino Reserve too short: {} bytes", data.len()));
    }
    let lending_market = read_pubkey(data, 32)?;
    let mint_pubkey = read_pubkey(data, 128)?;
    let supply_vault = read_pubkey(data, 160)?;
    let fee_vault = read_pubkey(data, 192)?;
    let available_amount = read_u64(data, 224)?;
    let mint_decimals_raw = read_u64(data, 272)?;
    if mint_decimals_raw > 18 {
        return Err(format!(
            "Kamino Reserve mint_decimals {mint_decimals_raw} out of range (max 18)"
        ));
    }
    let mint_decimals = mint_decimals_raw as u8;
    let token_program = read_pubkey(data, 408)?;
    // The lab borrows only WSOL, whose Kamino reserve settles through the
    // classic SPL token program. A WSOL-mint reserve naming any other
    // token program is not the deployed reserve this lab verified against:
    // fail closed instead of threading an unverified program into quotes
    // and unsigned transaction builds.
    if mint_pubkey == WSOL_MINT && token_program != SPL_TOKEN_PROGRAM {
        return Err(format!(
            "Kamino WSOL reserve token_program {token_program} is not the classic SPL token program"
        ));
    }
    let flash_loan_fee_sf = read_u64(data, 4904)?;

    Ok(DecodedKaminoReserve {
        address: address.to_string(),
        lending_market,
        mint_pubkey,
        supply_vault,
        fee_vault,
        token_program,
        available_amount,
        mint_decimals,
        flash_loan_fee_sf,
    })
}

/// Pure integer DAMM v2 concentrated-liquidity exact-in quote.
/// `a_to_b = true`: token A in -> token B out.
///
/// Scaling (verified against DAMM v2 IDL field order + on-chain vault
/// balances, 2026-12-24): the stored sqrt price `S` is a RAW integer, not
/// Q64.64. Reserve identities (Solana-DeFi-Knowledge
/// `02-METEORA/damm-v2-formulas.md:134-143`): token A amount is `L / S`
/// (bounded by `L / Smax`), token B amount is `L * S / 2^128` (bounded by
/// `L * Smin / 2^128`). Hence, with `S'` the post-swap sqrt price:
/// - A->B: `S' = L*S / (L + net_in*S)` clamped to `[Smin, S]`;
///   `out_b = L * (S - S') / 2^128`.
/// - B->A: `S' = S + net_in * 2^128 / L` clamped to `[S, Smax]`;
///   `out_a = L * (1/S - 1/S') = L*(S'-S) / (S*S')`.
///
/// The previous Q64.64-style `/2^64` shifts overstated DAMM outputs by
/// ~2^64 (constant saturated output regardless of input size).
pub fn quote_damm_v2_exact_in(
    pool: &DecodedDammV2Pool,
    amount_in: u128,
    a_to_b: bool,
    now_ts: i64,
) -> Result<(u128, u128, u128), String> {
    if pool.liquidity == 0 || pool.sqrt_price == 0 {
        return Err("DAMM v2 zero liquidity or sqrt_price".to_string());
    }
    // Fail closed: a freshly decoded pool carries default (0, MAX)
    // transfer-fee terms that were never fetched from the mint accounts.
    // Quoting gross would understate Token-2022 fees, so refuse until the
    // live builder has populated epoch-selected terms for both mints.
    if !pool.token_a_t22_fetched || !pool.token_b_t22_fetched {
        return Err(format!(
            "DAMM v2 pool {} Token-2022 transfer-fee terms not fetched (a_fetched={}, b_fetched={}): failing closed",
            pool.address, pool.token_a_t22_fetched, pool.token_b_t22_fetched
        ));
    }
    // Total fee numerator via the shared cp-amm helpers (pure crate):
    // base by scheduler mode + dynamic (decay-refreshed accumulator),
    // capped by fee_version (50%/99% of 1e9) — NOT the DLMM 10% cap.
    let pure_state = arbitrage_lab::venues::DammV2State {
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
    let current_point = if pool.activation_type == 1 {
        u64::try_from(now_ts).map_err(|_| "DAMM v2 negative timestamp".to_string())?
    } else if pool.base_fee_mode == 2 {
        0 // flat RateLimiter: point unused
    } else {
        return Err(
            "DAMM v2 slot-based fee scheduler needs current slot (unavailable)".to_string(),
        );
    };
    let cap = arbitrage_lab::venues::damm_fee_cap_numerator(pool.fee_version)
        .ok_or_else(|| "DAMM v2 invalid fee_version".to_string())?;
    let base_num = arbitrage_lab::venues::damm_base_fee_numerator(&pure_state, current_point)
        .ok_or_else(|| "DAMM v2 base fee numerator invalid".to_string())?;
    let dyn_num = if pool.dynamic_fee_initialized {
        let accum = arbitrage_lab::venues::damm_effective_accumulator(&pure_state, now_ts)
            .ok_or_else(|| "DAMM v2 dynamic accumulator invalid".to_string())?;
        arbitrage_lab::math::dlmm_variable_fee_rate(
            accum,
            u128::from(pool.bin_step),
            u128::from(pool.variable_fee_control),
        )
        .map_err(|e| e.to_string())?
    } else {
        0
    };
    let total_rate = (u128::from(base_num) + dyn_num).min(cap);
    if total_rate >= FEE_DENOMINATOR {
        return Err("DAMM v2 fee rate >= 100%".to_string());
    }
    // Meteora CP-AMM FeeMode::get_fee_mode matrix. The fee may be charged
    // on the output token; charging every fee on input overstates/understates
    // route output depending on direction and collect_fee_mode.
    let fees_on_input = match (pool.collect_fee_mode, a_to_b) {
        (0, _) => false, // BothToken: fee on output.
        (1, false) | (2, false) => true,
        (1, true) | (2, true) => false,
        _ => return Err("invalid DAMM v2 collect_fee_mode".to_string()),
    };
    // Token-2022 input fee first (program excludes it before pool fee).
    let (t22_in_bps, t22_in_max) = if a_to_b {
        (pool.token_a_t22.0, pool.token_a_t22.1)
    } else {
        (pool.token_b_t22.0, pool.token_b_t22.1)
    };
    let t22_in = arbitrage_lab::venues::capped_t22_fee(amount_in, t22_in_bps, Some(t22_in_max))
        .ok_or_else(|| "DAMM v2 T22 input fee overflow".to_string())?;
    let after_t22_in = amount_in
        .checked_sub(t22_in)
        .ok_or_else(|| "DAMM v2 T22 input fee exceeds input".to_string())?;
    let (curve_in, fee_in) = if fees_on_input {
        let fee = dlmm_fee_amount(after_t22_in, total_rate, true).map_err(|e| e.to_string())?;
        (
            after_t22_in
                .checked_sub(fee)
                .ok_or_else(|| "DAMM v2 input fee exceeds input".to_string())?,
            fee,
        )
    } else {
        (after_t22_in, 0)
    };
    if curve_in == 0 {
        return Ok((0, fee_in, total_rate));
    }

    // The on-chain exact-in swap cannot consume input beyond the active
    // sqrt-price clamp. Reject the quote instead of returning a capped
    // output while pretending the entire input was consumed.
    let l = pool.liquidity;
    let sp = pool.sqrt_price;
    let sp_min = pool.sqrt_min_price.max(1);
    let sp_max = pool.sqrt_max_price.max(sp);
    let net_needed = if a_to_b {
        mul_div_ceil_u128(l, sp.saturating_sub(sp_min), sp)
            .and_then(|first| mul_div_ceil_u128(first, 1, sp_min))
    } else {
        // ceil((sp_max - sp) * L / 2^128) via two ceil steps, matching
        // `shift_l128_div` in the price walk below. A single /2^64 step
        // inflates the bound by 2^64 and admits partially-consumed inputs.
        mul_div_ceil_u128(sp_max.saturating_sub(sp), l, 1u128 << 64)
            .and_then(|first| mul_div_ceil_u128(first, 1, 1u128 << 64))
    };
    // Overflow (needed beyond u128) means the clamp is unreachable by any
    // representable input: skip the check rather than failing the quote.
    if let Ok(net_needed) = net_needed {
        if curve_in > net_needed {
            return Err(format!(
                "DAMM v2 exact-in amount exceeds sqrt clamp: net input {curve_in} > {net_needed}"
            ));
        }
    }

    // Raw-integer sqrt price S (see doc comment): U256 helpers keep the
    // L*S / net*S products overflow-safe in u128 arithmetic.
    let out = if a_to_b {
        // next_sqrt_price = L * sp / (L + net_in * sp), clamped to [sp_min, sp]
        let next_sp = match curve_in.checked_mul(sp) {
            Some(prod) => {
                let denom = l.checked_add(prod).ok_or("denom overflow")?;
                mul_div_u128(l, sp, denom)?.max(sp_min)
            }
            // Input overwhelming for u128: price pins at the lower bound.
            None => sp_min,
        };
        if next_sp >= sp {
            0
        } else {
            // out_b = L * (sp - next_sp) / 2^128
            mul_shift_r128(l, sp - next_sp)?
        }
    } else {
        // next_sqrt_price = sp + net_in * 2^128 / L, clamped to [sp, sp_max]
        let delta_sp = shift_l128_div(curve_in, l)?;
        let next_sp = sp.saturating_add(delta_sp).min(sp_max);
        if next_sp <= sp {
            0
        } else {
            // out_a = L * (next_sp - sp) / (sp * next_sp): first divide by sp,
            // then by next_sp (two U256-safe steps, no double-counted factor).
            let diff = next_sp - sp;
            let step1 = mul_div_u128(l, diff, sp)?;
            div_u256_by_u128(0, step1, next_sp)?
        }
    };
    let (after_pool_fee, pool_fee) = if fees_on_input {
        (out, fee_in)
    } else {
        let fee_out = dlmm_fee_amount(out, total_rate, true).map_err(|e| e.to_string())?;
        (
            out.checked_sub(fee_out)
                .ok_or_else(|| "DAMM v2 output fee exceeds curve output".to_string())?,
            fee_out,
        )
    };
    // Token-2022 output fee last (on the amount actually transferred).
    let (t22_out_bps, t22_out_max) = if a_to_b {
        (pool.token_b_t22.0, pool.token_b_t22.1)
    } else {
        (pool.token_a_t22.0, pool.token_a_t22.1)
    };
    let t22_out =
        arbitrage_lab::venues::capped_t22_fee(after_pool_fee, t22_out_bps, Some(t22_out_max))
            .ok_or_else(|| "DAMM v2 T22 output fee overflow".to_string())?;
    let net_out = after_pool_fee
        .checked_sub(t22_out)
        .ok_or_else(|| "DAMM v2 T22 output fee exceeds output".to_string())?;
    Ok((net_out, pool_fee, total_rate))
}

/// Exact U256 multiplication helpers so Q64.64 math never overflows `u128`.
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
    let lo = (p0 & 0xffff_ffff_ffff_ffff) | (mid << 64);
    let hi = p3 + (p1 >> 64) + (p2 >> 64) + (mid >> 64);
    (hi, lo)
}

fn mul_shift_r64(a: u128, b: u128) -> Result<u128, String> {
    let (hi, lo) = mul_u128_to_u256(a, b);
    if hi >= (1u128 << 64) {
        return Err("mul_shift_r64 overflow".to_string());
    }
    Ok((hi << 64) | (lo >> 64))
}

fn div_u256_by_u128(hi: u128, lo: u128, d: u128) -> Result<u128, String> {
    if d == 0 {
        return Err("div by zero".to_string());
    }
    if hi >= d {
        return Err("div_u256_by_u128 overflow".to_string());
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
    Ok(q)
}

fn mul_div_u128(a: u128, b: u128, d: u128) -> Result<u128, String> {
    let (hi, lo) = mul_u128_to_u256(a, b);
    div_u256_by_u128(hi, lo, d)
}

fn shift_l64_div(a: u128, d: u128) -> Result<u128, String> {
    let hi = a >> 64;
    let lo = a << 64;
    div_u256_by_u128(hi, lo, d)
}

/// `(a * b) >> 128` via the U256 product split (top 128 bits).
fn mul_shift_r128(a: u128, b: u128) -> Result<u128, String> {
    let (hi, _lo) = mul_u128_to_u256(a, b);
    Ok(hi)
}

/// `(a << 128) / d` (a as the high 128 bits, zero low word).
fn shift_l128_div(a: u128, d: u128) -> Result<u128, String> {
    div_u256_by_u128(a, 0, d)
}

pub fn mul_shift_r64_pub(a: u128, b: u128) -> Result<u128, String> {
    mul_shift_r64(a, b)
}

pub fn mul_div_u128_pub(a: u128, b: u128, d: u128) -> Result<u128, String> {
    mul_div_u128(a, b, d)
}

pub fn shift_l64_div_pub(a: u128, d: u128) -> Result<u128, String> {
    shift_l64_div(a, d)
}

/// Exact Solana `Pubkey::find_program_address` using SHA-256 + Ed25519 off-curve check.
pub fn find_program_address(
    seeds: &[&[u8]],
    program_id: &[u8; 32],
) -> Result<([u8; 32], u8), String> {
    let marker = b"ProgramDerivedAddress";
    for bump in (0u8..=255).rev() {
        let mut hasher = Sha256::new();
        for seed in seeds {
            hasher.update(seed);
        }
        hasher.update([bump]);
        hasher.update(program_id);
        hasher.update(marker);
        let digest = hasher.finalize();
        let mut cand = [0u8; 32];
        cand.copy_from_slice(&digest);
        if CompressedEdwardsY(cand).decompress().is_none() {
            return Ok((cand, bump));
        }
    }
    Err("unable to find viable PDA bump".to_string())
}

pub fn derive_bin_array_pda(lb_pair_b58: &str, index: i64) -> Result<String, String> {
    let lb_bytes: [u8; 32] = bs58::decode(lb_pair_b58)
        .into_vec()
        .map_err(|e| format!("lb_pair bs58: {e}"))?
        .try_into()
        .map_err(|_| "lb_pair not 32 bytes".to_string())?;
    let prog_bytes: [u8; 32] = bs58::decode(arbitrage_lab::policy::METEORA_DLMM_PROGRAM)
        .into_vec()
        .map_err(|e| format!("prog bs58: {e}"))?
        .try_into()
        .map_err(|_| "prog not 32 bytes".to_string())?;
    let idx_le = index.to_le_bytes();
    let (pda, _) = find_program_address(&[b"bin_array", &lb_bytes, &idx_le], &prog_bytes)?;
    Ok(bs58::encode(pda).into_string())
}

pub fn derive_ata(owner: &str, token_program: &str, mint: &str) -> Result<String, String> {
    let ata_prog: [u8; 32] = bs58::decode("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL")
        .into_vec()
        .map_err(|e| format!("ata prog: {e}"))?
        .try_into()
        .map_err(|_| "ata prog len".to_string())?;
    let o: [u8; 32] = bs58::decode(owner)
        .into_vec()
        .map_err(|e| format!("owner: {e}"))?
        .try_into()
        .map_err(|_| "owner len".to_string())?;
    let tp: [u8; 32] = bs58::decode(token_program)
        .into_vec()
        .map_err(|e| format!("tp: {e}"))?
        .try_into()
        .map_err(|_| "tp len".to_string())?;
    let m: [u8; 32] = bs58::decode(mint)
        .into_vec()
        .map_err(|e| format!("mint: {e}"))?
        .try_into()
        .map_err(|_| "mint len".to_string())?;
    let (pda, _) = find_program_address(&[&o, &tp, &m], &ata_prog)?;
    Ok(bs58::encode(pda).into_string())
}

/// Safe U256-backed DLMM swap inside a single bin to prevent `u128` overflow on large supplies/prices.
pub fn dlmm_swap_in_bin_safe(
    amount_in: u128,
    price_q64: u128,
    swap_for_y: bool,
) -> Result<u128, String> {
    if price_q64 == 0 {
        return Err("zero bin price".to_string());
    }
    if swap_for_y {
        mul_shift_r64(amount_in, price_q64)
    } else {
        shift_l64_div(amount_in, price_q64)
    }
}

/// Checked `ceil(a * b / d)` using exact U256 intermediate product so it never overflows `u128`.
#[allow(dead_code)]
pub fn mul_div_ceil_u128(a: u128, b: u128, d: u128) -> Result<u128, String> {
    if d == 0 {
        return Err("div by zero".to_string());
    }
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let (hi, lo) = mul_u128_to_u256(a, b);
    let q = div_u256_by_u128(hi, lo, d)?;
    // Recompute remainder via checking whether q * d == (hi, lo)
    let (p_hi, p_lo) = mul_u128_to_u256(q, d);
    if p_hi < hi || (p_hi == hi && p_lo < lo) {
        q.checked_add(1)
            .ok_or_else(|| "mul_div_ceil overflow".to_string())
    } else {
        Ok(q)
    }
}

pub fn is_token_2022(owner: &str) -> bool {
    owner == TOKEN_2022_PROGRAM
}

/// Decode SPL/Token-2022 mint decimals from the shared 82-byte base layout.
pub fn decode_mint_decimals(owner: &str, data: &[u8]) -> Result<u8, String> {
    if owner != SPL_TOKEN_PROGRAM && owner != TOKEN_2022_PROGRAM {
        return Err(format!("unsupported mint owner program: {owner}"));
    }
    if data.len() < 82 {
        return Err(format!("mint account too short: {} bytes", data.len()));
    }
    let decimals = read_u8(data, 44)?;
    if read_u8(data, 45)? == 0 {
        return Err("mint account is not initialized".to_string());
    }
    if decimals > 18 {
        return Err(format!("mint decimals out of range: {decimals}"));
    }
    Ok(decimals)
}

/// Mint base length (SPL `Mint::LEN`, SOURCE_CODE_VERIFIED
/// spl-token-2022-interface 3.1.1 `state.rs`).
const MINT_BASE_LEN: usize = 82;
/// Token account base length: the `AccountType` byte of a mint with
/// extensions sits at absolute offset 165, TLV data starts at 166
/// (`extension/mod.rs`: `BASE_ACCOUNT_LENGTH = Account::LEN = 165`,
/// `type_and_tlv_indices`).
const MINT_ACCOUNT_TYPE_OFFSET: usize = 165;
const MINT_TLV_START: usize = 166;
/// `AccountType::Mint` discriminant (Uninitialized=0, Mint=1, Account=2).
const ACCOUNT_TYPE_MINT: u8 = 1;
/// `ExtensionType::TransferFeeConfig` discriminant (`Uninitialized`=0 first).
const EXT_TYPE_UNINITIALIZED: u16 = 0;
const EXT_TYPE_TRANSFER_FEE_CONFIG: u16 = 1;
/// spl-token-2022 ExtensionType::TransferHook (enum discriminant 14).
const EXT_TYPE_TRANSFER_HOOK: u16 = 14;
/// `size_of::<TransferFeeConfig>()` = 32 (authority, MaybeNull<Address> is
/// repr(transparent)) + 32 (withdraw authority) + 8 (withheld_amount)
/// + 18 + 18 (older/newer `TransferFee` = u64+u64+u16 each).
const TRANSFER_FEE_CONFIG_LEN: usize = 108;
const TF_OLDER_OFFSET: usize = 72;
const TF_NEWER_OFFSET: usize = 90;

fn read_u64_le(data: &[u8], off: usize) -> Result<u64, String> {
    let b = data
        .get(off..off + 8)
        .ok_or_else(|| format!("oob u64 @ {off}"))?;
    Ok(u64::from_le_bytes(b.try_into().expect("8 bytes")))
}

fn parse_transfer_fee_period(
    value: &[u8],
    offset: usize,
) -> Result<arbitrage_lab::venues::TransferFeePeriod, String> {
    let epoch = read_u64_le(value, offset)?;
    let maximum_fee = read_u64_le(value, offset + 8)?;
    let bps_bytes = value
        .get(offset + 16..offset + 18)
        .ok_or_else(|| "oob fee bps".to_string())?;
    let fee_bps = u16::from_le_bytes(bps_bytes.try_into().expect("2 bytes"));
    if fee_bps > 10_000 {
        return Err(format!("transfer fee bps {fee_bps} exceeds 100%"));
    }
    Ok(arbitrage_lab::venues::TransferFeePeriod {
        epoch,
        fee_bps: u128::from(fee_bps),
        max_fee_raw: u128::from(maximum_fee),
    })
}

/// Decode epoch-selected Token-2022 transfer-fee terms `(fee_bps,
/// max_fee_raw)` from raw mint account data.
///
/// Layout SOURCE_CODE_VERIFIED against spl-token-2022-interface 3.1.1
/// (local cargo registry): mint base 82B, `AccountType` byte at 165,
/// TLV entries `[type u16 LE][len u16 LE][value]` from 166;
/// `TransferFeeConfig` (type 1, 108B) = authorities[64] +
/// withheld_amount u64 @64 + older{epoch@72,max@80,bps@88} +
/// newer{epoch@90,max@98,bps@106}; epoch selection via
/// `venues::transfer_fee_terms_for_epoch` (newer once reached).
///
/// Returns `(0, u128::MAX)` when no `TransferFeeConfig` extension exists
/// (82B legacy-shaped mint, or TLV area without the extension). Fails
/// closed (`Err`) on truncated/malformed TLV or a non-mint account type
/// byte when extension data is present — caller must skip the pool
/// rather than quote with fabricated zero fees.
pub fn decode_mint_transfer_fee_terms(
    data: &[u8],
    current_epoch: u64,
) -> Result<(u128, u128), String> {
    if data.len() < MINT_BASE_LEN {
        return Err("mint account shorter than 82-byte base".to_string());
    }
    if data.len() <= MINT_TLV_START {
        // No complete TLV header can exist yet: no fee extension.
        return Ok((0, u128::MAX));
    }
    if data[MINT_ACCOUNT_TYPE_OFFSET] != ACCOUNT_TYPE_MINT {
        return Err(format!(
            "mint account type byte {} != Mint(1)",
            data[MINT_ACCOUNT_TYPE_OFFSET]
        ));
    }
    let mut off = MINT_TLV_START;
    while off + 4 <= data.len() {
        let ext_type = u16::from_le_bytes(
            data[off..off + 2]
                .try_into()
                .expect("2-byte extension type"),
        );
        if ext_type == EXT_TYPE_UNINITIALIZED {
            break;
        }
        let ext_len = usize::from(u16::from_le_bytes(
            data[off + 2..off + 4]
                .try_into()
                .expect("2-byte extension length"),
        ));
        let value_start = off + 4;
        let value_end = value_start
            .checked_add(ext_len)
            .ok_or_else(|| "TLV length overflow".to_string())?;
        if value_end > data.len() {
            return Err(format!(
                "TLV entry type {ext_type} len {ext_len} exceeds mint data"
            ));
        }
        if ext_type == EXT_TYPE_TRANSFER_FEE_CONFIG {
            if ext_len < TRANSFER_FEE_CONFIG_LEN {
                return Err(format!(
                    "TransferFeeConfig len {ext_len} < {TRANSFER_FEE_CONFIG_LEN}"
                ));
            }
            let value = &data[value_start..value_start + TRANSFER_FEE_CONFIG_LEN];
            let older = parse_transfer_fee_period(value, TF_OLDER_OFFSET)?;
            let newer = parse_transfer_fee_period(value, TF_NEWER_OFFSET)?;
            return Ok(arbitrage_lab::venues::transfer_fee_terms_for_epoch(
                &older,
                &newer,
                current_epoch,
            ));
        }
        off = value_end;
    }
    // Loop exited on a partial (<4-byte) header: only all-zero padding may
    // remain. Any non-zero trailing byte is a truncated TLV header — fail
    // closed instead of reporting zero fees for a mint whose fee extension
    // may exist but was cut off. (An Uninitialized break needs no check:
    // its header legitimately carries a non-zero padding length, matching
    // the TransferHook parser, and no entries follow it.)
    if off + 4 > data.len() && data[off..].iter().any(|&b| b != 0) {
        return Err(format!(
            "truncated TLV header at mint offset {off}: {} trailing byte(s) remain",
            data.len() - off
        ));
    }
    Ok((0, u128::MAX))
}

/// Decode the TransferHook program id from a Token-2022 mint account
/// (`TransferHook` extension type 14: authority@+0, program_id@+32,
/// 64B value; `SOURCE_CODE_VERIFIED` spl-token-2022 12.0.0 ExtensionType
/// discriminant + TransferHook struct layout). Returns `Ok(None)` for
/// legacy SPL mints and T2022 mints without the extension. Fails closed
/// on malformed TLV (same semantics as `mint_has_transfer_hook`).
pub fn decode_mint_transfer_hook_program(
    owner: &str,
    data: &[u8],
) -> Result<Option<String>, String> {
    if !is_token_2022(owner) {
        return Ok(None);
    }
    if data.len() < MINT_BASE_LEN {
        return Err("mint account shorter than 82-byte base".to_string());
    }
    if data.len() <= MINT_TLV_START {
        return Ok(None);
    }
    if data[MINT_ACCOUNT_TYPE_OFFSET] != ACCOUNT_TYPE_MINT {
        return Err("Token-2022 mint has invalid account type byte".to_string());
    }
    let mut offset = MINT_TLV_START;
    while offset < data.len() {
        let remaining = data.len() - offset;
        if remaining < 4 {
            if data[offset..].iter().all(|byte| *byte == 0) {
                break;
            }
            return Err("truncated Token-2022 mint TLV header".to_string());
        }
        let extension_type = u16::from_le_bytes(
            data[offset..offset + 2]
                .try_into()
                .map_err(|_| "invalid Token-2022 extension type".to_string())?,
        );
        if extension_type == EXT_TYPE_UNINITIALIZED {
            break;
        }
        let extension_len = usize::from(u16::from_le_bytes(
            data[offset + 2..offset + 4]
                .try_into()
                .map_err(|_| "invalid Token-2022 extension length".to_string())?,
        ));
        let value_start = offset + 4;
        let value_end = value_start
            .checked_add(extension_len)
            .ok_or_else(|| "Token-2022 TLV length overflow".to_string())?;
        if value_end > data.len() {
            return Err(format!(
                "Token-2022 extension {extension_type} length exceeds mint data"
            ));
        }
        if extension_type == EXT_TYPE_TRANSFER_HOOK {
            if extension_len < 64 {
                return Err(format!(
                    "TransferHook extension length {extension_len} < 64"
                ));
            }
            let program_id = read_pubkey(data, value_start + 32)?;
            if program_id == "11111111111111111111111111111111" {
                return Ok(None);
            }
            return Ok(Some(program_id));
        }
        offset = value_end;
    }
    Ok(None)
}

/// Detect Token-2022 TransferHook mint extensions via
/// `decode_mint_transfer_hook_program`.
#[cfg(test)]
pub fn mint_has_transfer_hook(owner: &str, data: &[u8]) -> Result<bool, String> {
    if !is_token_2022(owner) {
        return Ok(false);
    }
    if data.len() < MINT_BASE_LEN {
        return Err("mint account shorter than 82-byte base".to_string());
    }
    if data.len() <= MINT_TLV_START {
        return Ok(false);
    }
    if data[MINT_ACCOUNT_TYPE_OFFSET] != ACCOUNT_TYPE_MINT {
        return Err("Token-2022 mint has invalid account type byte".to_string());
    }
    let mut offset = MINT_TLV_START;
    while offset < data.len() {
        let remaining = data.len() - offset;
        if remaining < 4 {
            if data[offset..].iter().all(|byte| *byte == 0) {
                break;
            }
            return Err("truncated Token-2022 mint TLV header".to_string());
        }
        let extension_type = u16::from_le_bytes(
            data[offset..offset + 2]
                .try_into()
                .map_err(|_| "invalid Token-2022 extension type".to_string())?,
        );
        if extension_type == EXT_TYPE_UNINITIALIZED {
            break;
        }
        let extension_len = usize::from(u16::from_le_bytes(
            data[offset + 2..offset + 4]
                .try_into()
                .map_err(|_| "invalid Token-2022 extension length".to_string())?,
        ));
        let value_start = offset + 4;
        let value_end = value_start
            .checked_add(extension_len)
            .ok_or_else(|| "Token-2022 TLV length overflow".to_string())?;
        if value_end > data.len() {
            return Err(format!(
                "Token-2022 extension {extension_type} length exceeds mint data"
            ));
        }
        if extension_type == EXT_TYPE_TRANSFER_HOOK {
            if extension_len < 64 {
                return Err(format!(
                    "TransferHook extension length {extension_len} < 64"
                ));
            }
            return Ok(true);
        }
        offset = value_end;
    }
    Ok(false)
}

/// Owner-aware mint fee terms: a legacy SPL-token mint cannot carry
/// extensions, so it yields `(0, u128::MAX)` without parsing; a
/// Token-2022 mint is decoded (fail-closed on malformed data).
pub fn mint_transfer_fee_terms(
    owner: &str,
    data: &[u8],
    current_epoch: u64,
) -> Result<(u128, u128), String> {
    if !is_token_2022(owner) {
        return Ok((0, u128::MAX));
    }
    decode_mint_transfer_fee_terms(data, current_epoch)
}

/// Meteora DLMM `swap2` discriminator (required when either mint is Token-2022).
/// Remaining accounts MUST place transfer-hook slices FIRST, then BinArrays.
#[allow(dead_code)]
pub const DLMM_SWAP2_DISC: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];
#[allow(dead_code)]
pub const MEMO_PROGRAM: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";

/// Returns `true` when signed `array_index` sits outside `LbPair.bin_array_bitmap` (`-512..=511`)
/// and therefore requires `BinArrayBitmapExtension` PDA (`["bitmap", lb_pair]`).
#[allow(dead_code)]
pub fn needs_bitmap_extension(array_index: i64) -> bool {
    !(arbitrage_lab::dlmm::INLINE_BITMAP_MIN_INDEX..=arbitrage_lab::dlmm::INLINE_BITMAP_MAX_INDEX)
        .contains(&array_index)
}

/// Derive Meteora DLMM `BinArrayBitmapExtension` PDA (`["bitmap", lb_pair]`).
#[allow(dead_code)]
pub fn derive_bitmap_extension_pda(lb_pair_b58: &str) -> Result<String, String> {
    let lb_bytes: [u8; 32] = bs58::decode(lb_pair_b58)
        .into_vec()
        .map_err(|e| format!("lb_pair bs58: {e}"))?
        .try_into()
        .map_err(|_| "lb_pair not 32 bytes".to_string())?;
    let prog_bytes: [u8; 32] = bs58::decode(arbitrage_lab::policy::METEORA_DLMM_PROGRAM)
        .into_vec()
        .map_err(|e| format!("prog bs58: {e}"))?
        .try_into()
        .map_err(|_| "prog not 32 bytes".to_string())?;
    let (pda, _) = find_program_address(&[b"bitmap", &lb_bytes], &prog_bytes)?;
    Ok(bs58::encode(pda).into_string())
}

/// Extract populated signed `i64` BinArray indexes from `BinArrayBitmapExtension` (outside `-512..=511`).
/// Layout after 8B discriminator + 32B `lb_pair`:
/// - `40..808`: `positive_bin_array_bitmap: [[u64; 8]; 12]` (indices `512 + chunk*512 + word*64 + bit`)
/// - `808..1576`: `negative_bin_array_bitmap: [[u64; 8]; 12]` (indices `-(513 + chunk*512 + word*64 + bit)`)
pub fn decode_bitmap_extension_indices(data: &[u8]) -> Result<Vec<i64>, String> {
    if data.len() < 1576 {
        return Err(format!(
            "BinArrayBitmapExtension too short: {} bytes",
            data.len()
        ));
    }
    if data.get(0..8) != Some(DLMM_BIN_ARRAY_BITMAP_EXTENSION_DISC.as_slice()) {
        return Err("BinArrayBitmapExtension discriminator mismatch".to_string());
    }
    let mut out = Vec::new();
    for chunk in 0..12usize {
        for word in 0..8usize {
            let pos_off = 40 + (chunk * 8 + word) * 8;
            let pos_w = read_u64(data, pos_off)?;
            if pos_w != 0 {
                for bit in 0..64usize {
                    if (pos_w >> bit) & 1 == 1 {
                        out.push(512 + (chunk * 512 + word * 64 + bit) as i64);
                    }
                }
            }
            let neg_off = 808 + (chunk * 8 + word) * 8;
            let neg_w = read_u64(data, neg_off)?;
            if neg_w != 0 {
                for bit in 0..64usize {
                    if (neg_w >> bit) & 1 == 1 {
                        out.push(-(513 + (chunk * 512 + word * 64 + bit) as i64));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Decode the extension bitmap only when its parent matches the LbPair that
/// supplied the inline bitmap. The extension participates in route atomicity
/// and must never be taken from a different pool or provider snapshot.
pub fn decode_bitmap_extension_indices_for_pair(
    expected_lb_pair: &str,
    data: &[u8],
) -> Result<Vec<i64>, String> {
    if data.len() < 1576 {
        return Err(format!(
            "BinArrayBitmapExtension too short: {} bytes",
            data.len()
        ));
    }
    if data.get(0..8) != Some(DLMM_BIN_ARRAY_BITMAP_EXTENSION_DISC.as_slice()) {
        return Err("BinArrayBitmapExtension discriminator mismatch".to_string());
    }
    let actual_lb_pair = read_pubkey(data, 8)?;
    if actual_lb_pair != expected_lb_pair {
        return Err(format!(
            "BinArrayBitmapExtension parent mismatch: expected {expected_lb_pair}, got {actual_lb_pair}"
        ));
    }
    decode_bitmap_extension_indices(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic Token-2022 mint: 82B base + padding zeros to
    /// offset 165, AccountType::Mint byte, then the given TLV entries.
    fn mint_with_tlv(entries: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut data = vec![0u8; MINT_ACCOUNT_TYPE_OFFSET];
        data.push(ACCOUNT_TYPE_MINT);
        for (ty, value) in entries {
            data.extend_from_slice(&ty.to_le_bytes());
            data.extend_from_slice(&(value.len() as u16).to_le_bytes());
            data.extend_from_slice(value);
        }
        data
    }

    fn transfer_fee_config_value(older: (u64, u64, u16), newer: (u64, u64, u16)) -> Vec<u8> {
        let mut v = vec![0u8; TRANSFER_FEE_CONFIG_LEN];
        for (off, (epoch, maximum_fee, bps)) in [(TF_OLDER_OFFSET, older), (TF_NEWER_OFFSET, newer)]
        {
            v[off..off + 8].copy_from_slice(&epoch.to_le_bytes());
            v[off + 8..off + 16].copy_from_slice(&maximum_fee.to_le_bytes());
            v[off + 16..off + 18].copy_from_slice(&bps.to_le_bytes());
        }
        v
    }

    #[test]
    fn kamino_reserve_decode_guards_decimals_and_wsol_token_program() {
        fn reserve_bytes(mint: &str, decimals: u64, token_program: &str) -> Vec<u8> {
            let mut data = vec![0u8; 4912];
            let put_pubkey = |data: &mut [u8], off: usize, key: &str| {
                let bytes = bs58::decode(key).into_vec().expect("pubkey");
                data[off..off + 32].copy_from_slice(&bytes[..32]);
            };
            put_pubkey(&mut data, 128, mint);
            put_pubkey(&mut data, 408, token_program);
            data[272..280].copy_from_slice(&decimals.to_le_bytes());
            data[4904..4912].copy_from_slice(&7u64.to_le_bytes());
            data
        }
        // Canonical WSOL reserve shape decodes.
        let ok = decode_kamino_reserve(
            "reserve_ok",
            &reserve_bytes(WSOL_MINT, 9, SPL_TOKEN_PROGRAM),
        )
        .expect("canonical WSOL reserve");
        assert_eq!(ok.mint_pubkey, WSOL_MINT);
        assert_eq!(ok.mint_decimals, 9);
        assert_eq!(ok.flash_loan_fee_sf, 7);
        // Decimals beyond any SPL mint must fail closed, not truncate via `as u8`.
        let err = decode_kamino_reserve(
            "reserve_bad_dec",
            &reserve_bytes(WSOL_MINT, 300, SPL_TOKEN_PROGRAM),
        )
        .expect_err("decimals 300 must fail closed");
        assert!(err.contains("out of range"), "{err}");
        // A WSOL-mint reserve naming the Token-2022 program is not the
        // deployed reserve this lab verified: fail closed.
        let err = decode_kamino_reserve(
            "reserve_bad_prog",
            &reserve_bytes(WSOL_MINT, 9, TOKEN_2022_PROGRAM),
        )
        .expect_err("WSOL reserve over Token-2022 must fail closed");
        assert!(err.contains("classic SPL"), "{err}");
        // Generic (non-WSOL) reserves keep decoding: the guard is WSOL-scoped.
        assert!(decode_kamino_reserve(
            "reserve_t22",
            &reserve_bytes(USDC_MINT, 6, TOKEN_2022_PROGRAM)
        )
        .is_ok());
    }

    #[test]
    fn mint_t22_terms_reject_truncated_tlv_header() {
        // Valid mint type byte, then a single non-zero trailing byte: a
        // truncated TLV header must fail closed, not report zero fees.
        let mut truncated = vec![0u8; MINT_TLV_START + 1];
        truncated[MINT_ACCOUNT_TYPE_OFFSET] = ACCOUNT_TYPE_MINT;
        truncated[MINT_TLV_START] = 1;
        let err = decode_mint_transfer_fee_terms(&truncated, 0)
            .expect_err("truncated TLV header must fail closed");
        assert!(err.contains("truncated TLV"), "{err}");
        // All-zero padding after the account-type byte is legitimate:
        // no extensions, zero fees.
        let mut padded = vec![0u8; MINT_TLV_START + 3];
        padded[MINT_ACCOUNT_TYPE_OFFSET] = ACCOUNT_TYPE_MINT;
        assert_eq!(
            decode_mint_transfer_fee_terms(&padded, 0).expect("zero padding"),
            (0, u128::MAX)
        );
    }

    #[test]
    fn transfer_hook_program_decodes_from_extension() {
        let prog = bs58::encode([9u8; 32]).into_string();
        let mut value = vec![0u8; 64];
        value[..32].copy_from_slice(&[7u8; 32]); // authority
        value[32..].copy_from_slice(&[9u8; 32]); // program_id
        let mint = mint_with_tlv(&[(EXT_TYPE_TRANSFER_HOOK, value)]);
        assert_eq!(
            decode_mint_transfer_hook_program(TOKEN_2022_PROGRAM, &mint),
            Ok(Some(prog))
        );
        // Zero program id -> disabled hook -> None (but has-hook stays true).
        let zero_mint = mint_with_tlv(&[(EXT_TYPE_TRANSFER_HOOK, vec![0u8; 64])]);
        assert_eq!(
            decode_mint_transfer_hook_program(TOKEN_2022_PROGRAM, &zero_mint),
            Ok(None)
        );
        assert_eq!(
            mint_has_transfer_hook(TOKEN_2022_PROGRAM, &zero_mint),
            Ok(true)
        );
        // Legacy SPL owner -> None without parsing.
        assert_eq!(
            decode_mint_transfer_hook_program("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", &mint),
            Ok(None)
        );
    }

    #[test]
    fn transfer_hook_detection_is_owner_aware_and_fails_closed() {
        let hook_mint = mint_with_tlv(&[(EXT_TYPE_TRANSFER_HOOK, vec![0u8; 64])]);
        assert_eq!(
            mint_has_transfer_hook(TOKEN_2022_PROGRAM, &hook_mint),
            Ok(true)
        );
        assert_eq!(
            mint_has_transfer_hook("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", &[0u8; 40],),
            Ok(false)
        );

        let malformed = mint_with_tlv(&[(EXT_TYPE_TRANSFER_HOOK, vec![0u8; 63])]);
        assert!(mint_has_transfer_hook(TOKEN_2022_PROGRAM, &malformed).is_err());

        let mut truncated = mint_with_tlv(&[(EXT_TYPE_TRANSFER_HOOK, vec![0u8; 64])]);
        truncated.truncate(truncated.len() - 2);
        assert!(mint_has_transfer_hook(TOKEN_2022_PROGRAM, &truncated).is_err());
    }

    #[test]
    fn mint_transfer_fee_terms_select_epoch_period() {
        let data = mint_with_tlv(&[(
            EXT_TYPE_TRANSFER_FEE_CONFIG,
            transfer_fee_config_value((10, 1_000, 100), (20, 500, 200)),
        )]);
        assert_eq!(
            decode_mint_transfer_fee_terms(&data, 19).expect("older period"),
            (100, 1_000)
        );
        assert_eq!(
            decode_mint_transfer_fee_terms(&data, 20).expect("newer period"),
            (200, 500)
        );
        assert_eq!(
            decode_mint_transfer_fee_terms(&data, 0).expect("older at 0"),
            (100, 1_000)
        );
        // Owner-aware wrapper: legacy program owner never parses.
        assert_eq!(
            mint_transfer_fee_terms("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", &data, 20)
                .expect("legacy mint"),
            (0, u128::MAX)
        );
        assert_eq!(
            mint_transfer_fee_terms(TOKEN_2022_PROGRAM, &data, 20).expect("t22 mint"),
            (200, 500)
        );
    }

    #[test]
    fn mint_decimals_are_owner_aware_and_validated() {
        let mut mint = vec![0u8; 82];
        mint[44] = 9;
        mint[45] = 1;
        assert_eq!(decode_mint_decimals(SPL_TOKEN_PROGRAM, &mint), Ok(9));
        assert_eq!(decode_mint_decimals(TOKEN_2022_PROGRAM, &mint), Ok(9));
        assert!(decode_mint_decimals("unknown-program", &mint).is_err());
        assert!(decode_mint_decimals(SPL_TOKEN_PROGRAM, &mint[..44]).is_err());
        mint[45] = 0;
        assert!(decode_mint_decimals(SPL_TOKEN_PROGRAM, &mint).is_err());
    }

    #[test]
    fn mint_transfer_fee_terms_absent_extension_is_zero() {
        // Plain 82-byte mint (no room for extensions).
        assert_eq!(
            decode_mint_transfer_fee_terms(&[0u8; 82], 7).expect("82B mint"),
            (0, u128::MAX)
        );
        // Other extension first (type 3, 4B junk), no fee config after.
        let data = mint_with_tlv(&[(3, vec![9, 9, 9, 9])]);
        assert_eq!(
            decode_mint_transfer_fee_terms(&data, 7).expect("other ext only"),
            (0, u128::MAX)
        );
        // Fee config after an unrelated extension is still found.
        let data = mint_with_tlv(&[
            (3, vec![9, 9, 9, 9]),
            (
                EXT_TYPE_TRANSFER_FEE_CONFIG,
                transfer_fee_config_value((1, 77, 33), (2, 88, 44)),
            ),
        ]);
        assert_eq!(
            decode_mint_transfer_fee_terms(&data, 2).expect("second entry"),
            (44, 88)
        );
    }

    #[test]
    fn mint_transfer_fee_terms_fail_closed_on_malformed() {
        // Truncated TLV value (header promises 108B, buffer ends early):
        // build then chop.
        let mut data = mint_with_tlv(&[(
            EXT_TYPE_TRANSFER_FEE_CONFIG,
            transfer_fee_config_value((10, 1_000, 100), (20, 500, 200)),
        )]);
        data.truncate(data.len() - 10);
        assert!(decode_mint_transfer_fee_terms(&data, 20).is_err());
        // Short TransferFeeConfig payload.
        let data = mint_with_tlv(&[(EXT_TYPE_TRANSFER_FEE_CONFIG, vec![0u8; 50])]);
        assert!(decode_mint_transfer_fee_terms(&data, 20).is_err());
        // bps > 100% is invalid config data.
        let data = mint_with_tlv(&[(
            EXT_TYPE_TRANSFER_FEE_CONFIG,
            transfer_fee_config_value((10, 1_000, 10_001), (20, 500, 200)),
        )]);
        assert!(decode_mint_transfer_fee_terms(&data, 5).is_err());
        // Wrong account-type byte with extension-sized data.
        let mut data = mint_with_tlv(&[(
            EXT_TYPE_TRANSFER_FEE_CONFIG,
            transfer_fee_config_value((10, 1_000, 100), (20, 500, 200)),
        )]);
        data[MINT_ACCOUNT_TYPE_OFFSET] = 2;
        assert!(decode_mint_transfer_fee_terms(&data, 20).is_err());
        // Shorter than a mint base.
        assert!(decode_mint_transfer_fee_terms(&[0u8; 40], 20).is_err());
    }

    #[test]
    fn damm_quote_uses_raw_sqrt_scaling_not_q64() {
        // Regression (2026-12-24 live pool 7FZSue…): with Q64.64-style /2^64
        // shifts the quote returned a CONSTANT 4,197,699,198,092 lamports for
        // every input size (sp-next_sp quantized to 1) — 11x the pool's real
        // 366 SOL vault. Raw-S formulas (A0=L/S, B0=L*S/2^128) must be
        // monotonic in input and bounded by the B-side reserve identity.
        let pool = DecodedDammV2Pool {
            address: "7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS".to_string(),
            token_a_mint: "5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC".to_string(),
            token_b_mint: WSOL_MINT.to_string(),
            token_a_vault: "va".to_string(),
            token_b_vault: "vb".to_string(),
            liquidity: 77_433_882_805_631_697_573_487_887_561_908u128,
            sqrt_min_price: 4_295_048_016u128,
            sqrt_max_price: 79_226_673_521_066_979_257_578_248_091u128,
            sqrt_price: 1_565_401_940_714_610_490u128,
            cliff_fee_numerator: 10_000_000,
            protocol_fee_percent: 0,
            dynamic_fee_initialized: false,
            variable_fee_control: 0,
            max_volatility_accumulator: 0,
            bin_step: 0,
            filter_period: 0,
            decay_period: 0,
            reduction_factor: 0,
            last_update_timestamp: 0,
            volatility_accumulator: 0,
            volatility_reference: 0,
            pool_status: 0,
            collect_fee_mode: 0,
            fee_version: 1,
            activation_point: 0,
            activation_type: 0,
            base_fee_mode: 2,
            base_reduction_factor: 0,
            period_frequency: 0,
            number_of_period: 0,
            sqrt_price_step_bps: 0,
            scheduler_expiration_duration: 0,
            bin_step_u128: 0,
            sqrt_price_reference: 0,
            init_sqrt_price: 1_565_401_940_714_610_490u128,
            token_a_t22: (0, u128::MAX),
            token_b_t22: (0, u128::MAX),
            token_a_t22_fetched: true,
            token_b_t22_fetched: true,
        };
        // A->B: output must grow with input and stay small (≈8.7e6 at 1.22e9 in).
        let (out1, _, _) =
            quote_damm_v2_exact_in(&pool, 1_221_350_356, true, 0).expect("a2b small");
        let (out2, _, _) = quote_damm_v2_exact_in(&pool, 12_213_503_560, true, 0).expect("a2b 10x");
        assert!(out1 > 0 && out2 > out1, "monotonic: {out1} -> {out2}");
        assert!(
            out1 < 366_001_512_208,
            "out1 {out1} must be below real SOL vault"
        );
        assert!(
            out2 < 366_001_512_208,
            "out2 {out2} must be below real SOL vault"
        );
        // B->A: 10 SOL in buys ~1.34M token-A raw (dec6) at this pool's price.
        let (out_a, _, _) = quote_damm_v2_exact_in(&pool, 10_000_000_000, false, 0).expect("b2a");
        assert!(
            out_a > 1_000_000_000_000 && out_a < 2_000_000_000_000,
            "b2a out_a={out_a} expected ~1.34e12 raw token A"
        );
        // Fail-closed guard: unfetched (decode-default) transfer-fee terms
        // must refuse to quote instead of quoting gross.
        let mut unfetched = pool.clone();
        unfetched.token_b_t22_fetched = false;
        let err = quote_damm_v2_exact_in(&unfetched, 1_000_000, true, 0)
            .expect_err("unfetched terms must fail closed");
        assert!(err.contains("not fetched"), "unexpected error: {err}");
    }

    #[test]
    fn bin_array_decoder_checks_parent_before_mutating_liquidity_maps() {
        let expected = "11111111111111111111111111111111";
        let wrong_bytes = [7u8; 32];
        let wrong = bs58::encode(wrong_bytes).into_string();
        let mut data = vec![0u8; 56 + 70 * 144];
        data[0..8].copy_from_slice(&DLMM_BIN_ARRAY_DISC);
        data[8..16].copy_from_slice(&0i64.to_le_bytes());
        data[16] = 2; // current BinArray V2 layout
        data[24..56].copy_from_slice(&bs58::decode(expected).into_vec().expect("expected pubkey"));

        let mut bins = BTreeMap::new();
        let mut prices = BTreeMap::new();
        let error = decode_bin_array_for_pair(&wrong, &data, &mut bins, &mut prices)
            .expect_err("wrong-parent BinArray must be rejected");
        assert!(error.contains("parent mismatch"));
        assert!(bins.is_empty() && prices.is_empty());

        assert_eq!(
            decode_bin_array_for_pair(expected, &data, &mut bins, &mut prices)
                .expect("matching parent should decode"),
            0
        );
        assert_eq!(bins.len(), 70);

        let mut unsupported = data.clone();
        unsupported[16] = 3;
        assert!(decode_bin_array_for_pair(
            expected,
            &unsupported,
            &mut BTreeMap::new(),
            &mut BTreeMap::new()
        )
        .expect_err("unknown BinArray version must fail closed")
        .contains("unsupported BinArray layout version"));
    }

    #[test]
    fn bitmap_extension_decoder_checks_discriminator_and_parent() {
        let expected = "11111111111111111111111111111111";
        let wrong = bs58::encode([9u8; 32]).into_string();
        let mut data = vec![0u8; 1576];
        data[0..8].copy_from_slice(&DLMM_BIN_ARRAY_BITMAP_EXTENSION_DISC);
        data[8..40].copy_from_slice(&bs58::decode(expected).into_vec().expect("expected pubkey"));
        // First positive extension bit maps to index +512.
        data[40..48].copy_from_slice(&1u64.to_le_bytes());

        assert_eq!(
            decode_bitmap_extension_indices_for_pair(expected, &data)
                .expect("matching extension parent"),
            vec![512]
        );
        assert!(decode_bitmap_extension_indices_for_pair(&wrong, &data)
            .expect_err("wrong extension parent")
            .contains("parent mismatch"));

        let mut bad_disc = data.clone();
        bad_disc[0] ^= 0xff;
        assert!(decode_bitmap_extension_indices(&bad_disc)
            .expect_err("invalid discriminator")
            .contains("discriminator mismatch"));
    }

    #[test]
    fn bitmap_extension_boundary_matches_inline_512_range() {
        assert!(!needs_bitmap_extension(0));
        assert!(!needs_bitmap_extension(-512));
        assert!(!needs_bitmap_extension(511));
        assert!(needs_bitmap_extension(-513));
        assert!(needs_bitmap_extension(512));
    }

    #[test]
    fn bitmap_extension_pda_is_off_curve_and_valid_bs58() {
        let pda = derive_bitmap_extension_pda("5rCf1DM8LjKTw4YqhnoLcngyZYeNnQqztScTogYHAS6")
            .expect("derive bitmap ext pda");
        let bytes: [u8; 32] = bs58::decode(&pda).into_vec().unwrap().try_into().unwrap();
        assert!(CompressedEdwardsY(bytes).decompress().is_none());
    }
}

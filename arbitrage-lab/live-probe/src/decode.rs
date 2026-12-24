use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{BinState, LbPairParams, MAX_BIN_PER_ARRAY};
use arbitrage_lab::math::{dlmm_fee_amount, dlmm_total_fee_rate, DLMM_MAX_FEE_RATE, FEE_DENOMINATOR};
use curve25519_dalek::edwards::CompressedEdwardsY;
use sha2::{Digest, Sha256};

pub const DLMM_LB_PAIR_DISC: [u8; 8] = [33, 11, 49, 98, 181, 101, 177, 13];
pub const DLMM_BIN_ARRAY_DISC: [u8; 8] = [92, 142, 92, 220, 5, 148, 70, 181];
pub const DAMM_V2_POOL_DISC: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const TOKEN_2022_PROGRAM: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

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
    pub bin_array_bitmap: [u64; 16],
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
    let token_x_mint = read_pubkey(data, 88)?;
    let token_y_mint = read_pubkey(data, 120)?;
    let reserve_x = read_pubkey(data, 152)?;
    let reserve_y = read_pubkey(data, 184)?;
    let oracle = read_pubkey(data, 552)?;

    let mut bitmap = [0u64; 16];
    for (i, slot) in bitmap.iter_mut().enumerate() {
        *slot = read_u64(data, 584 + i * 8)?;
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
            fee_on_input: collect_fee_mode == 0,
        },
        token_x_mint,
        token_y_mint,
        reserve_x,
        reserve_y,
        oracle,
        status,
        pair_type,
        bin_array_bitmap: bitmap,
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
    let array_index = read_i64(data, 8)?;
    let base_bin_id = (array_index * MAX_BIN_PER_ARRAY) as i32;
    for i in 0..70usize {
        let off = 56 + i * 144;
        let amount_x = u128::from(read_u64(data, off)?);
        let amount_y = u128::from(read_u64(data, off + 8)?);
        let price_q64 = read_u128(data, off + 16)?;
        let liquidity_supply = read_u128(data, off + 32)?;
        let open_order_amount = u128::from(read_u64(data, off + 112)?);
        let bin_id = base_bin_id + i as i32;
        out_bins.insert(
            bin_id,
            BinState {
                bin_id,
                amount_x,
                amount_y,
                liquidity_supply,
                open_order_amount,
            },
        );
        if price_q64 > 0 {
            out_prices.insert(bin_id, price_q64);
        }
    }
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
    let mint_decimals = read_u64(data, 272)? as u8;
    let token_program = read_pubkey(data, 408)?;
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
/// The previous Q64.64-style `/2^64` shifts overstated DAMM outputs by
/// ~2^64 (constant saturated output regardless of input size).
pub fn quote_damm_v2_exact_in(
    pool: &DecodedDammV2Pool,
    amount_in: u128,
    a_to_b: bool,
) -> Result<(u128, u128, u128), String> {
    if pool.liquidity == 0 || pool.sqrt_price == 0 {
        return Err("DAMM v2 zero liquidity or sqrt_price".to_string());
    }
    let base_rate = u128::from(pool.cliff_fee_numerator).min(DLMM_MAX_FEE_RATE);
    let total_rate = if pool.dynamic_fee_initialized {
        dlmm_total_fee_rate(
            base_rate,
            pool.volatility_accumulator,
            u128::from(pool.bin_step),
            u128::from(pool.variable_fee_control),
            DLMM_MAX_FEE_RATE,
        )
        .map_err(|e| e.to_string())?
    } else {
        base_rate
    };
    if total_rate >= FEE_DENOMINATOR {
        return Err("DAMM v2 fee rate >= 100%".to_string());
    }
    let fee_in = dlmm_fee_amount(amount_in, total_rate, true).map_err(|e| e.to_string())?;
    let net_in = amount_in.saturating_sub(fee_in);
    if net_in == 0 {
        return Ok((0, fee_in, total_rate));
    }

    // Raw-integer sqrt price S (see doc comment): U256 helpers keep the
    // L*S / net*S products overflow-safe in u128 arithmetic.
    let l = pool.liquidity;
    let sp = pool.sqrt_price;
    let sp_min = pool.sqrt_min_price.max(1);
    let sp_max = pool.sqrt_max_price.max(sp);

    let out = if a_to_b {
        // next_sqrt_price = L * sp / (L + net_in * sp), clamped to [sp_min, sp]
        let next_sp = match net_in.checked_mul(sp) {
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
        let delta_sp = shift_l128_div(net_in, l)?;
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
    Ok((out, fee_in, total_rate))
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
pub fn find_program_address(seeds: &[&[u8]], program_id: &[u8; 32]) -> Result<([u8; 32], u8), String> {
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
        q.checked_add(1).ok_or_else(|| "mul_div_ceil overflow".to_string())
    } else {
        Ok(q)
    }
}

pub fn is_token_2022(owner: &str) -> bool {
    owner == TOKEN_2022_PROGRAM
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
        return Err(format!("BinArrayBitmapExtension too short: {} bytes", data.len()));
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

#[cfg(test)]
mod tests {
    use super::*;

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
        };
        // A->B: output must grow with input and stay small (≈8.7e6 at 1.22e9 in).
        let (out1, _, _) = quote_damm_v2_exact_in(&pool, 1_221_350_356, true).expect("a2b small");
        let (out2, _, _) = quote_damm_v2_exact_in(&pool, 12_213_503_560, true).expect("a2b 10x");
        assert!(out1 > 0 && out2 > out1, "monotonic: {out1} -> {out2}");
        assert!(out1 < 366_001_512_208, "out1 {out1} must be below real SOL vault");
        assert!(out2 < 366_001_512_208, "out2 {out2} must be below real SOL vault");
        // B->A: 10 SOL in buys ~1.34M token-A raw (dec6) at this pool's price.
        let (out_a, _, _) =
            quote_damm_v2_exact_in(&pool, 10_000_000_000, false).expect("b2a");
        assert!(
            out_a > 1_000_000_000_000 && out_a < 2_000_000_000_000,
            "b2a out_a={out_a} expected ~1.34e12 raw token A"
        );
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

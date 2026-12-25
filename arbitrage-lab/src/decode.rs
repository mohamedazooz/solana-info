//! On-chain account decoders for classic DLMM (`lb_clmm`).
//!
//! Layouts are derived field-by-field from the captured IDL
//! `Solana-DeFi-Knowledge/04-REFERENCES/dlmm.md` (`lb_clmm 0.12.0`):
//! - `LbPair` fields at lines 7076-7297, `StaticParameters` 8534-8629,
//!   `VariableParameters` 8992-9041, `RewardInfo` 8439-8493.
//! - `Bin` 5975-6072, `BinArray` 6075-6121, `BinArrayBitmapExtension` 6124-6165.
//! - Anchor discriminators at lines 5055-5072.
//!
//! All offsets below are **body offsets** (excluding the 8-byte discriminator).
//! Cross-check: `token_x_mint` body offset 80 + 8 = account offset 88, matching
//! the Quark DLMM mint-filter shape in `03-ARBITRAGE-HFT/RPCFAST-SOLANA-HFT-AND-QUARK.md`.
//! PDA derivation is deliberately NOT re-implemented here: production adapters
//! must use official SDK helpers (`derive_bin_array_pda` etc.) in `SOLANA-HFT`.

use std::collections::BTreeMap;
use std::fmt;

use crate::dlmm::{
    bin_array_index, requires_bitmap_extension, BinState, DlmmError, LbPairParams,
    MAX_BIN_PER_ARRAY,
};

pub const LB_PAIR_DISCRIMINATOR: [u8; 8] = [33, 11, 49, 98, 181, 101, 177, 13];
pub const BIN_ARRAY_DISCRIMINATOR: [u8; 8] = [92, 142, 92, 220, 5, 148, 70, 181];
pub const BITMAP_EXTENSION_DISCRIMINATOR: [u8; 8] = [80, 111, 124, 113, 55, 237, 18, 5];

pub const DISC_SIZE: usize = 8;
pub const LB_PAIR_BODY_SIZE: usize = 896; // +8 discriminator = 904 bytes total
pub const LB_PAIR_ACCOUNT_SIZE: usize = DISC_SIZE + LB_PAIR_BODY_SIZE;
pub const BIN_SIZE: usize = 144;
pub const BINS_PER_ARRAY: usize = 70;
pub const BIN_ARRAY_BODY_SIZE: usize = 48 + BINS_PER_ARRAY * BIN_SIZE; // 10_128
pub const BIN_ARRAY_ACCOUNT_SIZE: usize = DISC_SIZE + BIN_ARRAY_BODY_SIZE; // 10_136
pub const BITMAP_EXTENSION_BODY_SIZE: usize = 32 + 2 * 12 * 8 * 8; // 1_568
pub const BITMAP_EXTENSION_ACCOUNT_SIZE: usize = DISC_SIZE + BITMAP_EXTENSION_BODY_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    TooShort { needed: usize, actual: usize },
    BadDiscriminator { account: &'static str },
    InvalidField { field: &'static str },
    PoolDisabled,
    WrongPool,
    BitmapExtensionRequired,
    BinIdOutOfRange,
    MissingField { field: &'static str },
    InvalidBase64,
    InvalidNumber,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { needed, actual } => {
                write!(f, "account too short: need {needed} bytes, got {actual}")
            }
            Self::BadDiscriminator { account } => write!(f, "bad discriminator for {account}"),
            Self::InvalidField { field } => write!(f, "invalid value for field {field}"),
            Self::PoolDisabled => f.write_str("pool status is Disabled (1)"),
            Self::WrongPool => f.write_str("account belongs to a different LbPair"),
            Self::BitmapExtensionRequired => f.write_str(
                "bin array index outside inline bitmap requires bitmap extension (error 6036)",
            ),
            Self::BinIdOutOfRange => f.write_str("bin id outside i32 range"),
            Self::MissingField { field } => write!(f, "missing snapshot field {field}"),
            Self::InvalidBase64 => f.write_str("invalid base64 payload"),
            Self::InvalidNumber => f.write_str("invalid numeric value"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn body<'a>(
    data: &'a [u8],
    account: &'static str,
    expected_disc: &[u8; 8],
    min_total: usize,
) -> Result<&'a [u8], DecodeError> {
    if data.len() < min_total {
        return Err(DecodeError::TooShort {
            needed: min_total,
            actual: data.len(),
        });
    }
    if data[..8] != *expected_disc {
        return Err(DecodeError::BadDiscriminator { account });
    }
    Ok(&data[DISC_SIZE..])
}

fn u8_at(b: &[u8], off: usize) -> u8 {
    b[off]
}
fn u16_at(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn i32_at(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn u64_at(b: &[u8], off: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    u64::from_le_bytes(a)
}
fn i64_at(b: &[u8], off: usize) -> i64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    i64::from_le_bytes(a)
}
fn u128_at(b: &[u8], off: usize) -> u128 {
    let mut a = [0u8; 16];
    a.copy_from_slice(&b[off..off + 16]);
    u128::from_le_bytes(a)
}
fn pubkey_at(b: &[u8], off: usize) -> [u8; 32] {
    let mut a = [0u8; 32];
    a.copy_from_slice(&b[off..off + 32]);
    a
}

/// Decoded `LbPair` subset needed for quoting plus identity fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedLbPair {
    pub params: LbPairParams,
    pub token_x_mint: [u8; 32],
    pub token_y_mint: [u8; 32],
    pub reserve_x: [u8; 32],
    pub reserve_y: [u8; 32],
    pub pair_type: u8,
    pub status: u8,
    pub token_x_program_flag: u8,
    pub token_y_program_flag: u8,
    pub bin_array_bitmap: [u64; 16],
    pub last_updated_at: i64,
}

/// Decode an `LbPair` account (904 bytes incl. discriminator).
/// `has_referral` is a swap-time choice, not an on-chain field; it defaults
/// to `false` here and callers must set it explicitly when quoting.
pub fn decode_lb_pair(data: &[u8]) -> Result<DecodedLbPair, DecodeError> {
    let b = body(data, "LbPair", &LB_PAIR_DISCRIMINATOR, LB_PAIR_ACCOUNT_SIZE)?;

    // StaticParameters (dlmm.md:8542-8628), body offsets 0..32.
    let base_factor = u16_at(b, 0);
    let filter_period = u16_at(b, 2);
    let decay_period = u16_at(b, 4);
    let reduction_factor = u16_at(b, 6);
    let variable_fee_control = u32_at(b, 8);
    let max_volatility_accumulator = u32_at(b, 12);
    let protocol_share_bps = u16_at(b, 24);
    let base_fee_power_factor = u8_at(b, 26);
    let function_type = u8_at(b, 27);
    let collect_fee_mode = u8_at(b, 28);

    let limit_order_mode = match function_type {
        // Live pools commonly carry 0 (Undetermined/standard) or 1
        // (LiquidityMining); only 2 enables the limit-order fee path.
        0 | 1 => false,
        2 => true, // LimitOrder
        _ => {
            return Err(DecodeError::InvalidField {
                field: "function_type",
            })
        }
    };
    // Store the raw mode byte; the fee side is direction-dependent for
    // OnlyY (see `LbPairParams::fee_on_input_for`).
    if collect_fee_mode > 1 {
        return Err(DecodeError::InvalidField {
            field: "collect_fee_mode",
        });
    }
    if protocol_share_bps > 2_500 {
        return Err(DecodeError::InvalidField {
            field: "protocol_share",
        });
    }

    // VariableParameters (dlmm.md:9000-9041), body offsets 32..64.
    let volatility_accumulator = u32_at(b, 32);
    let volatility_reference = u32_at(b, 36);
    let index_reference = i32_at(b, 40);
    let last_update_timestamp = i64_at(b, 48);

    let status = u8_at(b, 74);
    if status != 0 {
        return Err(DecodeError::PoolDisabled);
    }

    let mut bitmap = [0u64; 16];
    for (i, word) in bitmap.iter_mut().enumerate() {
        *word = u64_at(b, 576 + i * 8);
    }

    Ok(DecodedLbPair {
        params: LbPairParams {
            active_id: i32_at(b, 68),
            bin_step_bps: u32::from(u16_at(b, 72)),
            base_factor: u128::from(base_factor),
            base_fee_power_factor,
            filter_period: u32::from(filter_period),
            decay_period: u32::from(decay_period),
            reduction_factor: u128::from(reduction_factor),
            variable_fee_control: u128::from(variable_fee_control),
            max_volatility_accumulator: u128::from(max_volatility_accumulator),
            volatility_accumulator: u128::from(volatility_accumulator),
            volatility_reference: u128::from(volatility_reference),
            index_reference,
            last_update_timestamp,
            protocol_share_bps,
            has_referral: false,
            limit_order_mode,
            collect_fee_mode,
        },
        token_x_mint: pubkey_at(b, 80),
        token_y_mint: pubkey_at(b, 112),
        reserve_x: pubkey_at(b, 144),
        reserve_y: pubkey_at(b, 176),
        pair_type: u8_at(b, 67),
        status,
        token_x_program_flag: u8_at(b, 864),
        token_y_program_flag: u8_at(b, 865),
        bin_array_bitmap: bitmap,
        last_updated_at: i64_at(b, 704),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedBin {
    pub amount_x: u128,
    pub amount_y: u128,
    pub price_q64: u128,
    pub liquidity_supply: u128,
    pub open_order_amount: u128,
    /// Bin offset 128 (widened u64), mirrors `BinState`.
    pub processed_order_remaining_amount: u128,
    /// Bin offset 140 flag, mirrors `BinState`.
    pub limit_order_ask_side: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBinArray {
    pub index: i64,
    pub version: u8,
    pub lb_pair: [u8; 32],
    pub bins: Vec<DecodedBin>,
}

/// Decode a `BinArray` account (70 bins).
pub fn decode_bin_array(data: &[u8]) -> Result<DecodedBinArray, DecodeError> {
    let b = body(
        data,
        "BinArray",
        &BIN_ARRAY_DISCRIMINATOR,
        BIN_ARRAY_ACCOUNT_SIZE,
    )?;
    let version = u8_at(b, 8);
    if version > 2 {
        return Err(DecodeError::InvalidField {
            field: "bin_array.version",
        });
    }
    let mut bins = Vec::with_capacity(BINS_PER_ARRAY);
    for i in 0..BINS_PER_ARRAY {
        let o = 48 + i * BIN_SIZE;
        bins.push(DecodedBin {
            amount_x: u128::from(u64_at(b, o)),
            amount_y: u128::from(u64_at(b, o + 8)),
            price_q64: u128_at(b, o + 16),
            liquidity_supply: u128_at(b, o + 32),
            open_order_amount: u128::from(u64_at(b, o + 112)),
            processed_order_remaining_amount: u128::from(u64_at(b, o + 128)),
            limit_order_ask_side: u8_at(b, o + 140) != 0,
        });
    }
    Ok(DecodedBinArray {
        index: i64_at(b, 0),
        version,
        lb_pair: pubkey_at(b, 16),
        bins,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBitmapExtension {
    pub lb_pair: [u8; 32],
    pub positive: [u64; 96],
    pub negative: [u64; 96],
}

/// Decode a `BinArrayBitmapExtension` account.
pub fn decode_bitmap_extension(data: &[u8]) -> Result<DecodedBitmapExtension, DecodeError> {
    let b = body(
        data,
        "BinArrayBitmapExtension",
        &BITMAP_EXTENSION_DISCRIMINATOR,
        BITMAP_EXTENSION_ACCOUNT_SIZE,
    )?;
    let mut positive = [0u64; 96];
    let mut negative = [0u64; 96];
    for (i, w) in positive.iter_mut().enumerate() {
        *w = u64_at(b, 32 + i * 8);
    }
    for (i, w) in negative.iter_mut().enumerate() {
        *w = u64_at(b, 800 + i * 8);
    }
    Ok(DecodedBitmapExtension {
        lb_pair: pubkey_at(b, 0),
        positive,
        negative,
    })
}

/// One immutable, single-slot snapshot bundle ready for quoting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotBundle {
    pub slot: u64,
    pub pool_address: [u8; 32],
    pub lb_pair: DecodedLbPair,
    pub bin_arrays: BTreeMap<i64, DecodedBinArray>,
    pub bitmap_extension: Option<DecodedBitmapExtension>,
}

impl SnapshotBundle {
    /// Expand decoded bin arrays into `quote_exact_in` inputs.
    /// Fails closed (`WrongPool`, `BitmapExtensionRequired`) instead of
    /// silently quoting from inconsistent or incomplete state.
    pub fn to_quote_inputs(&self) -> Result<(LbPairParams, BTreeMap<i32, BinState>), DecodeError> {
        let mut bins = BTreeMap::new();
        for (index, array) in &self.bin_arrays {
            if array.lb_pair != self.pool_address {
                return Err(DecodeError::WrongPool);
            }
            if requires_bitmap_extension(*index) && self.bitmap_extension.is_none() {
                return Err(DecodeError::BitmapExtensionRequired);
            }
            for (offset, bin) in array.bins.iter().enumerate() {
                let bin_id64 = index * MAX_BIN_PER_ARRAY + offset as i64;
                let bin_id = i32::try_from(bin_id64).map_err(|_| DecodeError::BinIdOutOfRange)?;
                debug_assert_eq!(bin_array_index(bin_id), *index);
                bins.insert(
                    bin_id,
                    BinState {
                        bin_id,
                        amount_x: bin.amount_x,
                        amount_y: bin.amount_y,
                        liquidity_supply: bin.liquidity_supply,
                        open_order_amount: bin.open_order_amount,
                        processed_order_remaining_amount: bin.processed_order_remaining_amount,
                        limit_order_ask_side: bin.limit_order_ask_side,
                    },
                );
            }
        }
        if let Some(ext) = &self.bitmap_extension {
            if ext.lb_pair != self.pool_address {
                return Err(DecodeError::WrongPool);
            }
        }
        Ok((self.lb_pair.params.clone(), bins))
    }

    pub fn quote_exact_in(
        &self,
        amount_in_raw: u128,
        swap_for_y: bool,
        now: i64,
        max_bins: usize,
    ) -> Result<crate::dlmm::DlmmQuote, DlmmError> {
        let (params, bins) = self
            .to_quote_inputs()
            .map_err(|_| DlmmError::IncompleteState)?;
        crate::dlmm::quote_exact_in(
            &params,
            &bins,
            amount_in_raw,
            swap_for_y,
            now,
            max_bins,
            (0, None),
            (0, None),
        )
    }
}

fn b64_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some(u32::from(c - b'A')),
        b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Strict standard-base64 decoder (with padding) for saved RPC account data.
pub fn base64_decode(input: &str) -> Result<Vec<u8>, DecodeError> {
    let bytes: Vec<u8> = input.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err(DecodeError::InvalidBase64);
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        if pad > 2 {
            return Err(DecodeError::InvalidBase64);
        }
        let mut vals = [0u32; 4];
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                vals[i] = 0;
            } else {
                vals[i] = b64_value(c).ok_or(DecodeError::InvalidBase64)?;
            }
        }
        let triple = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push((triple >> 16) as u8);
        if pad < 2 {
            out.push((triple >> 8) as u8);
        }
        if pad < 1 {
            out.push(triple as u8);
        }
    }
    Ok(out)
}

/// Parse a minimal text snapshot (saved RPC account dumps, base64 values):
/// ```text
/// slot=12345
/// pool=<base64 32 bytes>
/// lb_pair=<base64 account data>
/// bitmap_extension=<base64 account data>   (optional)
/// bin_array_<index>=<base64 account data>
/// ```
pub fn parse_snapshot_text(text: &str) -> Result<SnapshotBundle, DecodeError> {
    let field = |name: &str| -> Option<String> {
        text.lines().find_map(|l| {
            l.trim()
                .strip_prefix(&format!("{name}="))
                .map(str::to_string)
        })
    };
    let slot: u64 = field("slot")
        .ok_or(DecodeError::MissingField { field: "slot" })?
        .trim()
        .parse()
        .map_err(|_| DecodeError::InvalidNumber)?;
    let pool_raw = base64_decode(
        field("pool")
            .ok_or(DecodeError::MissingField { field: "pool" })?
            .trim(),
    )?;
    if pool_raw.len() != 32 {
        return Err(DecodeError::InvalidField { field: "pool" });
    }
    let mut pool_address = [0u8; 32];
    pool_address.copy_from_slice(&pool_raw);

    let lb_raw = base64_decode(
        field("lb_pair")
            .ok_or(DecodeError::MissingField { field: "lb_pair" })?
            .trim(),
    )?;
    let lb_pair = decode_lb_pair(&lb_raw)?;

    let bitmap_extension = match field("bitmap_extension") {
        Some(v) if !v.trim().is_empty() => {
            Some(decode_bitmap_extension(&base64_decode(v.trim())?)?)
        }
        _ => None,
    };

    let mut bin_arrays = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("bin_array_") else {
            continue;
        };
        let Some((idx, value)) = rest.split_once('=') else {
            continue;
        };
        let index: i64 = idx.trim().parse().map_err(|_| DecodeError::InvalidNumber)?;
        let decoded = decode_bin_array(&base64_decode(value.trim())?)?;
        if decoded.index != index {
            return Err(DecodeError::InvalidField {
                field: "bin_array.index",
            });
        }
        bin_arrays.insert(index, decoded);
    }
    Ok(SnapshotBundle {
        slot,
        pool_address,
        lb_pair,
        bin_arrays,
        bitmap_extension,
    })
}

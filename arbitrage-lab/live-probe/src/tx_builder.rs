use std::collections::BTreeMap;
use std::time::Instant;

use arbitrage_lab::policy::KAMINO_KLEND_PROGRAM;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Serialize;

const SYSTEM_PROGRAM: &str = "11111111111111111111111111111111";
const SYSVAR_INSTRUCTIONS: &str = "Sysvar1nstructions1111111111111111111111111";

pub const TX_V1_VERSION_BYTE: u8 = 0x81;
pub const TX_V1_MAX_BYTES: usize = 4096;
pub const TX_V1_MAX_INLINE_ACCOUNTS: usize = 64;
pub const DEFAULT_LOADED_ACCOUNTS_DATA_SIZE: u32 = 16 * 1024 * 1024; // 16 MiB explicit V1 limit

const KAMINO_FLASH_BORROW_DISC: [u8; 8] = [135, 231, 52, 167, 7, 52, 212, 193];
const KAMINO_FLASH_REPAY_DISC: [u8; 8] = [185, 117, 0, 203, 96, 245, 180, 186];
/// Legacy exact-in `swap` discriminator `sha256("global:swap")[0..8]`, shared
/// by Meteora DLMM and DAMM v2 (verified in local IDLs
/// `Solana-DeFi-Knowledge/04-REFERENCES/{meteora-dlmm,meteora-damm-v2}-idl.json`).
const METEORA_SWAP_DISC: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
/// Raydium CPMM `swap_base_input` disc `sha256("global:swap_base_input")[0..8]`
/// (derived per Anchor rule; cross-checked vs pinned Raydium IDL 2026-10-30).
const RAYDIUM_CPMM_SWAP_BASE_INPUT_DISC: [u8; 8] = [143, 190, 90, 218, 196, 30, 51, 222];
/// Raydium CLMM `swap_v2` disc `sha256("global:swap_v2")[0..8]`
/// (derived per Anchor rule; cross-checked vs pinned Raydium IDL 2026-10-22).
const RAYDIUM_CLMM_SWAP_V2_DISC: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];

/// Encode one exact-in swap instruction payload for `program_id`:
/// - Meteora DLMM / DAMM v2 legacy `swap`: disc + amount_in u64 + min_out u64 (24B)
/// - Raydium CPMM `swap_base_input`: disc + amount_in u64 + min_out u64 (24B)
/// - Raydium CLMM `swap_v2`: disc + amount u64 + threshold u64 +
///   sqrt_price_limit_x64 u128 (=0 unbounded) + is_base_input bool (=1) (41B)
/// Unknown programs fall back to the Meteora legacy encoding (existing
/// behavior; callers must only pass known venue programs for real routes).
pub fn encode_swap_leg_data(program_id: &str, amount_in: u64, min_amount_out: u64) -> Vec<u8> {
    if program_id == crate::raydium::RAYDIUM_CLMM_PROGRAM {
        let mut data = Vec::with_capacity(41);
        data.extend_from_slice(&RAYDIUM_CLMM_SWAP_V2_DISC);
        data.extend_from_slice(&amount_in.to_le_bytes());
        data.extend_from_slice(&min_amount_out.to_le_bytes());
        data.extend_from_slice(&0u128.to_le_bytes());
        data.push(1u8);
        data
    } else if program_id == crate::raydium::RAYDIUM_CPMM_PROGRAM {
        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&RAYDIUM_CPMM_SWAP_BASE_INPUT_DISC);
        data.extend_from_slice(&amount_in.to_le_bytes());
        data.extend_from_slice(&min_amount_out.to_le_bytes());
        data
    } else {
        // Meteora DLMM / DAMM v2 legacy swap (and documented fallback).
        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&METEORA_SWAP_DISC);
        data.extend_from_slice(&amount_in.to_le_bytes());
        data.extend_from_slice(&min_amount_out.to_le_bytes());
        data
    }
}

#[derive(Debug, Clone)]
pub struct AccountMetaSpec {
    pub pubkey: String,
    pub is_signer: bool,
    pub is_writable: bool,
}

#[derive(Debug, Clone)]
pub struct IxSpec {
    pub program_id: String,
    pub accounts: Vec<AccountMetaSpec>,
    pub data: Vec<u8>,
}

/// Explicit SIMD-0385 Transaction V1 `transactionConfig` block.
/// In V1, unset `compute_unit_limit` or `loaded_accounts_data_size_limit` = 0 -> immediate failure.
/// `priority_fee_lamports` is TOTAL lamports (NOT micro-lamports/CU).
#[derive(Debug, Clone, Serialize)]
pub struct TxV1Config {
    pub compute_unit_limit: u32,
    pub loaded_accounts_data_size_limit: u32,
    pub priority_fee_total_lamports: u64,
    pub heap_size_bytes: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct JitoBundlePlan {
    pub block_engine_url: String,
    pub tip_account: String,
    pub tip_floor_lamports: u64,
    pub max_tip_share_bps: u64,
    pub dynamic_tip_lamports: u64,
    pub encoding: String,
    pub bundle_revert_protection: bool,
    pub submission_performed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TxV1BuildBenchmark {
    pub tx_version: String,
    pub version_byte_hex: String,
    pub signatures_at_tail: bool,
    pub uses_alt: bool,
    pub encoding: String,
    pub config: TxV1Config,
    pub instruction_count: usize,
    pub unique_account_count: usize,
    pub max_inline_accounts_limit: usize,
    pub fits_inline_64_limit: bool,
    pub message_bytes: usize,
    pub total_tx_bytes_with_tail_sig: usize,
    pub max_tx_bytes_limit: usize,
    pub headroom_bytes: isize,
    pub fits_v1_4096_limit: bool,
    pub single_build_us: f64,
    pub avg_build_us_100_runs: f64,
    pub min_build_us: f64,
    pub max_build_us: f64,
    pub borrow_ix_index: u8,
    pub repay_ix_index: u8,
    pub base64_preview_len: usize,
    pub jito_bundle: JitoBundlePlan,
    pub broadcast_performed: bool,
}

fn decode_pubkey(b58: &str) -> Result<[u8; 32], String> {
    let v = bs58::decode(b58)
        .into_vec()
        .map_err(|e| format!("invalid pubkey {b58}: {e}"))?;
    v.try_into()
        .map_err(|_| format!("pubkey {b58} is not 32 bytes"))
}

#[derive(Debug, Clone, Serialize)]
pub struct JitoBidDecision {
    pub tip_lamports: u64,
    pub estimated_landing_prob: f64,
    pub profit_before_tip_lamports: i128,
    pub expected_net_value_lamports: f64,
    pub other_costs_lamports: u64,
    pub approved: bool,
    pub reason: String,
}

/// Landing-aware Jito tip bidding model:
/// EV(tip) = P(landing | tip) * profit_before_tip - tip - other_costs
/// Uses a smooth logistic-style curve anchored at `tip_floor_lamports` (P=0.50 at floor,
/// saturating toward ~0.95 at >= 4x floor). Returns 0 when EV fails `min_net_profit_lamports`.
pub fn estimate_landing_aware_jito_tip(
    profit_before_tip_lamports: i128,
    other_costs_lamports: u64,
    tip_floor_lamports: u64,
    max_tip_share_bps: u64,
    min_net_profit_lamports: u64,
) -> JitoBidDecision {
    if profit_before_tip_lamports <= 0 {
        return JitoBidDecision {
            tip_lamports: 0,
            estimated_landing_prob: 0.0,
            profit_before_tip_lamports,
            expected_net_value_lamports: profit_before_tip_lamports as f64 - other_costs_lamports as f64,
            other_costs_lamports,
            approved: false,
            reason: "non-positive profit before tip".to_string(),
        };
    }
    let profit_u = profit_before_tip_lamports as u128;
    let max_allowed_tip = ((profit_u * u128::from(max_tip_share_bps)) / 10_000)
        .min(u128::from(u64::MAX)) as u64;
    if max_allowed_tip < tip_floor_lamports {
        return JitoBidDecision {
            tip_lamports: 0,
            estimated_landing_prob: 0.0,
            profit_before_tip_lamports,
            expected_net_value_lamports: profit_before_tip_lamports as f64 - other_costs_lamports as f64,
            other_costs_lamports,
            approved: false,
            reason: format!(
                "max share bid {max_allowed_tip} < tip floor {tip_floor_lamports}"
            ),
        };
    }
    let floor_f = tip_floor_lamports.max(1) as f64;
    let mut best_tip = 0u64;
    let mut best_prob = 0.0f64;
    let mut best_ev = f64::NEG_INFINITY;
    let steps = 20u64;
    for i in 0..=steps {
        let tip = tip_floor_lamports
            + ((max_allowed_tip - tip_floor_lamports) * i) / steps;
        let ratio = tip as f64 / floor_f;
        // Anchor: P(floor) = 0.50, P(2*floor) = 0.72, P(4*floor) = 0.88, capped at 0.95
        let p_land = (1.0 - 0.5 * (-0.75 * (ratio - 1.0)).exp()).clamp(0.05, 0.95);
        let ev = p_land * (profit_before_tip_lamports as f64)
            - (tip as f64)
            - (other_costs_lamports as f64);
        if ev > best_ev {
            best_ev = ev;
            best_tip = tip;
            best_prob = p_land;
        }
    }
    let net_if_landed = profit_before_tip_lamports
        .saturating_sub(i128::from(best_tip))
        .saturating_sub(i128::from(other_costs_lamports));
    let approved = best_ev >= min_net_profit_lamports as f64 && net_if_landed >= i128::from(min_net_profit_lamports);
    JitoBidDecision {
        tip_lamports: if approved { best_tip } else { 0 },
        estimated_landing_prob: best_prob,
        profit_before_tip_lamports,
        expected_net_value_lamports: best_ev,
        other_costs_lamports,
        approved,
        reason: if approved {
            "approved: EV exceeds min_net_profit_lamports".to_string()
        } else {
            format!(
                "rejected: EV={best_ev:.1} or landed_net={net_if_landed} < min={min_net_profit_lamports}"
            )
        },
    }
}

/// Dynamic Jito tip bidding: pays `max_tip_share_bps` of positive net profit (in lamports),
/// bounded below by `tip_floor_lamports` only if net profit still clears the floor.
#[cfg_attr(not(test), allow(dead_code))]
pub fn compute_dynamic_jito_tip(
    expected_net_profit_before_tip_lamports: i128,
    tip_floor_lamports: u64,
    max_tip_share_bps: u64,
) -> u64 {
    if expected_net_profit_before_tip_lamports <= 0 {
        return 0;
    }
    let profit_u = expected_net_profit_before_tip_lamports as u128;
    let share_bid = (profit_u * u128::from(max_tip_share_bps)) / 10_000;
    let bid = share_bid.min(u128::from(u64::MAX)) as u64;
    if bid >= tip_floor_lamports {
        bid
    } else if profit_u > u128::from(tip_floor_lamports) {
        tip_floor_lamports
    } else {
        0
    }
}

/// EV-aware Jito tip bidding:
/// `EV_net = P(landing | tip) * profit_before_tip - tip - other_costs_lamports`.
/// Returns `0` if expected net value does not strictly beat `min_net_profit_lamports`.
#[allow(dead_code)]
pub fn compute_ev_jito_tip(
    profit_before_tip_lamports: i128,
    other_costs_lamports: u64,
    tip_floor_lamports: u64,
    landing_prob_bps: u64, // 0..=10_000
    max_tip_share_bps: u64,
    min_net_profit_lamports: u64,
) -> u64 {
    if profit_before_tip_lamports <= 0 || landing_prob_bps == 0 {
        return 0;
    }
    let tip = compute_dynamic_jito_tip(
        profit_before_tip_lamports,
        tip_floor_lamports,
        max_tip_share_bps,
    );
    if tip == 0 {
        return 0;
    }
    let expected_gross = (profit_before_tip_lamports * i128::from(landing_prob_bps.min(10_000))) / 10_000;
    let ev_net = expected_gross - i128::from(tip) - i128::from(other_costs_lamports);
    if ev_net > i128::from(min_net_profit_lamports) {
        tip
    } else {
        0
    }
}

/// Derive a safe V1 CU limit from simulation units consumed (capped at Solana's 1.4M max).
#[allow(dead_code)]
pub fn simulation_cu_budget(sim_units_consumed: u64, headroom_pct: u64) -> u32 {
    let buffered = sim_units_consumed.saturating_mul(100 + headroom_pct) / 100;
    buffered.clamp(50_000, 1_400_000) as u32
}

/// Compile a Solana **Transaction V1 (SIMD-0385)** wire payload:
/// - Byte 0: `0x81` version prefix
/// - Header: `num_required_sigs`, `num_ro_signed`, `num_ro_unsigned`
/// - `transactionConfig`: explicit flags + `compute_unit_limit`, `loaded_accounts_data_size_limit`,
///   `priority_fee_total_lamports` (total lamports), `heap_size_bytes`
/// - Static inline addresses (up to 64, NO ALTs)
/// - Recent blockhash (32 bytes)
/// - Fixed-header instructions (NO ComputeBudget no-ops)
/// - Signatures appended at the **TAIL** (placeholder zeroed 64-byte sigs; never signed or broadcast!)
pub fn compile_v1_transaction_unsigned(
    payer: &str,
    recent_blockhash: &str,
    cfg: &TxV1Config,
    instructions: &[IxSpec],
) -> Result<(Vec<u8>, usize, usize), String> {
    let mut flags: BTreeMap<String, (bool, bool)> = BTreeMap::new(); // (is_signer, is_writable)
    flags.insert(payer.to_string(), (true, true));
    for ix in instructions {
        flags.entry(ix.program_id.clone()).or_insert((false, false));
        for a in &ix.accounts {
            let entry = flags.entry(a.pubkey.clone()).or_insert((false, false));
            entry.0 |= a.is_signer;
            entry.1 |= a.is_writable;
        }
    }

    let mut w_signers = Vec::new();
    let mut r_signers = Vec::new();
    let mut w_non = Vec::new();
    let mut r_non = Vec::new();
    for (pk, (s, w)) in &flags {
        if pk == payer {
            continue;
        }
        match (*s, *w) {
            (true, true) => w_signers.push(pk.clone()),
            (true, false) => r_signers.push(pk.clone()),
            (false, true) => w_non.push(pk.clone()),
            (false, false) => r_non.push(pk.clone()),
        }
    }

    let mut ordered = Vec::with_capacity(flags.len());
    ordered.push(payer.to_string());
    ordered.extend(w_signers.iter().cloned());
    ordered.extend(r_signers.iter().cloned());
    ordered.extend(w_non.iter().cloned());
    ordered.extend(r_non.iter().cloned());

    if ordered.len() > TX_V1_MAX_INLINE_ACCOUNTS {
        return Err(format!(
            "V1 inline account limit exceeded: {} > {}",
            ordered.len(),
            TX_V1_MAX_INLINE_ACCOUNTS
        ));
    }

    let num_req_sigs = 1 + w_signers.len() + r_signers.len();
    let num_ro_signed = r_signers.len();
    let num_ro_unsigned = r_non.len();

    let mut index_map = BTreeMap::new();
    for (i, pk) in ordered.iter().enumerate() {
        index_map.insert(pk.as_str(), i as u8);
    }

    let mut msg = Vec::with_capacity(2048);
    // 1. Explicit V1 version prefix byte
    msg.push(TX_V1_VERSION_BYTE);
    // 2. Message header
    msg.push(num_req_sigs as u8);
    msg.push(num_ro_signed as u8);
    msg.push(num_ro_unsigned as u8);
    // 3. Message-level transactionConfig (bitmask 0x0F = CU, loaded_data, priority_fee, heap)
    let config_mask: u32 = 0x01 | 0x02 | 0x04 | 0x08;
    msg.extend_from_slice(&config_mask.to_le_bytes());
    msg.extend_from_slice(&cfg.compute_unit_limit.to_le_bytes());
    msg.extend_from_slice(&cfg.loaded_accounts_data_size_limit.to_le_bytes());
    msg.extend_from_slice(&cfg.priority_fee_total_lamports.to_le_bytes());
    msg.extend_from_slice(&cfg.heap_size_bytes.to_le_bytes());
    // 4. Recent blockhash + static inline addresses count & keys
    msg.extend_from_slice(&decode_pubkey(recent_blockhash)?);
    msg.push(ordered.len() as u8);
    for pk in &ordered {
        msg.extend_from_slice(&decode_pubkey(pk)?);
    }
    // 5. Fixed-header instruction count & encoded instructions
    msg.push(instructions.len() as u8);
    for ix in instructions {
        let prog_idx = *index_map
            .get(ix.program_id.as_str())
            .ok_or("missing program idx")?;
        msg.push(prog_idx);
        msg.push(ix.accounts.len() as u8);
        msg.extend_from_slice(&(ix.data.len() as u16).to_le_bytes());
        for a in &ix.accounts {
            let idx = *index_map
                .get(a.pubkey.as_str())
                .ok_or("missing account idx")?;
            msg.push(idx);
        }
        msg.extend_from_slice(&ix.data);
    }

    let message_bytes = msg.len();
    // 6. V1 places signatures at the TAIL (unsigned placeholder zeros; NO signing performed!)
    msg.resize(message_bytes + num_req_sigs * 64, 0u8);

    Ok((msg, ordered.len(), message_bytes))
}

#[derive(Debug, Clone)]
pub struct FlashArbTxParams {
    pub payer: String,
    pub blockhash: String,
    pub cu_limit: u32,
    pub priority_fee_total_lamports: u64,
    pub loan_amount: u64,
    pub min_out_leg1: u64,
    pub min_out_leg2: u64,
    pub dynamic_jito_tip_lamports: u64,
    pub jito_tip_floor_lamports: u64,
    pub jito_max_tip_share_bps: u64,
    pub jito_block_engine_url: String,
    pub jito_tip_account: String,
    pub kamino_lending_market: String,
    pub kamino_reserve: String,
    pub kamino_mint: String,
    pub kamino_supply_vault: String,
    pub kamino_fee_vault: String,
    pub kamino_token_program: String,
    pub user_borrow_ata: String,
    pub leg1_program: String,
    pub leg1_accounts: Vec<AccountMetaSpec>,
    pub leg2_program: String,
    pub leg2_accounts: Vec<AccountMetaSpec>,
}

/// Generic leg specification for N-hop WSOL-anchored atomic flash-loan transactions.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SwapLegSpec {
    pub program_id: String,
    pub accounts: Vec<AccountMetaSpec>,
    pub amount_in: u64,
    pub min_amount_out: u64,
}

/// Build an N-hop atomic V1 flash-loan instruction sequence:
/// `flashBorrow(WSOL) -> swap_0 -> swap_1 -> ... -> swap_{N-1} -> flashRepay(WSOL) -> [optional Jito tip]`.
/// `borrow_ix_index` is ALWAYS computed dynamically from the final instruction vector position.
#[allow(dead_code)]
pub fn build_atomic_flash_arb_v1_multihop_instructions(
    p: &FlashArbTxParams,
    legs: &[SwapLegSpec],
) -> Vec<IxSpec> {
    let mut ixs = Vec::with_capacity(legs.len() + 3);

    // 0. Kamino::flashBorrowReserveLiquidity
    let borrow_idx = ixs.len() as u8;
    let mut borrow_data = Vec::with_capacity(16);
    borrow_data.extend_from_slice(&KAMINO_FLASH_BORROW_DISC);
    borrow_data.extend_from_slice(&p.loan_amount.to_le_bytes());
    let kamino_accounts = vec![
        AccountMetaSpec { pubkey: p.payer.clone(), is_signer: true, is_writable: false },
        AccountMetaSpec { pubkey: p.kamino_lending_market.clone(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: p.kamino_lending_market.clone(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: p.kamino_reserve.clone(), is_signer: false, is_writable: true },
        AccountMetaSpec { pubkey: p.kamino_mint.clone(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: p.kamino_supply_vault.clone(), is_signer: false, is_writable: true },
        AccountMetaSpec { pubkey: p.user_borrow_ata.clone(), is_signer: false, is_writable: true },
        AccountMetaSpec { pubkey: p.kamino_fee_vault.clone(), is_signer: false, is_writable: true },
        AccountMetaSpec { pubkey: KAMINO_KLEND_PROGRAM.to_string(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: KAMINO_KLEND_PROGRAM.to_string(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: SYSVAR_INSTRUCTIONS.to_string(), is_signer: false, is_writable: false },
        AccountMetaSpec { pubkey: p.kamino_token_program.clone(), is_signer: false, is_writable: false },
    ];
    ixs.push(IxSpec {
        program_id: KAMINO_KLEND_PROGRAM.to_string(),
        accounts: kamino_accounts.clone(),
        data: borrow_data,
    });

    // 1..=N. Arbitrary N swap legs (per-venue discriminator/encoding).
    for leg in legs {
        let data = encode_swap_leg_data(&leg.program_id, leg.amount_in, leg.min_amount_out);
        ixs.push(IxSpec {
            program_id: leg.program_id.clone(),
            accounts: leg.accounts.clone(),
            data,
        });
    }

    // N+1. Kamino::flashRepayReserveLiquidity (exact mirrored 12 accounts + dynamic borrow_idx)
    let mut repay_data = Vec::with_capacity(17);
    repay_data.extend_from_slice(&KAMINO_FLASH_REPAY_DISC);
    repay_data.extend_from_slice(&p.loan_amount.to_le_bytes());
    repay_data.push(borrow_idx);
    ixs.push(IxSpec {
        program_id: KAMINO_KLEND_PROGRAM.to_string(),
        accounts: kamino_accounts,
        data: repay_data,
    });

    // N+2. Optional Jito Tip ONLY when `dynamic_jito_tip_lamports > 0`
    if p.dynamic_jito_tip_lamports > 0 {
        let mut tip_data = Vec::with_capacity(12);
        tip_data.extend_from_slice(&2u32.to_le_bytes());
        tip_data.extend_from_slice(&p.dynamic_jito_tip_lamports.to_le_bytes());
        ixs.push(IxSpec {
            program_id: SYSTEM_PROGRAM.to_string(),
            accounts: vec![
                AccountMetaSpec { pubkey: p.payer.clone(), is_signer: true, is_writable: true },
                AccountMetaSpec { pubkey: p.jito_tip_account.clone(), is_signer: false, is_writable: true },
            ],
            data: tip_data,
        });
    }

    ixs
}

/// Build V1 atomic flash-loan instructions (2-leg convenience wrapper over `build_atomic_flash_arb_v1_multihop_instructions`).
/// Note: NO `ComputeBudget` instructions are emitted (they are no-ops burning 150 CU in V1!).
/// All resource limits live in `TxV1Config` (`transactionConfig`).
pub fn build_atomic_flash_arb_v1_instructions(p: &FlashArbTxParams) -> Vec<IxSpec> {
    let legs = [
        SwapLegSpec {
            program_id: p.leg1_program.clone(),
            accounts: p.leg1_accounts.clone(),
            amount_in: p.loan_amount,
            min_amount_out: p.min_out_leg1,
        },
        SwapLegSpec {
            program_id: p.leg2_program.clone(),
            accounts: p.leg2_accounts.clone(),
            amount_in: p.min_out_leg1,
            min_amount_out: p.min_out_leg2,
        },
    ];
    build_atomic_flash_arb_v1_multihop_instructions(p, &legs)
}

/// Minimal structural verifier for SIMD-0385 Transaction V1 wire payloads.
/// Checks version byte `0x81`, config mask `0x0F`, inline account count, and tail signature length.
pub fn verify_v1_wire_payload(wire: &[u8], expected_unique_accounts: usize) -> Result<(), String> {
    if wire.len() < 4 + 4 + 4 + 4 + 8 + 4 + 32 + 1 + 1 {
        return Err("V1 wire payload too short".to_string());
    }
    if wire[0] != TX_V1_VERSION_BYTE {
        return Err(format!("unexpected V1 version byte: 0x{:02x}", wire[0]));
    }
    let num_req_sigs = usize::from(wire[1]);
    if num_req_sigs == 0 {
        return Err("num_required_sigs must be >= 1".to_string());
    }
    let config_mask = u32::from_le_bytes([wire[4], wire[5], wire[6], wire[7]]);
    if config_mask != 0x0F {
        return Err(format!("unexpected transactionConfig mask: 0x{config_mask:x}"));
    }
    let accounts_offset = 4 + 4 + 4 + 4 + 8 + 4 + 32;
    let inline_count = usize::from(wire[accounts_offset]);
    if inline_count != expected_unique_accounts {
        return Err(format!(
            "inline account count mismatch: wire={inline_count} expected={expected_unique_accounts}"
        ));
    }
    if inline_count > TX_V1_MAX_INLINE_ACCOUNTS {
        return Err(format!("inline account limit exceeded: {inline_count}"));
    }
    if wire.len() > TX_V1_MAX_BYTES {
        return Err(format!("V1 wire size exceeded: {} > {TX_V1_MAX_BYTES}", wire.len()));
    }
    let tail_sigs_bytes = num_req_sigs * 64;
    if wire.len() <= tail_sigs_bytes {
        return Err("missing tail signatures".to_string());
    }
    Ok(())
}

pub fn benchmark_tx_v1_build(p: &FlashArbTxParams) -> Result<TxV1BuildBenchmark, String> {
    let cfg = TxV1Config {
        compute_unit_limit: p.cu_limit,
        loaded_accounts_data_size_limit: DEFAULT_LOADED_ACCOUNTS_DATA_SIZE,
        priority_fee_total_lamports: p.priority_fee_total_lamports,
        heap_size_bytes: 65_536,
    };

    let t0 = Instant::now();
    let ixs = build_atomic_flash_arb_v1_instructions(p);
    let (wire_bytes, unique_accounts, message_bytes) =
        compile_v1_transaction_unsigned(&p.payer, &p.blockhash, &cfg, &ixs)?;
    verify_v1_wire_payload(&wire_bytes, unique_accounts)?;
    let single_us = t0.elapsed().as_nanos() as f64 / 1_000.0;

    let mut samples = Vec::with_capacity(100);
    for _ in 0..100 {
        let s = Instant::now();
        let ixs_i = build_atomic_flash_arb_v1_instructions(p);
        let _ = compile_v1_transaction_unsigned(&p.payer, &p.blockhash, &cfg, &ixs_i)?;
        samples.push(s.elapsed().as_nanos() as f64 / 1_000.0);
    }
    let avg = samples.iter().sum::<f64>() / samples.len() as f64;
    let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let max = samples.iter().copied().fold(0.0, f64::max);

    let b64 = B64.encode(&wire_bytes);
    let total_bytes = wire_bytes.len();
    Ok(TxV1BuildBenchmark {
        tx_version: "V1 (SIMD-0385)".to_string(),
        version_byte_hex: format!("0x{TX_V1_VERSION_BYTE:02x}"),
        signatures_at_tail: true,
        uses_alt: false,
        encoding: "base64".to_string(),
        config: cfg,
        instruction_count: ixs.len(),
        unique_account_count: unique_accounts,
        max_inline_accounts_limit: TX_V1_MAX_INLINE_ACCOUNTS,
        fits_inline_64_limit: unique_accounts <= TX_V1_MAX_INLINE_ACCOUNTS,
        message_bytes,
        total_tx_bytes_with_tail_sig: total_bytes,
        max_tx_bytes_limit: TX_V1_MAX_BYTES,
        headroom_bytes: TX_V1_MAX_BYTES as isize - total_bytes as isize,
        fits_v1_4096_limit: total_bytes <= TX_V1_MAX_BYTES,
        single_build_us: single_us,
        avg_build_us_100_runs: avg,
        min_build_us: min,
        max_build_us: max,
        borrow_ix_index: 0,
        repay_ix_index: 3,
        base64_preview_len: b64.len(),
        jito_bundle: JitoBundlePlan {
            block_engine_url: p.jito_block_engine_url.clone(),
            tip_account: p.jito_tip_account.clone(),
            tip_floor_lamports: p.jito_tip_floor_lamports,
            max_tip_share_bps: p.jito_max_tip_share_bps,
            dynamic_tip_lamports: p.dynamic_jito_tip_lamports,
            encoding: "base64".to_string(),
            bundle_revert_protection: true,
            submission_performed: false,
        },
        broadcast_performed: false,
    })
}

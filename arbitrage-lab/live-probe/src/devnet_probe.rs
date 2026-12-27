use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::{json, Value};

use crate::decode::{
    decode_bin_array_for_pair, decode_bitmap_extension_indices_for_pair, decode_kamino_reserve,
    decode_lb_pair, decode_mint_transfer_hook_program, derive_ata, derive_bin_array_pda,
    derive_bitmap_extension_pda, is_token_2022, mint_transfer_fee_terms, DLMM_LB_PAIR_DISC,
    SPL_TOKEN_PROGRAM, WSOL_MINT,
};
use crate::optimizer::{optimize_route, ExecutionMode, FeeInputs, LivePool};
use crate::tx_builder::{
    build_atomic_flash_arb_v1_multihop_instructions, compile_v1_transaction_unsigned,
    AccountMetaSpec, AtaCreationSpec, FlashArbTxParams, SwapLegSpec, TxV1Config,
};

const KLEND_PROGRAM: &str = "KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD";
const DLMM_PROGRAM: &str = arbitrage_lab::policy::METEORA_DLMM_PROGRAM;
/// Solana `getMultipleAccounts` hard limit per request.
const MAX_ATOMIC_ACCOUNTS: usize = 100;
/// Fixed (non-BinArray) accounts in one route snapshot: 2 pools + 2 bitmap
/// extensions + Kamino reserve + supply vault + fee vault + 2 mints.
const FIXED_ROUTE_ACCOUNTS: usize = 9;

/// Per-pool directional BinArray budget so the FINAL atomic snapshot
/// (fixed + 2 pools' arrays) never exceeds the 100-account RPC limit.
fn per_pool_array_cap() -> usize {
    MAX_ATOMIC_ACCOUNTS.saturating_sub(FIXED_ROUTE_ACCOUNTS) / 2
}

/// Nearest populated BinArrays in the actual swap direction from the
/// active array (`swap_for_y` = X->Y walks descending bin ids), always
/// including the active array itself. Pure function — unit-tested.
fn select_directional_arrays(
    center: i64,
    populated: &[i64],
    swap_for_y: bool,
    cap: usize,
) -> Vec<i64> {
    let mut in_dir: Vec<i64> = populated
        .iter()
        .copied()
        .filter(|idx| {
            if swap_for_y {
                *idx <= center
            } else {
                *idx >= center
            }
        })
        .collect();
    in_dir.sort_by_key(|idx| idx.abs_diff(center));
    in_dir.truncate(cap);
    if !in_dir.contains(&center) {
        in_dir.push(center);
    }
    in_dir.sort_unstable();
    in_dir.dedup();
    in_dir
}

/// Bucket a quote/snapshot failure string into an honest rejection class.
/// Missing coverage is NEVER reported as insufficient liquidity.
fn classify_rejection(msg: &str) -> &'static str {
    if msg.contains("populated BinArray")
        || msg.contains("BitmapExtension")
        || msg.contains("incomplete directional coverage")
    {
        "incomplete_coverage"
    } else if msg.contains("insufficient directional")
        || msg.contains("no fetched bin")
        || msg.contains("no populated")
    {
        "insufficient_liquidity"
    } else if msg.contains("no feasible quote") {
        "no_feasible_quote"
    } else if msg.contains("zero output") {
        "zero_output"
    } else if msg.contains("owner mismatch") || msg.contains("mint mismatch") {
        "snapshot_invalid"
    } else {
        "other_quote_error"
    }
}
type RpcAccount = Option<(String, Vec<u8>)>;
type AccountBatch = (u64, Vec<RpcAccount>);

fn rpc(url: &str, method: &str, params: Value) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    let body = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
    let response = agent
        .post(url)
        .send_json(body)
        .map_err(|e| crate::rpc::redact_url_query(&e.to_string()))?;
    let value: Value = response
        .into_json()
        .map_err(|e| format!("invalid RPC JSON: {e}"))?;
    if let Some(error) = value.get("error") {
        return Err(format!("{method} RPC error: {error}"));
    }
    Ok(value)
}

fn account_data(value: &Value) -> Result<Vec<u8>, String> {
    let encoded = value
        .get("data")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .ok_or_else(|| "account has no base64 data".to_string())?;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| format!("base64 decode: {e}"))
}

fn get_multiple(url: &str, keys: &[String]) -> Result<AccountBatch, String> {
    if keys.is_empty() || keys.len() > 100 {
        return Err(format!(
            "atomic account batch size {} outside 1..=100",
            keys.len()
        ));
    }
    let response = rpc(
        url,
        "getMultipleAccounts",
        json!([keys, {"encoding":"base64","commitment":"confirmed"}]),
    )?;
    let result = response
        .get("result")
        .ok_or("missing getMultipleAccounts.result")?;
    let slot = result
        .get("context")
        .and_then(|v| v.get("slot"))
        .and_then(Value::as_u64)
        .ok_or("missing snapshot context slot")?;
    let values = result
        .get("value")
        .and_then(Value::as_array)
        .ok_or("missing account values")?;
    if values.len() != keys.len() {
        return Err(format!(
            "atomic batch returned {} of {} accounts",
            values.len(),
            keys.len()
        ));
    }
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        if value.is_null() {
            out.push(None);
            continue;
        }
        let owner = value
            .get("owner")
            .and_then(Value::as_str)
            .ok_or("account owner missing")?
            .to_string();
        out.push(Some((owner, account_data(value)?)));
    }
    Ok((slot, out))
}

fn discover_wsol_pools(url: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let discriminator = bs58::encode(DLMM_LB_PAIR_DISC).into_string();
    let mut pools = BTreeMap::<String, Vec<u8>>::new();
    for offset in [88u64, 120u64] {
        let response = rpc(
            url,
            "getProgramAccounts",
            json!([
                DLMM_PROGRAM,
                {"encoding":"base64","commitment":"confirmed","dataSlice":{"offset":0,"length":904},
                 "filters":[
                   {"memcmp":{"offset":0,"bytes":discriminator}},
                   {"memcmp":{"offset":offset,"bytes":WSOL_MINT}}
                 ]}
            ]),
        )?;
        let rows = response
            .get("result")
            .and_then(Value::as_array)
            .ok_or("missing pool scan result")?;
        for row in rows {
            let address = row
                .get("pubkey")
                .and_then(Value::as_str)
                .ok_or("pool pubkey missing")?;
            let account = row.get("account").ok_or("pool account missing")?;
            if account.get("owner").and_then(Value::as_str) != Some(DLMM_PROGRAM) {
                continue;
            }
            if let Ok(data) = account_data(account) {
                pools.insert(address.to_string(), data);
            }
        }
    }
    Ok(pools.into_iter().collect())
}

fn discover_reserve(
    url: &str,
) -> Result<(String, crate::decode::DecodedKaminoReserve, u64), String> {
    let response = rpc(
        url,
        "getProgramAccounts",
        json!([
            KLEND_PROGRAM,
            {"encoding":"base64","commitment":"confirmed",
             "filters":[{"memcmp":{"offset":128,"bytes":WSOL_MINT}}]}
        ]),
    )?;
    let rows = response
        .get("result")
        .and_then(Value::as_array)
        .ok_or("missing Kamino reserve scan result")?;
    let mut candidates = Vec::new();
    for row in rows {
        let address = row
            .get("pubkey")
            .and_then(Value::as_str)
            .ok_or("reserve pubkey missing")?
            .to_string();
        let account = row.get("account").ok_or("reserve account missing")?;
        if account.get("owner").and_then(Value::as_str) != Some(KLEND_PROGRAM) {
            continue;
        }
        let data = account_data(account)?;
        if let Ok(reserve) = decode_kamino_reserve(&address, &data) {
            if reserve.mint_pubkey == WSOL_MINT && reserve.mint_decimals == 9 {
                candidates.push((address, reserve));
            }
        }
    }
    if candidates.is_empty() {
        return Err("no decodable Devnet Kamino WSOL reserve".to_string());
    }
    // Check the reserve supply vault on-chain; available_amount alone is not proof of borrowable tokens.
    let vaults: Vec<String> = candidates
        .iter()
        .map(|(_, r)| r.supply_vault.clone())
        .collect();
    let (_, accounts) = get_multiple(url, &vaults)?;
    let mut best: Option<(String, crate::decode::DecodedKaminoReserve, u64)> = None;
    for ((address, reserve), account) in candidates.into_iter().zip(accounts) {
        let Some((owner, data)) = account else {
            continue;
        };
        if owner != crate::decode::SPL_TOKEN_PROGRAM || data.len() < 72 {
            continue;
        }
        if bs58::encode(&data[0..32]).into_string() != WSOL_MINT {
            continue;
        }
        let vault_amount =
            u64::from_le_bytes(data[64..72].try_into().map_err(|_| "bad vault amount")?);
        let usable = reserve.available_amount.min(vault_amount);
        if usable == 0 {
            continue;
        }
        if best.as_ref().is_none_or(|(_, _, amount)| usable > *amount) {
            best = Some((address, reserve, usable));
        }
    }
    best.ok_or_else(|| {
        "WSOL reserves found, but none passed vault owner/mint/balance validation".to_string()
    })
}

struct LoadedDevnetRoute {
    pool_a: LivePool,
    pool_b: LivePool,
    reserve: crate::decode::DecodedKaminoReserve,
    usable_raw: u64,
    slot: u64,
    depth_a: arbitrage_lab::liquidity::DirectionalDepth,
    depth_b: arbitrage_lab::liquidity::DirectionalDepth,
    mint_programs: BTreeMap<String, String>,
    mint_hooks: BTreeMap<String, String>,
}

#[allow(clippy::too_many_arguments)]
fn load_dlmm_route(
    url: &str,
    a_addr: &str,
    a_input_mint: &str,
    b_addr: &str,
    b_input_mint: &str,
    reserve_address: &str,
    reserve_vault: &str,
    reserve_fee_vault: &str,
) -> Result<LoadedDevnetRoute, String> {
    let ext_a = derive_bitmap_extension_pda(a_addr)?;
    let ext_b = derive_bitmap_extension_pda(b_addr)?;
    let (_, warm_a) = get_multiple(url, &[a_addr.to_string(), ext_a.clone()])?;
    let (_, warm_b) = get_multiple(url, &[b_addr.to_string(), ext_b.clone()])?;
    let decode_indices = |address: &str,
                          accounts: &[Option<(String, Vec<u8>)>],
                          input_mint: &str|
     -> Result<Vec<i64>, String> {
        let pair_acc = accounts
            .first()
            .and_then(Option::as_ref)
            .ok_or("warmup LbPair missing")?;
        if pair_acc.0 != DLMM_PROGRAM {
            return Err("warmup LbPair owner mismatch".to_string());
        }
        let pair = decode_lb_pair(address, &pair_acc.1)?;
        let mut populated = pair.populated_bin_array_indices.clone();
        if let Some((owner, data)) = accounts.get(1).and_then(Option::as_ref) {
            if owner != DLMM_PROGRAM {
                return Err("warmup BitmapExtension owner mismatch".to_string());
            }
            populated.extend(decode_bitmap_extension_indices_for_pair(address, data)?);
        }
        let active = arbitrage_lab::dlmm::bin_array_index(pair.params.active_id);
        let swap_for_y = input_mint == pair.token_x_mint;
        populated.sort_unstable();
        populated.dedup();
        Ok(select_directional_arrays(
            active,
            &populated,
            swap_for_y,
            per_pool_array_cap(),
        ))
    };
    let arrays_a = decode_indices(a_addr, &warm_a, a_input_mint)?;
    let arrays_b = decode_indices(b_addr, &warm_b, b_input_mint)?;
    // Route mints (WSOL + counterpart) join the FINAL atomic snapshot so
    // Token-2022 transfer-fee terms and token programs are resolved from
    // the same slot as the pools/bins — never assumed to be zero-fee.
    let warm_pair = |address: &str,
                     accounts: &[Option<(String, Vec<u8>)>]|
     -> Result<crate::decode::DecodedLbPair, String> {
        let pair_acc = accounts
            .first()
            .and_then(Option::as_ref)
            .ok_or("warmup LbPair missing")?;
        if pair_acc.0 != DLMM_PROGRAM {
            return Err("warmup LbPair owner mismatch".into());
        }
        decode_lb_pair(address, &pair_acc.1)
    };
    let pair_a_warm = warm_pair(a_addr, &warm_a)?;
    let pair_b_warm = warm_pair(b_addr, &warm_b)?;
    let mut mint_keys: Vec<String> = vec![
        pair_a_warm.token_x_mint.clone(),
        pair_a_warm.token_y_mint.clone(),
        pair_b_warm.token_x_mint.clone(),
        pair_b_warm.token_y_mint.clone(),
    ];
    mint_keys.sort();
    mint_keys.dedup();
    let mut keys = vec![
        a_addr.to_string(),
        b_addr.to_string(),
        ext_a.clone(),
        ext_b.clone(),
        reserve_address.to_string(),
        reserve_vault.to_string(),
        reserve_fee_vault.to_string(),
    ];
    keys.extend(mint_keys.iter().cloned());
    for index in &arrays_a {
        keys.push(derive_bin_array_pda(a_addr, *index)?);
    }
    for index in &arrays_b {
        keys.push(derive_bin_array_pda(b_addr, *index)?);
    }
    keys.sort();
    keys.dedup();
    if keys.len() > 100 {
        return Err(format!(
            "strict route snapshot requires {} accounts (>100)",
            keys.len()
        ));
    }
    // Single atomic request for both pools, both bitmaps, all quote BinArrays, and Kamino reserve/vault.
    let (slot, accounts) = get_multiple(url, &keys)?;
    let by_key: BTreeMap<String, Option<(String, Vec<u8>)>> =
        keys.iter().cloned().zip(accounts).collect();
    let reserve_acc = by_key
        .get(reserve_address)
        .and_then(Option::as_ref)
        .ok_or("final Kamino reserve missing")?;
    if reserve_acc.0 != KLEND_PROGRAM {
        return Err("final Kamino reserve owner mismatch".to_string());
    }
    let reserve = decode_kamino_reserve(reserve_address, &reserve_acc.1)?;
    if reserve.supply_vault != reserve_vault {
        return Err("final reserve supply-vault address changed from warmup".to_string());
    }
    if reserve.mint_pubkey != WSOL_MINT || reserve.mint_decimals != 9 {
        return Err("final reserve is not WSOL/9 decimals".to_string());
    }
    let vault_acc = by_key
        .get(reserve_vault)
        .and_then(Option::as_ref)
        .ok_or("final Kamino supply vault missing")?;
    if vault_acc.0 != crate::decode::SPL_TOKEN_PROGRAM || vault_acc.1.len() < 72 {
        return Err("final Kamino vault owner/layout mismatch".to_string());
    }
    if bs58::encode(&vault_acc.1[0..32]).into_string() != WSOL_MINT {
        return Err("final Kamino vault mint mismatch".to_string());
    }
    let vault_amount = u64::from_le_bytes(
        vault_acc.1[64..72]
            .try_into()
            .map_err(|_| "bad vault amount")?,
    );
    let usable = reserve.available_amount.min(vault_amount);
    if usable == 0 {
        return Err("final Kamino reserve has zero usable WSOL liquidity".to_string());
    }
    // Fee vault joins the same atomic snapshot: the flash-repay instruction
    // credits it, so its owner/mint must be proven at this slot.
    let fee_vault_acc = by_key
        .get(reserve_fee_vault)
        .and_then(Option::as_ref)
        .ok_or("final Kamino fee vault missing")?;
    if fee_vault_acc.0 != reserve.token_program || fee_vault_acc.1.len() < 72 {
        return Err("final Kamino fee vault owner/layout mismatch".to_string());
    }
    if bs58::encode(&fee_vault_acc.1[0..32]).into_string() != WSOL_MINT {
        return Err("final Kamino fee vault mint mismatch".to_string());
    }
    // Epoch for Token-2022 transfer-fee period selection (warmup RPC; the
    // mint account bytes themselves come from the atomic snapshot above).
    let epoch = crate::rpc::get_current_epoch(url).ok();
    let mut mint_programs: BTreeMap<String, String> = BTreeMap::new();
    let mut mint_hooks: BTreeMap<String, String> = BTreeMap::new();
    for mint in &mint_keys {
        let acc = by_key
            .get(mint)
            .and_then(Option::as_ref)
            .ok_or_else(|| format!("mint {mint} missing in atomic snapshot"))?;
        mint_programs.insert(mint.clone(), acc.0.clone());
        if let Some(hook) = decode_mint_transfer_hook_program(&acc.0, &acc.1)? {
            mint_hooks.insert(mint.clone(), hook);
        }
    }
    let mint_terms = |mint: &str| -> Result<(u128, u128), String> {
        let acc = by_key
            .get(mint)
            .and_then(Option::as_ref)
            .ok_or_else(|| format!("mint {mint} missing in atomic snapshot"))?;
        if acc.0 == SPL_TOKEN_PROGRAM {
            Ok((0, u128::MAX))
        } else if is_token_2022(&acc.0) {
            let ep = epoch
                .ok_or_else(|| format!("mint {mint} is Token-2022 but devnet epoch unavailable"))?;
            mint_transfer_fee_terms(&acc.0, &acc.1, ep)
                .map_err(|e| format!("mint {mint} transfer-fee decode failed: {e}"))
        } else {
            Err(format!(
                "mint {mint} owner {} is neither SPL Token nor Token-2022",
                acc.0
            ))
        }
    };
    let build_pool =
        |address: &str, extension: &str, indices: &[i64]| -> Result<LivePool, String> {
            let pair_acc = by_key
                .get(address)
                .and_then(Option::as_ref)
                .ok_or("final LbPair missing")?;
            if pair_acc.0 != DLMM_PROGRAM {
                return Err("final LbPair owner mismatch".to_string());
            }
            let mut pair = decode_lb_pair(address, &pair_acc.1)?;
            if pair.status != 0 {
                return Err("final LbPair is not active".to_string());
            }
            // The extension PDA was requested in this same atomic response:
            // present+decoded, or confirmed-absent (null) both prove bitmap
            // coverage at this slot. Only an unrequested key would leave
            // coverage unloaded (false).
            match by_key.get(extension) {
                Some(Some((owner, ext_data))) => {
                    if owner != DLMM_PROGRAM {
                        return Err("final BitmapExtension owner mismatch".to_string());
                    }
                    let ext_indices = decode_bitmap_extension_indices_for_pair(address, ext_data)?;
                    pair.populated_bin_array_indices.extend(ext_indices);
                    pair.bitmap_extension_loaded = true;
                }
                Some(None) => {
                    pair.bitmap_extension_loaded = true;
                }
                None => {
                    pair.bitmap_extension_loaded = false;
                }
            }
            pair.populated_bin_array_indices.sort_unstable();
            pair.populated_bin_array_indices.dedup();
            let mut bins = BTreeMap::new();
            let mut prices = BTreeMap::new();
            let mut bin_addresses = Vec::new();
            for index in indices {
                if !pair.populated_bin_array_indices.contains(index) {
                    continue;
                }
                let key = derive_bin_array_pda(address, *index)?;
                let account = by_key.get(&key).and_then(Option::as_ref).ok_or_else(|| {
                    format!("populated BinArray {index} missing in atomic snapshot")
                })?;
                if account.0 != DLMM_PROGRAM {
                    return Err(format!("BinArray {index} owner mismatch"));
                }
                decode_bin_array_for_pair(address, &account.1, &mut bins, &mut prices)?;
                bin_addresses.push(key);
            }
            Ok(LivePool::Dlmm {
                token_x_t22: mint_terms(&pair.token_x_mint)?,
                token_y_t22: mint_terms(&pair.token_y_mint)?,
                pair,
                bins,
                bin_prices_q64: prices,
                bin_array_addresses: bin_addresses,
            })
        };
    let pool_a = build_pool(a_addr, &ext_a, &arrays_a)?;
    let pool_b = build_pool(b_addr, &ext_b, &arrays_b)?;
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs() as i64;
    let depth_of = |pool: &LivePool,
                    input_mint: &str|
     -> Result<arbitrage_lab::liquidity::DirectionalDepth, String> {
        let LivePool::Dlmm { pair, bins, .. } = pool else {
            return Err("not a DLMM pool".to_string());
        };
        let swap_for_y = if input_mint == pair.token_x_mint {
            true
        } else if input_mint == pair.token_y_mint {
            false
        } else {
            return Err("input mint not in pair".to_string());
        };
        Ok(arbitrage_lab::liquidity::calculate_directional_depth(
            &pair.params,
            bins,
            swap_for_y,
            now_ts,
            Some(&pair.populated_bin_array_indices),
            pair.bitmap_extension_loaded,
        ))
    };
    let depth_a = depth_of(&pool_a, a_input_mint)?;
    let depth_b = depth_of(&pool_b, b_input_mint)?;
    Ok(LoadedDevnetRoute {
        pool_a,
        pool_b,
        reserve,
        usable_raw: usable,
        slot,
        depth_a,
        depth_b,
        mint_programs,
        mint_hooks,
    })
}

pub fn run(endpoints: &[(String, String)]) -> Result<(), String> {
    if endpoints.is_empty() {
        return Err("no Devnet RPC endpoint configured".to_string());
    }
    let mut selected: Option<(String, String, u64)> = None;
    for (label, url) in endpoints {
        if let Ok(v) = rpc(url, "getSlot", json!([{"commitment":"confirmed"}])) {
            if let Some(slot) = v.get("result").and_then(Value::as_u64) {
                selected = Some((label.clone(), url.clone(), slot));
                break;
            }
        }
    }
    let (label, url, slot) = selected.ok_or("all Devnet RPC endpoints failed getSlot")?;
    eprintln!(
        "DEVNET_READ_ONLY_PROBE provider={label} slot={slot} signing=disabled broadcast=disabled"
    );
    let (reserve_address, reserve, vault_amount) = discover_reserve(&url)?;
    eprintln!(
        "DEVNET_KAMINO_WSOL reserve={} market={} available_raw={} vault_raw={} usable_raw={} fee_sf={}",
        reserve_address, reserve.lending_market, reserve.available_amount, vault_amount,
        reserve.available_amount.min(vault_amount), reserve.flash_loan_fee_sf
    );
    let pools = discover_wsol_pools(&url)?;
    eprintln!("DEVNET_DLMM_WSOL_POOL_DISCOVERY count={}", pools.len());
    let mut grouped: BTreeMap<String, Vec<(String, Vec<u8>)>> = BTreeMap::new();
    let mut decodable = 0usize;
    for (address, data) in pools {
        if let Ok(pair) = decode_lb_pair(&address, &data) {
            if pair.status == 0 {
                decodable += 1;
                let other = if pair.token_x_mint == WSOL_MINT {
                    pair.token_y_mint.clone()
                } else {
                    pair.token_x_mint.clone()
                };
                grouped.entry(other).or_default().push((address, data));
            }
        }
    }
    eprintln!(
        "DEVNET_DLMM_ACTIVE_DECODABLE={} counterpart_mints={}",
        decodable,
        grouped.len()
    );
    let mut groups: Vec<_> = grouped
        .into_iter()
        .filter(|(_, pools)| pools.len() >= 2)
        .collect();
    groups.sort_by_key(|(_, pools)| std::cmp::Reverse(pools.len()));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs() as i64;
    let mut tested = 0usize;
    let mut complete = 0usize;
    let mut profitable = 0usize;
    // Honest rejection funnel: incomplete coverage is never merged into
    // negative-spread or insufficient-liquidity counts.
    let mut snapshot_rejected = 0usize;
    let mut incomplete_coverage = 0usize;
    let mut insufficient_liquidity = 0usize;
    let mut no_feasible_quote = 0usize;
    let mut negative_spread = 0usize;
    let mut sub_cost_spread = 0usize;
    let mut below_viable_floor = 0usize;
    let mut no_profitable_borrow_size = 0usize;
    // Best exact-quoted route (largest reachable ceiling), kept for the
    // unsigned-transaction simulation below. Diagnostic only.
    let mut best_for_simulation: Option<(String, String, String, u128)> = None;
    for (mid_mint, candidates) in groups.into_iter().take(8) {
        'pair: for i in 0..candidates.len().min(6) {
            for j in (i + 1)..candidates.len().min(6) {
                let (a_addr, a_data) = &candidates[i];
                let (b_addr, b_data) = &candidates[j];
                let first_pair = decode_lb_pair(a_addr, a_data)?;
                let second_pair = decode_lb_pair(b_addr, b_data)?;
                // Need opposite directions: both pools share WSOL/mid but WSOL must be on same side for one leg each.
                if (first_pair.token_x_mint == WSOL_MINT) != (second_pair.token_x_mint == WSOL_MINT)
                {
                    continue;
                }
                let input_a = WSOL_MINT;
                let input_b = mid_mint.as_str();
                let loaded = load_dlmm_route(
                    &url,
                    a_addr,
                    input_a,
                    b_addr,
                    input_b,
                    &reserve_address,
                    &reserve.supply_vault,
                    &reserve.fee_vault,
                );
                let loaded = match loaded {
                    Ok(l) => l,
                    Err(error) => {
                        snapshot_rejected += 1;
                        eprintln!(
                            "DEVNET_ROUTE_SNAPSHOT_REJECTED pools={}->{} class={} error={}",
                            a_addr,
                            b_addr,
                            classify_rejection(&error),
                            error
                        );
                        continue;
                    }
                };
                let LoadedDevnetRoute {
                    pool_a,
                    pool_b,
                    reserve: reserve_final,
                    usable_raw: usable_final,
                    slot: snapshot_slot,
                    depth_a,
                    depth_b,
                    ..
                } = loaded;
                eprintln!(
                    "DEVNET_ATOMIC_ROUTE_SNAPSHOT slot={} reserve_usable_raw={} accounts={}+arrays budget_per_pool={}",
                    snapshot_slot,
                    usable_final,
                    FIXED_ROUTE_ACCOUNTS,
                    per_pool_array_cap()
                );
                for (tag, pool_addr, depth) in [
                    ("A", a_addr.as_str(), &depth_a),
                    ("B", b_addr.as_str(), &depth_b),
                ] {
                    eprintln!(
                        "DEVNET_DIRECTIONAL_DEPTH leg={} pool={} direction={} active_bin={} arrays_loaded={} bins_reachable={} available_input_raw={:?} estimated_output_raw={} coverage_complete={} first_unloaded_bin={:?} failure_reason={:?}",
                        tag,
                        pool_addr,
                        if depth.swap_for_y { "X_TO_Y" } else { "Y_TO_X" },
                        depth.active_bin_id,
                        depth.reachable_bin_array_count,
                        depth.reachable_bin_count,
                        depth.available_input_raw,
                        depth.estimated_output_raw,
                        depth.coverage_complete,
                        depth.first_unloaded_bin_id,
                        depth.failure_reason,
                    );
                }
                let (leg1, leg2, mid) = (pool_a, pool_b, mid_mint.as_str());
                let fees = FeeInputs {
                    kamino_flash_fee_sf: reserve_final.flash_loan_fee_sf,
                    kamino_available_raw: u128::from(usable_final),
                    base_network_fee_lamports: 5_000,
                    priority_fee_lamports: 0,
                    min_loan_lamports: 1_000_000, // Devnet viability floor: 0.001 WSOL
                    wallet_wsol_lamports: 0,
                    execution_mode: ExecutionMode::Rpc,
                    min_cu_fee_lamports: 0,
                    tip_share_bps: 0,
                    min_jito_tip_lamports: 0,
                    extra_token_2022_fee_bps: 0,
                    success_probability_bps: None,
                    failure_cost_lamports: None,
                    required_net_profit_raw: 1,
                };
                let result = optimize_route(&leg1, &leg2, WSOL_MINT, mid, 9, &fees, now);
                tested += 1;
                if result.quote_error.is_none() {
                    complete += 1;
                    let better = best_for_simulation
                        .as_ref()
                        .is_none_or(|(_, _, _, reach)| result.max_reachable_loan_raw > *reach);
                    if better {
                        best_for_simulation = Some((
                            a_addr.clone(),
                            b_addr.clone(),
                            mid_mint.clone(),
                            result.max_reachable_loan_raw,
                        ));
                    }
                }
                if result.profitable && result.net_profit_raw > 0 {
                    profitable += 1;
                } else if let Some(error) = &result.quote_error {
                    match classify_rejection(error) {
                        "incomplete_coverage" => incomplete_coverage += 1,
                        "insufficient_liquidity" => insufficient_liquidity += 1,
                        "no_feasible_quote" => no_feasible_quote += 1,
                        _ => no_feasible_quote += 1,
                    }
                    no_profitable_borrow_size += 1;
                } else if result.optimal_loan_raw < 1_000_000 {
                    below_viable_floor += 1;
                    no_profitable_borrow_size += 1;
                } else if result.gross_profit_raw <= 0 {
                    negative_spread += 1;
                    no_profitable_borrow_size += 1;
                } else {
                    sub_cost_spread += 1;
                    no_profitable_borrow_size += 1;
                }
                eprintln!(
                    "DEVNET_ROUTE_ATOMIC_DIAGNOSTIC pools={}->{} strict_snapshot=true profitable_diagnostic={} quote_error={:?} max_loan_raw={} chosen_loan_raw={} gross_raw={} net_raw={} note={}",
                    a_addr, b_addr, result.profitable, result.quote_error,
                    result.max_reachable_loan_raw, result.optimal_loan_raw, result.gross_profit_raw,
                    result.net_profit_raw, result.note
                );
                if result.quote_error.is_none() {
                    for amount in [
                        1_000u128,
                        10_000,
                        100_000,
                        1_000_000, // 0.001 SOL viability floor
                        5_000_000,
                        10_000_000,
                        20_000_000,
                        50_000_000,
                        100_000_000,
                        500_000_000,
                        1_000_000_000,
                        2_000_000_000,
                        5_000_000_000,
                        10_000_000_000,
                        20_000_000_000,
                    ] {
                        let ladder =
                            leg1.quote(WSOL_MINT, amount, now)
                                .and_then(|(mid_out, _, _, _)| {
                                    leg2.quote(mid, mid_out, now)
                                        .map(|(final_out, _, _, _)| final_out)
                                });
                        match ladder {
                            Ok(final_out) => {
                                let flash_fee = arbitrage_lab::math::kamino_flash_loan_fee(
                                    amount,
                                    reserve_final.flash_loan_fee_sf,
                                )
                                .map_err(|e| e.to_string())?;
                                let gross = i128::try_from(final_out).unwrap_or(i128::MAX)
                                    - i128::try_from(amount).unwrap_or(i128::MAX);
                                let net = gross
                                    - i128::try_from(flash_fee).unwrap_or(i128::MAX)
                                    - 5_000i128;
                                eprintln!("DEVNET_EXACT_SIZE_LADDER amount_raw={} amount_sol={:.9} final_out_raw={} gross_raw={} flash_fee_raw={} base_fee_raw=5000 net_raw={}",
                                    amount, amount as f64 / 1e9, final_out, gross, flash_fee, net);
                            }
                            Err(error) => eprintln!(
                                "DEVNET_EXACT_SIZE_LADDER amount_raw={} rejection_class={} quote_rejected={}",
                                amount,
                                classify_rejection(&error),
                                error
                            ),
                        }
                    }
                }
                if result.quote_error.is_none() {
                    break 'pair;
                }
            }
        }
    }
    eprintln!("DEVNET_SUMMARY routes_tested={} quote_completed_atomic={} positive_net_candidates={} snapshot_rejected={} incomplete_coverage={} insufficient_liquidity={} no_feasible_quote={} negative_spread={} sub_cost_spread={} below_viable_floor={} no_profitable_borrow_size={} reserve_cap_sol={:.9}",
        tested, complete, profitable, snapshot_rejected, incomplete_coverage,
        insufficient_liquidity, no_feasible_quote, negative_spread, sub_cost_spread,
        below_viable_floor, no_profitable_borrow_size,
        reserve.available_amount.min(vault_amount) as f64 / 1e9);
    // Unsigned Kamino flash-loan transaction build + Devnet simulation for
    // the best exact-quoted route. Never signs, never broadcasts; a failed
    // simulation is reported with its program/ix error, not hidden.
    match &best_for_simulation {
        Some((best_a, best_b, best_mid, _reach)) => {
            attempt_devnet_simulation(
                &url,
                best_a,
                best_b,
                best_mid,
                &reserve_address,
                &reserve.supply_vault,
                &reserve.fee_vault,
            );
        }
        None => {
            eprintln!(
                "DEVNET_UNSIGNED_SIMULATION skipped=no_route_completed_an_exact_quote signing=disabled broadcast=disabled"
            );
        }
    }
    Ok(())
}

/// DLMM `swap2` account metas for one leg (hook-free): fixed accounts in
/// IDL order, then decoded BinArrays in walk order (capped — the simulated
/// loan is the optimizer's small diagnostic size). Mirrors the main probe's
/// `make_pool_metas` DLMM branch.
fn devnet_dlmm_leg_metas(
    pool: &LivePool,
    input_mint: &str,
    input_ata: &str,
    output_ata: &str,
    payer: &str,
    mint_programs: &BTreeMap<String, String>,
) -> Result<Vec<AccountMetaSpec>, String> {
    let LivePool::Dlmm { pair, bins, .. } = pool else {
        return Err("not a DLMM pool".to_string());
    };
    let meta = |pk: &str, w: bool| AccountMetaSpec {
        pubkey: pk.to_string(),
        is_signer: false,
        is_writable: w,
    };
    let swap_for_y = if input_mint == pair.token_x_mint {
        true
    } else if input_mint == pair.token_y_mint {
        false
    } else {
        return Err("input mint not in pair".to_string());
    };
    let center = arbitrage_lab::dlmm::bin_array_index(pair.params.active_id);
    let mut arr_idx: Vec<i64> = bins
        .keys()
        .map(|id| arbitrage_lab::dlmm::bin_array_index(*id))
        .collect();
    arr_idx.sort_unstable();
    arr_idx.dedup();
    arr_idx.retain(|idx| {
        if swap_for_y {
            *idx <= center
        } else {
            *idx >= center
        }
    });
    if swap_for_y {
        arr_idx.reverse();
    }
    arr_idx.truncate(10);
    if arr_idx.is_empty() {
        return Err("no directional BinArrays decoded for simulation leg".to_string());
    }
    let uses_extension = arr_idx
        .iter()
        .any(|idx| arbitrage_lab::dlmm::requires_bitmap_extension(*idx));
    let bitmap_ext = if uses_extension {
        if !pair.bitmap_extension_loaded {
            return Err("BitmapExtension coverage missing for simulation leg".to_string());
        }
        derive_bitmap_extension_pda(&pair.address)?
    } else {
        DLMM_PROGRAM.to_string()
    };
    let token_program_for = |mint: &str| -> String {
        mint_programs
            .get(mint)
            .cloned()
            .unwrap_or_else(|| SPL_TOKEN_PROGRAM.to_string())
    };
    let event_authority = {
        let prog_bytes = bs58::decode(DLMM_PROGRAM).into_vec().unwrap_or_default();
        let mut prog = [0u8; 32];
        if prog_bytes.len() == 32 {
            prog.copy_from_slice(&prog_bytes);
        }
        match crate::decode::find_program_address(&[b"__event_authority"], &prog) {
            Ok((pda, _)) => bs58::encode(pda).into_string(),
            Err(_) => DLMM_PROGRAM.to_string(),
        }
    };
    const MEMO_PROGRAM: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";
    let mut metas = vec![
        meta(&pair.address, true),
        meta(&bitmap_ext, true),
        meta(&pair.reserve_x, true),
        meta(&pair.reserve_y, true),
        meta(input_ata, true),
        meta(output_ata, true),
        meta(&pair.token_x_mint, false),
        meta(&pair.token_y_mint, false),
        meta(&pair.oracle, true),
        meta(DLMM_PROGRAM, false),
        AccountMetaSpec {
            pubkey: payer.to_string(),
            is_signer: true,
            is_writable: false,
        },
        meta(&token_program_for(&pair.token_x_mint), false),
        meta(&token_program_for(&pair.token_y_mint), false),
        meta(MEMO_PROGRAM, false),
        meta(&event_authority, false),
        meta(DLMM_PROGRAM, false),
    ];
    for idx in arr_idx {
        metas.push(meta(&derive_bin_array_pda(&pair.address, idx)?, true));
    }
    Ok(metas)
}

/// Build the unsigned V1 Kamino flash-borrow → swap → swap → flash-repay
/// transaction for the best exact-quoted route and simulate it on Devnet
/// (`sigVerify=false`, zero signature tail). NEVER signs or broadcasts.
/// Every failure (build, compile, simulation program error) is printed.
fn attempt_devnet_simulation(
    url: &str,
    a_addr: &str,
    b_addr: &str,
    mid_mint: &str,
    reserve_address: &str,
    reserve_vault: &str,
    reserve_fee_vault: &str,
) {
    let loaded = match load_dlmm_route(
        url,
        a_addr,
        WSOL_MINT,
        b_addr,
        mid_mint,
        reserve_address,
        reserve_vault,
        reserve_fee_vault,
    ) {
        Ok(l) => l,
        Err(error) => {
            eprintln!(
                "DEVNET_UNSIGNED_SIMULATION skipped=fresh_snapshot_failed error={error} signing=disabled broadcast=disabled"
            );
            return;
        }
    };
    if !loaded.mint_hooks.is_empty() {
        eprintln!(
            "DEVNET_UNSIGNED_SIMULATION skipped=transfer_hook_mints_present mints={:?} signing=disabled broadcast=disabled",
            loaded.mint_hooks.keys().collect::<Vec<_>>()
        );
        return;
    }
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let fees = FeeInputs {
        kamino_flash_fee_sf: loaded.reserve.flash_loan_fee_sf,
        kamino_available_raw: u128::from(loaded.usable_raw),
        base_network_fee_lamports: 5_000,
        priority_fee_lamports: 0,
        min_loan_lamports: 1_000_000,
        wallet_wsol_lamports: 0,
        execution_mode: ExecutionMode::Rpc,
        min_cu_fee_lamports: 0,
        tip_share_bps: 0,
        min_jito_tip_lamports: 0,
        extra_token_2022_fee_bps: 0,
        success_probability_bps: None,
        failure_cost_lamports: None,
        required_net_profit_raw: 1,
    };
    let result = optimize_route(
        &loaded.pool_a,
        &loaded.pool_b,
        WSOL_MINT,
        mid_mint,
        9,
        &fees,
        now_ts,
    );
    if let Some(error) = &result.quote_error {
        eprintln!(
            "DEVNET_UNSIGNED_SIMULATION skipped=route_no_longer_quoteable quote_error={error} signing=disabled broadcast=disabled"
        );
        return;
    }
    let loan_u64 = match u64::try_from(result.optimal_loan_raw) {
        Ok(v) if v > 0 && v <= loaded.usable_raw => v,
        _ => {
            eprintln!(
                "DEVNET_UNSIGNED_SIMULATION skipped=loan_out_of_range loan_raw={} signing=disabled broadcast=disabled",
                result.optimal_loan_raw
            );
            return;
        }
    };
    let leg1_out = match loaded.pool_a.quote(WSOL_MINT, u128::from(loan_u64), now_ts) {
        Ok((out, _, _, _)) => out,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=leg1_requote_failed error={error}");
            return;
        }
    };
    let leg1_out_u64 = match u64::try_from(leg1_out) {
        Ok(v) if v > 0 => v,
        _ => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=leg1_out_range out={leg1_out}");
            return;
        }
    };
    // Simulation payer: `DEVNET_SIM_PAYER_PUBKEY` override when it is a
    // valid 32-byte pubkey (e.g. an existing funded Devnet system account —
    // simulation with sigVerify=false runs against a cloned bank, so no
    // funds move and no key is involved), else a deterministic ephemeral
    // pubkey for which no keypair exists.
    let payer = match std::env::var("DEVNET_SIM_PAYER_PUBKEY") {
        Ok(v) if bs58::decode(&v).into_vec().is_ok_and(|b| b.len() == 32) => {
            eprintln!("DEVNET_SIM_PAYER source=env_override payer={v}");
            v
        }
        _ => bs58::encode([42u8; 32]).into_string(),
    };
    let token_program_for = |mint: &str| -> String {
        loaded
            .mint_programs
            .get(mint)
            .cloned()
            .unwrap_or_else(|| SPL_TOKEN_PROGRAM.to_string())
    };
    let wsol_ata = match derive_ata(&payer, &token_program_for(WSOL_MINT), WSOL_MINT) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=ata_derive_failed error={error}");
            return;
        }
    };
    let mid_ata = match derive_ata(&payer, &token_program_for(mid_mint), mid_mint) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=ata_derive_failed error={error}");
            return;
        }
    };
    let leg1_accounts = match devnet_dlmm_leg_metas(
        &loaded.pool_a,
        WSOL_MINT,
        &wsol_ata,
        &mid_ata,
        &payer,
        &loaded.mint_programs,
    ) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=leg1_metas_failed error={error}");
            return;
        }
    };
    let leg2_accounts = match devnet_dlmm_leg_metas(
        &loaded.pool_b,
        mid_mint,
        &mid_ata,
        &wsol_ata,
        &payer,
        &loaded.mint_programs,
    ) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=leg2_metas_failed error={error}");
            return;
        }
    };
    let blockhash = match rpc(
        url,
        "getLatestBlockhash",
        json!([{"commitment": "confirmed"}]),
    )
    .ok()
    .and_then(|v| {
        v.get("result")
            .and_then(|r| r.get("value"))
            .and_then(|val| val.get("blockhash"))
            .and_then(Value::as_str)
            .map(str::to_string)
    }) {
        Some(bh) => bh,
        None => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION skipped=blockhash_unavailable");
            return;
        }
    };
    let params = FlashArbTxParams {
        payer: payer.clone(),
        blockhash: blockhash.clone(),
        cu_limit: 1_400_000,
        priority_fee_total_lamports: 0,
        loan_amount: loan_u64,
        min_out_leg1: 0,
        min_out_leg2: 0,
        dynamic_jito_tip_lamports: 0,
        jito_tip_floor_lamports: 0,
        jito_max_tip_share_bps: 0,
        jito_block_engine_url: String::new(),
        jito_tip_account: "11111111111111111111111111111111".to_string(),
        kamino_lending_market: loaded.reserve.lending_market.clone(),
        kamino_reserve: reserve_address.to_string(),
        kamino_mint: loaded.reserve.mint_pubkey.clone(),
        kamino_supply_vault: loaded.reserve.supply_vault.clone(),
        kamino_fee_vault: loaded.reserve.fee_vault.clone(),
        kamino_token_program: loaded.reserve.token_program.clone(),
        user_borrow_ata: wsol_ata.clone(),
        ata_creations: vec![
            AtaCreationSpec {
                ata: wsol_ata.clone(),
                mint: WSOL_MINT.to_string(),
                token_program: token_program_for(WSOL_MINT),
            },
            AtaCreationSpec {
                ata: mid_ata.clone(),
                mint: mid_mint.to_string(),
                token_program: token_program_for(mid_mint),
            },
        ],
        leg1_program: DLMM_PROGRAM.to_string(),
        leg1_accounts: leg1_accounts.clone(),
        leg2_program: DLMM_PROGRAM.to_string(),
        leg2_accounts: leg2_accounts.clone(),
        leg1_hook_slices: Vec::new(),
        leg2_hook_slices: Vec::new(),
    };
    let legs = vec![
        SwapLegSpec {
            program_id: DLMM_PROGRAM.to_string(),
            accounts: leg1_accounts,
            amount_in: loan_u64,
            min_amount_out: 0,
            hook_slices: Vec::new(),
            pump_base_is_input: false,
        },
        SwapLegSpec {
            program_id: DLMM_PROGRAM.to_string(),
            accounts: leg2_accounts,
            amount_in: leg1_out_u64,
            min_amount_out: 0,
            hook_slices: Vec::new(),
            pump_base_is_input: false,
        },
    ];
    let ixs = match build_atomic_flash_arb_v1_multihop_instructions(&params, &legs) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION build_failed error={error} signing=disabled broadcast=disabled");
            return;
        }
    };
    let cfg = TxV1Config {
        compute_unit_limit: 1_400_000,
        loaded_accounts_data_size_limit: 16 * 1024 * 1024,
        priority_fee_total_lamports: 0,
        heap_size_bytes: 256 * 1024,
    };
    let (wire, account_count, message_bytes) = match compile_v1_transaction_unsigned(
        &payer, &blockhash, &cfg, &ixs,
    ) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("DEVNET_UNSIGNED_SIMULATION compile_failed error={error} signing=disabled broadcast=disabled");
            return;
        }
    };
    eprintln!(
        "DEVNET_UNSIGNED_TX_BUILT tx_bytes={} message_bytes={} inline_accounts={} instructions={} loan_raw={} leg1_out_raw={} profitable={} signing=disabled broadcast=disabled",
        wire.len(),
        message_bytes,
        account_count,
        ixs.len(),
        loan_u64,
        leg1_out_u64,
        result.profitable
    );
    let wire_b64 = base64::engine::general_purpose::STANDARD.encode(&wire);
    let report_sim = |label: &str, outcome: &Result<crate::rpc::SimulationResult, String>| {
        match outcome {
            Ok(sim) => {
                eprintln!(
                    "DEVNET_UNSIGNED_SIMULATION label={} ok={} err={:?} units_consumed={:?} latency_ms={}",
                    label, sim.ok, sim.err, sim.units_consumed, sim.latency_ms
                );
                for line in sim.logs_tail.iter().rev().take(6).rev() {
                    eprintln!("DEVNET_SIMULATION_LOG label={label} {line}");
                }
            }
            Err(error) => {
                eprintln!("DEVNET_UNSIGNED_SIMULATION label={label} rpc_error={error}");
            }
        }
    };
    let first = crate::rpc::simulate_v1_transaction(url, &wire_b64);
    report_sim("first", &first);
    // If the ephemeral payer cannot cover simulation fees/rent, fund it via
    // the Devnet faucet (faucet transfer to a keyless pubkey — no signing
    // of our transaction is involved) and retry exactly once.
    let needs_funding = match &first {
        Ok(sim) => sim.err.as_deref().is_some_and(|e| {
            e.contains("InsufficientFundsForFee")
                || e.contains("InvalidAccountForFee")
                || e.contains("insufficient funds")
        }),
        Err(_) => false,
    };
    if needs_funding {
        match rpc(url, "requestAirdrop", json!([payer, 1_000_000_000])) {
            Ok(_) => {
                eprintln!("DEVNET_PAYER_AIRDROP requested_lamports=1000000000 payer={payer}");
                std::thread::sleep(Duration::from_secs(3));
                let retry = crate::rpc::simulate_v1_transaction(url, &wire_b64);
                report_sim("after_airdrop", &retry);
            }
            Err(error) => {
                eprintln!("DEVNET_PAYER_AIRDROP failed error={error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_pool_array_cap_keeps_atomic_snapshot_within_rpc_limit() {
        assert!(FIXED_ROUTE_ACCOUNTS + 2 * per_pool_array_cap() <= MAX_ATOMIC_ACCOUNTS);
        assert_eq!(per_pool_array_cap(), 45);
    }

    #[test]
    fn select_directional_arrays_nearest_in_walk_direction_only() {
        let populated = [-3, -1, 0, 2, 5];
        // X->Y (swap_for_y) walks descending: nearest below/at active 0.
        assert_eq!(
            select_directional_arrays(0, &populated, true, 2),
            vec![-1, 0]
        );
        // Y->X walks ascending: oppposite-side arrays excluded.
        assert_eq!(
            select_directional_arrays(0, &populated, false, 2),
            vec![0, 2]
        );
        // Active array always included even when bitmap-unpopulated.
        assert!(select_directional_arrays(0, &[7], true, 4).contains(&0));
    }

    #[test]
    fn rejection_classes_separate_coverage_from_liquidity() {
        assert_eq!(
            classify_rejection(
                "incomplete directional coverage: populated BinArray -1 was not fetched"
            ),
            "incomplete_coverage"
        );
        assert_eq!(
            classify_rejection(
                "insufficient directional DLMM liquidity: no populated/fetched bin beyond -71"
            ),
            "insufficient_liquidity"
        );
        assert_eq!(
            classify_rejection("no feasible quote within evaluation budget at any probed size"),
            "no_feasible_quote"
        );
    }
}

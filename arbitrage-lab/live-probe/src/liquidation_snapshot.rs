//! Read-only coherent Kamino position snapshots. No signing or submission.
use crate::rpc::get_multiple_accounts;
use klend_interface::state::{from_account_data, LendingMarket, Obligation, Reserve};
use serde::Serialize;
use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;
use std::time::{SystemTime, UNIX_EPOCH};

const SCOPE_MAINNET_PROGRAM_ID: &str = "HFn8GnPADiny6XqUoWE8uRPPxb29ikn4yTuPa9MF2fWJ";
const SPL_TOKEN_PROGRAM_ID: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const TOKEN_2022_PROGRAM_ID: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";
const ORACLE_PRICES_DISC: &[u8] = b"account:OraclePrices";
const HEADER: usize = 40;
const PRICE_COUNT: usize = 512;
const DATED_PRICE_BYTES: usize = 56;
const ORACLE_PRICES_BYTES: usize = HEADER + PRICE_COUNT * DATED_PRICE_BYTES;
const UNUSED: u16 = u16::MAX;

#[derive(Debug, Clone, Serialize)]
pub struct SnapshotCheck {
    pub obligation: String,
    pub verified: bool,
    pub slot: Option<u64>,
    pub reserve_count: usize,
    pub oracle_feed_count: usize,
    pub mint_count: usize,
    pub min_oracle_updated_slot: Option<u64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifiedOraclePrice {
    pub feed: String,
    pub chain: Vec<u16>,
    pub value: String,
    pub exponent: u32,
    pub oldest_updated_slot: u64,
    pub oldest_timestamp: u64,
    pub max_age_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifiedReserveSnapshot {
    pub reserve: String,
    pub mint: String,
    pub token_program: String,
    pub decimals: u8,
    pub available_liquidity_raw: u64,
    pub status: u8,
    pub borrow_factor_pct: u64,
    pub liquidation_threshold_pct: u8,
    pub oracle: VerifiedOraclePrice,
    pub account_sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifiedPositionSnapshot {
    pub obligation: String,
    pub owner: String,
    pub market: String,
    pub source_label: String,
    pub slot: u64,
    pub verified_at_unix: u64,
    pub obligation_sha256: String,
    pub reserves: Vec<VerifiedReserveSnapshot>,
}

struct ReservePlan {
    address: Pubkey,
    mint: Pubkey,
    token_program: Pubkey,
    decimals: u8,
    available: u64,
    status: u8,
    borrow_factor_pct: u64,
    liquidation_threshold_pct: u8,
    feed: Pubkey,
    chain: [u16; 4],
    max_age_seconds: u64,
    max_twap_divergence_bps: u64,
    twap_chain: [u16; 4],
    account_sha256: String,
}

fn account_hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn discriminator(input: &[u8]) -> [u8; 8] {
    let digest = Sha256::digest(input);
    let mut result = [0u8; 8];
    result.copy_from_slice(&digest[..8]);
    result
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64, String> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| "offset overflow".to_string())?;
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| format!("Scope account truncated at {offset}"))?;
    let array: [u8; 8] = bytes
        .try_into()
        .map_err(|_| "invalid u64 bytes".to_string())?;
    Ok(u64::from_le_bytes(array))
}

fn unique_sorted<T: Ord>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    items
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn parse_scope_price_chain(
    feed_data: &[u8],
    chain: [u16; 4],
    snapshot_slot: u64,
    now_unix: u64,
    max_age_seconds: u64,
) -> Result<VerifiedOraclePrice, String> {
    if feed_data.len() != ORACLE_PRICES_BYTES {
        return Err(format!(
            "Scope OraclePrices size mismatch: expected {ORACLE_PRICES_BYTES}, got {}",
            feed_data.len()
        ));
    }
    if feed_data.get(..8) != Some(discriminator(ORACLE_PRICES_DISC).as_slice()) {
        return Err("Scope OraclePrices discriminator mismatch".to_string());
    }
    if feed_data
        .get(8..40)
        .is_none_or(|key| key.iter().all(|byte| *byte == 0))
    {
        return Err("Scope OraclePrices has a default oracle_mappings key".to_string());
    }
    if max_age_seconds == 0 {
        return Err("reserve max_age_price_seconds is zero".to_string());
    }

    let mut value = 1u128;
    let mut exponent = 0u32;
    let mut oldest_updated_slot = u64::MAX;
    let mut oldest_timestamp = u64::MAX;
    let mut used = Vec::new();

    for index in chain {
        if index == UNUSED {
            continue;
        }
        let index = usize::from(index);
        if index >= PRICE_COUNT {
            return Err(format!("Scope price-chain index {index} is out of range"));
        }
        let offset = HEADER + index * DATED_PRICE_BYTES;
        let mantissa = read_u64(feed_data, offset)?;
        let exp = read_u64(feed_data, offset + 8)?;
        let updated_slot = read_u64(feed_data, offset + 16)?;
        let timestamp = read_u64(feed_data, offset + 24)?;
        if mantissa == 0 || updated_slot == 0 || timestamp == 0 {
            return Err(format!("Scope price slot {index} is unset"));
        }
        if exp > 19 {
            return Err(format!(
                "Scope price slot {index} exponent exceeds safe bound"
            ));
        }
        if updated_slot > snapshot_slot || timestamp > now_unix {
            return Err(format!("Scope price slot {index} has future provenance"));
        }
        let age = now_unix - timestamp;
        if age > max_age_seconds {
            return Err(format!(
                "Scope price slot {index} stale: age {age}s > max {max_age_seconds}s"
            ));
        }
        value = value
            .checked_mul(u128::from(mantissa))
            .ok_or_else(|| "Scope chained price numerator overflow".to_string())?;
        exponent = exponent
            .checked_add(u32::try_from(exp).map_err(|_| "Scope exponent conversion overflow")?)
            .ok_or_else(|| "Scope chained price exponent overflow".to_string())?;
        oldest_updated_slot = oldest_updated_slot.min(updated_slot);
        oldest_timestamp = oldest_timestamp.min(timestamp);
        used.push(u16::try_from(index).map_err(|_| "Scope index conversion overflow")?);
    }
    if used.is_empty() {
        return Err("reserve Scope price_chain has no configured index".to_string());
    }
    Ok(VerifiedOraclePrice {
        feed: String::new(),
        chain: used,
        value: value.to_string(),
        exponent,
        oldest_updated_slot,
        oldest_timestamp,
        max_age_seconds,
    })
}

fn validate_classic_spl_mint(
    mint: &str,
    owner: &str,
    data: &[u8],
    expected_decimals: u8,
) -> Result<(), String> {
    if owner == TOKEN_2022_PROGRAM_ID {
        return Err(format!(
            "Token-2022 mint {mint} requires extension-aware decoding; rejected"
        ));
    }
    if owner != SPL_TOKEN_PROGRAM_ID {
        return Err(format!("mint {mint} has unsupported token program owner"));
    }
    if data.len() != 82 {
        return Err(format!(
            "classic SPL mint {mint} has unexpected size {}",
            data.len()
        ));
    }
    if data[45] != 1 {
        return Err(format!("classic SPL mint {mint} is not initialized"));
    }
    if data[44] != expected_decimals {
        return Err(format!("mint {mint} decimals differ from Reserve"));
    }
    Ok(())
}

pub fn verify_position_snapshot(
    rpc_url: &str,
    source_label: &str,
    market: &Pubkey,
    obligation_address: &str,
    expected_reserves: &[String],
) -> Result<VerifiedPositionSnapshot, String> {
    if expected_reserves.is_empty() || expected_reserves.len() > 32 {
        return Err("candidate reserve set is empty or exceeds 32 accounts".to_string());
    }
    let obligation: Pubkey = obligation_address
        .parse()
        .map_err(|_| "invalid obligation public key".to_string())?;
    let expected_keys = expected_reserves
        .iter()
        .map(|address| {
            address
                .parse::<Pubkey>()
                .map_err(|_| "invalid reserve public key".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected_keys = unique_sorted(expected_keys);

    // Fetch the obligation, market and all referenced reserves from one RPC
    // endpoint in one getMultipleAccounts response.
    let mut first_keys = vec![obligation.to_string(), market.to_string()];
    first_keys.extend(expected_keys.iter().map(ToString::to_string));
    let first = get_multiple_accounts(rpc_url, &first_keys, "confirmed")?;
    if first.accounts.len() != first_keys.len() {
        return Err("RPC returned an incomplete position snapshot".to_string());
    }
    let klend_owner = klend_interface::KLEND_PROGRAM_ID.to_string();
    let (obligation_owner, obligation_data) = first.accounts[0]
        .as_ref()
        .ok_or_else(|| "obligation account is missing".to_string())?;
    if obligation_owner != &klend_owner {
        return Err("obligation account owner is not the pinned KLend program".to_string());
    }
    if obligation_data.len() != size_of::<Obligation>() + 8 {
        return Err(format!(
            "obligation account size mismatch: {}",
            obligation_data.len()
        ));
    }
    let obligation_state = from_account_data::<Obligation>(obligation_data)
        .map_err(|_| "obligation account decode failed".to_string())?;
    if obligation_state.lending_market != *market {
        return Err("obligation market changed since discovery".to_string());
    }
    let current_keys =
        klend_interface::ObligationContext::reserve_addresses_for_obligation(obligation_data)
            .map_err(|_| "obligation reserve references could not be decoded".to_string())?;
    if unique_sorted(current_keys) != expected_keys {
        return Err("obligation reserve set changed since discovery".to_string());
    }

    let (market_owner, market_data) = first.accounts[1]
        .as_ref()
        .ok_or_else(|| "lending market account is missing".to_string())?;
    if market_owner != &klend_owner {
        return Err("lending market account owner is not the pinned KLend program".to_string());
    }
    if market_data.len() != size_of::<LendingMarket>() + 8 {
        return Err(format!(
            "lending market account size mismatch: {}",
            market_data.len()
        ));
    }
    from_account_data::<LendingMarket>(market_data)
        .map_err(|_| "lending market account decode failed".to_string())?;

    let mut plans = Vec::with_capacity(expected_keys.len());
    for (index, address) in expected_keys.iter().enumerate() {
        let (owner, data) = first.accounts[index + 2]
            .as_ref()
            .ok_or_else(|| format!("referenced reserve {address} is missing"))?;
        if owner != &klend_owner {
            return Err(format!(
                "reserve {address} owner is not the pinned KLend program"
            ));
        }
        if data.len() != size_of::<Reserve>() + 8 {
            return Err(format!(
                "reserve {address} account size mismatch: {}",
                data.len()
            ));
        }
        let reserve = from_account_data::<Reserve>(data)
            .map_err(|_| format!("reserve {address} decode failed"))?;
        if reserve.lending_market != *market {
            return Err(format!("reserve {address} belongs to a different market"));
        }
        if reserve.config.status != 0 || reserve.config.emergency_mode != 0 {
            return Err(format!(
                "reserve {address} is inactive or in emergency mode"
            ));
        }
        let token_info = &reserve.config.token_info;
        if token_info.block_price_usage != 0 {
            return Err(format!("reserve {address} blocks oracle price usage"));
        }
        if token_info.max_age_price_seconds == 0 {
            return Err(format!(
                "reserve {address} has no configured price-age limit"
            ));
        }
        if token_info.max_twap_divergence_bps > 0 {
            return Err(format!(
                "reserve {address} requires TWAP verification; adapter not enabled"
            ));
        }
        let feed = token_info.scope_configuration.price_feed;
        if feed == Pubkey::default()
            || token_info
                .scope_configuration
                .price_chain
                .iter()
                .all(|index| *index == UNUSED)
        {
            return Err(format!(
                "reserve {address} has no configured Scope price feed/chain"
            ));
        }
        plans.push(ReservePlan {
            address: *address,
            mint: reserve.liquidity.mint_pubkey,
            token_program: reserve.liquidity.token_program,
            decimals: u8::try_from(reserve.liquidity.mint_decimals)
                .map_err(|_| format!("reserve {address} mint decimals exceed u8"))?,
            available: reserve.liquidity.total_available_amount,
            status: reserve.config.status,
            borrow_factor_pct: reserve.config.borrow_factor_pct,
            liquidation_threshold_pct: reserve.config.liquidation_threshold_pct,
            feed,
            chain: token_info.scope_configuration.price_chain,
            max_age_seconds: token_info.max_age_price_seconds,
            max_twap_divergence_bps: token_info.max_twap_divergence_bps,
            twap_chain: token_info.scope_configuration.twap_chain,
            account_sha256: account_hash(data),
        });
    }

    let feed_keys = unique_sorted(plans.iter().map(|plan| plan.feed));
    let mint_keys = unique_sorted(plans.iter().map(|plan| plan.mint));
    let mut second_keys = feed_keys
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    second_keys.extend(mint_keys.iter().map(ToString::to_string));
    if second_keys.len() > 100 {
        return Err("oracle and mint batch exceeds RPC 100-account limit".to_string());
    }

    // Oracle feeds and mints are a second batch. Accept only the exact same
    // bank slot and RPC source; a newer slot is not silently merged.
    let second = get_multiple_accounts(rpc_url, &second_keys, "confirmed")?;
    if second.slot != first.slot {
        return Err(format!(
            "mixed snapshot slots: position={} oracle/mints={}",
            first.slot, second.slot
        ));
    }
    if second.accounts.len() != second_keys.len() {
        return Err("RPC returned incomplete oracle/mint batch".to_string());
    }
    let feed_index = feed_keys
        .iter()
        .enumerate()
        .map(|(i, key)| (*key, i))
        .collect::<BTreeMap<_, _>>();
    let mint_index = mint_keys
        .iter()
        .enumerate()
        .map(|(i, key)| (*key, feed_keys.len() + i))
        .collect::<BTreeMap<_, _>>();
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before Unix epoch".to_string())?
        .as_secs();

    let mut verified_reserves = Vec::with_capacity(plans.len());
    for plan in plans {
        let feed_position = *feed_index
            .get(&plan.feed)
            .ok_or_else(|| "internal Scope feed index missing".to_string())?;
        let (feed_owner, feed_data) = second.accounts[feed_position]
            .as_ref()
            .ok_or_else(|| format!("Scope feed {} is missing", plan.feed))?;
        if feed_owner != SCOPE_MAINNET_PROGRAM_ID {
            return Err(format!("Scope feed {} owner mismatch", plan.feed));
        }
        let mut oracle = parse_scope_price_chain(
            feed_data,
            plan.chain,
            second.slot,
            now_unix,
            plan.max_age_seconds,
        )?;
        oracle.feed = plan.feed.to_string();

        let mint_position = *mint_index
            .get(&plan.mint)
            .ok_or_else(|| "internal mint index missing".to_string())?;
        let (mint_owner, mint_data) = second.accounts[mint_position]
            .as_ref()
            .ok_or_else(|| format!("reserve mint {} is missing", plan.mint))?;
        if mint_owner != &plan.token_program.to_string() {
            return Err(format!(
                "mint {} owner differs from reserve token_program",
                plan.mint
            ));
        }
        validate_classic_spl_mint(&plan.mint.to_string(), mint_owner, mint_data, plan.decimals)?;
        if plan.max_twap_divergence_bps > 0 || plan.twap_chain.iter().any(|index| *index != UNUSED)
        {
            return Err(format!(
                "reserve {} has TWAP configuration not yet verified",
                plan.address
            ));
        }
        verified_reserves.push(VerifiedReserveSnapshot {
            reserve: plan.address.to_string(),
            mint: plan.mint.to_string(),
            token_program: plan.token_program.to_string(),
            decimals: plan.decimals,
            available_liquidity_raw: plan.available,
            status: plan.status,
            borrow_factor_pct: plan.borrow_factor_pct,
            liquidation_threshold_pct: plan.liquidation_threshold_pct,
            oracle,
            account_sha256: plan.account_sha256,
        });
    }

    Ok(VerifiedPositionSnapshot {
        obligation: obligation.to_string(),
        owner: obligation_state.owner.to_string(),
        market: market.to_string(),
        source_label: source_label.to_string(),
        slot: first.slot,
        verified_at_unix: now_unix,
        obligation_sha256: account_hash(obligation_data),
        reserves: verified_reserves,
    })
}

pub fn summarize(
    rpc_url: &str,
    source_label: &str,
    market: &Pubkey,
    obligation: &str,
    reserve_addresses: &[String],
) -> SnapshotCheck {
    match verify_position_snapshot(rpc_url, source_label, market, obligation, reserve_addresses) {
        Ok(snapshot) => SnapshotCheck {
            obligation: snapshot.obligation,
            verified: true,
            slot: Some(snapshot.slot),
            reserve_count: snapshot.reserves.len(),
            oracle_feed_count: snapshot
                .reserves
                .iter()
                .map(|reserve| reserve.oracle.feed.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            mint_count: snapshot
                .reserves
                .iter()
                .map(|reserve| reserve.mint.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            min_oracle_updated_slot: snapshot
                .reserves
                .iter()
                .map(|reserve| reserve.oracle.oldest_updated_slot)
                .min(),
            reason: None,
        },
        Err(reason) => SnapshotCheck {
            obligation: obligation.to_string(),
            verified: false,
            slot: None,
            reserve_count: reserve_addresses.len(),
            oracle_feed_count: 0,
            mint_count: 0,
            min_oracle_updated_slot: None,
            reason: Some(reason),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_with_price(index: usize, value: u64, exp: u64, slot: u64, timestamp: u64) -> Vec<u8> {
        let mut data = vec![0u8; ORACLE_PRICES_BYTES];
        data[..8].copy_from_slice(&discriminator(ORACLE_PRICES_DISC));
        data[8..40].copy_from_slice(&[7u8; 32]);
        let offset = HEADER + index * DATED_PRICE_BYTES;
        data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        data[offset + 8..offset + 16].copy_from_slice(&exp.to_le_bytes());
        data[offset + 16..offset + 24].copy_from_slice(&slot.to_le_bytes());
        data[offset + 24..offset + 32].copy_from_slice(&timestamp.to_le_bytes());
        data
    }

    #[test]
    fn scope_chain_decodes_exact_price_and_provenance() {
        let data = feed_with_price(3, 25_000, 3, 100, 1_000);
        let result = parse_scope_price_chain(&data, [3, UNUSED, UNUSED, UNUSED], 101, 1_030, 60);
        assert!(result.is_ok());
        if let Ok(price) = result {
            assert_eq!(price.value, "25000");
            assert_eq!(price.exponent, 3);
            assert_eq!(price.oldest_updated_slot, 100);
            assert_eq!(price.oldest_timestamp, 1_000);
        }
    }

    #[test]
    fn scope_chain_multiplies_all_configured_hops() {
        let mut data = feed_with_price(3, 25_000, 3, 100, 1_000);
        let other = feed_with_price(4, 2_000, 3, 100, 1_000);
        let offset = HEADER + 4 * DATED_PRICE_BYTES;
        data[offset..offset + DATED_PRICE_BYTES]
            .copy_from_slice(&other[offset..offset + DATED_PRICE_BYTES]);
        let result = parse_scope_price_chain(&data, [3, 4, UNUSED, UNUSED], 100, 1_000, 1);
        assert!(result.is_ok());
        if let Ok(price) = result {
            assert_eq!(price.value, "50000000");
            assert_eq!(price.exponent, 6);
        }
    }

    #[test]
    fn scope_chain_rejects_stale_future_missing_and_zero_prices() {
        let stale = feed_with_price(0, 1_000, 2, 100, 900);
        assert!(
            parse_scope_price_chain(&stale, [0, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
        let future = feed_with_price(0, 1_000, 2, 101, 1_000);
        assert!(
            parse_scope_price_chain(&future, [0, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
        let missing = vec![0u8; ORACLE_PRICES_BYTES];
        assert!(
            parse_scope_price_chain(&missing, [0, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
        let zero = feed_with_price(0, 0, 2, 100, 1_000);
        assert!(
            parse_scope_price_chain(&zero, [0, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
    }

    #[test]
    fn scope_chain_rejects_bad_discriminator_and_index() {
        let mut data = feed_with_price(0, 1_000, 2, 100, 1_000);
        data[0] ^= 1;
        assert!(
            parse_scope_price_chain(&data, [0, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
        let valid = feed_with_price(0, 1_000, 2, 100, 1_000);
        assert!(
            parse_scope_price_chain(&valid, [512, UNUSED, UNUSED, UNUSED], 100, 1_000, 50).is_err()
        );
    }

    #[test]
    fn classic_mint_requires_owner_size_initialization_and_decimals() {
        let mut data = vec![0u8; 82];
        data[44] = 9;
        data[45] = 1;
        assert!(validate_classic_spl_mint("mint", SPL_TOKEN_PROGRAM_ID, &data, 9).is_ok());
        assert!(validate_classic_spl_mint("mint", SPL_TOKEN_PROGRAM_ID, &data, 6).is_err());
        assert!(validate_classic_spl_mint("mint", TOKEN_2022_PROGRAM_ID, &data, 9).is_err());
        assert!(validate_classic_spl_mint("mint", "unknown", &data, 9).is_err());
    }

    #[test]
    fn scope_oracle_prices_layout_matches_official_512_slot_contract() {
        assert_eq!(ORACLE_PRICES_BYTES, 28_712);
        assert_eq!(DATED_PRICE_BYTES, 56);
        assert_eq!(discriminator(ORACLE_PRICES_DISC).len(), 8);
    }
}

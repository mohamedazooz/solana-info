//! One-shot, read-only Kamino KLend Obligation discovery.
//! The cached health fields are only a prefilter. A result here is never
//! executable eligibility: reserves/oracles must be refreshed and revalidated
//! at one coherent slot before quoting or building any liquidation transaction.

use std::mem::size_of;
use std::str::FromStr;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use klend_interface::state::{from_account_data, Obligation};
use serde::Serialize;
use serde_json::{json, Value};
use solana_pubkey::Pubkey;

use crate::liquidation_snapshot::{self, SnapshotCheck};

use crate::decode::KAMINO_MAIN_MARKET;

const KAMINO_PROGRAM_ID: &str = "KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD";
const MARKET_MEMCMP_OFFSET: usize = 32; // discriminator + tag + LastUpdate

#[derive(Debug, Clone, Serialize)]
pub struct CachedObligationCandidate {
    pub obligation: String,
    pub owner: String,
    pub deposits: usize,
    pub borrows: usize,
    pub adjusted_debt_value_sf: String,
    pub unhealthy_borrow_value_sf: String,
    pub health_ratio_bps: Option<u128>,
    pub cached_liquidatable: bool,
    pub referenced_reserves: usize,
    pub reserve_addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KaminoDiscoveryReport {
    pub mode: &'static str,
    pub execution_enabled: bool,
    pub market: String,
    pub program_id: &'static str,
    pub rpc_label: String,
    pub scan_slot: u64,
    pub obligation_account_size: usize,
    pub program_accounts_returned: usize,
    pub obligations_decoded: usize,
    pub obligations_with_debt: usize,
    pub cached_liquidatable_count: usize,
    pub unique_reserves_referenced: usize,
    pub decode_errors: usize,
    pub candidate_examples: Vec<CachedObligationCandidate>,
    pub snapshot_checks: Vec<SnapshotCheck>,
    pub snapshots_verified: usize,
    pub snapshot_rejections: usize,
    pub health_source: &'static str,
    pub next_required_step: &'static str,
}

fn rpc_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(15))
        .timeout_write(Duration::from_secs(10))
        .build()
}

fn request_program_accounts(url: &str, market: &Pubkey, encoding: &str) -> Result<Value, String> {
    let account_size = size_of::<Obligation>()
        .checked_add(8)
        .ok_or_else(|| "obligation account size overflow".to_string())?;
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getProgramAccounts",
        "params": [
            KAMINO_PROGRAM_ID,
            {
                "commitment": "confirmed",
                "encoding": encoding,
                "withContext": true,
                "filters": [
                    { "dataSize": account_size },
                    { "memcmp": { "offset": MARKET_MEMCMP_OFFSET, "bytes": market.to_string() } }
                ]
            }
        ]
    });
    let response = rpc_agent()
        .post(url)
        .send_json(body)
        .map_err(|error| match error {
            ureq::Error::Status(status, _) => format!("HTTP status {status}"),
            ureq::Error::Transport(_) => "RPC transport failure".to_string(),
        })?;
    let value: Value = response
        .into_json()
        .map_err(|_| "RPC returned invalid JSON".to_string())?;
    if let Some(error) = value.get("error") {
        let code = error
            .get("code")
            .and_then(Value::as_i64)
            .unwrap_or_default();
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unspecified JSON-RPC error")
            .chars()
            .take(180)
            .collect::<String>();
        return Err(format!("JSON-RPC {code}: {message}"));
    }
    Ok(value)
}

fn decode_account_data(data: &Value) -> Result<Vec<u8>, String> {
    let encoded = data
        .get(0)
        .and_then(Value::as_str)
        .ok_or_else(|| "missing account data encoding".to_string())?;
    let encoding = data.get(1).and_then(Value::as_str).unwrap_or("base64");
    let compressed = BASE64
        .decode(encoded)
        .map_err(|_| "invalid base64 account data".to_string())?;
    match encoding {
        "base64+zstd" => zstd::stream::decode_all(compressed.as_slice())
            .map_err(|_| "invalid zstd account data".to_string()),
        "base64" => Ok(compressed),
        _ => Err("unsupported account data encoding".to_string()),
    }
}

fn ratio_bps(numerator: u128, denominator: u128) -> Option<u128> {
    if denominator == 0 {
        return None;
    }
    numerator.checked_mul(10_000).map(|v| v / denominator)
}

fn health_ratio_bps(obligation: &Obligation) -> Option<u128> {
    ratio_bps(
        obligation.borrow_factor_adjusted_debt_value(),
        obligation.unhealthy_borrow_value(),
    )
}

pub fn scan(
    endpoints: &[(String, String)],
    requested_market: Option<&str>,
) -> Result<KaminoDiscoveryReport, String> {
    if endpoints.is_empty() {
        return Err("no configured mainnet RPC endpoints".to_string());
    }
    let market_text = requested_market.unwrap_or(KAMINO_MAIN_MARKET);
    let market = Pubkey::from_str(market_text)
        .map_err(|_| "invalid Kamino market public key".to_string())?;

    let mut last_error = "no RPC endpoint completed the scan".to_string();
    for (label, url) in endpoints {
        // Prefer zstd for the large Obligation account set. Fall back to base64
        // only when the provider does not support base64+zstd.
        let response = match request_program_accounts(url, &market, "base64+zstd") {
            Ok(value) => Ok(value),
            Err(error)
                if error.contains("encoding")
                    || error.contains("unsupported")
                    || error.contains("HTTP status 415") =>
            {
                request_program_accounts(url, &market, "base64")
            }
            Err(error) => Err(error),
        };
        let value = match response {
            Ok(value) => value,
            Err(error) => {
                last_error = format!("{label}: {error}");
                continue;
            }
        };
        let result = value
            .get("result")
            .ok_or_else(|| "RPC response has no result".to_string())?;
        let context = result
            .get("context")
            .ok_or_else(|| "RPC response has no context slot".to_string())?;
        let slot = context
            .get("slot")
            .and_then(Value::as_u64)
            .ok_or_else(|| "RPC response has invalid context slot".to_string())?;
        let accounts = result
            .get("value")
            .and_then(Value::as_array)
            .ok_or_else(|| "RPC response has no account array".to_string())?;

        let mut decoded = 0usize;
        let mut with_debt = 0usize;
        let mut cached_liquidatable = 0usize;
        let mut decode_errors = 0usize;
        let mut unique_reserves = std::collections::BTreeSet::new();
        let mut candidates = Vec::new();

        for account in accounts {
            let address = account
                .get("pubkey")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let Some(data) = account.get("account").and_then(|a| a.get("data")) else {
                decode_errors += 1;
                continue;
            };
            let bytes = match decode_account_data(data) {
                Ok(bytes) => bytes,
                Err(_) => {
                    decode_errors += 1;
                    continue;
                }
            };
            let obligation = match from_account_data::<Obligation>(&bytes) {
                Ok(obligation) => obligation,
                Err(_) => {
                    decode_errors += 1;
                    continue;
                }
            };
            if obligation.lending_market != market {
                decode_errors += 1;
                continue;
            }
            decoded += 1;
            let deposits = obligation.num_deposits();
            let borrows = obligation.num_borrows();
            if borrows > 0 {
                with_debt += 1;
            }
            let reserve_addresses =
                match klend_interface::ObligationContext::reserve_addresses_for_obligation(&bytes) {
                    Ok(addresses) => addresses,
                    Err(_) => {
                        decode_errors += 1;
                        continue;
                    }
                };
            for reserve in &reserve_addresses {
                unique_reserves.insert(reserve.to_string());
            }

            let is_cached_liquidatable = borrows > 0 && obligation.is_liquidatable();
            if is_cached_liquidatable {
                cached_liquidatable += 1;
                candidates.push(CachedObligationCandidate {
                    obligation: address,
                    owner: obligation.owner.to_string(),
                    deposits,
                    borrows,
                    adjusted_debt_value_sf: obligation
                        .borrow_factor_adjusted_debt_value()
                        .to_string(),
                    unhealthy_borrow_value_sf: obligation.unhealthy_borrow_value().to_string(),
                    health_ratio_bps: health_ratio_bps(obligation),
                    cached_liquidatable: true,
                    referenced_reserves: reserve_addresses.len(),
                    reserve_addresses: reserve_addresses.iter().map(ToString::to_string).collect(),
                });
            }
        }

        candidates.sort_by(|a, b| {
            b.health_ratio_bps
                .unwrap_or(0)
                .cmp(&a.health_ratio_bps.unwrap_or(0))
        });
        candidates.truncate(20);
        let snapshot_checks = candidates
            .iter()
            .map(|candidate| {
                liquidation_snapshot::summarize(
                    url,
                    label,
                    &market,
                    &candidate.obligation,
                    &candidate.reserve_addresses,
                )
            })
            .collect::<Vec<_>>();
        let snapshots_verified = snapshot_checks
            .iter()
            .filter(|check| check.verified)
            .count();
        let snapshot_rejections = snapshot_checks.len().saturating_sub(snapshots_verified);

        return Ok(KaminoDiscoveryReport {
            mode: "READ_ONLY_KAMINO_OBLIGATION_DISCOVERY_CACHED_PREFILTER",
            execution_enabled: false,
            market: market.to_string(),
            program_id: KAMINO_PROGRAM_ID,
            rpc_label: label.clone(),
            scan_slot: slot,
            obligation_account_size: size_of::<Obligation>() + 8,
            program_accounts_returned: accounts.len(),
            obligations_decoded: decoded,
            obligations_with_debt: with_debt,
            cached_liquidatable_count: cached_liquidatable,
            unique_reserves_referenced: unique_reserves.len(),
            decode_errors,
            candidate_examples: candidates,
            snapshot_checks,
            snapshots_verified,
            snapshot_rejections,
            health_source: "cached Obligation aggregates from getProgramAccounts; not fresh oracle health",
            next_required_step: "refetch each candidate plus every referenced Reserve in one slot, refresh oracle state, recompute health, then simulate exact liquidation path",
        });
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_memcmp_offset_matches_obligation_layout() {
        // Verify the actual pinned klend-interface 0.12.0 C layout.
        assert_eq!(
            8 + std::mem::offset_of!(Obligation, lending_market),
            MARKET_MEMCMP_OFFSET
        );
        assert_eq!(MARKET_MEMCMP_OFFSET, 32);
    }

    #[test]
    fn health_ratio_uses_adjusted_debt_over_unhealthy_value() {
        // The actual Obligation parser is covered by klend-interface tests;
        // this test guards against silently treating a zero threshold as safe.
        assert_eq!(ratio_bps(10_000, 0), None);
        assert_eq!(ratio_bps(2, 1), Some(20_000));
    }
}

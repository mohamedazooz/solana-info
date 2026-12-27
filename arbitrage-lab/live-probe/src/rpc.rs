use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};

/// Strip query strings (`?api_key=...`, `?api-key=...`, etc.) from any URL
/// embedded in transport error text so secrets never leak to logs.
pub fn redact_url_query(msg: &str) -> String {
    let mut query_redacted = String::with_capacity(msg.len());
    let mut rest = msg;
    while let Some(pos) = rest.find('?') {
        query_redacted.push_str(&rest[..pos]);
        query_redacted.push_str("?<redacted>");
        let after = &rest[pos + 1..];
        let end = after
            .find(|c: char| c.is_whitespace() || matches!(c, ':' | ',' | ')' | ']' | '"' | '\''))
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    query_redacted.push_str(rest);

    // Ankr embeds API credentials in the URL path (/solana/<key>), not the
    // query string. Redact that credential segment in transport diagnostics too.
    let marker = "rpc.ankr.com/solana/";
    let mut out = String::with_capacity(query_redacted.len());
    let mut path_rest = query_redacted.as_str();
    while let Some(pos) = path_rest.find(marker) {
        let key_start = pos + marker.len();
        out.push_str(&path_rest[..key_start]);
        let after = &path_rest[key_start..];
        let end = after
            .find(|c: char| {
                c.is_whitespace() || matches!(c, ':' | ',' | ')' | ']' | '"' | '\'' | '/' | '?')
            })
            .unwrap_or(after.len());
        if end == 0 {
            out.push_str("<redacted>");
        } else {
            out.push_str("<redacted>");
            path_rest = &after[end..];
        }
        if end == 0 {
            path_rest = after;
        }
    }
    out.push_str(path_rest);
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct RpcProbeResult {
    pub label: String,
    pub ok: bool,
    pub slot: Option<u64>,
    pub latency_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SnapshotMeta {
    pub slot_pools: u64,
    pub slot_bin_arrays: u64,
    pub min_slot: u64,
    pub max_slot: u64,
    pub slot_spread: u64,
    pub max_allowed_slot_spread: u64,
    pub same_rpc_source: bool,
    pub pools_rpc_label: String,
    pub bin_arrays_rpc_label: String,
    pub synchronized: bool,
    pub snapshot_age_ms: u64,
    pub fetched_at_unix_ms: u64,
    pub reason: Option<String>,
}

impl SnapshotMeta {
    pub fn evaluate(
        slot_pools: u64,
        slot_bin_arrays: u64,
        pools_rpc_label: impl Into<String>,
        bin_arrays_rpc_label: impl Into<String>,
        max_allowed_slot_spread: u64,
        snapshot_started_at: Instant,
    ) -> Self {
        let pools_rpc_label = pools_rpc_label.into();
        let bin_arrays_rpc_label = bin_arrays_rpc_label.into();
        let min_slot = slot_pools.min(slot_bin_arrays);
        let max_slot = slot_pools.max(slot_bin_arrays);
        let slot_spread = max_slot.saturating_sub(min_slot);
        let same_rpc_source = pools_rpc_label == bin_arrays_rpc_label;
        let fetched_at_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let (synchronized, reason) = if slot_pools == 0 || slot_bin_arrays == 0 {
            (false, Some("missing snapshot slot (0)".to_string()))
        } else if !same_rpc_source {
            (
                false,
                Some(format!(
                    "rpc source mismatch: pools={pools_rpc_label} vs bin_arrays={bin_arrays_rpc_label}"
                )),
            )
        } else if slot_spread > max_allowed_slot_spread {
            (
                false,
                Some(format!(
                    "slot spread {slot_spread} exceeds max_allowed={max_allowed_slot_spread} (pools={slot_pools}, bin_arrays={slot_bin_arrays})"
                )),
            )
        } else {
            (true, None)
        };
        Self {
            slot_pools,
            slot_bin_arrays,
            min_slot,
            max_slot,
            slot_spread,
            max_allowed_slot_spread,
            same_rpc_source,
            pools_rpc_label,
            bin_arrays_rpc_label,
            synchronized,
            snapshot_age_ms: snapshot_started_at.elapsed().as_millis() as u64,
            fetched_at_unix_ms,
            reason,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcErrorKind {
    RateLimited429,
    Forbidden403,
    Timeout,
    HttpStatus(u16),
    Transport,
    RpcJsonError,
    ParseError,
}

pub fn classify_rpc_error(msg: &str) -> RpcErrorKind {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("429") || lower.contains("too many requests") {
        RpcErrorKind::RateLimited429
    } else if lower.contains("403") || lower.contains("forbidden") {
        RpcErrorKind::Forbidden403
    } else if lower.contains("timeout") || lower.contains("timed out") {
        RpcErrorKind::Timeout
    } else if let Some(idx) = lower.find("http ") {
        let digits: String = lower[idx + 5..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(code) = digits.parse::<u16>() {
            if code == 403 {
                RpcErrorKind::Forbidden403
            } else if code == 429 {
                RpcErrorKind::RateLimited429
            } else {
                RpcErrorKind::HttpStatus(code)
            }
        } else {
            RpcErrorKind::Transport
        }
    } else if lower.contains("rpc error") {
        RpcErrorKind::RpcJsonError
    } else if lower.contains("parse") || lower.contains("json") || lower.contains("base64") {
        RpcErrorKind::ParseError
    } else {
        RpcErrorKind::Transport
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AccountFetch {
    pub slot: u64,
    pub accounts: Vec<Option<(String, Vec<u8>)>>, // (owner, data)
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiProbeResult {
    pub name: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub note: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        // timeout_read is an idle-between-reads limit and can reset whenever
        // a slow provider dribbles bytes. Bound the entire RPC exchange too.
        .timeout(Duration::from_secs(12))
        .timeout_read(Duration::from_secs(8))
        .timeout_write(Duration::from_secs(4))
        .build()
}

pub fn probe_all_rpcs(
    endpoints: &[(String, String)],
) -> (Vec<RpcProbeResult>, Option<(String, String)>) {
    let results: Vec<RpcProbeResult> = std::thread::scope(|s| {
        let handles: Vec<_> = endpoints
            .iter()
            .map(|(label, url)| {
                s.spawn(move || {
                    let start = Instant::now();
                    let body = json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "getSlot",
                        "params": [{ "commitment": "confirmed" }]
                    });
                    match agent().post(url).send_json(body) {
                        Ok(resp) => {
                            let lat = start.elapsed().as_millis() as u64;
                            match resp.into_json::<Value>() {
                                Ok(v) => {
                                    if let Some(slot) = v.get("result").and_then(|r| r.as_u64()) {
                                        RpcProbeResult {
                                            label: label.clone(),
                                            ok: true,
                                            slot: Some(slot),
                                            latency_ms: lat,
                                            error: None,
                                        }
                                    } else {
                                        let err = v
                                            .get("error")
                                            .and_then(|e| e.get("message"))
                                            .and_then(|m| m.as_str())
                                            .unwrap_or("missing slot")
                                            .to_string();
                                        RpcProbeResult {
                                            label: label.clone(),
                                            ok: false,
                                            slot: None,
                                            latency_ms: lat,
                                            error: Some(err),
                                        }
                                    }
                                }
                                Err(e) => RpcProbeResult {
                                    label: label.clone(),
                                    ok: false,
                                    slot: None,
                                    latency_ms: lat,
                                    error: Some(format!("json parse: {e}")),
                                },
                            }
                        }
                        Err(e) => {
                            let lat = start.elapsed().as_millis() as u64;
                            let msg = match e {
                                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                                ureq::Error::Transport(_) => "transport/timeout error".to_string(),
                            };
                            RpcProbeResult {
                                label: label.clone(),
                                ok: false,
                                slot: None,
                                latency_ms: lat,
                                error: Some(msg),
                            }
                        }
                    }
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    // Pick fastest healthy RPC (prefer keyed .env RPCs over public fallback, within 5 slots of max)
    let max_slot = results.iter().filter_map(|r| r.slot).max().unwrap_or(0);
    let best = results
        .iter()
        .filter(|r| r.ok && r.slot.unwrap_or(0) + 5 >= max_slot)
        .min_by_key(|r| (r.label == "SOLANA_PUBLIC_MAINNET", r.latency_ms))
        .and_then(|r| endpoints.iter().find(|(l, _)| l == &r.label).cloned());

    (results, best)
}

#[derive(Debug, Clone, Serialize)]
pub struct RpcAccountProbeResult {
    pub label: String,
    pub ok: bool,
    pub slot: Option<u64>,
    pub latency_ms: u64,
    pub accounts_present: usize,
    pub accounts_total: usize,
    pub error: Option<String>,
}

/// Rank RPC providers using the actual account method used by the scanner,
/// not only getSlot latency. The tiny well-known account batch measures
/// getMultipleAccounts availability, coverage and response latency.
pub fn probe_all_rpcs_by_account_batch(
    endpoints: &[(String, String)],
    pubkeys: &[String],
) -> (Vec<RpcAccountProbeResult>, Option<(String, String)>) {
    if endpoints.is_empty() || pubkeys.is_empty() {
        return (Vec::new(), None);
    }
    let mut results: Vec<RpcAccountProbeResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = endpoints
            .iter()
            .map(|(label, url)| {
                scope.spawn(move || {
                    let started = Instant::now();
                    match get_multiple_accounts(url, pubkeys, "confirmed") {
                        Ok(fetch) => {
                            let present = fetch
                                .accounts
                                .iter()
                                .filter(|account| account.is_some())
                                .count();
                            let complete =
                                fetch.accounts.len() == pubkeys.len() && present == pubkeys.len();
                            RpcAccountProbeResult {
                                label: label.clone(),
                                ok: complete,
                                slot: Some(fetch.slot),
                                latency_ms: started.elapsed().as_millis() as u64,
                                accounts_present: present,
                                accounts_total: pubkeys.len(),
                                error: if complete {
                                    None
                                } else {
                                    Some(format!(
                                        "account probe coverage {present}/{}",
                                        pubkeys.len()
                                    ))
                                },
                            }
                        }
                        Err(error) => RpcAccountProbeResult {
                            label: label.clone(),
                            ok: false,
                            slot: None,
                            latency_ms: started.elapsed().as_millis() as u64,
                            accounts_present: 0,
                            accounts_total: pubkeys.len(),
                            error: Some(error),
                        },
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect()
    });

    let max_slot = results
        .iter()
        .filter(|result| result.ok)
        .filter_map(|result| result.slot)
        .max()
        .unwrap_or(0);
    // Mark stale endpoints ineligible for both primary selection and failover;
    // otherwise a fast but lagging RPC could re-enter the candidate list later.
    for result in &mut results {
        if result.ok
            && result
                .slot
                .is_some_and(|slot| slot.saturating_add(20) < max_slot)
        {
            result.ok = false;
            result.error = Some(format!(
                "account probe slot lag exceeds 20 slots (max_slot={max_slot})"
            ));
        }
    }
    let best = results
        .iter()
        .filter(|result| {
            result.ok
                && result
                    .slot
                    // Probe calls run concurrently; a provider can be several slots ahead
                    // simply because its response arrived later. Keep a bounded 12-slot
                    // freshness window so a faster account endpoint is not discarded by
                    // a narrow cross-provider probe race.
                    .is_some_and(|slot| slot.saturating_add(12) >= max_slot)
        })
        .min_by_key(|result| (result.label == "SOLANA_PUBLIC_MAINNET", result.latency_ms))
        .and_then(|result| {
            endpoints
                .iter()
                .find(|(label, _)| label == &result.label)
                .cloned()
        });
    results.sort_by_key(|result| {
        (
            !result.ok,
            result.label == "SOLANA_PUBLIC_MAINNET",
            result.latency_ms,
        )
    });
    (results, best)
}

pub fn get_multiple_accounts(
    url: &str,
    pubkeys: &[String],
    commitment: &str,
) -> Result<AccountFetch, String> {
    if pubkeys.is_empty() {
        return Ok(AccountFetch {
            slot: 0,
            accounts: vec![],
            latency_ms: 0,
        });
    }
    let start = Instant::now();
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getMultipleAccounts",
        "params": [
            pubkeys,
            { "encoding": "base64", "commitment": commitment }
        ]
    });
    let resp = agent().post(url).send_json(body).map_err(|e| match e {
        ureq::Error::Status(code, _) => format!("getMultipleAccounts HTTP {code}"),
        ureq::Error::Transport(t) => format!(
            "getMultipleAccounts transport: {}",
            redact_url_query(&t.to_string())
        ),
    })?;
    let v: Value = resp
        .into_json()
        .map_err(|e| format!("getMultipleAccounts json: {e}"))?;
    if let Some(err) = v.get("error") {
        return Err(format!("RPC error: {err}"));
    }
    let slot = v["result"]["context"]["slot"]
        .as_u64()
        .ok_or_else(|| "missing context.slot".to_string())?;
    let values = v["result"]["value"]
        .as_array()
        .ok_or_else(|| "missing result.value array".to_string())?;
    let mut accounts = Vec::with_capacity(values.len());
    for item in values {
        if item.is_null() {
            accounts.push(None);
            continue;
        }
        let owner = item["owner"].as_str().unwrap_or_default().to_string();
        let b64_str = item["data"][0].as_str().unwrap_or_default();
        let data = B64
            .decode(b64_str)
            .map_err(|e| format!("base64 decode: {e}"))?;
        accounts.push(Some((owner, data)));
    }
    Ok(AccountFetch {
        slot,
        accounts,
        latency_ms: start.elapsed().as_millis() as u64,
    })
}

pub type FailoverOutcome<T> = (T, String, String, Vec<(String, RpcErrorKind)>);
pub type BatchedAccountsResult = (Vec<Option<(String, Vec<u8>)>>, u64, u64);
pub type BatchedAccountsWithSlotsResult = (Vec<Option<(String, Vec<u8>)>>, Vec<u64>, u64, u64);

/// Testable failover helper: tries each candidate in order using `fetch_fn`.
/// Returns `(result, winning_label, winning_url, failed_attempts)`.
pub fn get_multiple_accounts_with_failover_using<T, F>(
    candidates: &[(String, String)],
    mut fetch_fn: F,
) -> Result<FailoverOutcome<T>, String>
where
    F: FnMut(&str) -> Result<T, String>,
{
    let mut last_err = "no candidate RPCs".to_string();
    let mut failures = Vec::new();
    for (lbl, url) in candidates {
        match fetch_fn(url) {
            Ok(fetch) => return Ok((fetch, lbl.clone(), url.clone(), failures)),
            Err(e) => {
                let kind = classify_rpc_error(&e);
                eprintln!("RPC failover ({lbl}) [{kind:?}]: {e}");
                failures.push((lbl.clone(), kind));
                last_err = e;
            }
        }
    }
    Err(format!("all RPC candidates failed: {last_err}"))
}

/// Fetch accounts with automatic failover across healthy RPC endpoints.
/// Returns `(AccountFetch, winning_label, winning_url)`.
#[allow(dead_code)]
pub fn get_multiple_accounts_with_failover(
    candidates: &[(String, String)],
    pubkeys: &[String],
    commitment: &str,
) -> Result<(AccountFetch, String, String), String> {
    let (fetch, lbl, url, _failures) =
        get_multiple_accounts_with_failover_using(candidates, |u| {
            get_multiple_accounts(u, pubkeys, commitment)
        })?;
    Ok((fetch, lbl, url))
}

fn get_multiple_accounts_with_429_retry(
    url: &str,
    pubkeys: &[String],
    commitment: &str,
) -> Result<AccountFetch, String> {
    const RETRY_DELAYS_MS: [u64; 3] = [250, 500, 1_000];
    for (attempt, delay_ms) in RETRY_DELAYS_MS.iter().enumerate() {
        match get_multiple_accounts(url, pubkeys, commitment) {
            Ok(fetch) => return Ok(fetch),
            Err(error) if error.contains("HTTP 429") && attempt < RETRY_DELAYS_MS.len() => {
                std::thread::sleep(Duration::from_millis(*delay_ms));
            }
            Err(error) => return Err(error),
        }
    }
    get_multiple_accounts(url, pubkeys, commitment)
}

/// Fetch >100 accounts in chunks pinned to a SINGLE RPC endpoint to prevent cross-RPC slot skew.
/// Returns `(accounts, min_slot, max_slot)`.
pub fn get_multiple_accounts_batched_single_rpc(
    url: &str,
    pubkeys: &[String],
    commitment: &str,
    chunk_size: usize,
) -> Result<BatchedAccountsResult, String> {
    if pubkeys.is_empty() {
        return Ok((vec![], 0, 0));
    }
    let cs = chunk_size.clamp(1, 100);
    let mut all = Vec::with_capacity(pubkeys.len());
    let mut min_slot = u64::MAX;
    let mut max_slot = 0u64;
    for chunk in pubkeys.chunks(cs) {
        let f = get_multiple_accounts_with_429_retry(url, chunk, commitment)?;
        min_slot = min_slot.min(f.slot);
        max_slot = max_slot.max(f.slot);
        all.extend(f.accounts);
    }
    Ok((all, min_slot, max_slot))
}

/// Batched same-provider fetch that preserves the context slot for every
/// returned account. This is for broad discovery hydration only; executable
/// route snapshots must still use one getMultipleAccounts request <=100 keys.
pub fn get_multiple_accounts_batched_with_slots_single_rpc(
    url: &str,
    pubkeys: &[String],
    commitment: &str,
    chunk_size: usize,
) -> Result<BatchedAccountsWithSlotsResult, String> {
    if pubkeys.is_empty() {
        return Ok((vec![], vec![], 0, 0));
    }
    let cs = chunk_size.clamp(1, 100);
    let chunks: Vec<&[String]> = pubkeys.chunks(cs).collect();
    // Bound provider fan-out. Unbounded chunk spawning caused large account
    // inventories to burst hundreds of getMultipleAccounts requests at once,
    // triggering provider throttling and leaving the warm-up snapshot empty.
    const MAX_IN_FLIGHT_BATCHES: usize = 3;
    let mut all = Vec::with_capacity(pubkeys.len());
    let mut account_slots = Vec::with_capacity(pubkeys.len());
    let mut min_slot = u64::MAX;
    let mut max_slot = 0u64;

    for (group_index, group) in chunks.chunks(MAX_IN_FLIGHT_BATCHES).enumerate() {
        let base_index = group_index * MAX_IN_FLIGHT_BATCHES;
        let mut results = std::thread::scope(|scope| {
            let handles: Vec<_> = group
                .iter()
                .enumerate()
                .map(|(local_index, chunk)| {
                    let index = base_index + local_index;
                    scope.spawn(move || (index, get_multiple_accounts(url, chunk, commitment)))
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .map_err(|_| "parallel getMultipleAccounts worker panicked".to_string())
                })
                .collect::<Result<Vec<_>, String>>()
        })?;
        results.sort_by_key(|(index, _)| *index);
        for (_, result) in results {
            let fetched = result?;
            min_slot = min_slot.min(fetched.slot);
            max_slot = max_slot.max(fetched.slot);
            account_slots.resize(account_slots.len() + fetched.accounts.len(), fetched.slot);
            all.extend(fetched.accounts);
        }
    }
    if all.len() != pubkeys.len() || account_slots.len() != pubkeys.len() {
        return Err(format!(
            "parallel batched account response incomplete: {} accounts and {} slots for {} keys",
            all.len(),
            account_slots.len(),
            pubkeys.len()
        ));
    }
    Ok((all, account_slots, min_slot, max_slot))
}

pub fn get_latest_blockhash(url: &str) -> Result<(String, u64), String> {
    let start = Instant::now();
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getLatestBlockhash",
        "params": [{ "commitment": "confirmed" }]
    });
    let v: Value = agent()
        .post(url)
        .send_json(body)
        .map_err(|e| {
            format!(
                "getLatestBlockhash failed: {}",
                redact_url_query(&e.to_string())
            )
        })?
        .into_json()
        .map_err(|e| format!("getLatestBlockhash json: {e}"))?;
    let bh = v["result"]["value"]["blockhash"]
        .as_str()
        .ok_or_else(|| "missing blockhash".to_string())?
        .to_string();
    Ok((bh, start.elapsed().as_millis() as u64))
}

/// Extract `result.epoch` from a `getEpochInfo` response (`None` on any
/// RPC error object or missing/non-integer field — caller fails closed).
/// Solana RPC has no `getEpoch` method; `getEpochInfo` returns an object.
pub fn parse_epoch_info_response(v: &Value) -> Option<u64> {
    if v.get("error").is_some_and(|e| !e.is_null()) {
        return None;
    }
    v["result"]["epoch"].as_u64()
}

/// Current epoch via `getEpochInfo` (for Token-2022 transfer-fee period
/// selection; `Err` on any RPC/parse failure — caller fails closed).
pub fn get_current_epoch(url: &str) -> Result<u64, String> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getEpochInfo",
        "params": [{ "commitment": "confirmed" }]
    });
    let v: Value = agent()
        .post(url)
        .send_json(body)
        .map_err(|e| format!("getEpochInfo failed: {}", redact_url_query(&e.to_string())))?
        .into_json()
        .map_err(|e| format!("getEpochInfo json: {e}"))?;
    parse_epoch_info_response(&v).ok_or_else(|| "missing epoch".to_string())
}

/// Returns median non-zero prioritization fee in micro-lamports per CU.
pub fn get_priority_fee_microlamports(
    url: &str,
    writable_accounts: &[String],
) -> Result<u64, String> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getRecentPrioritizationFees",
        "params": [writable_accounts]
    });
    let v: Value = agent()
        .post(url)
        .send_json(body)
        .map_err(|e| {
            format!(
                "getRecentPrioritizationFees failed: {}",
                redact_url_query(&e.to_string())
            )
        })?
        .into_json()
        .map_err(|e| format!("getRecentPrioritizationFees json: {e}"))?;
    let mut fees: Vec<u64> = v["result"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("prioritizationFee").and_then(|f| f.as_u64()))
                .filter(|&f| f > 0)
                .collect()
        })
        .unwrap_or_default();
    if fees.is_empty() {
        return Ok(1_000); // conservative 1000 micro-lamports/CU floor when recent slots are quiet
    }
    fees.sort_unstable();
    let p75_idx = (fees.len() * 3) / 4;
    Ok(fees[p75_idx.min(fees.len() - 1)])
}

/// Fetch live Jito tip floor (50th percentile in lamports) from public REST endpoint.
pub fn fetch_jito_tip_floor_lamports() -> (u64, ApiProbeResult) {
    let start = Instant::now();
    let url = "https://bundles.jito.wtf/api/v1/bundles/tip_floor";
    match agent().get(url).call() {
        Ok(resp) => {
            let lat = start.elapsed().as_millis() as u64;
            if let Ok(v) = resp.into_json::<Value>() {
                if let Some(arr) = v.as_array() {
                    if let Some(first) = arr.first() {
                        if let Some(p50_sol) = first
                            .get("landed_tips_50th_percentile")
                            .and_then(|x| x.as_f64())
                        {
                            let lamports = (p50_sol * 1_000_000_000.0).round() as u64;
                            let bounded = lamports.max(1_000);
                            return (
                                bounded,
                                ApiProbeResult {
                                    name: "JITO_TIP_FLOOR".to_string(),
                                    ok: true,
                                    latency_ms: lat,
                                    note: format!("p50={bounded} lamports"),
                                },
                            );
                        }
                    }
                }
            }
            (
                10_000,
                ApiProbeResult {
                    name: "JITO_TIP_FLOOR".to_string(),
                    ok: false,
                    latency_ms: lat,
                    note: "fallback 10000 lamports (parse)".to_string(),
                },
            )
        }
        Err(_) => (
            10_000,
            ApiProbeResult {
                name: "JITO_TIP_FLOOR".to_string(),
                ok: false,
                latency_ms: start.elapsed().as_millis() as u64,
                note: "fallback 10000 lamports (unreachable)".to_string(),
            },
        ),
    }
}

/// Optional reference check against Jupiter Swap API v2 (`/swap/v2/order`) using `.env` JUPITER_API_KEY.
/// Uses `forJitoBundle=true` so quotes reflect Jito-compatible venues (benchmark only — NOT assumed composable into Kamino flash loan).
pub fn probe_jupiter_quote(
    api_key: Option<&str>,
    input_mint: &str,
    output_mint: &str,
    amount: u64,
) -> (Option<u64>, ApiProbeResult) {
    let start = Instant::now();
    let urls = [
        format!(
            "https://api.jup.ag/swap/v2/order?inputMint={input_mint}&outputMint={output_mint}&amount={amount}&slippageBps=50&forJitoBundle=true"
        ),
        format!(
            "https://lite-api.jup.ag/swap/v1/quote?inputMint={input_mint}&outputMint={output_mint}&amount={amount}&slippageBps=50"
        ),
    ];
    for (idx, url) in urls.iter().enumerate() {
        let mut req = agent().get(url);
        if idx == 0 {
            if let Some(k) = api_key {
                req = req.set("x-api-key", k);
            } else {
                continue;
            }
        }
        if let Ok(resp) = req.call() {
            if let Ok(v) = resp.into_json::<Value>() {
                if let Some(out_s) = v.get("outAmount").and_then(|x| x.as_str()) {
                    if let Ok(out) = out_s.parse::<u64>() {
                        return (
                            Some(out),
                            ApiProbeResult {
                                name: if idx == 0 {
                                    "JUPITER_V2_ORDER"
                                } else {
                                    "JUPITER_LITE_V1_FALLBACK"
                                }
                                .to_string(),
                                ok: true,
                                latency_ms: start.elapsed().as_millis() as u64,
                                note: format!("outAmount={out}"),
                            },
                        );
                    }
                }
            }
        }
    }
    (
        None,
        ApiProbeResult {
            name: "JUPITER_QUOTE".to_string(),
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            note: "unavailable".to_string(),
        },
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulationResult {
    pub ok: bool,
    pub units_consumed: Option<u64>,
    pub err: Option<String>,
    pub logs_tail: Vec<String>,
    pub latency_ms: u64,
}

/// Parse a Solana `simulateTransaction` JSON-RPC response into `SimulationResult`.
pub fn parse_simulation_response(v: &Value, latency_ms: u64) -> SimulationResult {
    let val = v.get("result").and_then(|r| r.get("value"));
    let Some(val) = val else {
        let msg = v
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("missing result.value")
            .to_string();
        return SimulationResult {
            ok: false,
            units_consumed: None,
            err: Some(msg),
            logs_tail: vec![],
            latency_ms,
        };
    };
    let units_consumed = val.get("unitsConsumed").and_then(|u| u.as_u64());
    let err = val.get("err").and_then(|e| {
        if e.is_null() {
            None
        } else {
            Some(e.to_string())
        }
    });
    let logs: Vec<String> = val
        .get("logs")
        .and_then(|l| l.as_array())
        .map(|arr| {
            let start = arr.len().saturating_sub(40);
            arr[start..]
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    SimulationResult {
        ok: err.is_none(),
        units_consumed,
        err,
        logs_tail: logs,
        latency_ms,
    }
}

/// Read-only `simulateTransaction` (`encoding: "base64"`, `sigVerify: false`, `replaceRecentBlockhash: true`).
/// NEVER broadcasts or signs any transaction.
#[allow(dead_code)]
pub fn simulate_v1_transaction(url: &str, wire_b64: &str) -> Result<SimulationResult, String> {
    let start = Instant::now();
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "simulateTransaction",
        "params": [
            wire_b64,
            {
                "encoding": "base64",
                "sigVerify": false,
                "replaceRecentBlockhash": true,
                "commitment": "confirmed"
            }
        ]
    });
    let v: Value = agent()
        .post(url)
        .send_json(body)
        .map_err(|e| {
            format!(
                "simulateTransaction failed: {}",
                redact_url_query(&e.to_string())
            )
        })?
        .into_json()
        .map_err(|e| format!("simulateTransaction json: {e}"))?;
    Ok(parse_simulation_response(
        &v,
        start.elapsed().as_millis() as u64,
    ))
}

/// Optional reference price check from Birdeye using `.env` BIRDEYE_API_KEY.
pub fn probe_birdeye_price(api_key: Option<&str>, mint: &str) -> (Option<f64>, ApiProbeResult) {
    let start = Instant::now();
    let Some(k) = api_key else {
        return (
            None,
            ApiProbeResult {
                name: "BIRDEYE_PRICE".to_string(),
                ok: false,
                latency_ms: 0,
                note: "no key".to_string(),
            },
        );
    };
    let url = format!("https://public-api.birdeye.so/defi/price?address={mint}");
    match agent().get(&url).set("X-API-KEY", k).call() {
        Ok(resp) => {
            let lat = start.elapsed().as_millis() as u64;
            if let Ok(v) = resp.into_json::<Value>() {
                if let Some(price) = v
                    .get("data")
                    .and_then(|d| d.get("value"))
                    .and_then(|x| x.as_f64())
                {
                    return (
                        Some(price),
                        ApiProbeResult {
                            name: "BIRDEYE_PRICE".to_string(),
                            ok: true,
                            latency_ms: lat,
                            note: format!("price={price:.4}"),
                        },
                    );
                }
            }
            (
                None,
                ApiProbeResult {
                    name: "BIRDEYE_PRICE".to_string(),
                    ok: false,
                    latency_ms: lat,
                    note: "parse error".to_string(),
                },
            )
        }
        Err(e) => (
            None,
            ApiProbeResult {
                name: "BIRDEYE_PRICE".to_string(),
                ok: false,
                latency_ms: start.elapsed().as_millis() as u64,
                note: match e {
                    ureq::Error::Status(c, _) => format!("HTTP {c}"),
                    _ => "transport error".to_string(),
                },
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_epoch_info_reads_result_epoch_and_rejects_errors() {
        let ok = json!({
            "jsonrpc": "2.0", "id": 1,
            "result": { "epoch": 812, "slotIndex": 100, "slotsInEpoch": 432_000 }
        });
        assert_eq!(parse_epoch_info_response(&ok), Some(812));
        // Bare-number result (the old getEpoch assumption) must not parse.
        let bare = json!({ "jsonrpc": "2.0", "id": 1, "result": 812 });
        assert_eq!(parse_epoch_info_response(&bare), None);
        let err = json!({
            "jsonrpc": "2.0", "id": 1,
            "error": { "code": -32601, "message": "Method not found" }
        });
        assert_eq!(parse_epoch_info_response(&err), None);
        assert_eq!(parse_epoch_info_response(&json!({})), None);
    }

    #[test]
    fn snapshot_meta_rejects_slot_spread_and_rpc_mismatch() {
        let t = Instant::now();
        // Exact match with the real report bug: 485096034 vs 485096046 (spread = 12)
        let skewed = SnapshotMeta::evaluate(485_096_034, 485_096_046, "HELIUS", "HELIUS", 0, t);
        assert!(!skewed.synchronized);
        assert_eq!(skewed.slot_spread, 12);
        assert!(skewed.reason.unwrap().contains("slot spread 12"));

        let ok = SnapshotMeta::evaluate(485_096_046, 485_096_046, "HELIUS", "HELIUS", 0, t);
        assert!(ok.synchronized);
        assert_eq!(ok.slot_spread, 0);
        assert!(ok.same_rpc_source);

        let mismatch = SnapshotMeta::evaluate(485_096_046, 485_096_046, "HELIUS", "ALCHEMY", 0, t);
        assert!(!mismatch.synchronized);
        assert!(!mismatch.same_rpc_source);
    }

    #[test]
    fn rpc_failover_handles_429_and_timeout_and_picks_healthy_endpoint() {
        let candidates = vec![
            ("RPC_A".to_string(), "https://a.invalid".to_string()),
            ("RPC_B".to_string(), "https://b.invalid".to_string()),
            ("RPC_C".to_string(), "https://c.invalid".to_string()),
        ];
        let res = get_multiple_accounts_with_failover_using(&candidates, |url| match url {
            "https://a.invalid" => {
                Err("getMultipleAccounts HTTP 429 Too Many Requests".to_string())
            }
            "https://b.invalid" => {
                Err("getMultipleAccounts transport: request timed out".to_string())
            }
            "https://c.invalid" => Ok(AccountFetch {
                slot: 485_096_100,
                accounts: vec![None],
                latency_ms: 15,
            }),
            _ => unreachable!(),
        });
        let (fetch, winner_lbl, _, failures) = res.expect("failover should succeed on RPC_C");
        assert_eq!(winner_lbl, "RPC_C");
        assert_eq!(fetch.slot, 485_096_100);
        assert_eq!(failures.len(), 2);
        assert_eq!(
            failures[0],
            ("RPC_A".to_string(), RpcErrorKind::RateLimited429)
        );
        assert_eq!(failures[1], ("RPC_B".to_string(), RpcErrorKind::Timeout));
    }

    #[test]
    fn parse_simulation_response_handles_ok_and_error() {
        let ok_json = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "value": {
                    "err": null,
                    "unitsConsumed": 127260,
                    "logs": ["Program log: ok"]
                }
            }
        });
        let sim_ok = parse_simulation_response(&ok_json, 42);
        assert!(sim_ok.ok);
        assert_eq!(sim_ok.units_consumed, Some(127_260));
        assert_eq!(sim_ok.err, None);

        let err_json = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "value": {
                    "err": { "InstructionError": [1, "Custom"] },
                    "unitsConsumed": 23000,
                    "logs": ["Program log: failed"]
                }
            }
        });
        let sim_err = parse_simulation_response(&err_json, 19);
        assert!(!sim_err.ok);
        assert_eq!(sim_err.units_consumed, Some(23_000));
        assert!(sim_err.err.unwrap().contains("InstructionError"));
    }

    #[test]
    fn redact_url_query_strips_api_keys_from_transport_errors() {
        let raw =
            "https://rpc.example.com/sol?api_key=secret123&foo=bar: Connection Failed: tls EOF";
        let clean = redact_url_query(raw);
        assert!(!clean.contains("secret123"));
        assert!(!clean.contains("foo=bar"));
        assert!(
            clean.contains("https://rpc.example.com/sol?<redacted>: Connection Failed: tls EOF")
        );
    }

    #[test]
    fn redact_url_query_strips_ankr_path_credentials() {
        let raw = "https://rpc.ankr.com/solana/path_secret_123: Connection Failed: timeout";
        let clean = redact_url_query(raw);
        assert!(!clean.contains("path_secret_123"));
        assert!(clean.contains("https://rpc.ankr.com/solana/<redacted>"));
        assert!(clean.contains("Connection Failed: timeout"));
    }
}

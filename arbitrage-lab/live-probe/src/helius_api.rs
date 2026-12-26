//! Helius-specific API surface (read-only): LaserStream WebSocket endpoints,
//! DAS `getAssetBatch` mint metadata, `getPriorityFeeEstimate`, and devnet
//! connectivity health checks. Every call is metered (latency + credits are
//! surfaced in the report) and NEVER used to sign, send, or broadcast.
//!
//! Endpoint facts verified against docs.helius.dev (2026-12-24, llms.txt):
//! - Mainnet RPC:  https://mainnet.helius-rpc.com/?api-key=KEY
//! - Z2 route:     https://mainnet.global.z2.helius-rpc.com/?api-key=KEY
//! - Devnet RPC:   https://devnet.helius-rpc.com/?api-key=KEY
//! - DAS API:      same mainnet URL, JSON-RPC methods getAssetBatch etc.
//! - Priority Fee: same mainnet URL, method getPriorityFeeEstimate (1 credit).
//! - WS credits:   2 credits per 0.1 MB; connection open = 1 credit.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use ureq::Agent;

fn agent() -> Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(8))
        .build()
}

/// Mainnet RPC URL derived from a Helius API key (standard Gatekeeper route).
pub fn mainnet_rpc_url(api_key: &str) -> String {
    format!("https://mainnet.helius-rpc.com/?api-key={api_key}")
}

/// Alternate Z2 (Cloudflare) mainnet route — same key/methods; may be faster
/// far from a Helius edge location. Diagnostics only here.
pub fn mainnet_z2_rpc_url(api_key: &str) -> String {
    format!("https://mainnet.global.z2.helius-rpc.com/?api-key={api_key}")
}

/// Devnet RPC URL derived from a Helius API key (health-check only).
pub fn devnet_rpc_url(api_key: &str) -> String {
    format!("https://devnet.helius-rpc.com/?api-key={api_key}")
}

#[derive(Debug, Clone, Serialize)]
pub struct HeliusHealthCheck {
    pub endpoint_kind: String,
    pub url_label: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub slot: Option<u64>,
    pub epoch: Option<u64>,
    pub error: Option<String>,
}

/// Health-check one Helius HTTP endpoint with `getSlot` + `getEpochInfo`
/// (both zero-credit standard RPC methods on Helius metering as of docs).
pub fn helius_health_check(
    endpoint_kind: &str,
    url: &str,
) -> HeliusHealthCheck {
    let start = Instant::now();
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getEpochInfo",
        "params": []
    });
    let mut out = HeliusHealthCheck {
        endpoint_kind: endpoint_kind.to_string(),
        url_label: redact_helius_url(url),
        ok: false,
        latency_ms: 0,
        slot: None,
        epoch: None,
        error: None,
    };
    match agent().post(url).send_json(body) {
        Ok(resp) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            match resp.into_json::<Value>() {
                Ok(v) => {
                    if let Some(err) = v.get("error") {
                        out.error = Some(
                            err.get("message")
                                .and_then(|m| m.as_str())
                                .unwrap_or("rpc error")
                                .to_string(),
                        );
                        return out;
                    }
                    let slot = v.pointer("/result/absoluteSlot").and_then(|s| s.as_u64());
                    let epoch = v.pointer("/result/epoch").and_then(|e| e.as_u64());
                    if slot.is_some() {
                        out.ok = true;
                        out.slot = slot;
                        out.epoch = epoch;
                    } else {
                        out.error = Some("missing absoluteSlot in response".to_string());
                    }
                }
                Err(e) => out.error = Some(format!("json parse: {e}")),
            }
        }
        Err(e) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            out.error = Some(match e {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                ureq::Error::Transport(_) => "transport/timeout error".to_string(),
            });
        }
    }
    out
}

/// Redact the API key from a Helius URL before it ever reaches a report.
pub fn redact_helius_url(url: &str) -> String {
    if let Some(idx) = url.find("api-key=") {
        format!("{}api-key=<redacted>", &url[..idx])
    } else {
        url.to_string()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DasMintInfo {
    pub mint: String,
    pub decimals: Option<u8>,
    pub symbol: Option<String>,
    pub interface: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DasBatchResult {
    pub requested: usize,
    pub returned: usize,
    pub latency_ms: u64,
    pub mints: Vec<DasMintInfo>,
    pub error: Option<String>,
}

/// DAS `getAssetBatch` (10 credits/request, max 1,000 ids) to enrich discovered
/// mints with authoritative decimals/symbol instead of guessing. Read-only.
pub fn das_get_asset_batch(
    mainnet_rpc: &str,
    mint_ids: &[String],
) -> DasBatchResult {
    let start = Instant::now();
    let mut out = DasBatchResult {
        requested: mint_ids.len(),
        returned: 0,
        latency_ms: 0,
        mints: Vec::new(),
        error: None,
    };
    if mint_ids.is_empty() {
        return out;
    }
    if mint_ids.len() > 1_000 {
        out.error = Some(format!(
            "getAssetBatch limit is 1,000 ids per request; got {}",
            mint_ids.len()
        ));
        return out;
    }
    // DAS batches of ~200 mints can exceed a short read timeout on first
    // indexer contact; the agent's generous read window covers it.
    let body = json!({
        "jsonrpc": "2.0",
        "id": "das-batch",
        "method": "getAssetBatch",
        "params": { "ids": mint_ids }
    });
    match agent().post(mainnet_rpc).send_json(body) {
        Ok(resp) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            match resp.into_json::<Value>() {
                Ok(v) => {
                    if let Some(err) = v.get("error") {
                        out.error = Some(
                            err.get("message")
                                .and_then(|m| m.as_str())
                                .unwrap_or("das error")
                                .to_string(),
                        );
                        return out;
                    }
                    if let Some(items) = v.get("result").and_then(|r| r.as_array()) {
                        out.returned = items.len();
                        for item in items {
                            let id = item
                                .get("id")
                                .and_then(|i| i.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let decimals = item
                                .pointer("/token_info/decimals")
                                .and_then(|d| d.as_u64())
                                .and_then(|d| u8::try_from(d).ok());
                            let symbol = item
                                .pointer("/content/metadata/symbol")
                                .and_then(|s| s.as_str())
                                .map(|s| s.to_string());
                            let interface = item
                                .get("interface")
                                .and_then(|i| i.as_str())
                                .map(|i| i.to_string());
                            out.mints.push(DasMintInfo {
                                mint: id,
                                decimals,
                                symbol,
                                interface,
                            });
                        }
                    } else {
                        out.error = Some("missing result array".to_string());
                    }
                }
                Err(e) => out.error = Some(format!("json parse: {e}")),
            }
        }
        Err(e) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            out.error = Some(match e {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                ureq::Error::Transport(_) => "transport/timeout error".to_string(),
            });
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct PriorityFeeEstimate {
    pub latency_ms: u64,
    pub min_lamports_per_cu: Option<u64>,
    pub low_lamports_per_cu: Option<u64>,
    pub medium_lamports_per_cu: Option<u64>,
    pub high_lamports_per_cu: Option<u64>,
    pub very_high_lamports_per_cu: Option<u64>,
    pub unsafe_max_lamports_per_cu: Option<u64>,
    pub error: Option<String>,
}

/// `getPriorityFeeEstimate` (1 credit) scoped to the venue program accounts a
/// route would actually lock. Read-only measurement: the caller decides how to
/// use the levels; nothing here builds or sends a transaction.
pub fn get_priority_fee_estimate(
    mainnet_rpc: &str,
    account_keys: &[String],
) -> PriorityFeeEstimate {
    let start = Instant::now();
    let mut out = PriorityFeeEstimate {
        latency_ms: 0,
        min_lamports_per_cu: None,
        low_lamports_per_cu: None,
        medium_lamports_per_cu: None,
        high_lamports_per_cu: None,
        very_high_lamports_per_cu: None,
        unsafe_max_lamports_per_cu: None,
        error: None,
    };
    let body = json!({
        "jsonrpc": "2.0",
        "id": "pfee",
        "method": "getPriorityFeeEstimate",
        "params": [{
            "accountKeys": account_keys,
            "options": { "includeAllPriorityFeeLevels": true }
        }]
    });
    match agent().post(mainnet_rpc).send_json(body) {
        Ok(resp) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            match resp.into_json::<Value>() {
                Ok(v) => {
                    if let Some(err) = v.get("error") {
                        out.error = Some(
                            err.get("message")
                                .and_then(|m| m.as_str())
                                .unwrap_or("priority fee error")
                                .to_string(),
                        );
                        return out;
                    }
                    let lvl = v
                        .pointer("/result/priorityFeeLevels")
                        .cloned()
                        .unwrap_or_default();
                    let pick = |k: &str| {
                        lvl.get(k)
                            .and_then(|x| x.as_f64())
                            .map(|f| f.round() as u64)
                    };
                    out.min_lamports_per_cu = pick("min");
                    out.low_lamports_per_cu = pick("low");
                    out.medium_lamports_per_cu = pick("medium");
                    out.high_lamports_per_cu = pick("high");
                    out.very_high_lamports_per_cu = pick("veryHigh");
                    out.unsafe_max_lamports_per_cu = pick("unsafeMax");
                }
                Err(e) => out.error = Some(format!("json parse: {e}")),
            }
        }
        Err(e) => {
            out.latency_ms = start.elapsed().as_millis() as u64;
            out.error = Some(match e {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                ureq::Error::Transport(_) => "transport/timeout error".to_string(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helius_urls_derive_and_redact() {
        let url = mainnet_rpc_url("K");
        assert_eq!(url, "https://mainnet.helius-rpc.com/?api-key=K");
        assert_eq!(
            redact_helius_url(&url),
            "https://mainnet.helius-rpc.com/?api-key=<redacted>"
        );
        assert_eq!(
            redact_helius_url("https://no-key.example"),
            "https://no-key.example"
        );
        assert!(mainnet_z2_rpc_url("K").contains("mainnet.global.z2.helius-rpc.com"));
        assert!(devnet_rpc_url("K").contains("devnet.helius-rpc.com"));
    }

    #[test]
    fn das_batch_rejects_over_limit_without_network() {
        let ids: Vec<String> = (0..1_001).map(|i| i.to_string()).collect();
        let r = das_get_asset_batch("https://example.invalid", &ids);
        assert!(r.error.is_some());
        assert_eq!(r.mints.len(), 0);
        assert_eq!(r.returned, 0);
    }

    #[test]
    fn das_batch_empty_is_noop() {
        let r = das_get_asset_batch("https://example.invalid", &[]);
        assert_eq!(r.requested, 0);
        assert_eq!(r.returned, 0);
        assert!(r.error.is_none());
    }
}

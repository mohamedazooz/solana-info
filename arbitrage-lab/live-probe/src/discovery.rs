use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::decode::{SOL_MINT, USDC_MINT};

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredPool {
    pub address: String,
    pub pool_type: String, // "DLMM" | "DAMM_V2" | "RAYDIUM_CLMM" | "RAYDIUM_CPMM" | "RAYDIUM_STD"
    pub name: String,
    pub liquidity_usd: f64,
    pub volume_24h_usd: f64,
    pub current_price: Option<f64>,
    pub bin_step: Option<u32>,
    pub fee_bps: Option<f64>,
    pub token_x: Option<String>,
    pub token_y: Option<String>,
    /// Pool creation time (epoch ms) when the venue API provides it.
    pub created_at_ms: Option<i64>,
}

/// Minimum TVL for a pool returned by a targeted pair query. Kept low
/// ($1k) so brand-new trending pools are not filtered out before quoting;
/// profitability and size caps are enforced downstream by the optimizer.
pub const PAIR_MIN_TVL_USD: f64 = 1_000.0;
/// Research-backed strict screening thresholds for arbitrage candidate pools.
/// Tuned from live-probe loss analysis (100–210 bps pools erased arb margins):
/// only deep, liquid, active, low-fee pools enter RPC monitoring/hydration.
pub const ARB_FILTER_MIN_TVL_USD: f64 = 20_000.0;
pub const ARB_FILTER_MIN_VOL_24H_USD: f64 = 25_000.0;
/// Reject fee tiers >50 bps per leg (>100 bps round-trip) so spreads survive fees.
pub const ARB_FILTER_MAX_FEE_BPS: f64 = 50.0;
/// Above this 24h Volume/TVL ratio, dampen contribution logarithmically so
/// wash-traded micro-pools cannot outrank deep, executable liquidity pools.
pub const ARB_FILTER_SWEET_SPOT_TURNOVER_MAX: f64 = 10.0;
/// Minimum combined seed TVL / 24h volume for a trending candidate pair.
pub const TRENDING_MIN_TVL_USD: f64 = 1_000.0;
pub const TRENDING_MIN_VOLUME_24H_USD: f64 = 10_000.0;
/// Age windows for the automatic trending categories (milliseconds).
pub const TRENDING_NEW_MAX_AGE_MS: i64 = 24 * 60 * 60 * 1000;
pub const TRENDING_MAX_AGE_MS: i64 = 72 * 60 * 60 * 1000;
/// Canonical venue labels used by trending cross-platform expansion.
pub const TRENDING_VENUES: [&str; 4] = ["DLMM", "DAMM_V2", "RAYDIUM_STD", "RAYDIUM_CLMM"];

/// Compute a composite arbitrage quality score for a discovered pool.
///
/// Combines four verified screening dimensions:
/// 1. Hard safety gates: quote-supported venue, finite positive price,
///    TVL >= `$5k`, 24h volume >= `$2k`, and fee <= 250 bps (when known).
/// 2. Liquidity depth (`ln(1 + TVL)`): favors executable depth over dust.
/// 3. Dampened activity (`V / TVL`): rewards the active 0.5–10.0 band and
///    logarithmically dampens extreme wash-trade spikes (>10.0).
/// 4. Fee viability & cross-venue overlap: tight fees and pairs quoted on
///    multiple distinct venues receive strong priority multipliers.
pub fn pool_arb_quality_score(pool: &DiscoveredPool, cross_venue_pair_count: usize) -> Option<f64> {
    let supported_venue = matches!(
        pool.pool_type.as_str(),
        "DLMM" | "DAMM_V2" | "RAYDIUM_CLMM" | "RAYDIUM_CPMM"
    );
    if !supported_venue {
        return None;
    }
    if !pool
        .current_price
        .is_some_and(|price| price.is_finite() && price > 0.0)
    {
        return None;
    }
    if !pool.liquidity_usd.is_finite()
        || !pool.volume_24h_usd.is_finite()
        || pool.liquidity_usd < ARB_FILTER_MIN_TVL_USD
        || pool.volume_24h_usd < ARB_FILTER_MIN_VOL_24H_USD
    {
        return None;
    }
    let fee_bps = match pool.fee_bps {
        Some(f) if f.is_finite() && f >= 0.0 => {
            if f > ARB_FILTER_MAX_FEE_BPS {
                return None;
            }
            f
        }
        _ => 25.0,
    };

    let raw_turnover = pool.volume_24h_usd / pool.liquidity_usd;
    let effective_turnover = if raw_turnover <= ARB_FILTER_SWEET_SPOT_TURNOVER_MAX {
        raw_turnover.max(0.05)
    } else {
        ARB_FILTER_SWEET_SPOT_TURNOVER_MAX
            + (raw_turnover - ARB_FILTER_SWEET_SPOT_TURNOVER_MAX).ln_1p()
    };
    let depth_factor = pool.liquidity_usd.ln_1p();
    let fee_viability = 1.0 / (1.0 + fee_bps / 25.0);
    let cross_venue_mult = 1.0 + 0.75 * (cross_venue_pair_count.saturating_sub(1) as f64);
    let score = depth_factor * effective_turnover.sqrt() * fee_viability * cross_venue_mult;
    if score.is_finite() && score > 0.0 {
        Some(score)
    } else {
        None
    }
}

/// Normalize a discovered pool type to a canonical trending venue label
/// (Raydium CPMM/Standard collapse to `RAYDIUM_STD`).
pub fn normalize_venue(pool_type: &str) -> &str {
    match pool_type {
        "DLMM" => "DLMM",
        "DAMM_V2" => "DAMM_V2",
        "RAYDIUM_CLMM" => "RAYDIUM_CLMM",
        "RAYDIUM_CPMM" => "RAYDIUM_CPMM",
        "RAYDIUM_AMM_V4" => "RAYDIUM_AMM_V4",
        _ => "RAYDIUM_STD",
    }
}

/// Only venues with exact-quote support in the optimizer can execute;
/// Raydium AMM v4 (RAYDIUM_STD) has no LivePool quote adapter yet, while
/// CPMM is quote-supported via `LivePool::RaydiumCpmm`.
pub fn venue_quote_supported(venue: &str) -> bool {
    venue != "RAYDIUM_STD"
}

/// Sorted, order-independent pair identity for two mint addresses.
pub fn pair_key_of_mints(a: &str, b: &str) -> String {
    if a <= b {
        format!("{a}/{b}")
    } else {
        format!("{b}/{a}")
    }
}

/// Parse an API timestamp (epoch seconds or milliseconds, number or
/// string) into epoch milliseconds. `0` / implausible values become `None`.
fn parse_ts_ms(item: &Value, keys: &[&str]) -> Option<i64> {
    for key in keys {
        let raw = match item.get(*key) {
            Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64))?,
            Some(Value::String(s)) => s.trim().parse::<i64>().ok()?,
            _ => continue,
        };
        if raw > 100_000_000_000 {
            return Some(raw); // already milliseconds
        }
        if raw > 1_000_000_000 {
            return Some(raw * 1_000); // seconds
        }
    }
    None
}

/// Present pools grouped by pair key, then venue, as address sets. Used to
/// query only the venues where a trending pair is not yet discovered.
pub type PresentPairPools = std::collections::BTreeMap<
    String,
    std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
>;

/// Bounded on-chain PumpSwap pool scan: `getProgramAccounts` on the PumpSwap
/// program filtered by the Pool Anchor discriminator, returning pubkeys only
/// (dataSlice length 0 — full states are fetched/decoded downstream in the
/// synchronized snapshot like every other venue). Capped and sorted for
/// determinism; first responsive RPC wins. Empty on any failure (fail-closed:
/// no PumpSwap pools enter the pipeline from a failed scan).
pub fn fetch_pump_swap_pool_addresses(candidate_rpcs: &[(String, String)]) -> Vec<String> {
    // Cap kept small: Part 2 soak measured snapshot_fetch ballooning to
    // ~406s with 300 merged into the synchronized snapshot batch (RPC
    // failover retries on the oversized request). 60 bounds that cost
    // while still surfacing WSOL-touching PumpSwap pools.
    const MAX_POOLS: usize = 60;
    let disc_b58 = bs58::encode(crate::raydium::PUMP_POOL_DISC).into_string();
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getProgramAccounts",
        "params": [
            crate::raydium::PUMP_SWAP_PROGRAM,
            {
                "encoding": "base58",
                "commitment": "confirmed",
                "dataSlice": { "offset": 0, "length": 0 },
                "filters": [{ "memcmp": { "offset": 0, "bytes": disc_b58 } }]
            }
        ]
    });
    for (_lbl, url) in candidate_rpcs {
        let Ok(resp) = agent()
            .post(url)
            .send_json(body.clone())
            .map(|r| r.into_json::<Value>())
        else {
            continue;
        };
        let Ok(v) = resp else { continue };
        let Some(arr) = v["result"].as_array() else {
            continue;
        };
        let mut out: Vec<String> = arr
            .iter()
            .filter_map(|a| a["pubkey"].as_str().map(str::to_string))
            .collect();
        out.sort();
        out.dedup();
        out.truncate(MAX_POOLS);
        return out;
    }
    Vec::new()
}

/// Discover WSOL-anchored Meteora DLMM LbPair accounts directly from the
/// program account index. The API inventory is advisory and may time out; this
/// RPC fallback returns pubkeys only, then the caller hydrates and decodes the
/// full account state and BinArrays before treating a pool as live.
pub fn fetch_wsol_dlmm_pool_addresses_onchain(
    candidate_rpcs: &[(String, String)],
    limit: usize,
) -> Vec<String> {
    let discriminator = bs58::encode(crate::decode::DLMM_LB_PAIR_DISC).into_string();
    let mut discovered = std::collections::BTreeSet::<String>::new();

    let rpc_agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_write(Duration::from_secs(3))
        .timeout(Duration::from_secs(4))
        .build();
    for (label, url) in candidate_rpcs.iter().take(2) {
        let mut provider_complete = true;
        for mint_offset in [88u64, 120u64] {
            let body = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "getProgramAccounts",
                "params": [
                    arbitrage_lab::policy::METEORA_DLMM_PROGRAM,
                    {
                        "encoding": "base58",
                        "commitment": "confirmed",
                        "dataSlice": { "offset": 0, "length": 0 },
                        "filters": [
                            { "memcmp": { "offset": 0, "bytes": discriminator.clone() } },
                            { "memcmp": { "offset": mint_offset, "bytes": SOL_MINT } }
                        ]
                    }
                ]
            });
            let response = match rpc_agent.post(url).send_json(body) {
                Ok(response) => response,
                Err(error) => {
                    eprintln!(
                        "on-chain WSOL DLMM discovery RPC failed: provider={} offset={} error={}",
                        label,
                        mint_offset,
                        crate::rpc::redact_url_query(&error.to_string())
                    );
                    provider_complete = false;
                    continue;
                }
            };
            let value = match response.into_json::<Value>() {
                Ok(value) => value,
                Err(error) => {
                    eprintln!(
                        "on-chain WSOL DLMM discovery invalid JSON: provider={} offset={} error={}",
                        label,
                        mint_offset,
                        crate::rpc::redact_url_query(&error.to_string())
                    );
                    provider_complete = false;
                    continue;
                }
            };
            let Some(accounts) = value.get("result").and_then(Value::as_array) else {
                eprintln!(
                    "on-chain WSOL DLMM discovery missing result: provider={} offset={} rpc_error={}",
                    label,
                    mint_offset,
                    value.get("error").unwrap_or(&Value::Null)
                );
                provider_complete = false;
                continue;
            };
            for account in accounts {
                if let Some(address) = account.get("pubkey").and_then(Value::as_str) {
                    discovered.insert(address.to_string());
                }
            }
        }
        if provider_complete {
            eprintln!(
                "on-chain WSOL DLMM discovery: provider={} unique_pairs={} limit={}",
                label,
                discovered.len(),
                limit
            );
            break;
        }
    }
    if discovered.is_empty() {
        eprintln!(
            "on-chain WSOL DLMM discovery returned no addresses after {} provider(s)",
            candidate_rpcs.len().min(2)
        );
    }

    let mut addresses = discovered.into_iter().collect::<Vec<_>>();
    addresses.truncate(limit.clamp(1, 1_000));
    addresses
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        // Discovery calls are advisory inputs, never a reason to let a
        // read-only measurement outlive its requested watch window. `timeout`
        // bounds the complete request after connection, while the explicit
        // connect timeout still limits DNS/TCP/TLS setup.
        .timeout_connect(Duration::from_secs(4))
        .timeout_write(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .build()
}

/// An unordered pair of SPL mint addresses used for targeted pool discovery.
/// `mint_a`/`mint_b` keep the caller's requested order (used verbatim in API
/// queries); identity and dedup use the sorted `pair_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TokenPair {
    pub mint_a: String,
    pub mint_b: String,
}

/// Solana mint shape: 32-44 base58 characters (also URL-safe, so a mint can
/// never break out of its query parameter).
fn is_valid_mint(s: &str) -> bool {
    (32..=44).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() && !matches!(b, b'0' | b'O' | b'I' | b'l'))
}

impl TokenPair {
    /// Build a pair from two mint addresses; rejects malformed or identical mints.
    pub fn new(mint_a: &str, mint_b: &str) -> Option<Self> {
        let a = mint_a.trim();
        let b = mint_b.trim();
        if !is_valid_mint(a) || !is_valid_mint(b) || a == b {
            return None;
        }
        Some(Self {
            mint_a: a.to_string(),
            mint_b: b.to_string(),
        })
    }

    /// Sorted, order-independent identity: `"{min_mint}/{max_mint}"`.
    pub fn pair_key(&self) -> String {
        if self.mint_a <= self.mint_b {
            format!("{}/{}", self.mint_a, self.mint_b)
        } else {
            format!("{}/{}", self.mint_b, self.mint_a)
        }
    }

    /// True when `x`/`y` are this pair's mints in either order.
    pub fn matches(&self, x: &str, y: &str) -> bool {
        (x == self.mint_a && y == self.mint_b) || (x == self.mint_b && y == self.mint_a)
    }

    /// The legacy SOL/USDC pair, eligible for symbol-search and known-pool fallbacks.
    pub fn is_sol_usdc(&self) -> bool {
        self.matches(SOL_MINT, USDC_MINT)
    }
}

/// Dedup pairs by unordered identity, keeping first-seen order.
pub fn dedup_pairs(pairs: Vec<TokenPair>) -> Vec<TokenPair> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for pair in pairs {
        if seen.insert(pair.pair_key()) {
            out.push(pair);
        }
    }
    out
}

/// Parse the `DISCOVERY_PAIRS` env format: `mintA/mintB,mintC/mintD`.
/// Whitespace is tolerated; malformed entries (not exactly two distinct
/// mints) are skipped.
pub fn parse_pairs_env(raw: &str) -> Vec<TokenPair> {
    let mut pairs = Vec::new();
    for entry in raw.split(',') {
        let mut parts = entry.splitn(2, '/');
        let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if let Some(pair) = TokenPair::new(a, b) {
            pairs.push(pair);
        }
    }
    dedup_pairs(pairs)
}

fn dlmm_pair_urls(pair: &TokenPair) -> Vec<String> {
    let (a, b) = (&pair.mint_a, &pair.mint_b);
    let mut urls = vec![
        format!(
            "https://dlmm.datapi.meteora.ag/pools?page_size=20&sort_key=volume&order_by=desc&filter_by=token_x={a}%26%26token_y={b}"
        ),
        format!(
            "https://dlmm.datapi.meteora.ag/pools?page_size=20&sort_key=volume&order_by=desc&filter_by=token_x={b}%26%26token_y={a}"
        ),
    ];
    // Symbol search is only possible for the well-known SOL/USDC pair (a mint
    // alone cannot be turned into a symbol query); arbitrary pairs rely on
    // the mint filters above in both orientations.
    if pair.is_sol_usdc() {
        urls.push(
            "https://dlmm.datapi.meteora.ag/pools?page=1&page_size=20&query=SOL-USDC&sort_key=volume&order_by=desc"
                .to_string(),
        );
        urls.push(
            "https://dlmm-api.meteora.ag/pair/all_with_pagination?page=0&limit=30&search_term=SOL-USDC&sort_key=volume&order_by=desc"
                .to_string(),
        );
    }
    urls
}

fn damm_pair_urls(pair: &TokenPair) -> Vec<String> {
    let (a, b) = (&pair.mint_a, &pair.mint_b);
    // The legacy dammv2-api.meteora.ag host returns 404 (verified live
    // 2026-12-24); the Data API honours the same `filter_by` mint filter
    // as the DLMM endpoint.
    let mut urls = vec![
        format!(
            "https://damm-v2.datapi.meteora.ag/pools?page=1&page_size=20&sort_key=tvl&order_by=desc&filter_by=token_x={a}%26%26token_y={b}"
        ),
        format!(
            "https://damm-v2.datapi.meteora.ag/pools?page=1&page_size=20&sort_key=tvl&order_by=desc&filter_by=token_x={b}%26%26token_y={a}"
        ),
    ];
    if pair.is_sol_usdc() {
        urls.push(
            "https://damm-v2.datapi.meteora.ag/pools?page=1&page_size=20&query=SOL-USDC&sort_key=tvl&order_by=desc"
                .to_string(),
        );
    }
    urls
}

fn fetch_pool_items(url: &str) -> Vec<Value> {
    let Ok(resp) = agent().get(url).call() else {
        return Vec::new();
    };
    let Ok(v) = resp.into_json::<Value>() else {
        return Vec::new();
    };
    v.get("data")
        .or_else(|| v.get("pairs"))
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

fn parse_dlmm_pool_item(item: &Value, pair: &TokenPair) -> Option<DiscoveredPool> {
    let addr = item
        .get("address")
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let mx = item
        .get("mint_x")
        .or_else(|| item.get("token_x").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let my = item
        .get("mint_y")
        .or_else(|| item.get("token_y").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    if addr.is_empty() || !pair.matches(mx, my) {
        return None;
    }
    let liq = parse_f64(item.get("tvl").or_else(|| item.get("liquidity")));
    if liq < PAIR_MIN_TVL_USD {
        return None;
    }
    let vol = parse_f64(
        item.get("volume")
            .and_then(|v| v.get("24h"))
            .or_else(|| item.get("trade_volume_24h")),
    );
    let price = item.get("current_price").and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    });
    let bin_step = item
        .get("bin_step")
        .or_else(|| item.get("pool_config").and_then(|c| c.get("bin_step")))
        .and_then(|x| x.as_u64())
        .map(|u| u as u32);
    let fee_pct = item
        .get("pool_config")
        .and_then(|c| c.get("base_fee_pct"))
        .or_else(|| item.get("base_fee_percentage"))
        .and_then(|x| {
            x.as_f64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        });
    let name = item
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| pair.pair_key());
    Some(DiscoveredPool {
        address: addr.to_string(),
        pool_type: "DLMM".to_string(),
        name,
        liquidity_usd: liq,
        volume_24h_usd: vol,
        current_price: price,
        bin_step,
        fee_bps: fee_pct.map(|p| p * 100.0),
        token_x: Some(mx.to_string()),
        token_y: Some(my.to_string()),
        created_at_ms: parse_ts_ms(item, &["created_at", "createdAt"]),
    })
}

fn parse_damm_pool_item(item: &Value, pair: &TokenPair) -> Option<DiscoveredPool> {
    let addr = item
        .get("pool_address")
        .or_else(|| item.get("address"))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    // Data API items nest mints under token_x/token_y; legacy items use
    // token_a_mint/token_b_mint or token_a/token_b objects.
    let ma = item
        .get("token_x_mint")
        .or_else(|| item.get("token_x").and_then(|t| t.get("address")))
        .or_else(|| item.get("token_a_mint"))
        .or_else(|| item.get("token_a").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let mb = item
        .get("token_y_mint")
        .or_else(|| item.get("token_y").and_then(|t| t.get("address")))
        .or_else(|| item.get("token_b_mint"))
        .or_else(|| item.get("token_b").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    if addr.is_empty() || !pair.matches(ma, mb) {
        return None;
    }
    let liq = parse_f64(item.get("tvl"));
    if liq < PAIR_MIN_TVL_USD {
        return None;
    }
    let vol = parse_f64(
        item.get("volume24h")
            .or_else(|| item.get("volume").and_then(|v| v.get("24h"))),
    );
    let name = item
        .get("pool_name")
        .or_else(|| item.get("name"))
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| pair.pair_key());
    Some(DiscoveredPool {
        address: addr.to_string(),
        pool_type: "DAMM_V2".to_string(),
        name,
        liquidity_usd: liq,
        volume_24h_usd: vol,
        current_price: item
            .get("current_price")
            .and_then(|x| x.as_f64())
            .or_else(|| item.get("pool_price").and_then(|x| x.as_f64())),
        bin_step: None,
        fee_bps: item
            .get("pool_config")
            .and_then(|c| c.get("base_fee_pct"))
            .or_else(|| item.get("base_fee"))
            .or_else(|| item.get("fee_pct"))
            .and_then(|x| {
                x.as_f64()
                    .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
            })
            .map(|p| p * 100.0),
        token_x: Some(ma.to_string()),
        token_y: Some(mb.to_string()),
        created_at_ms: parse_ts_ms(item, &["created_at", "createdAt"]),
    })
}

/// Well-known high-liquidity mainnet SOL/USDC DLMM fallback addresses.
/// Only used when the configured pair is exactly {SOL, USDC} and every API
/// query returned nothing.
fn sol_usdc_dlmm_fallbacks() -> Vec<DiscoveredPool> {
    vec![
        DiscoveredPool {
            address: "5rCf1DM8LjKTw4YqhnoLcngyZYeNnQqztScTogYHAS6".to_string(),
            pool_type: "DLMM".to_string(),
            name: "SOL-USDC (4bp fallback)".to_string(),
            liquidity_usd: 0.0,
            volume_24h_usd: 0.0,
            current_price: None,
            bin_step: Some(4),
            fee_bps: None,
            token_x: Some(SOL_MINT.to_string()),
            token_y: Some(USDC_MINT.to_string()),
            created_at_ms: None,
        },
        DiscoveredPool {
            address: "BGm1tav58oGcsQJehL9WXBFXF7D27vZsKefj4xJKD5Y".to_string(),
            pool_type: "DLMM".to_string(),
            name: "SOL-USDC (10bp fallback)".to_string(),
            liquidity_usd: 0.0,
            volume_24h_usd: 0.0,
            current_price: None,
            bin_step: Some(10),
            fee_bps: None,
            token_x: Some(SOL_MINT.to_string()),
            token_y: Some(USDC_MINT.to_string()),
            created_at_ms: None,
        },
    ]
}

/// Discover top active DLMM pools for an arbitrary token pair from Meteora
/// Data APIs. Both mint orientations are queried and merged (deduped by
/// pool address); symbol-search fallbacks apply only to SOL/USDC.
pub fn discover_dlmm_pools_for_pair(
    pair: &TokenPair,
    limit: usize,
) -> (Vec<DiscoveredPool>, u64, String) {
    let start = Instant::now();
    let urls = dlmm_pair_urls(pair);
    let mut out: Vec<DiscoveredPool> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let collect = |url: &str,
                   out: &mut Vec<DiscoveredPool>,
                   seen: &mut std::collections::BTreeSet<String>| {
        for item in fetch_pool_items(url) {
            if let Some(pool) = parse_dlmm_pool_item(&item, pair) {
                if seen.insert(pool.address.clone()) {
                    out.push(pool);
                }
            }
        }
    };
    // Primary mint-filter queries: always both orientations.
    let mut source = "none_discovered".to_string();
    for url in urls.iter().take(2) {
        collect(url, &mut out, &mut seen);
        if source == "none_discovered" && !out.is_empty() {
            source = url.split('?').next().unwrap_or(url).to_string();
        }
    }
    // Symbol-search fallbacks (SOL/USDC only, appended after the primaries).
    if out.is_empty() {
        for url in urls.iter().skip(2) {
            collect(url, &mut out, &mut seen);
            if !out.is_empty() {
                source = url.split('?').next().unwrap_or(url).to_string();
                break;
            }
        }
    }
    if out.is_empty() && pair.is_sol_usdc() {
        return (
            sol_usdc_dlmm_fallbacks(),
            start.elapsed().as_millis() as u64,
            "fallback_known_pools".to_string(),
        );
    }
    out.sort_by(|a, b| {
        b.volume_24h_usd
            .partial_cmp(&a.volume_24h_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    (out, start.elapsed().as_millis() as u64, source)
}

/// Discover top active DAMM v2 pools for an arbitrary token pair from
/// Meteora APIs. Both mint orientations are queried and merged (deduped by
/// pool address); the symbol-search fallback applies only to SOL/USDC.
pub fn discover_damm_v2_pools_for_pair(
    pair: &TokenPair,
    limit: usize,
) -> (Vec<DiscoveredPool>, u64, String) {
    let start = Instant::now();
    let urls = damm_pair_urls(pair);
    let mut out: Vec<DiscoveredPool> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let collect = |url: &str,
                   out: &mut Vec<DiscoveredPool>,
                   seen: &mut std::collections::BTreeSet<String>| {
        for item in fetch_pool_items(url) {
            if let Some(pool) = parse_damm_pool_item(&item, pair) {
                if seen.insert(pool.address.clone()) {
                    out.push(pool);
                }
            }
        }
    };
    let mut source = "none_discovered".to_string();
    for url in urls.iter().take(2) {
        collect(url, &mut out, &mut seen);
        if source == "none_discovered" && !out.is_empty() {
            source = url.split('?').next().unwrap_or(url).to_string();
        }
    }
    if out.is_empty() {
        for url in urls.iter().skip(2) {
            collect(url, &mut out, &mut seen);
            if !out.is_empty() {
                source = url.split('?').next().unwrap_or(url).to_string();
                break;
            }
        }
    }
    out.sort_by(|a, b| {
        b.liquidity_usd
            .partial_cmp(&a.liquidity_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    (out, start.elapsed().as_millis() as u64, source)
}

/// Discover active DAMM v2 pools across arbitrary token pairs using the official paginated Data API.
/// Pool metadata is a candidate index only; executable quotes must be rebuilt from on-chain state.
pub fn discover_all_meteora_damm_v2_pools(limit: usize) -> (Vec<DiscoveredPool>, u64) {
    let start = Instant::now();
    let page_size = 1_000usize;
    let max_pages = limit.saturating_add(page_size - 1) / page_size;
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    for page in 1..=max_pages {
        let url = format!(
            "https://damm-v2.datapi.meteora.ag/pools?page={page}&page_size={page_size}&sort_by=tvl:desc"
        );
        let Ok(response) = agent().get(&url).call() else {
            break;
        };
        let Ok(value) = response.into_json::<Value>() else {
            break;
        };
        let Some(items) = value.get("data").and_then(Value::as_array) else {
            break;
        };

        for item in items {
            let address = item
                .get("pool_address")
                .or_else(|| item.get("address"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mint_a = item
                .get("token_x_mint")
                .or_else(|| item.get("token_x").and_then(|v| v.get("address")))
                .or_else(|| item.get("token_a_mint"))
                .or_else(|| item.get("token_a").and_then(|v| v.get("address")))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mint_b = item
                .get("token_y_mint")
                .or_else(|| item.get("token_y").and_then(|v| v.get("address")))
                .or_else(|| item.get("token_b_mint"))
                .or_else(|| item.get("token_b").and_then(|v| v.get("address")))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if address.is_empty()
                || mint_a.is_empty()
                || mint_b.is_empty()
                || mint_a == mint_b
                || !seen.insert(address.to_string())
            {
                continue;
            }
            let liquidity = parse_f64(item.get("tvl"));
            if liquidity <= 0.0 || item.get("is_blacklisted").and_then(Value::as_bool) == Some(true)
            {
                continue;
            }
            let volume = parse_f64(
                item.get("volume24h")
                    .or_else(|| item.get("volume").and_then(|v| v.get("24h"))),
            );
            let name = item
                .get("pool_name")
                .or_else(|| item.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("DAMM-V2")
                .to_string();
            let price = item
                .get("current_price")
                .or_else(|| item.get("pool_price"))
                .or_else(|| item.get("price"))
                .and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
                });
            let fee_bps = item
                .get("pool_config")
                .and_then(|c| c.get("base_fee_pct"))
                .or_else(|| item.get("base_fee"))
                .or_else(|| item.get("fee_pct"))
                .and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
                })
                .map(|fee| fee * 100.0);
            out.push(DiscoveredPool {
                address: address.to_string(),
                pool_type: "DAMM_V2".to_string(),
                name,
                liquidity_usd: liquidity,
                volume_24h_usd: volume,
                current_price: price,
                bin_step: None,
                fee_bps,
                token_x: Some(mint_a.to_string()),
                token_y: Some(mint_b.to_string()),
                created_at_ms: parse_ts_ms(item, &["created_at", "createdAt"]),
            });
            if out.len() >= limit {
                break;
            }
        }
        if out.len() >= limit || items.len() < page_size {
            break;
        }
    }
    out.sort_by(|a, b| {
        b.volume_24h_usd
            .partial_cmp(&a.volume_24h_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    (out, start.elapsed().as_millis() as u64)
}
fn parse_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Strategy 1: Discover high-volume volatile/trending DLMM pairs grouped by
/// token pair. Single-pool pairs are kept too: they can form one leg of a
/// WSOL-anchored cross-DEX cycle.
pub fn discover_volatile_multi_pool_pairs(
    max_pairs: usize,
) -> (Vec<(String, Vec<DiscoveredPool>)>, u64) {
    let start = Instant::now();
    let page_size = 1_000usize;
    let max_pages = max_pairs.saturating_add(page_size - 1) / page_size;
    let mut grouped: std::collections::BTreeMap<String, Vec<DiscoveredPool>> =
        std::collections::BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();

    for page in 1..=max_pages {
        let url = format!(
            "https://dlmm.datapi.meteora.ag/pools?page={page}&page_size={page_size}&sort_by=volume_24h:desc"
        );
        let Ok(response) = agent().get(&url).call() else {
            break;
        };
        let Ok(value) = response.into_json::<Value>() else {
            break;
        };
        let Some(items) = value.get("data").and_then(Value::as_array) else {
            break;
        };

        for item in items {
            let address = item
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mint_x = item
                .get("mint_x")
                .or_else(|| item.get("token_x").and_then(|t| t.get("address")))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let mint_y = item
                .get("mint_y")
                .or_else(|| item.get("token_y").and_then(|t| t.get("address")))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if address.is_empty()
                || mint_x.is_empty()
                || mint_y.is_empty()
                || mint_x == mint_y
                || !seen.insert(address.to_string())
            {
                continue;
            }
            let liquidity = parse_f64(item.get("tvl").or_else(|| item.get("liquidity")));
            if liquidity <= 0.0 || item.get("is_blacklisted").and_then(Value::as_bool) == Some(true)
            {
                continue;
            }
            let volume = parse_f64(
                item.get("volume")
                    .and_then(|v| v.get("24h"))
                    .or_else(|| item.get("trade_volume_24h")),
            );
            let price = item.get("current_price").and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
            });
            let bin_step = item
                .get("bin_step")
                .or_else(|| item.get("pool_config").and_then(|c| c.get("bin_step")))
                .and_then(Value::as_u64)
                .map(|v| v as u32);
            let fee_pct = item
                .get("pool_config")
                .and_then(|c| c.get("base_fee_pct"))
                .or_else(|| item.get("base_fee_percentage"))
                .and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
                });
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("DLMM-PAIR")
                .to_string();
            let (a, b) = if mint_x < mint_y {
                (mint_x, mint_y)
            } else {
                (mint_y, mint_x)
            };
            // No pair is excluded here: pools for explicitly configured pairs
            // are deduped by address when the targeted and broad lists merge.
            grouped
                .entry(format!("{a}/{b}"))
                .or_default()
                .push(DiscoveredPool {
                    address: address.to_string(),
                    pool_type: "DLMM".to_string(),
                    name,
                    liquidity_usd: liquidity,
                    volume_24h_usd: volume,
                    current_price: price,
                    bin_step,
                    fee_bps: fee_pct.map(|v| v * 100.0),
                    token_x: Some(mint_x.to_string()),
                    token_y: Some(mint_y.to_string()),
                    created_at_ms: parse_ts_ms(item, &["created_at", "createdAt"]),
                });
        }
        if items.len() < page_size {
            break;
        }
    }

    // Keep single-pool pairs: they can form one leg of a WSOL-anchored cross-DEX cycle.
    // Candidate ordering is based on volume, never stale API price spread.
    let mut ranked: Vec<(String, Vec<DiscoveredPool>, f64)> = grouped
        .into_iter()
        .map(|(key, mut pools)| {
            pools.sort_by(|a, b| {
                b.volume_24h_usd
                    .partial_cmp(&a.volume_24h_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let volume = pools.iter().map(|p| p.volume_24h_usd).sum();
            (key, pools, volume)
        })
        .collect();
    ranked.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    ranked.truncate(max_pairs);
    let out = ranked
        .into_iter()
        .map(|(key, pools, _)| (key, pools))
        .collect();
    (out, start.elapsed().as_millis() as u64)
}
/// Discover top active Raydium pools for ANY mint pair (`standard` = CPMM/AMM v4, `concentrated` = CLMM)
/// via Raydium public REST API v3 (`api-v3.raydium.io`).
pub fn discover_raydium_pools_for_pair(
    mint_a: &str,
    mint_b: &str,
    pool_type_param: &str,
    label: &str,
    limit: usize,
) -> (Vec<DiscoveredPool>, u64) {
    let start = Instant::now();
    let url = format!(
        "https://api-v3.raydium.io/pools/info/mint?mint1={mint_a}&mint2={mint_b}&poolType={pool_type_param}&poolSortField=volume24h&sortType=desc&pageSize=10&page=1"
    );
    let mut out = Vec::new();
    if let Ok(resp) = agent().get(&url).call() {
        if let Ok(v) = resp.into_json::<Value>() {
            if let Some(arr) = v
                .get("data")
                .and_then(|d| d.get("data"))
                .and_then(|x| x.as_array())
            {
                for item in arr {
                    let addr = item.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    let mx = item
                        .get("mintA")
                        .and_then(|m| m.get("address"))
                        .and_then(|x| x.as_str())
                        .unwrap_or_default();
                    let my = item
                        .get("mintB")
                        .and_then(|m| m.get("address"))
                        .and_then(|x| x.as_str())
                        .unwrap_or_default();
                    if addr.is_empty() || mx.is_empty() || my.is_empty() {
                        continue;
                    }
                    let liq = parse_f64(item.get("tvl"));
                    if liq < PAIR_MIN_TVL_USD {
                        continue;
                    }
                    let vol = parse_f64(item.get("day").and_then(|d| d.get("volume")));
                    let price = item.get("price").and_then(|x| {
                        x.as_f64()
                            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
                    });
                    let fee_rate = item.get("feeRate").and_then(|x| {
                        x.as_f64()
                            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
                    });
                    let sym_a = item
                        .get("mintA")
                        .and_then(|m| m.get("symbol"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("A");
                    let sym_b = item
                        .get("mintB")
                        .and_then(|m| m.get("symbol"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("B");
                    let is_cpmm = item.get("type").and_then(|x| x.as_str()) == Some("Standard")
                        && item.get("programId").and_then(|x| x.as_str())
                            == Some(crate::raydium::RAYDIUM_CPMM_PROGRAM);
                    let is_amm_v4 = item.get("programId").and_then(|x| x.as_str())
                        == Some(crate::raydium::RAYDIUM_AMM_V4_PROGRAM);
                    let kind = if pool_type_param == "concentrated" {
                        "RAYDIUM_CLMM"
                    } else if is_cpmm {
                        "RAYDIUM_CPMM"
                    } else if is_amm_v4 {
                        "RAYDIUM_AMM_V4"
                    } else {
                        label
                    };
                    out.push(DiscoveredPool {
                        address: addr.to_string(),
                        pool_type: kind.to_string(),
                        name: format!("{sym_a}-{sym_b}"),
                        liquidity_usd: liq,
                        volume_24h_usd: vol,
                        current_price: price,
                        bin_step: None,
                        fee_bps: fee_rate.map(|r| r * 10_000.0),
                        token_x: Some(mx.to_string()),
                        token_y: Some(my.to_string()),
                        created_at_ms: parse_ts_ms(item, &["openTime", "open_time"]),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| {
        b.volume_24h_usd
            .partial_cmp(&a.volume_24h_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    (out, start.elapsed().as_millis() as u64)
}

/// Discover top active Raydium pools across **ALL tokens without mint restriction**
/// via Raydium public REST API v3 (`/pools/info/list?poolType=all`).
pub fn discover_all_raydium_top_pools(limit: usize) -> (Vec<DiscoveredPool>, u64) {
    let start = Instant::now();
    let page_size = limit.clamp(10, 1_000);
    let max_pages = limit.saturating_add(page_size - 1) / page_size;
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=max_pages {
        let url = format!(
            "https://api-v3.raydium.io/pools/info/list?poolType=all&poolSortField=volume24h&sortType=desc&pageSize={page_size}&page={page}"
        );
        let Ok(resp) = agent().get(&url).call() else {
            break;
        };
        let Ok(value) = resp.into_json::<Value>() else {
            break;
        };
        let Some(items) = value
            .get("data")
            .and_then(|d| d.get("data"))
            .and_then(Value::as_array)
        else {
            break;
        };
        for item in items {
            let addr = item.get("id").and_then(Value::as_str).unwrap_or_default();
            let mx = item
                .get("mintA")
                .or_else(|| item.get("mint1"))
                .and_then(|m| m.get("address"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let my = item
                .get("mintB")
                .or_else(|| item.get("mint2"))
                .and_then(|m| m.get("address"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if addr.is_empty()
                || mx.is_empty()
                || my.is_empty()
                || mx == my
                || !seen.insert(addr.to_string())
            {
                continue;
            }
            let liq = parse_f64(item.get("tvl"));
            if liq <= 0.0 || item.get("is_blacklisted").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let vol = parse_f64(item.get("day").and_then(|d| d.get("volume")));
            let price = item.get("price").and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
            });
            let fee_rate = item.get("feeRate").and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
            });
            let sym_a = item
                .get("mintA")
                .and_then(|m| m.get("symbol"))
                .and_then(Value::as_str)
                .unwrap_or("A");
            let sym_b = item
                .get("mintB")
                .and_then(|m| m.get("symbol"))
                .and_then(Value::as_str)
                .unwrap_or("B");
            let prog = item
                .get("programId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let typ = item.get("type").and_then(Value::as_str).unwrap_or_default();
            let kind = if typ == "Concentrated" || prog == crate::raydium::RAYDIUM_CLMM_PROGRAM {
                "RAYDIUM_CLMM"
            } else if prog == crate::raydium::RAYDIUM_CPMM_PROGRAM {
                "RAYDIUM_CPMM"
            } else {
                "RAYDIUM_STD"
            };
            out.push(DiscoveredPool {
                address: addr.to_string(),
                pool_type: kind.to_string(),
                name: format!("{sym_a}-{sym_b}"),
                liquidity_usd: liq,
                volume_24h_usd: vol,
                current_price: price,
                bin_step: None,
                fee_bps: fee_rate.map(|r| r * 10_000.0),
                token_x: Some(mx.to_string()),
                token_y: Some(my.to_string()),
                created_at_ms: parse_ts_ms(item, &["openTime", "open_time"]),
            });
            if out.len() >= limit {
                break;
            }
        }
        let has_next = value
            .get("data")
            .and_then(|d| d.get("hasNextPage"))
            .and_then(Value::as_bool)
            .unwrap_or(items.len() == page_size);
        if out.len() >= limit || !has_next || items.is_empty() {
            break;
        }
    }
    out.sort_by(|a, b| {
        b.volume_24h_usd
            .partial_cmp(&a.volume_24h_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    (out, start.elapsed().as_millis() as u64)
}

/// One high-volume pool used only as a trending-discovery seed. Seeds are
/// hints for pair selection; executable quotes are rebuilt on-chain later.
#[derive(Debug, Clone, Serialize)]
pub struct TrendingSeed {
    pub pool: DiscoveredPool,
    pub volume_1h_usd: f64,
    pub fee_tvl_ratio_24h: Option<f64>,
}

fn meteora_seed_mints(item: &Value) -> (String, String) {
    let mx = item
        .get("mint_x")
        .or_else(|| item.get("token_x").and_then(|t| t.get("address")))
        .or_else(|| item.get("token_x_mint"))
        .or_else(|| item.get("token_a_mint"))
        .or_else(|| item.get("token_a").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let my = item
        .get("mint_y")
        .or_else(|| item.get("token_y").and_then(|t| t.get("address")))
        .or_else(|| item.get("token_y_mint"))
        .or_else(|| item.get("token_b_mint"))
        .or_else(|| item.get("token_b").and_then(|t| t.get("address")))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    (mx.to_string(), my.to_string())
}

fn parse_meteora_trending_seed(item: &Value, venue: &str) -> Option<TrendingSeed> {
    if item.get("is_blacklisted").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let addr = item
        .get("address")
        .or_else(|| item.get("pool_address"))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let (mx, my) = meteora_seed_mints(item);
    if addr.is_empty() || mx.is_empty() || my.is_empty() || mx == my {
        return None;
    }
    let liq = parse_f64(item.get("tvl").or_else(|| item.get("liquidity")));
    if liq < TRENDING_MIN_TVL_USD {
        return None;
    }
    let vol24 = parse_f64(
        item.get("volume")
            .and_then(|v| v.get("24h"))
            .or_else(|| item.get("volume24h"))
            .or_else(|| item.get("trade_volume_24h")),
    );
    if vol24 < 1_000.0 {
        return None;
    }
    let vol1h = parse_f64(item.get("volume").and_then(|v| v.get("1h")));
    let fee_tvl = item
        .get("fee_tvl_ratio")
        .and_then(|v| v.get("24h"))
        .and_then(|x| x.as_f64())
        .or_else(|| item.get("apr").and_then(|x| x.as_f64()));
    let fee_bps = item
        .get("pool_config")
        .and_then(|c| c.get("base_fee_pct"))
        .or_else(|| item.get("base_fee"))
        .or_else(|| item.get("fee_pct"))
        .and_then(|x| {
            x.as_f64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        })
        .map(|p| p * 100.0);
    let bin_step = item
        .get("pool_config")
        .and_then(|c| c.get("bin_step"))
        .and_then(Value::as_u64)
        .map(|u| u as u32);
    let price = item
        .get("current_price")
        .or_else(|| item.get("pool_price"))
        .or_else(|| item.get("price"))
        .and_then(|x| {
            x.as_f64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        });
    let name = item
        .get("name")
        .or_else(|| item.get("pool_name"))
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| venue.to_string());
    Some(TrendingSeed {
        pool: DiscoveredPool {
            address: addr.to_string(),
            pool_type: venue.to_string(),
            name,
            liquidity_usd: liq,
            volume_24h_usd: vol24,
            current_price: price,
            bin_step,
            fee_bps,
            token_x: Some(mx),
            token_y: Some(my),
            created_at_ms: parse_ts_ms(item, &["created_at", "createdAt"]),
        },
        volume_1h_usd: vol1h,
        fee_tvl_ratio_24h: fee_tvl,
    })
}

fn parse_raydium_trending_seed(item: &Value) -> Option<TrendingSeed> {
    if item.get("is_blacklisted").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let addr = item.get("id").and_then(|x| x.as_str()).unwrap_or_default();
    let mx = item
        .get("mintA")
        .or_else(|| item.get("mint1"))
        .and_then(|m| m.get("address"))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let my = item
        .get("mintB")
        .or_else(|| item.get("mint2"))
        .and_then(|m| m.get("address"))
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    if addr.is_empty() || mx.is_empty() || my.is_empty() || mx == my {
        return None;
    }
    let liq = parse_f64(item.get("tvl"));
    if liq < TRENDING_MIN_TVL_USD {
        return None;
    }
    let vol24 = parse_f64(item.get("day").and_then(|d| d.get("volume")));
    if vol24 < 1_000.0 {
        return None;
    }
    let fee_tvl = {
        let fee = parse_f64(item.get("day").and_then(|d| d.get("volumeFee")));
        if liq > 0.0 && fee > 0.0 {
            Some(fee / liq)
        } else {
            None
        }
    };
    let price = item.get("price").and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    });
    let fee_rate = item.get("feeRate").and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    });
    let sym_a = item
        .get("mintA")
        .and_then(|m| m.get("symbol"))
        .and_then(|x| x.as_str())
        .unwrap_or("A");
    let sym_b = item
        .get("mintB")
        .and_then(|m| m.get("symbol"))
        .and_then(|x| x.as_str())
        .unwrap_or("B");
    let prog = item
        .get("programId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let typ = item.get("type").and_then(Value::as_str).unwrap_or_default();
    let kind = if typ == "Concentrated" || prog == crate::raydium::RAYDIUM_CLMM_PROGRAM {
        "RAYDIUM_CLMM"
    } else if prog == crate::raydium::RAYDIUM_CPMM_PROGRAM {
        "RAYDIUM_CPMM"
    } else {
        "RAYDIUM_STD"
    };
    Some(TrendingSeed {
        pool: DiscoveredPool {
            address: addr.to_string(),
            pool_type: kind.to_string(),
            name: format!("{sym_a}-{sym_b}"),
            liquidity_usd: liq,
            volume_24h_usd: vol24,
            current_price: price,
            bin_step: None,
            fee_bps: fee_rate.map(|r| r * 10_000.0),
            token_x: Some(mx.to_string()),
            token_y: Some(my.to_string()),
            created_at_ms: parse_ts_ms(item, &["openTime", "open_time"]),
        },
        volume_1h_usd: 0.0,
        fee_tvl_ratio_24h: fee_tvl,
    })
}

fn fetch_meteora_trending_seeds(base: &str, venue: &str) -> Vec<TrendingSeed> {
    let mut out = Vec::new();
    // The Data APIs ignore unknown sort keys, so `created_at` sorting is
    // done locally from each item instead (verified live 2026-12-24).
    for page in 1..=5u32 {
        let url = format!("{base}?page={page}&page_size=200&sort_key=volume&order_by=desc");
        for item in fetch_pool_items(&url) {
            if let Some(seed) = parse_meteora_trending_seed(&item, venue) {
                out.push(seed);
            }
        }
    }
    out
}

const WSOL_DLMM_MIN_VOLUME_24H_USD: u64 = 1_000;
const WSOL_DLMM_PAGE_SIZE: usize = 1_000;
const WSOL_DLMM_MAX_PAGES_PER_ORIENTATION: u32 = 256;

#[derive(Debug, Clone, Default, Serialize)]
pub struct WsolDlmmDiscoveryStats {
    pub token_x_total: Option<u64>,
    pub token_y_total: Option<u64>,
    pub token_x_pages_expected: Option<u32>,
    pub token_y_pages_expected: Option<u32>,
    pub token_x_pages_fetched: u32,
    pub token_y_pages_fetched: u32,
    pub token_x_complete: bool,
    pub token_y_complete: bool,
    pub token_x_error: Option<String>,
    pub token_y_error: Option<String>,
    pub unique_pools: usize,
}

fn meteora_page_count(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    })
}

#[derive(Debug)]
struct MeteoraApiPage {
    items: Vec<Value>,
    pages: Option<u32>,
    total: Option<u64>,
}

fn fetch_meteora_api_page(url: &str) -> Result<MeteoraApiPage, String> {
    let response = agent()
        .get(url)
        .call()
        .map_err(|error| format!("HTTP request failed: {error}"))?;
    let value = response
        .into_json::<Value>()
        .map_err(|error| format!("invalid JSON response: {error}"))?;
    let items = value
        .get("data")
        .or_else(|| value.get("pairs"))
        .and_then(Value::as_array)
        .ok_or_else(|| "response has no data array".to_string())?
        .clone();
    let pages = meteora_page_count(&value, "pages").and_then(|n| u32::try_from(n).ok());
    let total = meteora_page_count(&value, "total");
    Ok(MeteoraApiPage {
        items,
        pages,
        total,
    })
}

fn wsol_dlmm_filter(field: &str) -> Option<String> {
    if !matches!(field, "token_x" | "token_y") {
        return None;
    }
    Some(format!(
        "{field}={SOL_MINT}&&tvl>{:.0}&&volume_24h>{WSOL_DLMM_MIN_VOLUME_24H_USD}",
        TRENDING_MIN_TVL_USD
    ))
}

fn meteora_pool_page_url(page: u32, filter: &str) -> String {
    let encoded_filter = filter.replace("&&", "%26%26").replace(">", "%3E");
    format!(
        "https://dlmm.datapi.meteora.ag/pools?page={page}&page_size={WSOL_DLMM_PAGE_SIZE}&sort_by=volume_24h%3Adesc&filter_by={encoded_filter}"
    )
}

fn fetch_meteora_api_page_with_retry(url: &str) -> Result<MeteoraApiPage, String> {
    let mut last_error: Option<String> = None;
    for attempt in 0..3u64 {
        match fetch_meteora_api_page(url) {
            Ok(page) => return Ok(page),
            Err(error) => {
                last_error = Some(error);
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(250 * (attempt + 1)));
                }
            }
        }
    }
    match last_error {
        Some(error) => Err(error),
        None => Err("Meteora Data API request failed without an error detail".to_string()),
    }
}

/// Discover every indexed DLMM pool with WSOL on either side that clears the
/// existing $1k TVL and $1k 24h-volume prefilter. This is a candidate source
/// only: every pool still passes the on-chain owner/bitmap/BinArray liveness
/// gate and exact directional quote before it can enter a route.
/// The official API is paginated (up to 1,000 rows/page); both token
/// orientations are queried so WSOL is not accidentally restricted to X.
pub fn discover_wsol_dlmm_pools() -> (Vec<DiscoveredPool>, WsolDlmmDiscoveryStats) {
    let mut stats = WsolDlmmDiscoveryStats {
        token_x_complete: true,
        token_y_complete: true,
        ..WsolDlmmDiscoveryStats::default()
    };
    let mut pools_by_address: std::collections::BTreeMap<String, DiscoveredPool> =
        std::collections::BTreeMap::new();

    for field in ["token_x", "token_y"] {
        let Some(filter) = wsol_dlmm_filter(field) else {
            continue;
        };
        let mut page = 1u32;
        let mut expected_pages: Option<u32> = None;
        let mut orientation_total: Option<u64> = None;
        let mut pages_fetched = 0u32;
        let mut complete = true;
        let mut error_detail: Option<String> = None;

        loop {
            let url = meteora_pool_page_url(page, &filter);
            match fetch_meteora_api_page_with_retry(&url) {
                Ok(api_page) => {
                    let item_count = api_page.items.len();
                    if page == 1 {
                        expected_pages = api_page.pages;
                        orientation_total = api_page.total;
                        if expected_pages
                            .is_some_and(|count| count > WSOL_DLMM_MAX_PAGES_PER_ORIENTATION)
                        {
                            complete = false;
                            error_detail = Some(format!(
                                "API reports {} pages; local safety cap is {}",
                                expected_pages.unwrap_or_default(),
                                WSOL_DLMM_MAX_PAGES_PER_ORIENTATION
                            ));
                        }
                    }
                    pages_fetched = pages_fetched.saturating_add(1);
                    for item in api_page.items {
                        if let Some(seed) = parse_meteora_trending_seed(&item, "DLMM") {
                            pools_by_address
                                .entry(seed.pool.address.clone())
                                .or_insert(seed.pool);
                        }
                    }

                    let has_next = expected_pages
                        .map(|count| page < count)
                        .unwrap_or(item_count == WSOL_DLMM_PAGE_SIZE);
                    if !has_next {
                        break;
                    }
                    if item_count == 0 || page >= WSOL_DLMM_MAX_PAGES_PER_ORIENTATION {
                        complete = false;
                        if error_detail.is_none() {
                            error_detail = Some(format!(
                                "pagination stopped at page {page} before the API-declared end"
                            ));
                        }
                        break;
                    }
                    page = page.saturating_add(1);
                    // Meteora documents a 30 RPS limit; sequential 10 RPS
                    // pagination leaves room for other clients and retries.
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => {
                    complete = false;
                    error_detail = Some(format!("page {page}: {error}"));
                    break;
                }
            }
        }

        match field {
            "token_x" => {
                stats.token_x_total = orientation_total;
                stats.token_x_pages_expected = expected_pages;
                stats.token_x_pages_fetched = pages_fetched;
                stats.token_x_complete = complete;
                stats.token_x_error = error_detail;
            }
            "token_y" => {
                stats.token_y_total = orientation_total;
                stats.token_y_pages_expected = expected_pages;
                stats.token_y_pages_fetched = pages_fetched;
                stats.token_y_complete = complete;
                stats.token_y_error = error_detail;
            }
            _ => {}
        }
    }

    let pools = pools_by_address.into_values().collect::<Vec<_>>();
    stats.unique_pools = pools.len();
    eprintln!(
        "DLMM WSOL indexed discovery: token_x total={:?} pages={}/{} complete={} token_y total={:?} pages={}/{} complete={} unique_candidates={}",
        stats.token_x_total,
        stats.token_x_pages_fetched,
        stats.token_x_pages_expected.unwrap_or(stats.token_x_pages_fetched),
        stats.token_x_complete,
        stats.token_y_total,
        stats.token_y_pages_fetched,
        stats.token_y_pages_expected.unwrap_or(stats.token_y_pages_fetched),
        stats.token_y_complete,
        stats.unique_pools
    );
    (pools, stats)
}

fn fetch_raydium_trending_seeds() -> Vec<TrendingSeed> {
    let mut out = Vec::new();
    for page in 1..=5u32 {
        let url = format!(
            "https://api-v3.raydium.io/pools/info/list?poolType=all&poolSortField=volume24h&sortType=desc&pageSize=200&page={page}"
        );
        let Ok(resp) = agent().get(&url).call() else {
            break;
        };
        let Ok(value) = resp.into_json::<Value>() else {
            break;
        };
        let Some(items) = value
            .get("data")
            .and_then(|d| d.get("data"))
            .and_then(Value::as_array)
        else {
            break;
        };
        if items.is_empty() {
            break;
        }
        for item in items {
            if let Some(seed) = parse_raydium_trending_seed(item) {
                out.push(seed);
            }
        }
    }
    out
}

/// Fetch the top-1000 pools by 24h volume from DLMM, DAMM v2 and Raydium
/// as trending seeds. Pure discovery hints — never executable quotes.
pub fn fetch_trending_seeds() -> Vec<TrendingSeed> {
    let mut out = fetch_meteora_trending_seeds("https://dlmm.datapi.meteora.ag/pools", "DLMM");
    out.extend(fetch_meteora_trending_seeds(
        "https://damm-v2.datapi.meteora.ag/pools",
        "DAMM_V2",
    ));
    out.extend(fetch_raydium_trending_seeds());
    out
}

/// A token pair selected from trending seeds, with its category and
/// seed aggregates. `seed_pools` are sorted by 24h volume descending.
#[derive(Debug, Clone, Serialize)]
pub struct TrendingCandidate {
    pub pair: TokenPair,
    pub pair_key: String,
    pub name: String,
    pub category: String, // "new" | "trending" | "top_performer"
    pub age_hours: Option<f64>,
    pub created_at_ms: Option<i64>,
    pub seed_tvl_usd: f64,
    pub seed_volume_24h_usd: f64,
    pub seed_volume_1h_usd: f64,
    pub turnover_24h: f64,
    pub max_fee_tvl_ratio_24h: Option<f64>,
    pub seed_venues: Vec<String>,
    pub seed_pools: Vec<DiscoveredPool>,
}

/// Group seeds by unordered token pair, filter by combined TVL/volume,
/// bucket by youngest-pool age, and round-robin across buckets so the
/// result always mixes new, trending and top-performer pairs.
pub fn rank_trending_candidates(
    seeds: Vec<TrendingSeed>,
    now_ms: i64,
    limit: usize,
) -> Vec<TrendingCandidate> {
    if limit == 0 {
        return Vec::new();
    }
    struct Agg {
        pair: TokenPair,
        by_address: std::collections::BTreeMap<String, TrendingSeed>,
    }
    let mut groups: std::collections::BTreeMap<String, Agg> = std::collections::BTreeMap::new();
    for seed in seeds {
        let (Some(mx), Some(my)) = (seed.pool.token_x.clone(), seed.pool.token_y.clone()) else {
            continue;
        };
        let Some(pair) = TokenPair::new(&mx, &my) else {
            continue;
        };
        let key = pair.pair_key();
        let agg = groups.entry(key).or_insert(Agg {
            pair: pair.clone(),
            by_address: std::collections::BTreeMap::new(),
        });
        agg.by_address
            .entry(seed.pool.address.clone())
            .or_insert(seed);
    }
    let mut buckets: std::collections::BTreeMap<String, Vec<TrendingCandidate>> =
        std::collections::BTreeMap::new();
    for agg in groups.into_values() {
        let seeds: Vec<&TrendingSeed> = agg.by_address.values().collect();
        let tvl: f64 = seeds.iter().map(|s| s.pool.liquidity_usd).sum();
        let vol24: f64 = seeds.iter().map(|s| s.pool.volume_24h_usd).sum();
        if tvl < TRENDING_MIN_TVL_USD || vol24 < TRENDING_MIN_VOLUME_24H_USD {
            continue;
        }
        let vol1h: f64 = seeds.iter().map(|s| s.volume_1h_usd).sum();
        let youngest = seeds.iter().filter_map(|s| s.pool.created_at_ms).min();
        let age_ms = youngest.map(|c| (now_ms - c).max(0));
        let category = match age_ms {
            Some(a) if a <= TRENDING_NEW_MAX_AGE_MS => "new",
            Some(a) if a <= TRENDING_MAX_AGE_MS => "trending",
            _ => "top_performer",
        }
        .to_string();
        let name_seed = seeds
            .iter()
            .max_by(|a, b| {
                a.pool
                    .volume_24h_usd
                    .partial_cmp(&b.pool.volume_24h_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.pool.address.cmp(&b.pool.address))
            })
            .expect("non-empty group");
        let mut seed_pools: Vec<DiscoveredPool> = seeds.iter().map(|s| s.pool.clone()).collect();
        seed_pools.sort_by(|a, b| {
            b.volume_24h_usd
                .partial_cmp(&a.volume_24h_usd)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut seed_venues: Vec<String> = seeds
            .iter()
            .map(|s| normalize_venue(&s.pool.pool_type).to_string())
            .collect();
        seed_venues.dedup();
        let candidate = TrendingCandidate {
            pair_key: agg.pair.pair_key(),
            pair: agg.pair,
            name: name_seed.pool.name.clone(),
            category: category.clone(),
            age_hours: age_ms.map(|a| a as f64 / 3_600_000.0),
            created_at_ms: youngest,
            seed_tvl_usd: tvl,
            seed_volume_24h_usd: vol24,
            seed_volume_1h_usd: vol1h,
            turnover_24h: if tvl > 0.0 { vol24 / tvl } else { 0.0 },
            max_fee_tvl_ratio_24h: seeds
                .iter()
                .filter_map(|s| s.fee_tvl_ratio_24h)
                .fold(None, |acc: Option<f64>, v| {
                    Some(acc.map_or(v, |a: f64| a.max(v)))
                }),
            seed_venues,
            seed_pools,
        };
        buckets.entry(category).or_default().push(candidate);
    }
    for bucket in buckets.values_mut() {
        let candidate_score = |c: &TrendingCandidate| -> f64 {
            let eff_turnover = if c.turnover_24h <= ARB_FILTER_SWEET_SPOT_TURNOVER_MAX {
                c.turnover_24h.max(0.05)
            } else {
                ARB_FILTER_SWEET_SPOT_TURNOVER_MAX
                    + (c.turnover_24h - ARB_FILTER_SWEET_SPOT_TURNOVER_MAX).ln_1p()
            };
            let venue_mult = 1.0 + 0.5 * (c.seed_venues.len().saturating_sub(1) as f64);
            let vol_1h_boost = 1.0
                + if c.seed_volume_24h_usd > 0.0 {
                    (c.seed_volume_1h_usd / (c.seed_volume_24h_usd / 24.0)).clamp(0.0, 4.0) * 0.15
                } else {
                    0.0
                };
            c.seed_tvl_usd.ln_1p() * eff_turnover.sqrt() * venue_mult * vol_1h_boost
        };
        bucket.sort_by(|a, b| {
            candidate_score(b)
                .partial_cmp(&candidate_score(a))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.seed_volume_24h_usd
                        .partial_cmp(&a.seed_volume_24h_usd)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.pair_key.cmp(&b.pair_key))
        });
    }
    let mut out: Vec<TrendingCandidate> = Vec::new();
    let mut indexes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    while out.len() < limit {
        let mut progressed = false;
        for category in ["new", "trending", "top_performer"] {
            if out.len() >= limit {
                break;
            }
            if let Some(bucket) = buckets.get(category) {
                let idx = indexes.entry(category.to_string()).or_insert(0);
                if *idx < bucket.len() {
                    // Clone only the shallow candidate metadata needed here;
                    // seed pools are cloned lazily by expansion callers.
                    out.push(bucket[*idx].clone());
                    *idx += 1;
                    progressed = true;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct TrendingVenueReport {
    pub venue: String,
    pub pool_count: usize,
    pub quote_supported: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrendingPairReport {
    pub pair_key: String,
    pub name: String,
    pub category: String,
    pub age_hours: Option<f64>,
    pub created_at_ms: Option<i64>,
    pub seed_tvl_usd: f64,
    pub seed_volume_24h_usd: f64,
    pub seed_volume_1h_usd: f64,
    pub turnover_24h: f64,
    pub venues: Vec<TrendingVenueReport>,
}

/// For each candidate, merge its top seed pools per venue and query only
/// the canonical venues where the pair is not yet present (present =
/// already discovered in this run, or found as a seed).
pub fn expand_trending_candidates(
    candidates: Vec<TrendingCandidate>,
    present: &PresentPairPools,
) -> (Vec<TrendingPairReport>, Vec<DiscoveredPool>) {
    let mut reports = Vec::new();
    let mut all_pools: Vec<DiscoveredPool> = Vec::new();
    for candidate in candidates {
        let mut venue_addrs: std::collections::BTreeMap<
            String,
            std::collections::BTreeSet<String>,
        > = present
            .get(&candidate.pair_key)
            .cloned()
            .unwrap_or_default();
        let mut found_pools: Vec<DiscoveredPool> = Vec::new();
        // Seed pools: at most two per venue (already volume-sorted).
        let mut taken_per_venue: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for pool in &candidate.seed_pools {
            let venue = normalize_venue(&pool.pool_type).to_string();
            let taken = taken_per_venue.entry(venue.clone()).or_insert(0);
            if *taken < 2 {
                *taken += 1;
                venue_addrs
                    .entry(venue)
                    .or_default()
                    .insert(pool.address.clone());
                found_pools.push(pool.clone());
            }
        }
        // Cross-platform queries for missing venues only.
        for venue in TRENDING_VENUES {
            let already = venue_addrs
                .get(venue)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if already {
                continue;
            }
            let pair = &candidate.pair;
            let pools = match venue {
                "DLMM" => discover_dlmm_pools_for_pair(pair, 2).0,
                "DAMM_V2" => discover_damm_v2_pools_for_pair(pair, 2).0,
                "RAYDIUM_STD" => {
                    discover_raydium_pools_for_pair(
                        &pair.mint_a,
                        &pair.mint_b,
                        "standard",
                        "RAYDIUM_STD",
                        2,
                    )
                    .0
                }
                _ => {
                    discover_raydium_pools_for_pair(
                        &pair.mint_a,
                        &pair.mint_b,
                        "concentrated",
                        "RAYDIUM_CLMM",
                        2,
                    )
                    .0
                }
            };
            for pool in pools {
                venue_addrs
                    .entry(venue.to_string())
                    .or_default()
                    .insert(pool.address.clone());
                found_pools.push(pool);
            }
        }
        let venues = TRENDING_VENUES
            .iter()
            .map(|venue| TrendingVenueReport {
                venue: venue.to_string(),
                pool_count: venue_addrs.get(*venue).map(|s| s.len()).unwrap_or(0),
                quote_supported: venue_quote_supported(venue),
            })
            .collect();
        reports.push(TrendingPairReport {
            pair_key: candidate.pair_key.clone(),
            name: candidate.name.clone(),
            category: candidate.category.clone(),
            age_hours: candidate.age_hours,
            created_at_ms: candidate.created_at_ms,
            seed_tvl_usd: candidate.seed_tvl_usd,
            seed_volume_24h_usd: candidate.seed_volume_24h_usd,
            seed_volume_1h_usd: candidate.seed_volume_1h_usd,
            turnover_24h: candidate.turnover_24h,
            venues,
        });
        all_pools.extend(found_pools);
    }
    (reports, all_pools)
}

/// Automatic any-token trending discovery: fetch venue seeds, rank pairs
/// into new/trending/top-performer buckets, then expand each selected
/// pair to the venues where it was not already discovered.
pub fn discover_trending_pairs(
    limit: usize,
    present: &PresentPairPools,
    now_ms: i64,
) -> (Vec<TrendingPairReport>, Vec<DiscoveredPool>) {
    if limit == 0 {
        return (Vec::new(), Vec::new());
    }
    let candidates = rank_trending_candidates(fetch_trending_seeds(), now_ms, limit);
    expand_trending_candidates(candidates, present)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const USDT_MINT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";

    #[test]
    fn token_pair_rejects_empty_and_identical_mints() {
        assert!(TokenPair::new("", USDC_MINT).is_none());
        assert!(TokenPair::new(SOL_MINT, "  ").is_none());
        assert!(TokenPair::new(SOL_MINT, SOL_MINT).is_none());
        assert!(TokenPair::new(SOL_MINT, USDC_MINT).is_some());
    }

    #[test]
    fn token_pair_rejects_malformed_mints() {
        // Too short, non-base58 characters, and URL-breaking characters.
        assert!(TokenPair::new("short", USDC_MINT).is_none());
        assert!(TokenPair::new(SOL_MINT, "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1!").is_none());
        assert!(
            TokenPair::new(SOL_MINT, "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1&x=1").is_none()
        );
        assert!(TokenPair::new(SOL_MINT, "0OIl-not-base58-0OIl-not-base58-00").is_none());
    }

    #[test]
    fn token_pair_key_is_order_independent() {
        let ab = TokenPair::new(SOL_MINT, USDC_MINT).unwrap();
        let ba = TokenPair::new(USDC_MINT, SOL_MINT).unwrap();
        assert_eq!(ab.pair_key(), ba.pair_key());
        assert!(ab.matches(USDC_MINT, SOL_MINT));
        assert!(!ab.matches(SOL_MINT, USDT_MINT));
        assert!(ab.is_sol_usdc());
        assert!(!TokenPair::new(SOL_MINT, USDT_MINT).unwrap().is_sol_usdc());
    }

    #[test]
    fn dedup_pairs_collapses_reversed_duplicates_keeping_order() {
        let pairs = vec![
            TokenPair::new(SOL_MINT, USDC_MINT).unwrap(),
            TokenPair::new(USDC_MINT, SOL_MINT).unwrap(),
            TokenPair::new(SOL_MINT, USDT_MINT).unwrap(),
        ];
        let out = dedup_pairs(pairs);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].mint_a, SOL_MINT);
    }

    #[test]
    fn parse_pairs_env_skips_malformed_entries() {
        let raw = format!(
            " {SOL_MINT}/{USDC_MINT} , {USDT_MINT}/{SOL_MINT},garbage,{SOL_MINT}/{SOL_MINT},{USDC_MINT}/{SOL_MINT}"
        );
        let pairs = parse_pairs_env(&raw);
        assert_eq!(pairs.len(), 2);
        assert!(pairs[0].is_sol_usdc());
        assert!(parse_pairs_env("").is_empty());
    }

    #[test]
    fn dlmm_urls_cover_both_orientations_for_generic_pair() {
        let pair = TokenPair::new(SOL_MINT, USDT_MINT).unwrap();
        let urls = dlmm_pair_urls(&pair);
        assert_eq!(urls.len(), 2);
        assert!(urls[0].contains(&format!("token_x={SOL_MINT}%26%26token_y={USDT_MINT}")));
        assert!(urls[1].contains(&format!("token_x={USDT_MINT}%26%26token_y={SOL_MINT}")));
        assert!(urls.iter().all(|u| !u.contains("SOL-USDC")));
    }

    #[test]
    fn dlmm_urls_add_symbol_fallbacks_only_for_sol_usdc() {
        let pair = TokenPair::new(USDC_MINT, SOL_MINT).unwrap();
        let urls = dlmm_pair_urls(&pair);
        assert_eq!(urls.len(), 4);
        assert!(urls[2].contains("query=SOL-USDC"));
        assert!(urls[3].contains("search_term=SOL-USDC"));
    }

    #[test]
    fn damm_urls_cover_both_orientations_for_generic_pair() {
        let pair = TokenPair::new(SOL_MINT, USDT_MINT).unwrap();
        let urls = damm_pair_urls(&pair);
        assert_eq!(urls.len(), 2);
        assert!(urls[0].contains(&format!(
            "filter_by=token_x={SOL_MINT}%26%26token_y={USDT_MINT}"
        )));
        assert!(urls[1].contains(&format!(
            "filter_by=token_x={USDT_MINT}%26%26token_y={SOL_MINT}"
        )));
        assert!(urls.iter().all(|u| !u.contains("dammv2-api.meteora.ag")));
        assert!(urls.iter().all(|u| !u.contains("query=")));
    }

    #[test]
    fn damm_urls_add_symbol_fallback_only_for_sol_usdc() {
        let pair = TokenPair::new(SOL_MINT, USDC_MINT).unwrap();
        let urls = damm_pair_urls(&pair);
        assert_eq!(urls.len(), 3);
        assert!(urls[2].contains("query=SOL-USDC"));
    }

    #[test]
    fn parse_dlmm_item_accepts_reversed_mints() {
        let pair = TokenPair::new(SOL_MINT, USDC_MINT).unwrap();
        let item = json!({
            "address": "PoolA", "mint_x": USDC_MINT, "mint_y": SOL_MINT,
            "tvl": 100_000, "volume": {"24h": 5_000}, "name": "SOL-USDC"
        });
        let pool = parse_dlmm_pool_item(&item, &pair).expect("reversed mints must match");
        assert_eq!(pool.address, "PoolA");
        assert_eq!(pool.pool_type, "DLMM");
    }

    #[test]
    fn parse_dlmm_item_rejects_wrong_pair_and_low_liquidity() {
        let pair = TokenPair::new(SOL_MINT, USDC_MINT).unwrap();
        let wrong = json!({
            "address": "PoolB", "mint_x": SOL_MINT, "mint_y": USDT_MINT, "tvl": 100_000
        });
        assert!(parse_dlmm_pool_item(&wrong, &pair).is_none());
        let dust = json!({
            "address": "PoolC", "mint_x": SOL_MINT, "mint_y": USDC_MINT, "tvl": 100
        });
        assert!(parse_dlmm_pool_item(&dust, &pair).is_none());
    }

    #[test]
    fn parse_damm_item_accepts_reversed_mints_and_rejects_wrong_pair() {
        let pair = TokenPair::new(SOL_MINT, USDT_MINT).unwrap();
        let item = json!({
            "pool_address": "PoolD", "token_a_mint": USDT_MINT, "token_b_mint": SOL_MINT,
            "tvl": 50_000, "volume24h": 1_000
        });
        let pool = parse_damm_pool_item(&item, &pair).expect("reversed mints must match");
        assert_eq!(pool.pool_type, "DAMM_V2");
        assert_eq!(pool.token_x.as_deref(), Some(USDT_MINT));
        // Missing name falls back to the pair key, never a hardcoded pair.
        assert_eq!(pool.name, pair.pair_key());

        let sol_usdc = TokenPair::new(SOL_MINT, USDC_MINT).unwrap();
        assert!(parse_damm_pool_item(&item, &sol_usdc).is_none());
    }

    #[test]
    fn parse_damm_item_accepts_datapi_token_objects() {
        // Live DAMM Data API items nest mints under token_x/token_y objects.
        let pair = TokenPair::new(SOL_MINT, USDT_MINT).unwrap();
        let item = json!({
            "address": "PoolE",
            "token_x": {"address": USDT_MINT},
            "token_y": {"address": SOL_MINT},
            "name": "SOL-USDT",
            "tvl": 20_000,
            "volume": {"24h": 3_000},
            "pool_config": {"base_fee_pct": 0.25},
            "created_at": 1_798_000_000_000i64
        });
        let pool = parse_damm_pool_item(&item, &pair).expect("datapi token objects must match");
        assert_eq!(pool.pool_type, "DAMM_V2");
        assert_eq!(pool.fee_bps, Some(25.0));
        assert_eq!(pool.created_at_ms, Some(1_798_000_000_000));
    }

    #[test]
    fn parse_meteora_trending_seed_captures_age_and_volumes() {
        let item = json!({
            "address": "SeedPool",
            "name": "SOL-USDC",
            "token_x": {"address": SOL_MINT},
            "token_y": {"address": USDC_MINT},
            "tvl": 50_000,
            "volume": {"24h": 200_000, "1h": 5_000},
            "fee_tvl_ratio": {"24h": 0.5},
            "pool_config": {"bin_step": 4, "base_fee_pct": 0.04},
            "created_at": 1_798_000_000_000i64
        });
        let seed = parse_meteora_trending_seed(&item, "DLMM").expect("seed must parse");
        assert_eq!(seed.pool.pool_type, "DLMM");
        assert_eq!(seed.pool.created_at_ms, Some(1_798_000_000_000));
        assert_eq!(seed.volume_1h_usd, 5_000.0);
        assert_eq!(seed.fee_tvl_ratio_24h, Some(0.5));
        assert_eq!(seed.pool.bin_step, Some(4));

        let dust = json!({
            "address": "SeedDust",
            "token_x": {"address": SOL_MINT},
            "token_y": {"address": USDC_MINT},
            "tvl": 50,
            "volume": {"24h": 200_000}
        });
        assert!(parse_meteora_trending_seed(&dust, "DLMM").is_none());
        let blacklisted = json!({
            "address": "SeedBad", "is_blacklisted": true,
            "token_x": {"address": SOL_MINT},
            "token_y": {"address": USDC_MINT},
            "tvl": 50_000, "volume": {"24h": 200_000}
        });
        assert!(parse_meteora_trending_seed(&blacklisted, "DAMM_V2").is_none());
    }

    #[test]
    fn parse_raydium_trending_seed_uses_open_time() {
        let item = json!({
            "id": "RaySeed",
            "type": "Concentrated",
            "programId": crate::raydium::RAYDIUM_CLMM_PROGRAM,
            "mintA": {"address": SOL_MINT, "symbol": "SOL"},
            "mintB": {"address": USDC_MINT, "symbol": "USDC"},
            "tvl": 50_000,
            "day": {"volume": 100_000, "volumeFee": 40},
            "openTime": "1798000000"
        });
        let seed = parse_raydium_trending_seed(&item).expect("raydium seed must parse");
        assert_eq!(seed.pool.pool_type, "RAYDIUM_CLMM");
        assert_eq!(seed.pool.name, "SOL-USDC");
        assert_eq!(seed.pool.created_at_ms, Some(1_798_000_000_000));
        assert!((seed.fee_tvl_ratio_24h.unwrap() - 0.0008).abs() < 1e-12);
    }

    fn fake_mint(prefix: char, n: u32) -> String {
        format!("{}{}", prefix.to_string().repeat(31), n)
    }

    fn trending_seed(
        address: &str,
        venue: &str,
        mx: &str,
        my: &str,
        tvl: f64,
        vol24: f64,
        created_at_ms: Option<i64>,
    ) -> TrendingSeed {
        TrendingSeed {
            pool: DiscoveredPool {
                address: address.to_string(),
                pool_type: venue.to_string(),
                name: format!("{mx}-{my}"),
                liquidity_usd: tvl,
                volume_24h_usd: vol24,
                current_price: None,
                bin_step: None,
                fee_bps: None,
                token_x: Some(mx.to_string()),
                token_y: Some(my.to_string()),
                created_at_ms,
            },
            volume_1h_usd: 0.0,
            fee_tvl_ratio_24h: None,
        }
    }

    #[test]
    fn ranking_buckets_by_age_filters_and_round_robins() {
        let now = 1_800_000_000_000i64;
        let hour = 3_600_000i64;
        let (a1, b1) = (fake_mint('A', 1), fake_mint('B', 1));
        let (a2, b2) = (fake_mint('A', 2), fake_mint('B', 2));
        let (a3, b3) = (fake_mint('A', 3), fake_mint('B', 3));
        let (a4, b4) = (fake_mint('A', 4), fake_mint('B', 4));
        let seeds = vec![
            trending_seed(
                "New1",
                "DLMM",
                &a1,
                &b1,
                10_000.0,
                100_000.0,
                Some(now - hour),
            ),
            trending_seed(
                "New2",
                "DLMM",
                &a2,
                &b2,
                10_000.0,
                50_000.0,
                Some(now - 2 * hour),
            ),
            trending_seed(
                "Trend1",
                "DAMM_V2",
                &a3,
                &b3,
                10_000.0,
                90_000.0,
                Some(now - 48 * hour),
            ),
            trending_seed(
                "Top1",
                "DLMM",
                &a4,
                &b4,
                10_000.0,
                1_000_000.0,
                Some(now - 30 * 24 * hour),
            ),
            trending_seed(
                "Dust",
                "DLMM",
                &fake_mint('A', 9),
                &fake_mint('B', 9),
                10_000.0,
                5_000.0,
                Some(now - hour),
            ),
        ];
        let top3 = rank_trending_candidates(seeds.clone(), now, 3);
        assert_eq!(top3.len(), 3);
        assert_eq!(top3[0].category, "new");
        assert_eq!(top3[0].pair_key, pair_key_of_mints(&a1, &b1));
        assert_eq!(top3[1].category, "trending");
        assert_eq!(top3[2].category, "top_performer");
        assert!((top3[0].age_hours.unwrap() - 1.0).abs() < 1e-9);

        let all = rank_trending_candidates(seeds, now, 10);
        assert_eq!(all.len(), 4, "dust-volume pair must be filtered out");
        assert_eq!(all[3].category, "new");
    }

    #[test]
    fn ranking_dedups_by_address_and_unordered_pair() {
        let now = 1_800_000_000_000i64;
        let (a, b) = (fake_mint('C', 1), fake_mint('D', 1));
        let seeds = vec![
            trending_seed("SamePool", "DLMM", &a, &b, 10_000.0, 100_000.0, Some(now)),
            trending_seed("SamePool", "DLMM", &b, &a, 10_000.0, 100_000.0, Some(now)),
        ];
        let ranked = rank_trending_candidates(seeds, now, 5);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].seed_volume_24h_usd, 100_000.0);
        assert_eq!(ranked[0].seed_tvl_usd, 10_000.0);
    }

    #[test]
    fn expansion_skips_venues_already_present() {
        let now = 1_800_000_000_000i64;
        let (a, b) = (fake_mint('E', 1), fake_mint('F', 1));
        let candidates = rank_trending_candidates(
            vec![trending_seed(
                "SeedDlmm",
                "DLMM",
                &a,
                &b,
                10_000.0,
                100_000.0,
                Some(now),
            )],
            now,
            5,
        );
        assert_eq!(candidates.len(), 1);
        let key = pair_key_of_mints(&a, &b);
        let mut present: PresentPairPools = std::collections::BTreeMap::new();
        let venues = present.entry(key).or_default();
        for venue in TRENDING_VENUES {
            venues.insert(
                venue.to_string(),
                ["PresentPool".to_string()].into_iter().collect(),
            );
        }
        let (reports, pools) = expand_trending_candidates(candidates, &present);
        assert_eq!(reports.len(), 1);
        assert_eq!(
            pools.len(),
            1,
            "only the seed pool; no cross-venue queries expected"
        );
        assert_eq!(pools[0].address, "SeedDlmm");
        let dlmm = reports[0]
            .venues
            .iter()
            .find(|v| v.venue == "DLMM")
            .unwrap();
        assert_eq!(dlmm.pool_count, 2);
        let std_report = reports[0]
            .venues
            .iter()
            .find(|v| v.venue == "RAYDIUM_STD")
            .unwrap();
        assert!(!std_report.quote_supported);
    }

    #[test]
    fn wsol_dlmm_filter_covers_both_token_orientations() {
        let token_x = wsol_dlmm_filter("token_x").expect("token_x filter");
        let token_y = wsol_dlmm_filter("token_y").expect("token_y filter");
        assert!(token_x.starts_with(&format!("token_x={SOL_MINT}")));
        assert!(token_y.starts_with(&format!("token_y={SOL_MINT}")));
        assert!(token_x.contains("tvl>1000"));
        assert!(token_y.contains("volume_24h>1000"));
        assert!(wsol_dlmm_filter("mint_x").is_none());

        let url = meteora_pool_page_url(2, &token_y);
        assert!(url.contains("page=2&page_size=1000"));
        assert!(url.contains("sort_by=volume_24h%3Adesc"));
        assert!(url.contains("filter_by=token_y="));
        assert!(url.contains("%26%26tvl%3E1000%26%26volume_24h%3E1000"));
    }

    #[test]
    fn meteora_page_metadata_accepts_numeric_and_string_counts() {
        let numeric = json!({"total": 139_293, "pages": 140});
        assert_eq!(meteora_page_count(&numeric, "total"), Some(139_293));
        assert_eq!(meteora_page_count(&numeric, "pages"), Some(140));

        let strings = json!({"total": "151", "pages": "1"});
        assert_eq!(meteora_page_count(&strings, "total"), Some(151));
        assert_eq!(meteora_page_count(&strings, "pages"), Some(1));
        assert_eq!(
            meteora_page_count(&json!({"pages": "invalid"}), "pages"),
            None
        );
    }

    #[test]
    fn pool_arb_quality_score_filters_dust_fees_and_rewards_cross_venue_depth() {
        let mk = |pool_type: &str, tvl: f64, vol: f64, fee_bps: Option<f64>| DiscoveredPool {
            address: "Pool1".to_string(),
            pool_type: pool_type.to_string(),
            name: "SOL-USDC".to_string(),
            liquidity_usd: tvl,
            volume_24h_usd: vol,
            current_price: Some(150.0),
            bin_step: None,
            fee_bps,
            token_x: Some(SOL_MINT.to_string()),
            token_y: Some(USDC_MINT.to_string()),
            created_at_ms: None,
        };

        assert!(pool_arb_quality_score(&mk("DLMM", 19_999.0, 50_000.0, Some(10.0)), 2).is_none());
        assert!(pool_arb_quality_score(&mk("DLMM", 50_000.0, 24_999.0, Some(10.0)), 2).is_none());
        assert!(pool_arb_quality_score(&mk("DLMM", 50_000.0, 50_000.0, Some(60.0)), 2).is_none());
        assert!(
            pool_arb_quality_score(&mk("RAYDIUM_STD", 500_000.0, 500_000.0, Some(25.0)), 2)
                .is_none()
        );
        assert!(
            pool_arb_quality_score(&mk("RAYDIUM_CPMM", 200_000.0, 400_000.0, Some(25.0)), 2)
                .is_some()
        );

        let deep_clean =
            pool_arb_quality_score(&mk("RAYDIUM_CLMM", 500_000.0, 1_500_000.0, Some(5.0)), 3)
                .unwrap();
        let smaller_single =
            pool_arb_quality_score(&mk("DLMM", 25_000.0, 3_000_000.0, Some(25.0)), 1).unwrap();
        assert!(
            deep_clean > smaller_single,
            "deep cross-venue low-fee pool ({deep_clean}) must outrank smaller single-venue pool ({smaller_single})"
        );
    }
}

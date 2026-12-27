use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use crate::discovery::{parse_pairs_env, TokenPair};

/// Parsed, redacted view of `.env` relevant to read-only live measurement.
/// Private keys (`SOLANA_PRIVATE_KEY`, `OPERATOR_PRIVATE_KEY`, `EVM_PRIVATE_KEY`)
/// are intentionally NEVER loaded or stored in memory.
#[derive(Debug, Default, Clone)]
pub struct EnvConfig {
    pub rpc_endpoints: Vec<(String, String)>,
    pub ws_endpoints: Vec<(String, String)>,
    pub jupiter_api_key: Option<String>,
    pub jupiter_quote_url: Option<String>,
    pub birdeye_api_key: Option<String>,
    pub solscan_api_key: Option<String>,
    pub solscan_base_url: Option<String>,
    pub jito_block_engine_url: Option<String>,
    pub jito_tip_accounts: Vec<String>,
    pub operator_pubkey: Option<String>,
    pub profit_receiver: Option<String>,
    pub max_slippage_bps: Option<u64>,
    pub min_net_profit_lamports: Option<u64>,
    pub jito_max_tip_share_bps: Option<u64>,
    pub max_priority_fee_share_bps: Option<u64>,
    /// Targeted discovery pairs from `DISCOVERY_PAIRS` (`mintA/mintB,...`).
    /// Empty when unset: there is no default pair.
    pub discovery_pairs: Vec<TokenPair>,
    /// Automatic trending/new pair discovery cap from
    /// `DISCOVERY_TRENDING_LIMIT`. `None` when unset (main defaults to 20;
    /// `0` disables). CLI `--trending-limit` wins over this.
    pub discovery_trending_limit: Option<usize>,
    /// Bounded live-probe inventory size and provider fan-out; call sites clamp these again.
    /// Neither setting relaxes the per-route atomic snapshot requirement.
    pub live_probe_max_pools: Option<usize>,
    pub live_probe_max_rpc_providers: Option<usize>,
    /// Devnet endpoints (Helius devnet RPC by default) for connectivity
    /// health checks. NEVER used for mainnet snapshots or quotes.
    pub devnet_endpoints: Vec<(String, String)>,
    /// Helius API key when present (never printed; used to derive DAS /
    /// priority-fee endpoints at call sites).
    pub helius_api_key: Option<String>,
    pub loaded_key_names: Vec<String>,
    pub skipped_secret_key_names: Vec<String>,
}

impl EnvConfig {
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {}", path.display(), e))?;
        Ok(Self::parse(&raw))
    }

    pub fn parse(raw: &str) -> Self {
        let mut map = BTreeMap::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                continue;
            };
            let key = k.trim();
            if key.is_empty() {
                continue;
            }
            let mut val = v.trim();
            if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                val = &val[1..val.len() - 1];
            }
            if !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }

        let mut cfg = EnvConfig::default();
        let mut seen_urls = HashSet::new();
        let mut seen_ws_urls = HashSet::new();

        // Explicit exclusion of signing/sensitive credentials
        for secret in [
            "SOLANA_PRIVATE_KEY",
            "OPERATOR_PRIVATE_KEY",
            "EVM_PRIVATE_KEY",
            "VPS_PASSWORD",
            "WEB_ADMIN_PASSWORD",
            "JWT_SECRET",
            "TELEGRAM_BOT_TOKEN",
            "TELEGRAM_BOT_TOKEN_BACKUP",
            "POSTGRES_PASSWORD",
            "REDIS_PASSWORD",
            "BINANCE_API_SECRET",
            "OKX_SECRET_KEY",
            "OKX_PASSPHRASE",
        ] {
            if map.contains_key(secret) {
                cfg.skipped_secret_key_names.push(secret.to_string());
            }
        }

        let push_rpc =
            |cfg: &mut EnvConfig, seen: &mut HashSet<String>, label: &str, url: String| {
                let u = url.trim().to_string();
                if (u.starts_with("https://") || u.starts_with("http://"))
                    && !u.contains("devnet")
                    && !u.contains("arbitrum")
                    && !u.contains("base")
                    && seen.insert(u.clone())
                {
                    cfg.rpc_endpoints.push((label.to_string(), u));
                    cfg.loaded_key_names.push(label.to_string());
                }
            };

        // Direct RPC URL keys in .env
        for key in [
            "HELIUS_RPC_URL",
            "HELIUS_RPC",
            "SOLAMI_RPC_URL",
            "SOLAMI_RPC_2",
            "ALCHEMY_RPC_URL",
            "SHYFT_RPC_URL",
            "ONFINALITY_RPC_URL",
            "NODIT_SOLANA_RPC",
            "SOLANA_RPC_URL",
            "SOLANA_RPC_PRIMARY",
            "SOLANA_RPC_FALLBACK_1",
            "SOLANA_RPC_FALLBACK_2",
            "SOLANA_RPC_FALLBACK_3",
            "SOLANA_RPC_FALLBACK_4",
            "SOLANA_RPC_FALLBACK_5",
        ] {
            if let Some(url) = map.get(key) {
                push_rpc(&mut cfg, &mut seen_urls, key, url.clone());
            }
        }

        // Compose Helius URL from key if RPC URL was not present
        for k in ["HELIUS_API_KEY", "HELIUS_API_KEY_VERIFIED", "HELIUS_API"] {
            if let Some(api_key) = map.get(k) {
                let url = format!("https://mainnet.helius-rpc.com/?api-key={api_key}");
                push_rpc(&mut cfg, &mut seen_urls, &format!("{k}_DERIVED"), url);
            }
        }

        // Compose Alchemy URL from key if needed
        for k in ["ALCHEMY_API_KEY", "ALCHEMY_API_KEY_BACKUP"] {
            if let Some(api_key) = map.get(k) {
                let url = format!("https://solana-mainnet.g.alchemy.com/v2/{api_key}");
                push_rpc(&mut cfg, &mut seen_urls, &format!("{k}_DERIVED"), url);
            }
        }

        // Compose Shyft URL from key if needed
        if let Some(api_key) = map.get("SHYFT_API_KEY") {
            let url = format!("https://rpc.shyft.to?api_key={api_key}");
            push_rpc(&mut cfg, &mut seen_urls, "SHYFT_API_KEY_DERIVED", url);
        }

        // Compose Ankr if present
        if let Some(api_key) = map.get("ANKR_RPC_KEY_LIMITED") {
            let url = format!("https://rpc.ankr.com/solana/{api_key}");
            push_rpc(
                &mut cfg,
                &mut seen_urls,
                "ANKR_RPC_KEY_LIMITED_DERIVED",
                url,
            );
        }

        // Public mainnet fallback last
        push_rpc(
            &mut cfg,
            &mut seen_urls,
            "SOLANA_PUBLIC_MAINNET",
            "https://api.mainnet-beta.solana.com".to_string(),
        );

        // Devnet endpoints (connectivity health checks only — never part of
        // the mainnet quote/snapshot path). Loaded BEFORE the mainnet pool
        // pushers so they cannot leak into it.
        let push_devnet = |cfg: &mut EnvConfig, label: &str, url: String| {
            let u = url.trim().to_string();
            if u.starts_with("https://") || u.starts_with("http://") {
                cfg.devnet_endpoints.push((label.to_string(), u));
            }
        };
        for key in [
            "HELIUS_DEVNET_RPC_URL",
            "SOLANA_DEVNET_RPC_URL",
            "SHYFT_DEVNET_RPC_URL",
        ] {
            if let Some(url) = map.get(key) {
                push_devnet(&mut cfg, key, url.clone());
            }
        }
        if let Some(api_key) = map
            .get("HELIUS_API_KEY")
            .or_else(|| map.get("HELIUS_API_KEY_VERIFIED"))
        {
            push_devnet(
                &mut cfg,
                "HELIUS_DEVNET_DERIVED",
                format!("https://devnet.helius-rpc.com/?api-key={api_key}"),
            );
        }

        // Helius API key (name only in reports; value never printed/logged).
        cfg.helius_api_key = map
            .get("HELIUS_API_KEY")
            .or_else(|| map.get("HELIUS_API_KEY_VERIFIED"))
            .or_else(|| map.get("HELIUS_API"))
            .cloned();

        // Solana mainnet WebSocket endpoints
        let push_ws =
            |cfg: &mut EnvConfig, seen: &mut HashSet<String>, label: &str, url: String| {
                let u = url.trim().to_string();
                let low = u.to_ascii_lowercase();
                if (low.starts_with("wss://") || low.starts_with("ws://"))
                    && !low.contains("devnet")
                    && !low.contains("arbitrum")
                    && !low.contains("base")
                    && !low.contains("ethereum")
                    && !low.contains("eth")
                    && seen.insert(u.clone())
                {
                    cfg.ws_endpoints.push((label.to_string(), u));
                    cfg.loaded_key_names.push(label.to_string());
                }
            };
        for key in [
            "HELIUS_WS_URL",
            "HELIUS_WSS_URL",
            "SOLAMI_WS_URL",
            "SHYFT_RPC_WS_URL",
            "ALCHEMY_WS_URL",
            "SOLANA_WS_PRIMARY",
            "SOLANA_WS_FALLBACK_1",
            "SOLANA_WS_FALLBACK_2",
            "SOLANA_WS_1_URL",
            "SOLANA_WS_2_URL",
            "SOLANA_WS_3_URL",
            "SOLANA_WS_URL",
            "SOLANA_MAINNET_PUBLIC_WS",
            "SOLANA_PUBLICNODE_WS",
        ] {
            if let Some(url) = map.get(key) {
                push_ws(&mut cfg, &mut seen_ws_urls, key, url.clone());
            }
        }
        // Derive WSS from keyed HTTP API keys when available
        if let Some(api_key) = map
            .get("HELIUS_API_KEY")
            .or_else(|| map.get("HELIUS_API_KEY_VERIFIED"))
        {
            push_ws(
                &mut cfg,
                &mut seen_ws_urls,
                "HELIUS_WS_DERIVED",
                format!("wss://mainnet.helius-rpc.com/?api-key={api_key}"),
            );
        }
        if let Some(api_key) = map.get("SHYFT_API_KEY") {
            push_ws(
                &mut cfg,
                &mut seen_ws_urls,
                "SHYFT_WS_DERIVED",
                format!("wss://rpc.shyft.to?api_key={api_key}"),
            );
        }
        if let Some(api_key) = map.get("ALCHEMY_API_KEY_BACKUP") {
            push_ws(
                &mut cfg,
                &mut seen_ws_urls,
                "ALCHEMY_WS_BACKUP_DERIVED",
                format!("wss://solana-mainnet.g.alchemy.com/v2/{api_key}"),
            );
        }
        push_ws(
            &mut cfg,
            &mut seen_ws_urls,
            "SOLANA_PUBLIC_MAINNET_WS",
            "wss://api.mainnet-beta.solana.com".to_string(),
        );

        // Data & fee API keys
        cfg.jupiter_api_key = map
            .get("JUPITER_API_KEY")
            .or_else(|| map.get("JUP_API_KEY"))
            .cloned();
        if cfg.jupiter_api_key.is_some() {
            cfg.loaded_key_names.push("JUPITER_API_KEY".to_string());
        }
        cfg.jupiter_quote_url = map.get("JUPITER_QUOTE_API_URL").cloned();
        cfg.birdeye_api_key = map.get("BIRDEYE_API_KEY").cloned();
        if cfg.birdeye_api_key.is_some() {
            cfg.loaded_key_names.push("BIRDEYE_API_KEY".to_string());
        }
        cfg.solscan_api_key = map.get("SOLSCAN_API_KEY").cloned();
        if cfg.solscan_api_key.is_some() {
            cfg.loaded_key_names.push("SOLSCAN_API_KEY".to_string());
        }
        cfg.solscan_base_url = map.get("SOLSCAN_API_BASE_URL").cloned();
        cfg.jito_block_engine_url = map.get("JITO_BLOCK_ENGINE_URL").cloned();
        if let Some(tips) = map.get("SOLAMI_BEAM_TIP_ACCOUNTS") {
            cfg.jito_tip_accounts = tips
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        cfg.operator_pubkey = map.get("OPERATOR_PUBLIC_KEY").cloned();
        cfg.profit_receiver = map.get("PROFIT_RECEIVER_ADDRESS").cloned();
        cfg.max_slippage_bps = map.get("MAX_SLIPPAGE_BPS").and_then(|v| v.parse().ok());
        cfg.min_net_profit_lamports = map
            .get("MIN_NET_PROFIT_LAMPORTS")
            .and_then(|v| v.parse().ok());
        cfg.jito_max_tip_share_bps = map
            .get("JITO_MAX_TIP_SHARE_BPS")
            .and_then(|v| v.parse().ok());
        cfg.max_priority_fee_share_bps = map
            .get("MAX_PRIORITY_FEE_SHARE_BPS")
            .and_then(|v| v.parse().ok());
        cfg.discovery_pairs = map
            .get("DISCOVERY_PAIRS")
            .map(|v| parse_pairs_env(v))
            .unwrap_or_default();
        if !cfg.discovery_pairs.is_empty() {
            cfg.loaded_key_names.push("DISCOVERY_PAIRS".to_string());
        }
        cfg.discovery_trending_limit = map
            .get("DISCOVERY_TRENDING_LIMIT")
            .and_then(|v| v.parse::<usize>().ok());
        if cfg.discovery_trending_limit.is_some() {
            cfg.loaded_key_names
                .push("DISCOVERY_TRENDING_LIMIT".to_string());
        }
        cfg.live_probe_max_pools = map
            .get("LIVE_PROBE_MAX_POOLS")
            .and_then(|v| v.parse::<usize>().ok())
            .map(|v| v.clamp(1, 512));
        if cfg.live_probe_max_pools.is_some() {
            cfg.loaded_key_names
                .push("LIVE_PROBE_MAX_POOLS".to_string());
        }
        cfg.live_probe_max_rpc_providers = map
            .get("LIVE_PROBE_MAX_RPC_PROVIDERS")
            .and_then(|v| v.parse::<usize>().ok())
            .map(|v| v.clamp(1, 4));
        if cfg.live_probe_max_rpc_providers.is_some() {
            cfg.loaded_key_names
                .push("LIVE_PROBE_MAX_RPC_PROVIDERS".to_string());
        }

        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_probe_limits_parse_and_clamp_safely() {
        let cfg = EnvConfig::parse("LIVE_PROBE_MAX_POOLS=999\nLIVE_PROBE_MAX_RPC_PROVIDERS=0\n");
        assert_eq!(cfg.live_probe_max_pools, Some(512));
        assert_eq!(cfg.live_probe_max_rpc_providers, Some(1));

        let invalid =
            EnvConfig::parse("LIVE_PROBE_MAX_POOLS=bad\nLIVE_PROBE_MAX_RPC_PROVIDERS=bad\n");
        assert_eq!(invalid.live_probe_max_pools, None);
        assert_eq!(invalid.live_probe_max_rpc_providers, None);
    }

    #[test]
    fn discovery_pairs_default_empty_without_env_key() {
        let cfg = EnvConfig::parse("SOLANA_RPC_URL=https://example.invalid\n");
        assert!(cfg.discovery_pairs.is_empty());
    }

    #[test]
    fn trending_limit_defaults_none_and_parses_from_env() {
        let cfg = EnvConfig::parse("SOLANA_RPC_URL=https://example.invalid\n");
        assert_eq!(cfg.discovery_trending_limit, None);
        let cfg = EnvConfig::parse("DISCOVERY_TRENDING_LIMIT=7\n");
        assert_eq!(cfg.discovery_trending_limit, Some(7));
        assert!(cfg
            .loaded_key_names
            .iter()
            .any(|k| k == "DISCOVERY_TRENDING_LIMIT"));
        let cfg = EnvConfig::parse("DISCOVERY_TRENDING_LIMIT=banana\n");
        assert_eq!(cfg.discovery_trending_limit, None);
    }

    #[test]
    fn discovery_pairs_parsed_from_env() {
        let raw = "DISCOVERY_PAIRS=So11111111111111111111111111111111111111112/EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v,Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB/So11111111111111111111111111111111111111112\n";
        let cfg = EnvConfig::parse(raw);
        assert_eq!(cfg.discovery_pairs.len(), 2);
        assert!(cfg.discovery_pairs[0].is_sol_usdc());
        assert!(cfg.loaded_key_names.iter().any(|k| k == "DISCOVERY_PAIRS"));
    }
}

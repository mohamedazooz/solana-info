use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AccountVersion {
    pub pubkey: String,
    pub slot: u64,
    pub owner: String,
    pub data_len: usize,
    pub source: String,
    pub observed_at_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteSnapshotCheck {
    pub complete: bool,
    pub missing_accounts: Vec<String>,
    pub min_slot: u64,
    pub max_slot: u64,
    pub slot_spread: u64,
    pub max_allowed_slot_spread: u64,
    pub single_source: bool,
    pub reason: Option<String>,
}

/// Immutable, versioned snapshot registry tracking slot and source metadata per account.
/// Allows route-level consistency checks instead of assuming global market atomicity.
#[derive(Debug, Clone, Serialize)]
pub struct MarketSnapshot {
    pub snapshot_id: u64,
    pub accounts_count: usize,
    pub min_slot: u64,
    pub max_slot: u64,
    pub slot_spread: u64,
    pub sources_seen: Vec<String>,
    pub accounts: BTreeMap<String, AccountVersion>,
}

impl MarketSnapshot {
    pub fn new(snapshot_id: u64) -> Self {
        Self {
            snapshot_id,
            accounts_count: 0,
            min_slot: 0,
            max_slot: 0,
            slot_spread: 0,
            sources_seen: vec![],
            accounts: BTreeMap::new(),
        }
    }

    pub fn record_account(&mut self, pubkey: &str, slot: u64, owner: &str, data_len: usize, source: &str) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let should_update = self
            .accounts
            .get(pubkey)
            .map(|prev| slot >= prev.slot)
            .unwrap_or(true);
        if should_update {
            self.accounts.insert(
                pubkey.to_string(),
                AccountVersion {
                    pubkey: pubkey.to_string(),
                    slot,
                    owner: owner.to_string(),
                    data_len,
                    source: source.to_string(),
                    observed_at_unix_ms: now_ms,
                },
            );
            self.recompute_summary();
        }
    }

    fn recompute_summary(&mut self) {
        self.accounts_count = self.accounts.len();
        if self.accounts.is_empty() {
            self.min_slot = 0;
            self.max_slot = 0;
            self.slot_spread = 0;
            self.sources_seen.clear();
            return;
        }
        let mut min_s = u64::MAX;
        let mut max_s = 0u64;
        let mut srcs = std::collections::BTreeSet::new();
        for av in self.accounts.values() {
            min_s = min_s.min(av.slot);
            max_s = max_s.max(av.slot);
            srcs.insert(av.source.clone());
        }
        self.min_slot = min_s;
        self.max_slot = max_s;
        self.slot_spread = max_s.saturating_sub(min_s);
        self.sources_seen = srcs.into_iter().collect();
    }

    /// Validate that all accounts required by a specific route are present,
    /// come from a single authoritative source (when required), and sit within `max_allowed_slot_spread`.
    pub fn check_route_consistency(
        &self,
        required_pubkeys: &[String],
        max_allowed_slot_spread: u64,
        require_single_source: bool,
    ) -> RouteSnapshotCheck {
        let mut missing = Vec::new();
        let mut min_s = u64::MAX;
        let mut max_s = 0u64;
        let mut srcs = std::collections::BTreeSet::new();
        for pk in required_pubkeys {
            match self.accounts.get(pk) {
                Some(av) => {
                    min_s = min_s.min(av.slot);
                    max_s = max_s.max(av.slot);
                    srcs.insert(av.source.as_str());
                }
                None => missing.push(pk.clone()),
            }
        }
        if !missing.is_empty() {
            return RouteSnapshotCheck {
                complete: false,
                missing_accounts: missing,
                min_slot: 0,
                max_slot: 0,
                slot_spread: 0,
                max_allowed_slot_spread,
                single_source: srcs.len() <= 1,
                reason: Some("missing required route accounts in snapshot".to_string()),
            };
        }
        if required_pubkeys.is_empty() {
            return RouteSnapshotCheck {
                complete: false,
                missing_accounts: vec![],
                min_slot: 0,
                max_slot: 0,
                slot_spread: 0,
                max_allowed_slot_spread,
                single_source: true,
                reason: Some("empty required accounts list".to_string()),
            };
        }
        let spread = max_s.saturating_sub(min_s);
        let single_source = srcs.len() <= 1;
        let (complete, reason) = if require_single_source && !single_source {
            (
                false,
                Some(format!("route accounts span {} distinct sources", srcs.len())),
            )
        } else if spread > max_allowed_slot_spread {
            (
                false,
                Some(format!(
                    "route slot spread {spread} exceeds max_allowed={max_allowed_slot_spread}"
                )),
            )
        } else {
            (true, None)
        };
        RouteSnapshotCheck {
            complete,
            missing_accounts: vec![],
            min_slot: min_s,
            max_slot: max_s,
            slot_spread: spread,
            max_allowed_slot_spread,
            single_source,
            reason,
        }
    }

    /// Check whether any account in `required_pubkeys` is older than `max_age_ms` relative to `now_unix_ms`.
    #[allow(dead_code)]
    pub fn find_stale_accounts(
        &self,
        required_pubkeys: &[String],
        now_unix_ms: u64,
        max_age_ms: u64,
    ) -> Vec<String> {
        required_pubkeys
            .iter()
            .filter(|pk| {
                self.accounts
                    .get(*pk)
                    .map(|av| now_unix_ms.saturating_sub(av.observed_at_unix_ms) > max_age_ms)
                    .unwrap_or(true)
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_snapshot_check_enforces_completeness_source_and_slot_spread() {
        let mut snap = MarketSnapshot::new(1);
        snap.record_account("pool_a", 100, "owner", 884, "http:SHYFT");
        snap.record_account("pool_b", 100, "owner", 884, "http:SHYFT");
        snap.record_account("pool_c", 107, "owner", 884, "http:SHYFT");

        let ok = snap.check_route_consistency(&["pool_a".into(), "pool_b".into()], 0, true);
        assert!(ok.complete);
        assert_eq!(ok.slot_spread, 0);

        let skewed = snap.check_route_consistency(&["pool_a".into(), "pool_c".into()], 0, true);
        assert!(!skewed.complete);
        assert_eq!(skewed.slot_spread, 7);

        let missing = snap.check_route_consistency(&["pool_a".into(), "pool_missing".into()], 0, true);
        assert!(!missing.complete);
        assert_eq!(missing.missing_accounts, vec!["pool_missing"]);

        snap.record_account("pool_b", 100, "owner", 884, "ws:PUBLIC");
        let mixed_src = snap.check_route_consistency(&["pool_a".into(), "pool_b".into()], 0, true);
        assert!(!mixed_src.complete);
        assert!(!mixed_src.single_source);
    }

    #[test]
    fn record_account_ignores_older_slot_updates() {
        let mut snap = MarketSnapshot::new(2);
        snap.record_account("pool_a", 200, "owner", 900, "ws:PUBLIC");
        snap.record_account("pool_a", 199, "owner", 100, "http:OLD");
        let av = snap.accounts.get("pool_a").expect("present");
        assert_eq!(av.slot, 200);
        assert_eq!(av.source, "ws:PUBLIC");
        assert_eq!(av.data_len, 900);
    }
}

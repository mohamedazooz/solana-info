use std::collections::{BTreeMap, BTreeSet};

/// Incremental Dependency Index mapping:
/// `account_pubkey -> pool_address -> cycle_indices`
/// So a WebSocket `accountNotification` only triggers decoding and repricing
/// for the cycles directly affected by that account.
#[derive(Debug, Default, Clone)]
pub struct DependencyIndex {
    pub account_to_pools: BTreeMap<String, BTreeSet<String>>,
    pub pool_to_cycles: BTreeMap<String, BTreeSet<usize>>,
}

impl DependencyIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a pool account or auxiliary account (e.g. BinArray, TickArray, vault)
    /// as a dependency of `pool_address`.
    pub fn register_account(&mut self, account_pubkey: &str, pool_address: &str) {
        self.account_to_pools
            .entry(account_pubkey.to_string())
            .or_default()
            .insert(pool_address.to_string());
    }

    /// Register every price-affecting account for a pool (pool state, vaults,
    /// configs, BinArrays, TickArrays, observation/bitmap accounts). Every
    /// account notification then invalidates/reprices every dependent cycle.
    pub fn register_pool_dependencies(&mut self, pool_address: &str, accounts: &[String]) {
        self.register_account(pool_address, pool_address);
        for account in accounts {
            if !account.is_empty() {
                self.register_account(account, pool_address);
            }
        }
    }

    /// Register a cycle index and all pool addresses it traverses.
    pub fn register_cycle(&mut self, cycle_idx: usize, pool_addresses: &[String]) {
        for pool in pool_addresses {
            self.register_account(pool, pool);
            self.pool_to_cycles
                .entry(pool.clone())
                .or_default()
                .insert(cycle_idx);
        }
    }

    /// Return the sorted, deduplicated set of cycle indices impacted by an update to `account_pubkey`.
    pub fn affected_cycles(&self, account_pubkey: &str) -> Vec<usize> {
        let mut out = BTreeSet::new();
        if let Some(pools) = self.account_to_pools.get(account_pubkey) {
            for pool in pools {
                if let Some(cycles) = self.pool_to_cycles.get(pool) {
                    out.extend(cycles.iter().copied());
                }
            }
        }
        out.into_iter().collect()
    }

    /// Return the pool addresses impacted by an update to `account_pubkey`.
    #[allow(dead_code)]
    pub fn affected_pools(&self, account_pubkey: &str) -> Vec<String> {
        self.account_to_pools
            .get(account_pubkey)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }
}

/// Incremental account-state version tracker coupled with `DependencyIndex`.
/// Tracks `(slot, monotone_version)` per account, drops stale updates, marks
/// only impacted pools/cycles dirty, and computes deterministic version
/// fingerprints so cached quotes can never serve stale state.
#[allow(dead_code)]
#[derive(Debug, Default, Clone)]
pub struct DirtyAccountTracker {
    pub versions: BTreeMap<String, (u64, u64)>, // pubkey -> (slot, version)
    pub dirty_pools: BTreeSet<String>,
    pub dirty_cycles: BTreeSet<usize>,
    next_version: u64,
}

#[allow(dead_code)]
impl DirtyAccountTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record an observed account update. Returns `true` iff it advanced state
    /// (newer slot or same-slot update) and marked dependent pools/cycles dirty.
    pub fn record_update(&mut self, pubkey: &str, slot: u64, index: &DependencyIndex) -> bool {
        if let Some(&(prev_slot, _)) = self.versions.get(pubkey) {
            if slot < prev_slot {
                return false;
            }
        }
        self.next_version = self.next_version.saturating_add(1);
        self.versions
            .insert(pubkey.to_string(), (slot, self.next_version));
        for pool in index.affected_pools(pubkey) {
            self.dirty_pools.insert(pool);
        }
        for cyc in index.affected_cycles(pubkey) {
            self.dirty_cycles.insert(cyc);
        }
        true
    }

    pub fn drain_dirty_cycles(&mut self) -> Vec<usize> {
        let out = self.dirty_cycles.iter().copied().collect();
        self.dirty_cycles.clear();
        self.dirty_pools.clear();
        out
    }

    /// Deterministic FNV-1a fingerprint over `(account, slot, version)`.
    /// Returns `None` if any required dependency is absent (fail-closed).
    pub fn fingerprint(&self, required_accounts: &[String]) -> Option<u64> {
        let mut h: u64 = 0xcbf29ce484222325;
        for pk in required_accounts {
            let &(slot, ver) = self.versions.get(pk)?;
            for b in pk.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100000001b3);
            }
            for b in slot.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
            for b in ver.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        Some(h)
    }
}

/// Bounded quote cache strictly keyed by `(cycle_idx, state_fingerprint)`.
/// Any account update changes the fingerprint and invalidates the old entry.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct VersionedQuoteCache<V> {
    max_entries: usize,
    entries: BTreeMap<(usize, u64), V>,
}

#[allow(dead_code)]
impl<V> VersionedQuoteCache<V> {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, cycle_idx: usize, fingerprint: u64) -> Option<&V> {
        self.entries.get(&(cycle_idx, fingerprint))
    }

    pub fn insert(&mut self, cycle_idx: usize, fingerprint: u64, value: V) {
        if self.entries.len() >= self.max_entries {
            if let Some(oldest) = self.entries.keys().next().copied() {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert((cycle_idx, fingerprint), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_update_triggers_only_affected_cycles() {
        let mut idx = DependencyIndex::new();
        idx.register_cycle(0, &["pool_a".into(), "pool_b".into()]);
        idx.register_cycle(1, &["pool_b".into(), "pool_c".into()]);
        idx.register_cycle(2, &["pool_d".into(), "pool_e".into()]);

        idx.register_account("ba_a_1", "pool_a");
        idx.register_account("ba_b_1", "pool_b");
        idx.register_account("ba_d_1", "pool_d");

        assert_eq!(idx.affected_cycles("ba_a_1"), vec![0]);
        assert_eq!(idx.affected_cycles("ba_b_1"), vec![0, 1]);
        assert_eq!(idx.affected_cycles("ba_d_1"), vec![2]);
        assert!(idx.affected_cycles("unrelated_account").is_empty());
    }

    #[test]
    fn every_declared_pool_dependency_reaches_its_cycles() {
        let mut idx = DependencyIndex::new();
        idx.register_cycle(4, &["pool_cpmm".into(), "pool_clmm".into()]);
        idx.register_pool_dependencies(
            "pool_cpmm",
            &[
                "pool_cpmm".into(),
                "amm_config".into(),
                "vault_0".into(),
                "vault_1".into(),
                "observation".into(),
            ],
        );
        idx.register_pool_dependencies(
            "pool_clmm",
            &[
                "pool_clmm".into(),
                "clmm_config".into(),
                "tick_array".into(),
            ],
        );

        assert_eq!(idx.affected_cycles("amm_config"), vec![4]);
        assert_eq!(idx.affected_cycles("vault_1"), vec![4]);
        assert_eq!(idx.affected_cycles("tick_array"), vec![4]);
        assert_eq!(idx.affected_pools("vault_0"), vec!["pool_cpmm".to_string()]);
    }

    #[test]
    fn dirty_tracker_and_versioned_quote_cache_invalidate_on_update() {
        let mut idx = DependencyIndex::new();
        idx.register_cycle(0, &["pool_a".into(), "pool_b".into()]);
        idx.register_account("ba_a", "pool_a");

        let mut tracker = DirtyAccountTracker::new();
        let deps = vec!["ba_a".to_string(), "pool_b".to_string()];
        assert!(tracker.record_update("ba_a", 100, &idx));
        assert!(tracker.record_update("pool_b", 100, &idx));
        let fp1 = tracker.fingerprint(&deps).expect("complete deps");
        let mut cache = VersionedQuoteCache::new(4);
        cache.insert(0, fp1, 42i128);
        assert_eq!(cache.get(0, fp1), Some(&42));
        assert_eq!(tracker.drain_dirty_cycles(), vec![0]);

        // Stale older-slot update must be dropped and must not change fingerprint.
        assert!(!tracker.record_update("ba_a", 99, &idx));
        assert_eq!(tracker.fingerprint(&deps), Some(fp1));
        assert!(tracker.drain_dirty_cycles().is_empty());

        // Newer-slot update marks cycle dirty and invalidates prior quote cache key.
        assert!(tracker.record_update("ba_a", 101, &idx));
        let fp2 = tracker.fingerprint(&deps).expect("complete deps");
        assert_ne!(fp1, fp2);
        assert_eq!(cache.get(0, fp2), None);
        assert_eq!(tracker.drain_dirty_cycles(), vec![0]);
    }
}

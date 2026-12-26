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
}

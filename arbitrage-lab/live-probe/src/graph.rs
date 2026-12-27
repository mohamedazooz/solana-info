use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub src: usize,
    pub dst: usize,
    pub weight: f64, // -ln(rate * (1 - fee))
    pub pool_address: String,
    pub pool_name: String,
    pub effective_rate: f64,
    pub fee_bps: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArbCycle {
    pub canonical_key: String,
    pub tokens: Vec<String>,
    pub pools: Vec<String>,
    pub pool_names: Vec<String>,
    pub cumulative_rate_after_fees: f64,
    /// Marginal-price spread estimate from graph edges ONLY (NOT executable profit).
    pub net_spread_bps: f64,
    pub hop_count: usize,
    /// Always `true`: SPFA uses marginal edge prices and MUST be verified via exact-in BinArray simulation.
    pub is_marginal_candidate_only: bool,
}

/// Canonicalize a **directed** cycle `(tokens[0..k], pools[0..k])` by rotating to the
/// lexicographically smallest `(pool_address, src_token)` start index.
/// Preserves swap direction while deduplicating cyclic rotations of the same directed loop.
pub fn canonical_directed_cycle_key(tokens: &[String], pools: &[String]) -> String {
    let k = pools.len();
    if k == 0 || tokens.len() < k {
        return String::new();
    }
    let mut best_rot = 0usize;
    for r in 1..k {
        let cur = (&pools[r], &tokens[r]);
        let best = (&pools[best_rot], &tokens[best_rot]);
        if cur < best {
            best_rot = r;
        }
    }
    let mut parts = Vec::with_capacity(k);
    for i in 0..k {
        let idx = (best_rot + i) % k;
        parts.push(format!("{}@{}", tokens[idx], pools[idx]));
    }
    parts.join("->")
}

/// Rotate a cycle so it starts at the first matching preferred mint (e.g. SOL or USDC) while preserving direction.
pub fn rotate_cycle_to_preferred_mint(
    tokens: &[String],
    pools: &[String],
    preferred_mints: &[&str],
) -> (Vec<String>, Vec<String>) {
    let k = pools.len();
    if k == 0 || tokens.len() != k + 1 {
        return (tokens.to_vec(), pools.to_vec());
    }
    let mut chosen: Option<usize> = None;
    for pref in preferred_mints {
        if let Some(pos) = tokens[..k].iter().position(|m| m == pref) {
            chosen = Some(pos);
            break;
        }
    }
    let Some(pos) = chosen else {
        return (tokens.to_vec(), pools.to_vec());
    };
    if pos == 0 {
        return (tokens.to_vec(), pools.to_vec());
    }
    let mut t = tokens[..k].to_vec();
    let mut p = pools.to_vec();
    t.rotate_left(pos);
    p.rotate_left(pos);
    let first = t[0].clone();
    t.push(first);
    (t, p)
}

/// Registry tracking discovery, SCC pruning, and **mutually exclusive** terminal outcomes
/// so every discovered candidate ends in exactly one category:
/// `total_discovered == evaluated + rejected_non_atomic + rejected_unsupported
///                   + rejected_invalid_route + rejected_stale + rejected_quote_failure`.
#[derive(Debug, Clone, Serialize, Default)]
pub struct CandidateRegistry {
    pub total_nodes: usize,
    pub nodes_in_cyclic_scc: usize,
    pub scc_pruned_nodes: usize,
    pub total_discovered: usize,
    pub evaluated_count: usize,
    pub profitable_count: usize,
    pub rejected_non_atomic: usize,
    pub rejected_unsupported: usize,
    pub rejected_invalid_route: usize,
    pub rejected_stale: usize,
    pub rejected_quote_failure: usize,
    pub rejected_negative_spot_spread: usize,
    pub rejected_sub_cost_spread: usize,
    pub non_atomic_evaluated_warnings: usize,
    /// Pool-level (not candidate-level) count: elite DLMM pools dropped before
    /// graph construction by the on-chain bitmap liveness gate (zero populated
    /// bin arrays inline AND in the bitmap extension). Excluded from
    /// `terminal_sum`/`is_reconciled`, which reconcile SPFA candidates only.
    pub liveness_dropped_pools: usize,
    pub exclusion_reasons: BTreeMap<String, usize>,
}

impl CandidateRegistry {
    pub fn record_exclusion(&mut self, reason: &str) {
        *self
            .exclusion_reasons
            .entry(reason.to_string())
            .or_insert(0) += 1;
        match reason {
            "non_atomic" | "route_snapshot_not_atomic_slot0" => self.rejected_non_atomic += 1,
            "unsupported_program_owner" | "pool_unavailable_or_unsupported" => {
                self.rejected_unsupported += 1
            }
            "invalid_route" => self.rejected_invalid_route += 1,
            "stale_snapshot" => self.rejected_stale += 1,
            "negative_spot_spread" => self.rejected_negative_spot_spread += 1,
            "sub_cost_spread" => self.rejected_sub_cost_spread += 1,
            _ => self.rejected_quote_failure += 1,
        }
    }

    pub fn terminal_sum(&self) -> usize {
        self.evaluated_count
            + self.rejected_non_atomic
            + self.rejected_unsupported
            + self.rejected_invalid_route
            + self.rejected_stale
            + self.rejected_quote_failure
            + self.rejected_negative_spot_spread
            + self.rejected_sub_cost_spread
    }

    pub fn is_reconciled(&self) -> bool {
        self.total_discovered == self.terminal_sum()
    }
}

/// Tarjan's Strongly Connected Components algorithm.
/// Returns `in_cyclic_scc[v] == true` iff vertex `v` belongs to an SCC with size >= 2
/// or has a self-loop. Nodes outside cyclic SCCs cannot participate in any cycle.
pub fn compute_cyclic_scc_mask(n: usize, edges: &[GraphEdge]) -> Vec<bool> {
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    let mut has_self_loop = vec![false; n];
    for e in edges {
        if e.src < n && e.dst < n && e.effective_rate > 0.0 && e.weight.is_finite() {
            if e.src == e.dst {
                has_self_loop[e.src] = true;
            } else {
                adj[e.src].push(e.dst);
            }
        }
    }
    let mut index = 0usize;
    let mut indices: Vec<Option<usize>> = vec![None; n];
    let mut lowlink = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut in_cyclic = vec![false; n];

    #[allow(clippy::too_many_arguments)]
    fn strongconnect(
        v: usize,
        adj: &[Vec<usize>],
        index: &mut usize,
        indices: &mut [Option<usize>],
        lowlink: &mut [usize],
        on_stack: &mut [bool],
        stack: &mut Vec<usize>,
        in_cyclic: &mut [bool],
    ) {
        indices[v] = Some(*index);
        lowlink[v] = *index;
        *index += 1;
        stack.push(v);
        on_stack[v] = true;

        for &w in &adj[v] {
            if indices[w].is_none() {
                strongconnect(w, adj, index, indices, lowlink, on_stack, stack, in_cyclic);
                lowlink[v] = lowlink[v].min(lowlink[w]);
            } else if on_stack[w] {
                if let Some(iw) = indices[w] {
                    lowlink[v] = lowlink[v].min(iw);
                }
            }
        }

        if indices[v] == Some(lowlink[v]) {
            let mut comp = Vec::new();
            while let Some(w) = stack.pop() {
                on_stack[w] = false;
                comp.push(w);
                if w == v {
                    break;
                }
            }
            if comp.len() >= 2 {
                for u in comp {
                    in_cyclic[u] = true;
                }
            }
        }
    }

    for v in 0..n {
        if indices[v].is_none() {
            strongconnect(
                v,
                &adj,
                &mut index,
                &mut indices,
                &mut lowlink,
                &mut on_stack,
                &mut stack,
                &mut in_cyclic,
            );
        }
        if has_self_loop[v] {
            in_cyclic[v] = true;
        }
    }
    in_cyclic
}

fn pools_are_distinct(pools: &[String]) -> bool {
    let mut set = BTreeSet::new();
    for p in pools {
        if !set.insert(p) {
            return false;
        }
    }
    true
}

/// Queue-optimized SPFA negative-cycle detector (O(k * E) average) + bounded 2..=max_hops
/// candidate enumeration (default `max_hops = 6`).
/// IMPORTANT: edge weights represent marginal spot rates (`-ln(rate * (1 - fee))`).
/// Every returned `ArbCycle` is a **candidate only** (`is_marginal_candidate_only = true`)
/// and MUST be verified via exact-in BinArray simulation before claiming profitability.
#[cfg(test)]
pub fn detect_negative_cycles(
    token_mints: &[String],
    edges: &[GraphEdge],
    max_cycles: usize,
) -> Vec<ArbCycle> {
    detect_negative_cycles_with_depth(token_mints, edges, max_cycles, 6)
}

pub fn detect_negative_cycles_with_depth(
    token_mints: &[String],
    edges: &[GraphEdge],
    max_cycles: usize,
    max_hops: usize,
) -> Vec<ArbCycle> {
    let max_hops = max_hops.clamp(2, 6);
    let n = token_mints.len();
    if n < 2 || edges.is_empty() || max_cycles == 0 {
        return vec![];
    }

    let in_cyclic_scc = compute_cyclic_scc_mask(n, edges);
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    for (idx, e) in edges.iter().enumerate() {
        if e.src < n
            && e.dst < n
            && in_cyclic_scc[e.src]
            && in_cyclic_scc[e.dst]
            && e.effective_rate > 0.0
            && e.weight.is_finite()
        {
            adj[e.src].push(idx);
        }
    }

    let mut found: Vec<ArbCycle> = Vec::new();
    let mut seen_keys = BTreeSet::new();

    let mut try_push_cycle = |cyc_edges: &[usize]| -> bool {
        if cyc_edges.len() < 2 || cyc_edges.len() > max_hops {
            return false;
        }
        let rate: f64 = cyc_edges.iter().map(|&i| edges[i].effective_rate).product();
        if !(rate > 1.00001 && rate < 10.0) {
            return false;
        }
        let pools: Vec<String> = cyc_edges
            .iter()
            .map(|&i| edges[i].pool_address.clone())
            .collect();
        if !pools_are_distinct(&pools) {
            return false;
        }
        let mut tokens: Vec<String> = cyc_edges
            .iter()
            .map(|&i| token_mints[edges[i].src].clone())
            .collect();
        tokens.push(token_mints[edges[cyc_edges[0]].src].clone());
        let key = canonical_directed_cycle_key(&tokens, &pools);
        if !seen_keys.insert(key.clone()) {
            return false;
        }
        let pool_names = cyc_edges
            .iter()
            .map(|&i| edges[i].pool_name.clone())
            .collect();
        found.push(ArbCycle {
            canonical_key: key,
            tokens,
            pools,
            pool_names,
            cumulative_rate_after_fees: rate,
            net_spread_bps: (rate - 1.0) * 10_000.0,
            hop_count: cyc_edges.len(),
            is_marginal_candidate_only: true,
        });
        found.len() >= max_cycles
    };

    // 1. SPFA negative-cycle check starting from all nodes (0-init dist)
    let mut dist = vec![0.0f64; n];
    let mut pred_node: Vec<Option<usize>> = vec![None; n];
    let mut pred_edge: Vec<Option<usize>> = vec![None; n];
    let mut in_queue = vec![true; n];
    let mut relax_count = vec![0usize; n];
    let mut queue: VecDeque<usize> = (0..n).collect();
    let mut spfa_full = false;

    while let Some(u) = queue.pop_front() {
        in_queue[u] = false;
        for &eidx in &adj[u] {
            let e = &edges[eidx];
            let v = e.dst;
            let cand = dist[u] + e.weight;
            if cand + 1e-12 < dist[v] {
                dist[v] = cand;
                pred_node[v] = Some(u);
                pred_edge[v] = Some(eidx);
                relax_count[v] = relax_count[u] + 1;
                if relax_count[v] >= n {
                    let mut curr = v;
                    for _ in 0..n {
                        if let Some(p) = pred_node[curr] {
                            curr = p;
                        } else {
                            break;
                        }
                    }
                    let mut cyc_edges = Vec::new();
                    let mut cur = curr;
                    let mut ok = true;
                    for _ in 0..=n {
                        if let Some(ei) = pred_edge[cur] {
                            cyc_edges.push(ei);
                            cur = edges[ei].src;
                            if cur == curr {
                                break;
                            }
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        cyc_edges.reverse();
                        if try_push_cycle(&cyc_edges) {
                            spfa_full = true;
                            break;
                        }
                    }
                }
                if !in_queue[v] && relax_count[v] < n {
                    queue.push_back(v);
                    in_queue[v] = true;
                }
            }
        }
        if spfa_full {
            break;
        }
    }

    // 2. Bounded exact directed enumeration for 2-hop, 3-hop, and 4-hop simple cycles
    let mut pair_edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (idx, e) in edges.iter().enumerate() {
        if e.src < n && e.dst < n && e.effective_rate > 0.0 && e.weight.is_finite() {
            pair_edges.entry((e.src, e.dst)).or_default().push(idx);
        }
    }

    // 2-hop
    for (&(a, b), ab_list) in &pair_edges {
        if a == b {
            continue;
        }
        if let Some(ba_list) = pair_edges.get(&(b, a)) {
            for &i1 in ab_list {
                for &i2 in ba_list {
                    let _ = try_push_cycle(&[i1, i2]);
                }
            }
        }
    }

    // 3-hop & 4-hop bounded DFS (only keeps top candidates by marginal rate)
    let max_dfs_visits = 20_000usize;
    let mut visits = 0usize;
    for start in 0..n {
        if visits >= max_dfs_visits {
            break;
        }
        for &e1 in &adj[start] {
            let n1 = edges[e1].dst;
            if n1 == start {
                continue;
            }
            for &e2 in &adj[n1] {
                visits += 1;
                if visits >= max_dfs_visits {
                    break;
                }
                let n2 = edges[e2].dst;
                if n2 == start || n2 == n1 {
                    continue;
                }
                // Check 3-hop closing edge n2 -> start
                if let Some(back3) = pair_edges.get(&(n2, start)) {
                    for &e3 in back3 {
                        let _ = try_push_cycle(&[e1, e2, e3]);
                    }
                }
                // Check 4-hop extension n2 -> n3 -> start
                if max_hops >= 4 && edges[e1].effective_rate * edges[e2].effective_rate > 0.5 {
                    for &e3 in &adj[n2] {
                        let n3 = edges[e3].dst;
                        if n3 == start || n3 == n1 || n3 == n2 {
                            continue;
                        }
                        if let Some(back4) = pair_edges.get(&(n3, start)) {
                            for &e4 in back4 {
                                let _ = try_push_cycle(&[e1, e2, e3, e4]);
                            }
                        }
                        // Check 5-hop & 6-hop extensions with budget guard
                        if max_hops >= 5 && visits < max_dfs_visits {
                            for &e4 in &adj[n3] {
                                visits += 1;
                                if visits >= max_dfs_visits {
                                    break;
                                }
                                let n4 = edges[e4].dst;
                                if n4 == start || n4 == n1 || n4 == n2 || n4 == n3 {
                                    continue;
                                }
                                if let Some(back5) = pair_edges.get(&(n4, start)) {
                                    for &e5 in back5 {
                                        let _ = try_push_cycle(&[e1, e2, e3, e4, e5]);
                                    }
                                }
                                if max_hops >= 6 && visits < max_dfs_visits {
                                    for &e5 in &adj[n4] {
                                        visits += 1;
                                        if visits >= max_dfs_visits {
                                            break;
                                        }
                                        let n5 = edges[e5].dst;
                                        if n5 == start
                                            || n5 == n1
                                            || n5 == n2
                                            || n5 == n3
                                            || n5 == n4
                                        {
                                            continue;
                                        }
                                        if let Some(back6) = pair_edges.get(&(n5, start)) {
                                            for &e6 in back6 {
                                                let _ = try_push_cycle(&[e1, e2, e3, e4, e5, e6]);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Rank realistic executable spreads ahead of extreme/stale API outliers,
    // and prefer shorter hop counts (2-hop / 3-hop) so atomic cycles are not
    // crowded out by implausible 4-hop+ marginal spreads.
    let spread_bucket = |bps: f64| -> u8 {
        if bps <= 500.0 {
            0
        } else if bps <= 1_500.0 {
            1
        } else {
            2
        }
    };
    found.sort_by(|a, b| {
        spread_bucket(a.net_spread_bps)
            .cmp(&spread_bucket(b.net_spread_bps))
            .then_with(|| a.hop_count.cmp(&b.hop_count))
            .then_with(|| {
                b.net_spread_bps
                    .partial_cmp(&a.net_spread_bps)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    found.truncate(max_cycles);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spfa_detects_profitable_3_hop_triangular_cycle() {
        let mints = vec!["SOL".to_string(), "USDC".to_string(), "HYPE".to_string()];
        let edges = vec![
            GraphEdge {
                src: 0,
                dst: 1,
                weight: -(60.0f64).ln(),
                pool_address: "p1".to_string(),
                pool_name: "SOL-USDC".to_string(),
                effective_rate: 60.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 1,
                dst: 2,
                weight: -(1.0f64 / 59.0).ln(),
                pool_address: "p2".to_string(),
                pool_name: "HYPE-USDC".to_string(),
                effective_rate: 1.0 / 59.0,
                fee_bps: 4.0,
            },
            GraphEdge {
                src: 2,
                dst: 0,
                weight: -(1.0f64).ln(),
                pool_address: "p3".to_string(),
                pool_name: "HYPE-SOL".to_string(),
                effective_rate: 1.0,
                fee_bps: 4.0,
            },
        ];
        let cycles = detect_negative_cycles(&mints, &edges, 5);
        assert!(!cycles.is_empty());
        assert_eq!(cycles[0].hop_count, 3);
        assert!(cycles[0].is_marginal_candidate_only);
        assert!(cycles[0].cumulative_rate_after_fees > 1.01);
        assert!(cycles[0].net_spread_bps > 100.0);
    }

    #[test]
    fn spfa_detects_4_hop_cycle_and_preserves_direction_canonicalization() {
        let mints = vec![
            "SOL".to_string(),
            "USDC".to_string(),
            "HYPE".to_string(),
            "JUP".to_string(),
        ];
        let edges = vec![
            GraphEdge {
                src: 0,
                dst: 1,
                weight: -(100.0f64).ln(),
                pool_address: "p1".to_string(),
                pool_name: "SOL-USDC".to_string(),
                effective_rate: 100.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 1,
                dst: 2,
                weight: -(1.0f64 / 50.0).ln(),
                pool_address: "p2".to_string(),
                pool_name: "USDC-HYPE".to_string(),
                effective_rate: 1.0 / 50.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 2,
                dst: 3,
                weight: -(2.0f64).ln(),
                pool_address: "p3".to_string(),
                pool_name: "HYPE-JUP".to_string(),
                effective_rate: 2.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 3,
                dst: 0,
                weight: -(0.255f64).ln(),
                pool_address: "p4".to_string(),
                pool_name: "JUP-SOL".to_string(),
                effective_rate: 0.255,
                fee_bps: 1.0,
            },
        ];
        let cycles = detect_negative_cycles(&mints, &edges, 5);
        assert!(cycles.iter().any(|c| c.hop_count == 4));
        let k_fwd = canonical_directed_cycle_key(
            &["A".into(), "B".into(), "A".into()],
            &["p1".into(), "p2".into()],
        );
        let k_rot = canonical_directed_cycle_key(
            &["B".into(), "A".into(), "B".into()],
            &["p2".into(), "p1".into()],
        );
        let k_rev = canonical_directed_cycle_key(
            &["A".into(), "B".into(), "A".into()],
            &["p2".into(), "p1".into()],
        );
        assert_eq!(k_fwd, k_rot);
        assert_ne!(k_fwd, k_rev);
    }

    #[test]
    fn spfa_ignores_unprofitable_cycle() {
        let mints = vec!["A".to_string(), "B".to_string()];
        let edges = vec![
            GraphEdge {
                src: 0,
                dst: 1,
                weight: -(0.99f64).ln(),
                pool_address: "p1".to_string(),
                pool_name: "A-B".to_string(),
                effective_rate: 0.99,
                fee_bps: 100.0,
            },
            GraphEdge {
                src: 1,
                dst: 0,
                weight: -(0.99f64).ln(),
                pool_address: "p2".to_string(),
                pool_name: "B-A".to_string(),
                effective_rate: 0.99,
                fee_bps: 100.0,
            },
        ];
        let cycles = detect_negative_cycles(&mints, &edges, 5);
        assert!(cycles.is_empty());
    }

    #[test]
    fn rotate_cycle_to_preferred_mint_preserves_order() {
        let tokens = vec!["HYPE".into(), "SOL".into(), "USDC".into(), "HYPE".into()];
        let pools = vec!["p_hs".into(), "p_su".into(), "p_uh".into()];
        let (rt, rp) = rotate_cycle_to_preferred_mint(&tokens, &pools, &["SOL", "USDC"]);
        assert_eq!(rt, vec!["SOL", "USDC", "HYPE", "SOL"]);
        assert_eq!(rp, vec!["p_su", "p_uh", "p_hs"]);
    }

    #[test]
    fn tarjan_scc_prunes_dead_end_nodes_and_keeps_cycle_nodes() {
        let edges = vec![
            GraphEdge {
                src: 0,
                dst: 1,
                weight: 0.0,
                pool_address: "p01".into(),
                pool_name: "".into(),
                effective_rate: 1.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 1,
                dst: 0,
                weight: 0.0,
                pool_address: "p10".into(),
                pool_name: "".into(),
                effective_rate: 1.0,
                fee_bps: 1.0,
            },
            GraphEdge {
                src: 1,
                dst: 2,
                weight: 0.0,
                pool_address: "p12".into(),
                pool_name: "".into(),
                effective_rate: 1.0,
                fee_bps: 1.0,
            }, // dead end!
            GraphEdge {
                src: 3,
                dst: 0,
                weight: 0.0,
                pool_address: "p30".into(),
                pool_name: "".into(),
                effective_rate: 1.0,
                fee_bps: 1.0,
            }, // source only!
        ];
        let mask = compute_cyclic_scc_mask(4, &edges);
        assert_eq!(mask, vec![true, true, false, false]);
    }

    #[test]
    fn candidate_registry_counters_are_mutually_exclusive_and_reconcile() {
        let mut reg = CandidateRegistry {
            total_discovered: 6,
            ..Default::default()
        };
        reg.evaluated_count += 2;
        reg.non_atomic_evaluated_warnings += 1; // informational, NOT a terminal rejection!
        reg.record_exclusion("non_atomic");
        reg.record_exclusion("pool_unavailable_or_unsupported");
        reg.record_exclusion("stale_snapshot");
        reg.record_exclusion("insufficient_bin_liquidity");
        reg.liveness_dropped_pools += 3; // pool-level pre-filter: must NOT break reconciliation
        assert!(reg.is_reconciled());
        assert_eq!(reg.terminal_sum(), 6);
        assert_eq!(reg.liveness_dropped_pools, 3);
        assert_eq!(reg.evaluated_count, 2);
        assert_eq!(reg.rejected_non_atomic, 1);
        assert_eq!(reg.rejected_unsupported, 1);
        assert_eq!(reg.rejected_stale, 1);
        assert_eq!(reg.rejected_quote_failure, 1);
    }

    #[test]
    fn spfa_ranks_realistic_short_cycles_ahead_of_extreme_outliers() {
        let mints = vec![
            "SOL".to_string(),
            "USDC".to_string(),
            "AAA".to_string(),
            "BBB".to_string(),
        ];
        // Realistic 2-hop SOL <-> USDC cycle (~100 bps)
        // Implausible 4-hop cycle (~5000 bps)
        let edges = vec![
            GraphEdge {
                src: 0,
                dst: 1,
                weight: -(1.006_f64).ln(),
                pool_address: "P1".into(),
                pool_name: "SOL-USDC".into(),
                effective_rate: 1.006,
                fee_bps: 5.0,
            },
            GraphEdge {
                src: 1,
                dst: 0,
                weight: -(1.005_f64).ln(),
                pool_address: "P2".into(),
                pool_name: "USDC-SOL".into(),
                effective_rate: 1.005,
                fee_bps: 5.0,
            },
            GraphEdge {
                src: 0,
                dst: 2,
                weight: -(1.2_f64).ln(),
                pool_address: "P3".into(),
                pool_name: "SOL-AAA".into(),
                effective_rate: 1.2,
                fee_bps: 10.0,
            },
            GraphEdge {
                src: 2,
                dst: 3,
                weight: -(1.2_f64).ln(),
                pool_address: "P4".into(),
                pool_name: "AAA-BBB".into(),
                effective_rate: 1.2,
                fee_bps: 10.0,
            },
            GraphEdge {
                src: 3,
                dst: 1,
                weight: -(1.05_f64).ln(),
                pool_address: "P5".into(),
                pool_name: "BBB-USDC".into(),
                effective_rate: 1.05,
                fee_bps: 10.0,
            },
        ];
        let cycles = detect_negative_cycles_with_depth(&mints, &edges, 10, 4);
        assert!(!cycles.is_empty());
        assert_eq!(cycles[0].hop_count, 2, "realistic 2-hop must rank first");
    }
}

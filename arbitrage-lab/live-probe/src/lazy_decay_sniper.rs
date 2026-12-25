//! `LazyDecayClockSniper` — Exploits Meteora DLMM's lazy volatility fee decay.
//!
//! When a large swap spikes `volatility_accumulator`, reactive MEV bots reject the
//! cycle because `spread < base_fee + variable_fee`. Because DLMM decays volatility
//! lazily on the next on-chain interaction based on `Clock::unix_timestamp`, zero
//! account-write events fire when the fee drops. This module tracks candidate cycles
//! in a min-heap shadow watchlist keyed by `t_fire_ms`, invalidates them immediately
//! when any leg updates, and emits read-only `LAZY_DECAY_TRIGGER` telemetry events.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use arbitrage_lab::dlmm::LbPairParams;
use arbitrage_lab::math::{dlmm_total_fee_rate, DLMM_MAX_FEE_RATE};
use serde::Serialize;

pub const BASIS_POINT_MAX: u128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DecayWatchStage {
    FilterDecay,
    FullDecay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecayWatchCandidate {
    pub cycle_id: String,
    pub cycle_path: String,
    pub dlmm_pool: String,
    /// Every pool address in the cycle (all legs), so a live update to ANY leg
    /// can evict the candidate before its decay trigger fires.
    pub leg_pools: Vec<String>,
    pub t_detected: i64,
    pub t_trigger: i64,
    pub t_fire_ms: i64,
    pub stage: DecayWatchStage,
    pub fee_bps_now_milli: u64,
    pub fee_bps_at_trigger_milli: u64,
    pub projected_loan_lamports: u128,
    pub projected_gross_lamports: i128,
    pub projected_net_lamports: i128,
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LazyDecayTriggerEvent {
    pub event: &'static str,
    pub cycle_path: String,
    pub dlmm_pool: String,
    pub t_detected: i64,
    pub t_trigger: i64,
    pub stage: DecayWatchStage,
    pub fee_bps_now: f64,
    pub fee_bps_at_trigger: f64,
    pub projected_loan_wsol: f64,
    pub projected_gross_lamports: i128,
    pub projected_net_wsol: f64,
    pub survived_until_trigger: bool,
}

#[derive(Debug, Default)]
pub struct LazyDecayTelemetry {
    pub detected_count: usize,
    pub evicted_before_trigger_count: usize,
    pub survived_and_triggered_count: usize,
    pub events: Vec<LazyDecayTriggerEvent>,
}

/// Pure, non-mutating Meteora DLMM `update_references` + total fee rate at `target_unix_ts`.
/// Returns `(decayed_vol_ref, total_fee_rate_1e9)`.
pub fn dlmm_fee_rate_at_timestamp(
    params: &LbPairParams,
    target_unix_ts: i64,
) -> Result<(u128, u128), String> {
    let base_fee = params.base_fee_rate().map_err(|e| e.to_string())?;
    let elapsed = target_unix_ts.saturating_sub(params.last_update_timestamp);
    let decayed_vol_ref = if elapsed < i64::from(params.filter_period) {
        params.volatility_reference
    } else if elapsed < i64::from(params.decay_period) {
        params
            .volatility_accumulator
            .saturating_mul(params.reduction_factor)
            / BASIS_POINT_MAX
    } else {
        0
    };
    let dist = i64::from(params.index_reference).abs_diff(i64::from(params.active_id)) as u128;
    let vol_acc = decayed_vol_ref
        .saturating_add(dist.saturating_mul(BASIS_POINT_MAX))
        .min(params.max_volatility_accumulator);
    let total_rate = dlmm_total_fee_rate(
        base_fee,
        vol_acc,
        u128::from(params.bin_step_bps),
        params.variable_fee_control,
        DLMM_MAX_FEE_RATE,
    )
    .map_err(|e| e.to_string())?;
    Ok((decayed_vol_ref, total_rate))
}

/// Min-heap shadow watchlist deduplicated by `cycle_id`.
/// Uses lazy generation checks so updates/evictions stay O(log N) without rebuilding the heap.
#[derive(Debug, Default)]
pub struct ShadowWatchlist {
    heap: BinaryHeap<Reverse<(i64, u64, String)>>, // (t_fire_ms, generation, cycle_id)
    active: BTreeMap<String, DecayWatchCandidate>,
    next_gen: u64,
    pub telemetry: LazyDecayTelemetry,
}

impl ShadowWatchlist {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.active.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn enqueue(&mut self, mut cand: DecayWatchCandidate) {
        let is_new = !self.active.contains_key(&cand.cycle_id);
        self.next_gen = self.next_gen.wrapping_add(1);
        cand.generation = self.next_gen;
        let key = (cand.t_fire_ms, cand.generation, cand.cycle_id.clone());
        self.active.insert(cand.cycle_id.clone(), cand);
        self.heap.push(Reverse(key));
        if is_new {
            self.telemetry.detected_count += 1;
        }
    }

    /// Evict a watched cycle when a counter-venue update closes its spread before `t_trigger`.
    pub fn evict(&mut self, cycle_id: &str) -> bool {
        if self.active.remove(cycle_id).is_some() {
            self.telemetry.evicted_before_trigger_count += 1;
            true
        } else {
            false
        }
    }

    /// Evict every watched candidate touching any of `pool_addrs` (any leg).
    /// Returns how many candidates were evicted before their trigger.
    pub fn evict_pools(&mut self, pool_addrs: &[String]) -> usize {
        if pool_addrs.is_empty() || self.active.is_empty() {
            return 0;
        }
        let touched: std::collections::BTreeSet<&str> =
            pool_addrs.iter().map(String::as_str).collect();
        let ids: Vec<String> = self
            .active
            .values()
            .filter(|c| {
                touched.contains(c.dlmm_pool.as_str())
                    || c.leg_pools.iter().any(|p| touched.contains(p.as_str()))
            })
            .map(|c| c.cycle_id.clone())
            .collect();
        ids.iter().filter(|id| self.evict(id)).count()
    }

    /// Pop all due candidates where `t_fire_ms <= current_unix_ms`, verifying they were not evicted/superseded.
    pub fn pop_due(&mut self, current_unix_ms: i64) -> Vec<DecayWatchCandidate> {
        let mut due = Vec::new();
        loop {
            let is_due = self
                .heap
                .peek()
                .map(|Reverse((t_fire_ms, _, _))| *t_fire_ms <= current_unix_ms)
                .unwrap_or(false);
            if !is_due {
                break;
            }
            let Some(Reverse((_, g, id))) = self.heap.pop() else {
                break;
            };
            if let Some(cur) = self.active.get(&id) {
                if cur.generation == g {
                    if let Some(cand) = self.active.remove(&id) {
                        due.push(cand);
                    }
                }
            }
        }
        due
    }

    /// Record a trigger verification event (read-only simulation mode).
    pub fn record_trigger(&mut self, cand: &DecayWatchCandidate, survived_until_trigger: bool) {
        if survived_until_trigger {
            self.telemetry.survived_and_triggered_count += 1;
        } else {
            self.telemetry.evicted_before_trigger_count += 1;
        }
        self.telemetry.events.push(LazyDecayTriggerEvent {
            event: "LAZY_DECAY_TRIGGER",
            cycle_path: cand.cycle_path.clone(),
            dlmm_pool: cand.dlmm_pool.clone(),
            t_detected: cand.t_detected,
            t_trigger: cand.t_trigger,
            stage: cand.stage,
            fee_bps_now: cand.fee_bps_now_milli as f64 / 1_000.0,
            fee_bps_at_trigger: cand.fee_bps_at_trigger_milli as f64 / 1_000.0,
            projected_loan_wsol: cand.projected_loan_lamports as f64 / 1e9,
            projected_gross_lamports: cand.projected_gross_lamports,
            projected_net_wsol: cand.projected_net_lamports as f64 / 1e9,
            survived_until_trigger,
        });
    }
}

/// Evaluate whether a DLMM pool's fee decays enough at `t_filter` or `t_decay` to merit watchlisting.
/// Returns `Some((stage, t_trigger, fee_now_1e9, fee_at_trigger_1e9))` if fee drops by >= 1 bps.
/// Single-pool diagnostic; cycle-level DW-B scheduling lives in
/// `optimizer::find_decay_breakeven`.
#[allow(dead_code)]
pub fn find_earliest_fee_decay_window(
    params: &LbPairParams,
    now_ts: i64,
) -> Option<(DecayWatchStage, i64, u128, u128)> {
    if params.variable_fee_control == 0 || params.volatility_accumulator == 0 {
        return None;
    }
    let (_, fee_now) = dlmm_fee_rate_at_timestamp(params, now_ts).ok()?;
    let t_filter = params
        .last_update_timestamp
        .saturating_add(i64::from(params.filter_period));
    let t_decay = params
        .last_update_timestamp
        .saturating_add(i64::from(params.decay_period));
    let min_drop_1e9 = 100_000u128; // >= 1.0 bps fee drop

    if t_filter > now_ts {
        if let Ok((_, fee_f)) = dlmm_fee_rate_at_timestamp(params, t_filter) {
            if fee_now.saturating_sub(fee_f) >= min_drop_1e9 {
                return Some((DecayWatchStage::FilterDecay, t_filter, fee_now, fee_f));
            }
        }
    }
    if t_decay > now_ts {
        if let Ok((_, fee_d)) = dlmm_fee_rate_at_timestamp(params, t_decay) {
            if fee_now.saturating_sub(fee_d) >= min_drop_1e9 {
                return Some((DecayWatchStage::FullDecay, t_decay, fee_now, fee_d));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_params() -> LbPairParams {
        LbPairParams {
            active_id: 0,
            bin_step_bps: 10,
            base_factor: 1_000,
            base_fee_power_factor: 0,
            filter_period: 30,
            decay_period: 600,
            reduction_factor: 5_000, // 50% decay per filter step
            variable_fee_control: 40_000,
            max_volatility_accumulator: 350_000,
            volatility_accumulator: 200_000,
            volatility_reference: 150_000,
            index_reference: 0,
            last_update_timestamp: 1_000,
            protocol_share_bps: 1_000,
            has_referral: false,
            limit_order_mode: false,
            collect_fee_mode: 0,
        }
    }

    #[test]
    fn dlmm_fee_decay_matches_all_three_regimes() {
        let p = sample_params();
        // Regime 1: elapsed < filter_period (keep volatility_reference = 150_000)
        let (v1, f1) = dlmm_fee_rate_at_timestamp(&p, 1_010).expect("regime 1");
        assert_eq!(v1, 150_000);

        // Regime 2: filter_period <= elapsed < decay_period (200_000 * 5000 / 10_000 = 100_000)
        let (v2, f2) = dlmm_fee_rate_at_timestamp(&p, 1_050).expect("regime 2");
        assert_eq!(v2, 100_000);
        assert!(f2 < f1);

        // Regime 3: elapsed >= decay_period (resets to 0)
        let (v3, f3) = dlmm_fee_rate_at_timestamp(&p, 1_700).expect("regime 3");
        assert_eq!(v3, 0);
        assert!(f3 < f2);
        assert_eq!(f3, p.base_fee_rate().expect("base fee"));
    }

    #[test]
    fn shadow_watchlist_enqueues_evicts_and_fires_due_candidates() {
        let mut wl = ShadowWatchlist::new();
        let c1 = DecayWatchCandidate {
            cycle_id: "cyc_1".into(),
            cycle_path: "WSOL->TOKEN->WSOL".into(),
            dlmm_pool: "dlmm_a".into(),
            leg_pools: vec!["dlmm_a".into(), "damm_b".into()],
            t_detected: 1_000,
            t_trigger: 1_030,
            t_fire_ms: 1_029_500,
            stage: DecayWatchStage::FilterDecay,
            fee_bps_now_milli: 25_000,
            fee_bps_at_trigger_milli: 8_000,
            projected_loan_lamports: 100_000_000,
            projected_gross_lamports: 50_000,
            projected_net_lamports: 15_000,
            generation: 0,
        };
        let mut c2 = c1.clone();
        c2.cycle_id = "cyc_2".into();
        c2.t_fire_ms = 1_050_000;

        wl.enqueue(c1);
        wl.enqueue(c2);
        assert_eq!(wl.len(), 2);
        assert_eq!(wl.telemetry.detected_count, 2);

        // Evict cyc_2 before trigger (counter-leg moved)
        assert!(wl.evict("cyc_2"));
        assert_eq!(wl.len(), 1);
        assert_eq!(wl.telemetry.evicted_before_trigger_count, 1);

        // Not due yet
        assert!(wl.pop_due(1_029_000).is_empty());

        // Due at 1_029_500
        let due = wl.pop_due(1_029_500);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].cycle_id, "cyc_1");
        wl.record_trigger(&due[0], true);
        assert_eq!(wl.telemetry.survived_and_triggered_count, 1);
        assert_eq!(wl.telemetry.events.len(), 1);
    }

    #[test]
    fn evict_pools_evicts_on_any_leg_update() {
        let mut wl = ShadowWatchlist::new();
        let mut c = DecayWatchCandidate {
            cycle_id: "cyc_x".into(),
            cycle_path: "WSOL->T->WSOL".into(),
            dlmm_pool: "dlmm_a".into(),
            leg_pools: vec!["dlmm_a".into(), "pool_b".into(), "pool_c".into()],
            t_detected: 1_000,
            t_trigger: 1_600,
            t_fire_ms: 1_599_700,
            stage: DecayWatchStage::FullDecay,
            fee_bps_now_milli: 200_000,
            fee_bps_at_trigger_milli: 1_000,
            projected_loan_lamports: 10_000_000,
            projected_gross_lamports: 200_000,
            projected_net_lamports: 50_000,
            generation: 0,
        };
        wl.enqueue(c.clone());
        // Update to an unrelated pool: no eviction.
        assert_eq!(wl.evict_pools(&["unrelated".into()]), 0);
        assert_eq!(wl.len(), 1);
        // Update to the middle leg: candidate evicted before trigger.
        assert_eq!(wl.evict_pools(&["pool_b".into()]), 1);
        assert_eq!(wl.len(), 0);
        assert_eq!(wl.telemetry.evicted_before_trigger_count, 1);
        c.cycle_id = "cyc_y".into();
        wl.enqueue(c);
        // Update to the DLMM leg itself: also evicted.
        assert_eq!(wl.evict_pools(&["dlmm_a".into()]), 1);
        assert!(wl.is_empty());
    }
}

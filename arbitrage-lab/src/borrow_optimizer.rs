//! Adaptive borrow-size optimizer: maximize quoted **net** profit — or, when
//! execution terms are supplied, Executable Expected Value — over exact
//! integer quotes, with a hard, counted evaluation budget.
//!
//! Locked design (2026-12-24, see skill `adaptive-borrow-optimizer`):
//! - Quoted objective: `P_net(L) = Q(L) - L - flash(L) - fixed_external - ATA - jito(L)`
//!   in borrow-token raw units. Pool/transfer fees already embedded in `Q(L)`
//!   are never subtracted again.
//! - Executable objective (when `NetCostTerms::execution` is `Some`):
//!   `E[P](L) = p_s * P_net(L) - (1 - p_s) * C_f`, with `p_s` in bps and
//!   failure cost `C_f` in borrow raw units. Both must be explicit; unknown
//!   fails closed. The search maximizes the active objective and reports both.
//! - Admission gate: `profitable` requires the active objective to be > 0 and
//!   >= `BorrowBounds::required_net_profit_raw` (policy min + safety margin).
//! - Bounds: `hi = min(policy_cap, reserve_available, liquidity_max)`.
//!   Missing reserve fails closed; missing liquidity ceiling is probed by
//!   exponential + binary search on quote feasibility (budget-counted).
//! - Search: log-span-balanced coarse grid (floating point only for probe
//!   placement; all quote/PnL math is exact integer) -> caller-supplied
//!   liquidity-boundary candidates -> adaptive subdivision around local peaks
//!   for piecewise venues (DLMM bins / CLMM ticks / DAMM clamps).
//! - A narrowly gated two-leg proportional-CPMM path may use discrete
//!   golden-section refinement only when Jito/EV discontinuities are absent,
//!   followed by a +/-64 integer neighborhood. Jito/EV and piecewise venues
//!   retain multi-peak subdivision and a +/-4 incumbent neighborhood.
//! - Neither path proves a global optimum for an arbitrary integer/piecewise
//!   route. Completeness depends on discovered liquidity boundaries and the
//!   hard quote budget; validate bounded cases against exhaustive search.
//! - Every distinct quote evaluation is cached and counted; the budget
//!   (`OptimizerConfig::max_evaluations`, default 256) is a hard cap.

use std::collections::{BTreeMap, BTreeSet};

use crate::closed_form::ConstantProductLeg;
use crate::math::kamino_flash_loan_fee;

/// A route whose exact-quote output is expressed back in borrow-token units.
///
/// Implementations must return `None` (never a fabricated number) when the
/// input cannot be fully consumed within the quoted liquidity/state.
pub trait ExactRoute {
    /// Final borrow-token raw output for borrowing `amount_in_raw`.
    fn final_out(&self, amount_in_raw: u128) -> Option<u128>;
    /// Borrow sizes (in the same units as the route input) where the profit
    /// regime can change abruptly: DLMM bin exhaustion, CLMM tick crossing,
    /// DAMM sqrt-price clamp, etc. Evaluated as priority candidates.
    fn boundary_inputs(&self) -> Vec<u128> {
        Vec::new()
    }
    /// Optional analytical seeds for smooth route families (currently a
    /// two-leg constant-product cycle). These are hints only: each seed is
    /// evaluated by `final_out` and competes under the exact integer objective.
    /// The flash fee is supplied from the same live cost terms used by sizing.
    fn analytical_candidates(&self, _flash_fee_sf: u64, _lo_raw: u128, _hi_raw: u128) -> Vec<u128> {
        Vec::new()
    }
    /// Exposes a smooth constant-product leg to a two-hop parent route.
    /// Non-CPMM venues and non-proportional fee schedules return None.
    fn constant_product_leg(&self) -> Option<ConstantProductLeg> {
        None
    }
    /// Largest input the quoted liquidity can fully consume, if known
    /// analytically. `None` => the optimizer probes the ceiling.
    fn liquidity_max_in(&self) -> Option<u128> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowBounds {
    /// Smallest viable borrow (raw). `0` is invalid (dust collapse guard).
    pub lo_raw: u128,
    /// Hard policy cap on flash principal (raw), e.g.
    /// `Policy::max_flash_loan_principal_raw`.
    pub policy_cap_raw: u128,
    /// Live Kamino reserve available liquidity (raw). `None` = unknown =
    /// fail-closed (`MissingReserve`); never treated as "unlimited".
    pub reserve_available_raw: Option<u128>,
    /// Minimum acceptable objective value (borrow raw), typically
    /// `Policy::required_net_profit_raw()` (min profit + safety margin).
    /// `0` means "strictly positive is enough".
    pub required_net_profit_raw: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptimizerConfig {
    /// Hard cap on distinct route-quote evaluations. Default 256.
    pub max_evaluations: usize,
}

impl Default for OptimizerConfig {
    fn default() -> Self {
        Self {
            max_evaluations: 256,
        }
    }
}

/// Profit-share Jito tip terms expressed in borrow-token raw units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitoTerms {
    pub enabled: bool,
    /// Minimum tip floor (borrow raw). Tip is only charged when the
    /// pre-tip net profit exceeds this floor (mirrors live-probe rule).
    pub min_tip_borrow_raw: u128,
    /// Share of pre-tip profit paid as tip, in bps (<= 10_000).
    pub tip_share_bps: u128,
}

impl JitoTerms {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            min_tip_borrow_raw: 0,
            tip_share_bps: 0,
        }
    }
}

/// Executable expected-value terms. Both fields are explicit `Option`s:
/// `None` inside a present `ExecutionExpectation` means *unknown* and fails
/// closed. `success_probability_bps` is `p_s * 10_000` (0..=10_000);
/// `failure_cost_borrow_raw` is what a failed landing actually costs
/// (base + priority + ATA paid despite revert), in borrow raw units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionExpectation {
    pub success_probability_bps: Option<u128>,
    pub failure_cost_borrow_raw: Option<u128>,
}

/// Unified external cost terms. Every component must be explicit:
/// `None` means *unknown* and fails closed — it is never coerced to zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetCostTerms {
    /// Kamino KLend flash-loan fee scale factor (U68F60). `Some(0)` = free.
    pub flash_fee_sf: Option<u64>,
    /// Base network + priority (+ resource) fees already converted into
    /// borrow-token raw units from the same snapshot
    /// (`ExecutionCosts::in_quote_raw`). `Some(0)` = explicitly zero.
    pub fixed_external_borrow_raw: Option<u128>,
    /// Non-recoverable ATA expense in borrow raw units (PnL only). `Some(0)` = explicit zero expense;
    /// refundable ATA rent is tracked as funding/capital, never deducted as a trading cost.
    pub ata_borrow_raw: Option<u128>,
    pub jito: JitoTerms,
    /// `None` = quoted-net objective only (legacy). `Some` = maximize
    /// Executable Expected Value; any unknown field inside fails closed.
    pub execution: Option<ExecutionExpectation>,
}

impl NetCostTerms {
    fn unknown_component(&self) -> Option<&'static str> {
        if self.flash_fee_sf.is_none() {
            Some("flash_fee_sf")
        } else if self.fixed_external_borrow_raw.is_none() {
            Some("fixed_external_borrow_raw")
        } else if self.ata_borrow_raw.is_none() {
            Some("ata_borrow_raw")
        } else if self.jito.enabled && self.jito.tip_share_bps > 10_000 {
            Some("jito_tip_share_bps")
        } else if let Some(exec) = &self.execution {
            if exec.success_probability_bps.is_none()
                || exec.success_probability_bps.is_some_and(|p| p > 10_000)
            {
                Some("success_probability_bps")
            } else if exec.failure_cost_borrow_raw.is_none() {
                Some("failure_cost_borrow_raw")
            } else {
                None
            }
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowOptimization {
    pub best_loan_raw: u128,
    pub final_out_raw: u128,
    /// `final_out - best_loan` before any external costs (pool/transfer fees
    /// are already embedded in `final_out`).
    pub gross_raw: i128,
    pub flash_fee_raw: u128,
    pub fixed_external_borrow_raw: u128,
    pub ata_borrow_raw: u128,
    pub jito_tip_borrow_raw: u128,
    pub net_profit_raw: i128,
    /// Executable Expected Value at the chosen size; `None` in quoted mode.
    pub expected_net_raw: Option<i128>,
    pub success_probability_bps: Option<u128>,
    pub failure_cost_borrow_raw: Option<u128>,
    pub required_net_profit_raw: u128,
    /// True when quoted net alone clears the required-profit gate.
    pub quoted_net_profitable: bool,
    /// True when the *active objective* (expected if enabled, else quoted
    /// net) is > 0 and >= `required_net_profit_raw`.
    pub profitable: bool,
    pub lo_raw: u128,
    pub effective_hi_raw: u128,
    pub evaluations_used: usize,
    /// How many caller-supplied boundary candidates fell inside bounds and
    /// were evaluated (subject to budget).
    pub boundary_evaluated: usize,
    /// Objective delta at `best+delta` vs `best` (`delta = max(1, best/1000)`,
    /// objective = expected when enabled, else quoted net), computed only if
    /// the extra quote fits the remaining budget.
    pub marginal_net_delta: Option<i128>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum SizingOutcome {
    Optimal(BorrowOptimization),
    NoFeasibleQuote {
        evaluations_used: usize,
        effective_hi_raw: Option<u128>,
    },
    UnknownCost {
        component: &'static str,
    },
    InvalidBounds {
        reason: &'static str,
    },
    MissingReserve,
}

impl SizingOutcome {
    pub fn optimization(&self) -> Option<&BorrowOptimization> {
        match self {
            Self::Optimal(o) => Some(o),
            _ => None,
        }
    }
    pub fn is_profitable(&self) -> bool {
        self.optimization().is_some_and(|o| o.profitable)
    }
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    final_out_raw: u128,
    flash_fee_raw: u128,
    jito_raw: u128,
    net_raw: i128,
    /// Active objective: expected value when execution terms are enabled,
    /// otherwise quoted net.
    objective_raw: i128,
    expected_raw: Option<i128>,
}

fn floor_div_i128(num: i128, den: i128) -> i128 {
    let q = num / den;
    if (num % den != 0) && ((num < 0) != (den < 0)) {
        q - 1
    } else {
        q
    }
}

struct Searcher<'a> {
    route: &'a dyn ExactRoute,
    flash_fee_sf: u64,
    fixed_external: u128,
    ata: u128,
    jito: JitoTerms,
    execution: Option<(u128, u128)>, // (success_probability_bps, failure_cost_raw)
    budget: usize,
    evaluations: usize,
    feasible: BTreeMap<u128, Candidate>,
    infeasible: BTreeSet<u128>,
}

impl<'a> Searcher<'a> {
    /// Cached evaluation. Returns `None` when infeasible OR when the budget
    /// is exhausted (callers distinguish via `budget_exhausted()`).
    fn evaluate(&mut self, loan: u128) -> Option<Candidate> {
        if let Some(c) = self.feasible.get(&loan) {
            return Some(*c);
        }
        if self.infeasible.contains(&loan) {
            return None;
        }
        if self.evaluations >= self.budget {
            return None;
        }
        self.evaluations += 1;
        let cand = self.compute(loan);
        match cand {
            Some(c) => {
                self.feasible.insert(loan, c);
                Some(c)
            }
            None => {
                self.infeasible.insert(loan);
                None
            }
        }
    }

    fn budget_exhausted(&self) -> bool {
        self.evaluations >= self.budget
    }

    fn compute(&self, loan: u128) -> Option<Candidate> {
        if loan == 0 {
            return None;
        }
        let final_out = self.route.final_out(loan)?;
        if final_out == 0 {
            return None;
        }
        let flash_fee = kamino_flash_loan_fee(loan, self.flash_fee_sf).ok()?;
        let to_i = i128::try_from(loan).ok()?;
        let gross = i128::try_from(final_out).ok()? - to_i;
        let pre_tip = gross
            .checked_sub(i128::try_from(flash_fee).ok()?)?
            .checked_sub(i128::try_from(self.fixed_external).ok()?)?
            .checked_sub(i128::try_from(self.ata).ok()?)?;
        let jito_raw: u128 =
            if self.jito.enabled && pre_tip > i128::try_from(self.jito.min_tip_borrow_raw).ok()? {
                let share = (pre_tip as u128).checked_mul(self.jito.tip_share_bps)? / 10_000;
                share.max(self.jito.min_tip_borrow_raw)
            } else {
                0
            };
        let net = pre_tip.checked_sub(i128::try_from(jito_raw).ok()?)?;
        let expected = match self.execution {
            Some((p_bps, cf_raw)) => {
                let p = i128::try_from(p_bps).ok()?;
                let cf = i128::try_from(cf_raw).ok()?;
                let num = net
                    .checked_mul(p)?
                    .checked_sub((10_000i128.checked_sub(p)?).checked_mul(cf)?)?;
                Some(floor_div_i128(num, 10_000))
            }
            None => None,
        };
        Some(Candidate {
            final_out_raw: final_out,
            flash_fee_raw: flash_fee,
            jito_raw,
            net_raw: net,
            objective_raw: expected.unwrap_or(net),
            expected_raw: expected,
        })
    }

    fn best(&self) -> Option<(u128, Candidate)> {
        self.feasible
            .iter()
            .max_by(|a, b| {
                a.1.objective_raw
                    .cmp(&b.1.objective_raw)
                    .then(a.1.net_raw.cmp(&b.1.net_raw))
                    // Equal objective AND equal net: prefer the SMALLER loan
                    // (identical profit, less capital at risk / flash fee
                    // exposure). `max_by` therefore orders loan descending.
                    .then(b.0.cmp(a.0))
            })
            .map(|(k, v)| (*k, *v))
    }

    /// Feasible samples sorted by loan: `(loan, active_objective)`.
    fn samples(&self) -> Vec<(u128, i128)> {
        self.feasible
            .iter()
            .map(|(k, v)| (*k, v.objective_raw))
            .collect()
    }
}

/// Geometric midpoint. Floating point is used only to choose a probe location;
/// all route quotes, fees, and objective comparisons remain exact integers.
/// This form also avoids multiplication overflow for large u128 reserve bounds.
fn geo_mid(a: u128, b: u128) -> u128 {
    if b <= a.saturating_add(1) {
        return a;
    }
    let ratio = (b as f64) / (a as f64);
    let candidate = ((a as f64) * ratio.sqrt()) as u128;
    if candidate > a && candidate < b {
        candidate
    } else {
        a + (b - a) / 2
    }
}

/// Relative interval width. Coarse sampling must cover logarithmic scales
/// fairly: selecting the largest absolute gap repeatedly starves small
/// borrow sizes whenever the policy cap is many orders of magnitude larger.
fn relative_gap_score(a: u128, b: u128) -> f64 {
    if b <= a {
        return 0.0;
    }
    ((b - a) as f64 / a as f64).ln_1p()
}

/// Exact integer floor(value * numerator / denominator), without an
/// intermediate multiplication overflow.
fn mul_ratio_floor(value: u128, numerator: u128, denominator: u128) -> u128 {
    (value / denominator) * numerator + ((value % denominator) * numerator) / denominator
}

/// Discrete golden-section maximization for a bracketed unimodal objective.
/// Used only for the narrowly gated proportional-CPMM cycle path. Each probe
/// still calls the exact integer quote/cost objective; the floating ratio is
/// only a way to place integer probes. Piecewise venues never use this method.
fn golden_section_maximize(
    searcher: &mut Searcher<'_>,
    mut left: u128,
    mut right: u128,
    budget_reserve: usize,
) {
    const DEN: u128 = 1_000_000;
    const LEFT_NUM: u128 = 381_966;
    const RIGHT_NUM: u128 = 618_034;

    if right <= left.saturating_add(24) {
        return;
    }
    let span = right - left;
    let mut x1 = left + mul_ratio_floor(span, LEFT_NUM, DEN);
    let mut x2 = left + mul_ratio_floor(span, RIGHT_NUM, DEN);
    if x1 <= left || x1 >= x2 || x2 >= right {
        return;
    }
    let mut f1 = searcher
        .evaluate(x1)
        .map(|candidate| candidate.objective_raw)
        .unwrap_or(i128::MIN);
    let mut f2 = searcher
        .evaluate(x2)
        .map(|candidate| candidate.objective_raw)
        .unwrap_or(i128::MIN);

    while right.saturating_sub(left) > 24
        && searcher.evaluations.saturating_add(budget_reserve) < searcher.budget
    {
        let before = searcher.evaluations;
        if f1 < f2 {
            left = x1;
            x1 = x2;
            f1 = f2;
            let new_span = right - left;
            x2 = left + mul_ratio_floor(new_span, RIGHT_NUM, DEN);
            if x2 <= x1 || x2 >= right {
                break;
            }
            f2 = searcher
                .evaluate(x2)
                .map(|candidate| candidate.objective_raw)
                .unwrap_or(i128::MIN);
        } else {
            right = x2;
            x2 = x1;
            f2 = f1;
            let new_span = right - left;
            x1 = left + mul_ratio_floor(new_span, LEFT_NUM, DEN);
            if x1 <= left || x1 >= x2 {
                break;
            }
            f1 = searcher
                .evaluate(x1)
                .map(|candidate| candidate.objective_raw)
                .unwrap_or(i128::MIN);
        }
        if searcher.evaluations == before {
            break;
        }
    }
}

/// Probe the largest feasible input in `[lo, cap]` assuming feasibility is
/// monotone non-increasing above the first feasible point (standard for
/// exact-in AMM quotes). Returns `None` when nothing feasible was found
/// within budget. All probes are budget-counted evaluations.
fn probe_ceiling(s: &mut Searcher, lo: u128, cap: u128) -> Option<u128> {
    if s.evaluate(lo).is_some() {
        let (mut feas, mut infeas) = (lo, cap);
        if s.evaluate(cap).is_some() {
            return Some(cap);
        }
        while infeas > feas.saturating_add(1) && !s.budget_exhausted() {
            let mid = geo_mid(feas, infeas);
            let mid = if mid <= feas || mid >= infeas {
                feas + (infeas - feas) / 2
            } else {
                mid
            };
            if s.evaluate(mid).is_some() {
                feas = mid;
            } else {
                infeas = mid;
            }
        }
        return Some(feas);
    }
    // lo infeasible: exponential climb to the first feasible point.
    let mut prev = lo;
    let mut x = lo.saturating_mul(2).max(lo.saturating_add(1));
    while x <= cap && !s.budget_exhausted() {
        if s.evaluate(x).is_some() {
            // Binary-search the ceiling in [x, cap].
            let (mut feas, mut infeas) = (x, cap);
            if s.evaluate(cap).is_some() {
                return Some(cap);
            }
            while infeas > feas.saturating_add(1) && !s.budget_exhausted() {
                let mid = feas + (infeas - feas) / 2;
                if mid <= feas || mid >= infeas {
                    break;
                }
                if s.evaluate(mid).is_some() {
                    feas = mid;
                } else {
                    infeas = mid;
                }
            }
            return Some(feas);
        }
        prev = x;
        match x.checked_mul(2) {
            Some(n) if n > x => x = n,
            _ => break,
        }
    }
    let _ = prev;
    None
}

/// Peak brackets among feasible samples: for each local maximum (and the
/// global best), the bracket `[prev_sample, next_sample]` around it.
fn peak_brackets(samples: &[(u128, i128)], lo: u128, hi: u128) -> Vec<(u128, u128)> {
    let mut out: Vec<(u128, u128)> = Vec::new();
    if samples.is_empty() {
        return out;
    }
    let global_best = samples
        .iter()
        .enumerate()
        .max_by(|a, b| a.1 .1.cmp(&b.1 .1).then(a.0.cmp(&b.0)))
        .map(|(i, _)| i)
        .unwrap_or(0);
    for i in 0..samples.len() {
        let left_ok = i == 0 || samples[i].1 >= samples[i - 1].1;
        let right_ok = i + 1 == samples.len() || samples[i].1 >= samples[i + 1].1;
        if !(left_ok && right_ok) && i != global_best {
            continue;
        }
        let l = if i > 0 { samples[i - 1].0 } else { lo };
        let r = if i + 1 < samples.len() {
            samples[i + 1].0
        } else {
            hi
        };
        if r > l {
            out.push((l, r));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Optimize borrow size for `route` under `bounds` + `costs` + `config`.
///
/// Fail-closed outcomes (never a fabricated size): invalid bounds, missing
/// reserve, any unknown cost component, or no feasible quote within budget.
pub fn optimize_borrow(
    route: &dyn ExactRoute,
    bounds: &BorrowBounds,
    costs: &NetCostTerms,
    config: &OptimizerConfig,
) -> SizingOutcome {
    if config.max_evaluations == 0 {
        return SizingOutcome::InvalidBounds {
            reason: "max_evaluations must be > 0",
        };
    }
    if bounds.lo_raw == 0 {
        return SizingOutcome::InvalidBounds {
            reason: "lo_raw must be > 0 (viable floor, not dust)",
        };
    }
    if bounds.policy_cap_raw == 0 || bounds.lo_raw > bounds.policy_cap_raw {
        return SizingOutcome::InvalidBounds {
            reason: "lo_raw exceeds policy_cap_raw",
        };
    }
    let Some(reserve) = bounds.reserve_available_raw else {
        return SizingOutcome::MissingReserve;
    };
    if let Some(component) = costs.unknown_component() {
        return SizingOutcome::UnknownCost { component };
    }
    let cap = bounds.policy_cap_raw.min(reserve);
    if bounds.lo_raw > cap {
        return SizingOutcome::InvalidBounds {
            reason: "lo_raw exceeds min(policy_cap, reserve)",
        };
    }

    let mut searcher = Searcher {
        route,
        flash_fee_sf: costs.flash_fee_sf.unwrap_or(0),
        fixed_external: costs.fixed_external_borrow_raw.unwrap_or(0),
        ata: costs.ata_borrow_raw.unwrap_or(0),
        jito: costs.jito.clone(),
        execution: costs.execution.as_ref().map(|e| {
            (
                e.success_probability_bps.unwrap_or(0),
                e.failure_cost_borrow_raw.unwrap_or(0),
            )
        }),
        budget: config.max_evaluations,
        evaluations: 0,
        feasible: BTreeMap::new(),
        infeasible: BTreeSet::new(),
    };

    // Resolve the liquidity ceiling (probed only when not known).
    let hi: u128 = match route.liquidity_max_in() {
        Some(liq) => {
            let h = cap.min(liq);
            if h < bounds.lo_raw {
                return SizingOutcome::InvalidBounds {
                    reason: "liquidity_max_in below lo_raw",
                };
            }
            h
        }
        None => match probe_ceiling(&mut searcher, bounds.lo_raw, cap) {
            Some(h) => h,
            None => {
                return SizingOutcome::NoFeasibleQuote {
                    evaluations_used: searcher.evaluations,
                    effective_hi_raw: Some(cap),
                }
            }
        },
    };

    let budget = config.max_evaluations;
    let after_probe = searcher.evaluations;
    let analytical_candidates =
        route.analytical_candidates(searcher.flash_fee_sf, bounds.lo_raw, hi);
    // A two-leg proportional CPMM cycle has a smooth unimodal continuous
    // objective only when Jito min-tip activation and execution-EV transforms
    // are absent. Jito/EV retain multi-peak search.
    let analytical_fast_path =
        !analytical_candidates.is_empty() && !costs.jito.enabled && costs.execution.is_none();

    // Phase 1: endpoints + logarithmic-span coarse subdivision.
    searcher.evaluate(bounds.lo_raw);
    searcher.evaluate(hi);
    let remaining = budget.saturating_sub(searcher.evaluations);
    let coarse_allowance = if analytical_fast_path {
        remaining.min(24)
    } else {
        remaining / 2
    };
    let coarse_end = searcher.evaluations + coarse_allowance;
    // Breadth subdivision over the coarsest gaps first.
    while searcher.evaluations < coarse_end && !searcher.budget_exhausted() {
        let pts: Vec<u128> = searcher
            .feasible
            .keys()
            .copied()
            .chain(
                searcher
                    .infeasible
                    .iter()
                    .copied()
                    .filter(|x| *x >= bounds.lo_raw && *x <= hi),
            )
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut best_gap: Option<(f64, u128, u128)> = None; // (log span, a, b)
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b <= a.saturating_add(1) {
                continue;
            }
            let score = relative_gap_score(a, b);
            if best_gap.is_none_or(|(best_score, _, _)| score > best_score) {
                best_gap = Some((score, a, b));
            }
        }
        // Split the interval with the greatest multiplicative/logarithmic
        // span, not the greatest raw width. This prevents a large reserve cap
        // from consuming the quote budget near the upper endpoint only.
        let Some((_, a, b)) = best_gap else { break };
        let m = geo_mid(a, b);
        let m = if m <= a || m >= b { a + (b - a) / 2 } else { m };
        if m <= a || m >= b {
            break;
        }
        searcher.evaluate(m);
    }

    // Phase 2: analytical seeds for smooth route families. The continuous
    // stationary point can differ from the integer optimum because each
    // protocol leg rounds fees/output. Probe a logarithmic exact-quote stencil
    // around the seed, then let the normal peak refiner close the bracket.
    // These are candidate quotes only; no floating-point value enters PnL.
    let analytical_seeds: Vec<u128> = analytical_candidates
        .into_iter()
        .filter(|seed| *seed >= bounds.lo_raw && *seed <= hi)
        .collect();
    let mut analytical_points = Vec::new();
    let mut analytical_seen = BTreeSet::new();
    // Always evaluate each analytical seed before any stencil point. Keeping
    // a sorted set here silently prioritized the smallest loan sizes and
    // could exhaust the 24-quote allowance before reaching a large seed.
    for &seed in &analytical_seeds {
        if analytical_seen.insert(seed) {
            analytical_points.push(seed);
        }
    }
    for seed in analytical_seeds {
        for delta in [1u128, 2, 4, 8, 16, 32, 64, 128, 256, 512] {
            if let Some(left) = seed.checked_sub(delta) {
                if left >= bounds.lo_raw && analytical_seen.insert(left) {
                    analytical_points.push(left);
                }
            }
            if let Some(right) = seed.checked_add(delta) {
                if right <= hi && analytical_seen.insert(right) {
                    analytical_points.push(right);
                }
            }
        }
    }
    let analytical_allowance = searcher.budget.saturating_sub(searcher.evaluations).min(24);
    let mut analytical_evaluated = 0usize;
    for candidate in analytical_points {
        if searcher.feasible.contains_key(&candidate) || searcher.infeasible.contains(&candidate) {
            continue;
        }
        if analytical_evaluated >= analytical_allowance || searcher.budget_exhausted() {
            break;
        }
        searcher.evaluate(candidate);
        analytical_evaluated += 1;
    }

    // Phase 3: liquidity-boundary candidates (priority order, budget-aware).
    let boundary_budget = (budget.saturating_sub(searcher.evaluations)) / 4;
    let mut boundary_evaluated = 0usize;
    let mut seen: BTreeSet<u128> = BTreeSet::new();
    for cand in route.boundary_inputs() {
        if cand < bounds.lo_raw || cand > hi || !seen.insert(cand) {
            continue;
        }
        if boundary_evaluated >= boundary_budget && boundary_budget > 0 {
            break;
        }
        if searcher.feasible.contains_key(&cand) || searcher.infeasible.contains(&cand) {
            continue;
        }
        if searcher.budget_exhausted() {
            break;
        }
        searcher.evaluate(cand);
        boundary_evaluated += 1;
    }
    let _ = after_probe;

    // Phase 3: refine. A proportional two-leg CPMM cycle has a smooth
    // unimodal continuous profit curve, so use discrete golden-section
    // narrowing with exact integer quote evaluations. DLMM/CLMM/DAMM and any
    // EV/Jito objective retain multi-peak subdivision instead.
    let neighborhood_reserve = if budget > 24 { 9 } else { 0 };
    if analytical_fast_path {
        golden_section_maximize(&mut searcher, bounds.lo_raw, hi, neighborhood_reserve);
    } else {
        while searcher.evaluations + neighborhood_reserve < budget {
            let samples = searcher.samples();
            let brackets = peak_brackets(&samples, bounds.lo_raw, hi);
            // Refine the bracket with the largest LOGARITHMIC span first
            // (same rule as the coarse phase): with a reserve-scale cap,
            // absolute-width selection starves small/medium loan peaks —
            // typically the economically viable ones — behind one huge
            // upper bracket. Tie-break on absolute width.
            let target = brackets
                .iter()
                .filter(|(l, r)| r.saturating_sub(*l) > 4)
                .max_by(|a, b| {
                    relative_gap_score(a.0, a.1)
                        .partial_cmp(&relative_gap_score(b.0, b.1))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| (a.1 - a.0).cmp(&(b.1 - b.0)))
                })
                .copied();
            let Some((l, r)) = target else { break };
            let mid = l + (r - l) / 2;
            if mid <= l || mid >= r {
                break;
            }
            let before = searcher.evaluations;
            searcher.evaluate(mid);
            let gm = geo_mid(l, r);
            if gm != mid && gm > l && gm < r && searcher.evaluations + neighborhood_reserve < budget
            {
                searcher.evaluate(gm);
            }
            if searcher.evaluations == before {
                break;
            }
        }
    }

    // Phase 4: exact integer neighborhood. CPMM's continuous seed plus
    // golden bracket can still be displaced by ceil/floor fee discontinuities;
    // scan a wider local window while staying inside the hard quote budget.
    let final_radius = if analytical_fast_path { 64i128 } else { 4i128 };
    if let Some((best_x, _)) = searcher.best() {
        for d in -final_radius..=final_radius {
            if searcher.budget_exhausted() {
                break;
            }
            let Some(cand) = i128::try_from(best_x).ok().and_then(|x| x.checked_add(d)) else {
                continue;
            };
            if cand >= 1 && (cand as u128) >= bounds.lo_raw && (cand as u128) <= hi {
                searcher.evaluate(cand as u128);
            }
        }
    }

    let Some((best_x, best)) = searcher.best() else {
        return SizingOutcome::NoFeasibleQuote {
            evaluations_used: searcher.evaluations,
            effective_hi_raw: Some(hi),
        };
    };

    // Marginal-profit numerator at the incumbent, only within budget.
    let marginal = {
        let delta = (best_x / 1000).max(1);
        match best_x.checked_add(delta) {
            Some(probe_x) if probe_x <= hi => {
                let before = searcher.evaluations;
                match searcher.evaluate(probe_x) {
                    Some(c)
                        if searcher.evaluations > before
                            || searcher.feasible.contains_key(&probe_x) =>
                    {
                        Some(c.objective_raw - best.objective_raw)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    };

    let gross = i128::try_from(best.final_out_raw).unwrap_or(i128::MAX)
        - i128::try_from(best_x).unwrap_or(i128::MAX);
    SizingOutcome::Optimal(BorrowOptimization {
        best_loan_raw: best_x,
        final_out_raw: best.final_out_raw,
        gross_raw: gross,
        flash_fee_raw: best.flash_fee_raw,
        fixed_external_borrow_raw: searcher.fixed_external,
        ata_borrow_raw: searcher.ata,
        jito_tip_borrow_raw: best.jito_raw,
        net_profit_raw: best.net_raw,
        expected_net_raw: best.expected_raw,
        success_probability_bps: searcher.execution.map(|(p, _)| p),
        failure_cost_borrow_raw: searcher.execution.map(|(_, cf)| cf),
        required_net_profit_raw: bounds.required_net_profit_raw,
        quoted_net_profitable: best.net_raw > 0
            && u128::try_from(best.net_raw).is_ok_and(|n| n >= bounds.required_net_profit_raw),
        profitable: best.objective_raw > 0
            && u128::try_from(best.objective_raw)
                .is_ok_and(|n| n >= bounds.required_net_profit_raw),
        lo_raw: bounds.lo_raw,
        effective_hi_raw: hi,
        evaluations_used: searcher.evaluations,
        boundary_evaluated,
        marginal_net_delta: marginal,
    })
}

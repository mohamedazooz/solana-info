# Dynamic Borrow Optimizer (2026-12-24)

## Objective (locked)

`L* = argmax objective(L)` over exact integer quotes, in borrow-token
(WSOL) raw units, `L ∈ [lo, min(policy_cap, reserve_available, liquidity_max)]`.

- Quoted net: `P_net(L) = Q(L) − L − flash(L) − fixed_external − ATA − jito(L)`.
  Pool/transfer fees are inside `Q(L)` and never subtracted twice.
- Executable Expected Value (only when both terms explicit):
  `E[P](L) = p_s·P_net(L) − (1−p_s)·C_f`, floor-divided. Either term
  unknown/invalid → `UnknownCost` fail-closed; never coerced to 0.
- Admission: active objective > 0 AND ≥ `required_net_profit_raw`
  (policy min profit + safety margin), enforced in the pure optimizer
  and (after audit fixes) AND-ed into both live paths' authoritative
  `profitable` flags.
- Jito tip (quoted objective): charged only when pre-tip profit exceeds
  the min-tip floor; `tip = max(min_tip, share_bps·pre_tip/10000)`.
  Tip terms are caller configuration (CLI), not hardcoded protocol
  constants; landing-probability modeling for the *tx-build bid* is a
  separate uncalibrated heuristic (see PROFIT-ACCOUNTING-SPEC.md).

## Search (no smoothness assumption)

DLMM bin / CLMM tick discontinuities make the profit curve piecewise and
potentially multimodal, so ternary/golden search alone is unsound.
Implemented in `borrow_optimizer.rs::optimize_borrow` (line 479):

1. Ceiling resolution: analytic `liquidity_max_in` or budget-counted
   probe (monotone-feasibility assumption for exact-in walking quotes,
   documented in code).
2. Integer-geometric coarse subdivision (geometric midpoints via
   integer sqrt, no floats) over the widest gaps first.
3. Caller-supplied liquidity-boundary candidates (DLMM bin exhaustion,
   CLMM tick crossings, DAMM clamp grosses incl. T22 gross-up), budget-aware.
4. Adaptive subdivision around *every* local peak.
5. Exhaustive ±4 neighborhood of the incumbent.
6. Hard evaluation budget (default 256; every distinct quote counted,
   cached in feasible/infeasible maps). Budget-exhausted ≠ fabricated:
   incomplete search still returns the best *evaluated* feasible point
   with `evaluations_used` reported.

Validation: exhaustive-reference differential test
(`multi_hop_optimizer_matches_exhaustive_reference_at_later_leg_boundary`),
boundary-optimum test (`finds_global_optimum_at_liquidity_boundary_not_decoy_peak`),
EV-changes-optimum test, budget-cap test, fail-closed unknown-cost tests.

## Live wiring

- 2-leg (`optimize_route`, optimizer.rs:2778): `TwoLegRoute`
  delegates to `optimize_borrow`; chosen size re-evaluated by `evaluate_once` (line 2661)
  for the authoritative ledger. Audit fixes made the decompositions
  identical: external T22 fee inside `final_out`; recoverable ATA rent is excluded from PnL in both paths (`Some(0)` known-zero).
- Multi-hop (`verify_multi_hop_cycle`, optimizer.rs:1853): `LiveCycleRoute`
  subtracts external T22 in `final_out`; authoritative `eval_cycle`
  CostLedger remains the reported net; pure gate AND-ed into `profitable`.
- No arbitrary caps: `policy_cap_raw = u128::MAX` from live-probe; effective
  ceiling = min(reserve, reachable liquidity). Viability floor
  (`min_loan`, default 0.01 WSOL CLI) is a profitability gate only —
  probing searches below it to dust and reports the true reachable ceiling.

## Known limitations (honest)

- Tie-breaking on equal objective + equal net prefers the SMALLER loan in
  the pure searcher (`best()` ordering, fixed 2026-12-24: identical profit,
  less capital/flash exposure; regression test
  `equal_profit_tie_prefers_smaller_loan`).
- Boundary-candidate budget share is fixed (¼ of remaining after coarse
  phase); routes with very many boundaries may not evaluate all of them
  within budget — coarse+peak phases still cover the interval.
- `probe_ceiling` assumes feasibility is monotone non-increasing in size
  above the first feasible point (true for exact-in walking quotes;
  documented assumption in code).
- Marginal delta is reported only when budget remains for one extra quote.

## Part 2 addendum — new venue inputs (2026-12-24)

PumpSwap legs enter the same optimizer surfaces: smooth curve (ceiling
probed, no boundary candidates), fees inside quote output (sell:
output-side component fees; buy: aggregate-bps effective input), T22
terms required-or-reject at build (unresolved mint terms skip the pool).
Orca pure route exposes boundary grosses (tick-reach, fee/T22 grossed)
but is NOT connected to `optimize_route`/live eligibility. No optimizer
algorithm changes in Part 2; budget/objective/gates unchanged.

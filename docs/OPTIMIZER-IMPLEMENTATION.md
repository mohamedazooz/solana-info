# Optimizer Implementation (2026-12-24)

Engine: `arbitrage-lab/src/borrow_optimizer.rs::optimize_borrow` (716 lines,
zero dependencies, exact `u128`/`i128`). Live-probe `optimize_route` and
`verify_multi_hop_cycle` delegate sizing to it; the live authoritative
ledgers (`evaluate_once` / `eval_cycle`) re-evaluate the chosen size and own
the reported decomposition.

## Objective and admission

- Quoted: `P_net(L) = Q(L) − L − flash(L) − fixed_external − ATA − jito(L)`
  (pool/transfer fees embedded in `Q(L)` never subtracted again).
  Recoverable ATA rent is excluded from PnL (`ata_borrow_raw = Some(0)`
  known-zero in live paths; builder funding tracked separately).
- Executable EV (only when `NetCostTerms.execution = Some` with BOTH
  `success_probability_bps` and `failure_cost_borrow_raw` explicit):
  `E[P] = floor((p·P_net − (10⁴−p)·C_f)/10⁴)`. Unknown/invalid → `UnknownCost`.
- `profitable` ⇔ active objective `> 0` AND `>= required_net_profit_raw`
  (`Policy::required_net_profit_raw` = min profit + safety margin).
- No global-optimality claim: result is best evaluated point under a hard
  budget; exhaustive-reference tests measure when it equals the true optimum.

## Bounds (no fixed MAX_BORROW without evidence)

`hi = min(policy_cap_raw, reserve_available_raw, liquidity_max)`
- `reserve_available_raw = None` → `MissingReserve` (fail-closed).
- `liquidity_max_in()` per route: DAMM clamp gross, CLMM last-tick gross,
  multi-hop min over legs mapped through prefix inverses; DLMM cycle /
  constant-product → probed ceiling (budget-counted exponential + binary
  search; monotone-feasibility assumption for exact-in walking quotes,
  documented in code).
- Tx-side limits (4096 B, 64 inline accounts, CU config, fetched bin/tick
  coverage) bind at build/compose time in live-probe, not in pure sizing.

## Search phases (all integer, no floats)

1. Ceiling resolution (above), endpoints evaluated.
2. Coarse subdivision: widest-gap splitting with geometric midpoints
   (`geo_mid` via integer sqrt; arithmetic fallback on overflow). Budget:
   half of remaining evaluations.
3. Liquidity-boundary candidates (`ExactRoute::boundary_inputs()`):
   DLMM bin-exhaustion cumulatives, CLMM tick crossings, DAMM clamp gross —
   priority-evaluated, budget-aware (¼ of remaining after coarse).
4. Multi-region refinement: every local peak bracket (plus global best)
   subdivided (arithmetic + geometric midpoints) until width ≤ 4 or budget
   (minus ±4 neighborhood reserve) exhausted. Preserves alternative peaks.
5. Exhaustive ±4 integer neighborhood of incumbent.
6. Marginal delta probe at `best + max(1, best/1000)` only if budget remains.

Stopping: hard `max_evaluations` budget (default 256, every distinct quote
cached/counted), bracket width ≤ 4, or no uncached midpoint remains.
`evaluations_used` and `boundary_evaluated` are always reported.

### Fix applied this pass: tie-breaking

`Searcher::best()` previously ordered equal (objective, net) by LARGER loan
(`.then(a.0.cmp(b.0))` under `max_by`). Changed to prefer the SMALLER loan
(identical profit, less capital/flash exposure):
`.then(b.0.cmp(a.0))`. Regression test:
`equal_profit_tie_prefers_smaller_loan` (flat route, net=100 everywhere →
best = lo). `docs/DYNAMIC-BORROW-OPTIMIZER.md` limitation bullet corrected.

## Performance characteristics (measured, release)

- Snapshot decoded once; routes hold `&BTreeMap`/owned state by reference;
  `Searcher` cache dedups every quote. Zero RPC in sizing.
- DLMM cycle fixture: 140 adaptive evaluations in ~1.6 ms (≈11 µs/eval,
  `examples/borrow_benchmark.rs` run 2026-12-24).
- Parallel evaluation: NOT implemented (deliberate, documented). The budget
  caps work at 256 quotes (~ms scale), phases are sequential by design
  (widest-gap / peak brackets depend on prior samples), and
  `ExactRoute` is not `Send + Sync`-bounded — parallel batches would require
  a trait-bound change plus a phase restructure for a bounded <2 ms gain on
  measured fixtures. Revisit if live evaluations-per-route grows by orders
  of magnitude. This is the one Phase-6 item consciously deferred.

## Fail-closed matrix (all tested)

| Condition | Outcome |
|---|---|
| Unknown flash/fixed/ATA component, bad Jito share, unknown EV term | `UnknownCost{component}` |
| Missing Kamino reserve | `MissingReserve` |
| lo=0, lo>cap, cap=0, budget=0, liquidity<lo | `InvalidBounds{reason}` |
| No feasible quote in budget (incl. Kamino disabled sf=`u64::MAX`) | `NoFeasibleQuote{evaluations_used, effective_hi}` |
| Missing bin/tick beyond fetched coverage | per-quote `None` (infeasible point), never fabricated output |

## Verification (exact commands, 2026-12-24)

```text
# arbitrage-lab/
cargo test            -> 86 passed; 0 failed (baseline 73 at session start
                         + 7 new benchmark + 5 new liquidity + 1 added by
                         concurrent session during the pass)
cargo clippy --all-targets -- -D warnings -> clean
cargo run --release --example borrow_benchmark -- benchmarks
                      -> writes benchmarks/borrow-optimization-2026-12-24.{json,csv}

# arbitrage-lab/live-probe/
cargo test            -> 103 passed; 0 failed
cargo build           -> ok
```

Baseline at session start (same tree, before this pass): pure 73 passed;
live-probe did not compile due to concurrent-session PumpSwap WIP (see
`BORROW-OPTIMIZATION-RESEARCH.md` §2). No existing test was deleted or
weakened; two new test files added (`arbitrage_borrow_benchmark.rs` ×7,
`arbitrage_liquidity.rs` ×5).

## Interfaces preserved

`optimize_borrow`, `ExactRoute`, `BorrowBounds`, `NetCostTerms`,
`SizingOutcome`, `BorrowOptimization` fields unchanged (additive-only new
module `liquidity`). Live-probe compiles against them unmodified.
`optimize.rs::maximize_integer/optimize_cycle` retained as legacy baseline.

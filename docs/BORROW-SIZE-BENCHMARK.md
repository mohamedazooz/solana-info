# Borrow-Size Benchmark (2026-12-24)

Reproducible harness: `arbitrage-lab/examples/borrow_benchmark.rs`
(zero deps). Raw data: `arbitrage-lab/benchmarks/borrow-optimization-2026-12-24.{json,csv}`.

```text
cd arbitrage-lab
cargo run --release --example borrow_benchmark -- benchmarks
```

Method: identical route fixture + snapshot for all strategies; counted
evaluations via an `AtomicUsize` wrapper; single-run wall times (release,
indicative only — evaluation counts are the deterministic metric).
Objective for every strategy: `net(L)=Q(L)−L−flash(L)` with example Kamino
sf = 0.1% U68F60 (the `math.rs` test vector; live sizing reads the reserve's
own rate), fixed external = ATA PnL = explicit 0 to isolate search quality.
Strategies: `fixed_grid` = legacy `maximize_integer` (128 linear grid +
ternary in top-2 brackets); `adaptive` = `optimize_borrow` (budget 256);
`exhaustive` = step-1 scan where range ≤200k, else dense 5000-point grid
(labelled `grid_exhaustive_5000` — NOT ground truth).

## Results (verbatim from 2026-12-24 release runs)

| Route | Exhaustive best (loan / net) | Fixed grid | Adaptive | Exhaustive-found % (adaptive) |
|---|---|---|---|---|
| synthetic_two_peak (multimodal; decoy peak 2000, spike at boundary 7777) | 7777 / 2492 (step-1, 20,000 evals) | 7809 / 984, 308 evals | **7777 / 2492, 238 evals** | 100% |
| dlmm_to_dlmm_cycle (mispriced bins, range-capped) | 4000 / 2570 (step-1, 4,000) | 4000 / 2570, 290 evals | 4000 / 2570, 140 evals | 100% |
| dlmm_cycle_gap_missing_bin (bin −1 absent) | 1500 / 967 (step-1, 4,000) | 1500 / 967, 214 evals | 1500 / 967, 139 evals | 100% |
| cpmm_to_cpmm_cycle (leg2 skewed 15%, trade fee 0.25%) | 34348 / 2403 (step-1, 199,001) | 34269 / 2402, 331 evals | 34439 / 2402, 256 evals | 99.96% (−1 raw, flat peak) |
| damm_v2_b_to_a_near_clamp (single leg, control) | 13744 / −15 (grid-5000) | none (never >0 filter), 385 evals | 86 / −2, 255 evals | n/a (negative nets; % suppressed) |
| raydium_clmm_multi_tick (single leg, control) | 36694 / −38 (grid-5000) | none, 395 evals | 12 / −2, 255 evals | n/a (negative nets; % suppressed) |

## Deltas vs fixed grid

- Synthetic multimodal: adaptive net **+153.3%** vs fixed grid
  ((2492−984)/984), with **−22.7% evaluations** (238 vs 308). Fixed grid's
  ternary refinement converges to the wide decoy peak's shoulder (7809)
  and structurally cannot find the 1-raw-wide boundary spike; adaptive
  finds it via boundary candidates + multi-peak subdivision.
- DLMM cycle: equal net (both find the range-edge optimum at hi=4000 —
  the fixture's optimum is at the bound, so this case proves eval
  efficiency, not peak-finding): adaptive **−51.7% evaluations** (140 vs 290).
- DLMM gap: equal net, adaptive −35% evaluations; both respect the missing
  bin (loans needing bin −1 are infeasible; fee-exact exhaustion at 1501,
  first infeasible 1502 — see `arbitrage_borrow_benchmark.rs`).
- CPMM cycle: both 99.96% of exhaustive (off by 1 raw unit on a flat peak);
  adaptive 256 evals (at budget cap) vs fixed 331 (unbounded ternary).
- Single-leg DAMM/CLMM controls: a single fair pool has no positive cycle,
  so nets are ≤0 by construction. Fixed grid returns `None` (its
  strictly-positive filter); adaptive returns the least-bad dust size
  (−2 raw). The dense grid "exhaustive" is WORSE (−15/−38) because its
  first points already incur spread+fee — evidence that grid resolution,
  not search intelligence, dominates at coarse steps. These rows measure
  argmax tracking only; they are not profit routes.

Times (single release run, ms): adaptive 1.1–3.2 ms/route vs fixed
0.04–5.0 ms — on trivial synthetic routes fixed-grid wall time is lower
(searcher BTreeMap overhead dominates µs quotes); on DLMM walks adaptive
was faster despite fewer evals in most runs. Report times as indicative;
evaluation counts are exact and reproducible.

## Failure modes exercised

| Case | Result |
|---|---|
| Kamino disabled (`flashLoanFeeSf = u64::MAX`) | `NoFeasibleQuote{evaluations_used:12}` — fail-closed, no fabricated size |
| Overflow loan `u128::MAX` | `final_out = None` on DLMM cycle, synthetic, DAMM (never wraps) |
| Missing DLMM bin mid-walk | Loans beyond fee-exact active-bin exhaustion infeasible; best capped at 1500 |
| DAMM one-past-clamp | `final_out(max+1) = None` (amount_left) |
| CLMM beyond fetched ticks | `None` unless `complete=true` asserted (integration tests) |
| Unknown cost component / missing reserve | `UnknownCost` / `MissingReserve` (existing tests) |

Not exercised here (require live snapshot): slot mismatch mid-search,
dynamic-fee change mid-search, liquidity change between snapshots — the
design answer is structural (single immutable snapshot per comparison set;
mixed slot rejected; requote after refresh), covered by live-probe snapshot
consistency tests, not by this offline harness.

## Interpretation guardrails

- Quoted net ≠ executable proof ≠ realized profit. These fixtures are
  synthetic snapshots; no mainnet profit is claimed.
- Adaptive = exhaustive on every step-1 case measured (within 1 raw unit
  on the CPMM flat peak). That is evidence on these fixtures, not a
  global-optimality proof for arbitrary routes.

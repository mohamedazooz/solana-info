# Implementation Changelog — audit fixes (2026-12-24)

All changes are in the uncommitted working tree on branch
`feat/arbitrage-lab-and-knowledge-updates` (pre-existing user WIP
preserved; nothing committed/pushed by this audit). One concurrent
session was also editing `live-probe/src/main.rs`/`optimizer.rs` during
the audit; its DLMM liquidity-profile wiring is included in the final
green state and credited where noted.

## Pure crate (`arbitrage-lab/`)

1. `src/venues.rs` — DAMM v2 B→A clamp bound: two-step ceil /2^128
   (`clamp_net_needed`); `boundary_gross` applies T22 input-fee gross-up
   (`t22_gross_up_amount`) after pool-fee gross-up; CLMM
   `clmm_limit_order_in_for_out` inverse pricing corrected (divide for
   zero_for_one, multiply for one_for_zero); dynamic-fee tail beyond last
   fetched tick now walks spacing boundaries (`final_out_dynamic`);
   `DlmmCycleRoute` doc corrected (orientation swap claim removed).
2. `src/ledger.rs` — `lamports_to_quote` checked multiply (overflow ⇒
   unknown `None`, never panic/wrap); `explicit_total_raw` saturating sum.
3. `tests/arbitrage_math.rs` — lamports overflow regression test.
4. `tests/arbitrage_borrow_optimizer.rs` — DAMM B→A bound + T22 gross-up
   test; CLMM limit-order inverse at prices 0.25/4.0 test.

## Live probe (`arbitrage-lab/live-probe/`)

5. `src/optimizer.rs` — `evaluate_once` charges ATA rent + external T22
   (parity with multi-hop ledger); `TwoLegRoute` objective includes
   external T22; quoted-mode authoritative net re-gated in
   `optimize_route`; multi-hop `profitable` ANDs pure required/EV gate;
   `fee_unit_mint` DLMM branch follows `fee_on_input_for`;
   `ATA_RENT_EXEMPT_LAMPORTS = 2_039_280` constant; failure-branch
   network costs `u128::MAX`→`0`; liquidity-profile coverage/capacity
   fixes (round 2); new regression tests (×4). Concurrent-session WIP
   items annotated where still unused at audit time.
6. `src/decode.rs` — DAMM B→A bound /2^128 two-step; mint TLV truncated
   header fail-closed; Kamino reserve guards (decimals ≤18, WSOL reserve
   must use classic SPL token program) + `SPL_TOKEN_PROGRAM` const;
   regression tests (×2).
7. `src/rpc.rs` — `getEpoch`→`getEpochInfo` + `result.epoch` parsing
   (`parse_epoch_info_response`) + test.
8. `src/raydium.rs` — `clmm_effective_volatility` returns 0 beyond decay
   period (reference reset); test expectation updated.
9. `src/main.rs` — simulation gate includes `--simulate-fixed`; fixed-route
   load failure refuses substitution (fail-closed); fetched fixed pools
   replace stale `live_pools` copies; tx-build pool lookup consults
   `pool_cache` (`find_route_pool`, 6 sites); snapshot consistency expanded
   to `required_accounts()` (initial loop + `fresh_requote_cycle`); ATA rent
   charged at all FeeInputs sites (2-leg ×2 rent, per-cycle exact count,
   WS generic × max_hops); WS phase-2 reload of invalidated pools with
   dependency re-registration + stale-verification invalidation; DB persist
   registers simulated multi-hop evaluation exactly once; live CLMM maker
   capacity zeroed (unverified side semantics, fail-closed).

## Formatting

`cargo fmt` applied to both crates (live-probe main.rs had 4 pre-existing
unformatted hunks; formatting only, no semantic change).

## Not changed

- No transaction signing/broadcast code added anywhere.
- No new dependencies. No generated knowledge trees edited.
- No commits, pushes, merges, resets, or cleanups; untracked user paths
  (`workspace .tar.gz`, `archive-workspace/`, `data/`, `arbitrage-lab/db/`)
  untouched.


## Continuation — DLMM bitmap coverage and verification (2026-12-24)

10. `live-probe/src/main.rs` — the initial warm-up path now derives each pool's BitmapExtension PDA, fetches extensions from the selected RPC, and accepts extension state only when the returned context slot exactly matches the LbPair snapshot slot. Decoded populated extension indexes are merged into the pool's populated BinArray index set before directional BinArray selection. Accepted extension account bytes are recorded in `MarketSnapshot`.
11. `live-probe/src/main.rs` — BitmapExtension accounts are included in the WebSocket watch/dependency index. Pair or extension updates during warm-up invalidate that pool's warm-up state so old BinArrays are not paired with newer pair/bitmap state.
12. `live-probe/src/optimizer.rs` — extension requirement is checked only for populated BinArrays reachable in the actual swap direction; X→Y walks toward lower bin-array indexes, Y→X toward higher indexes. Quote inputs were grouped in `DlmmQuoteState` to keep the live quote interface explicit.
13. `live-probe/src/ws_stream.rs` — removed the unused non-dynamic batched-stream wrapper; the live phase-2 caller uses the dynamic subscription interface.

Continuation verification: pure tests 71/71; live-probe tests 111/111; both Clippy suites pass with `-D warnings`; both format checks pass; live-probe release build passes; `git diff --check` passes. This remains read-only and does not establish a simulation-proven profitable route.

## Follow-up — multi-hop admission correctness (2026-12-24)

14. `arbitrage-lab/live-probe/src/optimizer.rs` — multi-hop profitability now enforces `FeeInputs.required_net_profit_raw` in addition to positive net, complete ledger, and minimum viable loan. An unrepresentable `u128` policy threshold fails closed instead of overflowing or being ignored.
15. `arbitrage-lab/live-probe/src/optimizer.rs` — corrected the success note from `VERIFIED POSITIVE ON-CHAIN` to `LOCALLY QUOTED POSITIVE ... (on-chain state, unsimulated, read-only)`, so a local quote is not misrepresented as a landed or simulated transaction.
16. Added a regression assertion proving a positive multi-hop quote is rejected when its net does not meet the configured minimum-profit threshold.

Verification for this follow-up: focused regression test passed; full live-probe suite 91/91 passed; `cargo clippy --all-targets -- -D warnings` passed. Core suite baseline 71/71 and core Clippy passed before this live-probe-only follow-up. No signing, broadcasting, or Mainnet submission was performed.

## Follow-up — exclude recoverable ATA rent from PnL (2026-12-24)

17. `arbitrage-lab/live-probe/src/optimizer.rs` — removed ATA rent from the mandatory `CostLedger`; the pure optimizer passes `ata_borrow_raw: Some(0)` to mark the recoverable rent as a known zero PnL expense (rather than an unknown cost). Removed the ATA rent input from `FeeInputs` entirely so no route constructor can accidentally deduct it from quoted net profit.
18. `arbitrage-lab/live-probe/src/main.rs` — removed worst-case/per-cycle ATA rent deductions from two-leg, generic multi-hop, exact-cycle, and fixed-route evaluations. ATA creation instructions remain a transaction-building concern; rent is not classified as a consumed trading fee in PnL.
19. Fixed an existing partial-move compile error in the BitmapExtension liveness check by borrowing the account owner/data while decoding; this was required to build the current source for the requested remeasurement.

Verification before live remeasurement: `cargo fmt -- --check` passed; `cargo test --all-targets` passed (91/91); `cargo clippy --all-targets -- -D warnings` passed; `cargo build --release` passed. No signing, broadcasting, or live submission.

20. First post-change measurement exposed that `None` means an unknown ATA cost and is rejected fail-closed by `NetCostTerms::validate`; corrected it to `Some(0)`, whose documented semantics are explicitly zero. The first measurement is retained as an invalid-input diagnostic, not a profit result. The corrected read-only Mainnet measurement completed: best two-leg net quote `-340,502` lamports (`-0.000340502 SOL`), with `network_costs_in_borrow_raw=6,000`, flash fee `100`, and ATA deduction `0`. No route was profitable; snapshot spread remained non-atomic (3 slots > 0), and diagnostic simulation of the losing route failed at Kamino repayment with insufficient funds. Full results: `docs/mainnet-scan-2026-12-24-1723-ata-excluded.md`.
21. Final verification after the `Some(0)` correction: pure crate tests 71/71, live-probe tests 91/91, both Clippy suites with `-D warnings`, both format checks, release build, and `git diff --check` passed. The read-only remeasurement found best two-leg net `-340,502` lamports; no profitable route. Full measurement: `docs/mainnet-scan-2026-12-24-1723-ata-excluded.md`.

## Follow-up — DLMM sparse-bin quoting and route-atomic refresh (2026-12-24)

22. `arbitrage-lab/live-probe/src/main.rs` — added a final route-scoped `getMultipleAccounts` refresh for LbPair, BitmapExtension, and selected BinArrays. Final LbPair/extension data are re-decoded from that response; final BinArray bytes replace warm-up bytes; MarketSnapshot records are advanced only after a same-slot, complete response.
23. `arbitrage-lab/live-probe/src/main.rs` — corrected BinArray dependency tracking so only returned, correctly owned, successfully decoded accounts enter `bin_array_addresses`. Added per-array diagnostics for null accounts, owner mismatches, decode errors, and loaded counts. Extension discovery is fetched alongside LbPair rather than in a separate slot-racing request.
24. `arbitrage-lab/live-probe/src/optimizer.rs` — added bitmap-aware sparse limit-order quoting. Bitmap-proven empty arrays may be represented by zero-liquidity bins; a bitmap-populated but missing array, incomplete extension coverage, or remaining input beyond fetched directional coverage is rejected. Added regression tests for sparse gaps and missing populated arrays, plus transfer-fee rounding/cap coverage.
25. Added the same final atomic refresh to the reusable fresh-pool path. The bounded runtime confirmed the primary cycle path; the fresh-pool atomic branch compiled and passed tests but did not emit an acceptance log in this particular run.

Verification: core 71/71, live-probe 95/95, both Clippy suites with `-D warnings`, both fmt checks, release build, and `git diff --check` passed. Latest read-only run produced two complete route snapshots at slot 485454941; both candidates failed directional liquidity and neither was profitable. No transaction was built, signed, or broadcast. Detailed report: `docs/LIVE-READONLY-DLMM-ATOMIC-2026-12-24.md`.

## Follow-up — route-bounded DLMM snapshots (2026-12-24)

22. `arbitrage-lab/live-probe/src/main.rs` — replaced the fixed 64-BinArray-per-direction route fetch with `dlmm_route_array_budget`, which keeps pool accounts, DLMM BitmapExtensions, and selected BinArrays within one 100-account RPC response. Added a same-slot final snapshot for DLMM and DAMM v2 pool accounts, unchanged pool/extension checks, active-BinArray validation, and fail-closed withholding of DLMM pools when the final atomic snapshot is not accepted.
23. Candidate admission now treats the broad discovery snapshot as a prefilter: a positive quote with a non-atomic global snapshot is re-fetched and re-quoted from the route-specific snapshot; only the fresh quote can be eligible. The global liveness bitmap gate was not loosened.

Verification: Live Probe 100/100 tests and Clippy `-D warnings` passed; core crate 86/86 tests and Clippy `-D warnings` passed; Live Probe release build passed. Full scope and remaining venue-specific atomic-snapshot limitations: `docs/DLMM-ATOMIC-SNAPSHOT-REMEDIATION-2026-12-24.md`. Post-change Mainnet remeasurement remained in progress at report time; no signing or broadcast.

## Follow-up — liquidity depth + borrow-size benchmark (2026-12-24, this pass)

26. `arbitrage-lab/src/borrow_optimizer.rs` — equal (objective, net) ties now prefer the SMALLER loan (was larger); regression test `equal_profit_tie_prefers_smaller_loan`.
27. `arbitrage-lab/src/liquidity.rs` (new, exported in `lib.rs`) — directional depth curves: `dlmm_depth_curve` (per-bin capacity/fee/cumulative exhaustion, gap-stop), `damm_depth`, `clmm_depth_curve`, `cpmm_net_reserves`, `constant_product_depth_points`. Tests: `tests/arbitrage_liquidity.rs` (×5).
28. `arbitrage-lab/examples/borrow_benchmark.rs` (new) + `tests/arbitrage_borrow_benchmark.rs` (×7) — FixedGrid vs Adaptive vs Exhaustive harness; raw data in `arbitrage-lab/benchmarks/borrow-optimization-2026-12-24.{json,csv}`. Adaptive matched step-1 exhaustive on synthetic multimodal (+153% net vs fixed grid), DLMM cycle and gap cases; CPMM cycle within 1 raw unit.
29. Docs: `BORROW-OPTIMIZATION-RESEARCH.md`, `LIQUIDITY-DEPTH-ANALYSIS.md`, `OPTIMIZER-IMPLEMENTATION.md`, `BORROW-SIZE-BENCHMARK.md`, `EXECUTION-SIMULATION-RESULTS.md`; DYNAMIC-BORROW-OPTIMIZER tie-break limitation corrected.

Verification (this pass): pure `cargo test` 86/86 + clippy `-D warnings` clean; live-probe `cargo test` 103/103 (after concurrent-session PumpSwap WIP landed; at session start live-probe did not compile — see research doc §2); bounded live read-only run `--watch-secs 5 --simulate-positive` → `best_route: null`, no wire built, simulation correctly not attempted. No signing/broadcast; no SOLANA-HFT files touched.

## Part 2 (2026-12-24 continuation)

- `live-probe/src/ws_stream.rs`: dynamic subscription lifecycle —
  `SubscriptionTracker` (pending/active/failed state machine),
  `subscription_diff` (bounded, sorted), `SubscriptionRequests`,
  `stream_account_updates_batched_dynamic`; pending-confirmation expiry
  (10s) reported fail-closed via `failed`; summary counters
  (dynamic subscribe/unsubscribe/failed/active-end). Unit tests ×2.
- `live-probe/src/main.rs`: phase-2 closure consumes dynamic requests —
  desired-set diff (pool cache required accounts + Kamino reserve, ≤256
  new subs/flush), fail-closed invalidation of dependent pools/cycles on
  subscription failure (registry-adjusted), Kamino reserve added to
  initial subs; `--min-cu-fee-lamports` CLI threaded to all 4 FeeInputs
  sites (default 1000 unchanged).
- `arbitrage-lab/src/venues.rs`: CLMM limit-order inverse price variant
  aligned to program (round-up iff !swap_zero_for_one, same variant as
  forward); PumpSwap exact-in route (SDK buyQuoteInput/sellBaseInput
  formulas, per-component ceil fees on sell, aggregate-bps effective on
  buy, T22 in/out); Orca Whirlpool pure route with exact U256 delta
  divisions mirroring orca core `compute_swap` (specified-input).
- `live-probe/src/raydium.rs`: PumpSwap Pool/GlobalConfig/FeeConfig
  decoders + tier selection + PDA helpers; Orca Whirlpool/FixedTickArray
  decoders (pure slice, not wired live); CLMM effective-volatility decay
  reset already in Part 1.
- `live-probe/src/optimizer.rs`: PumpSwap LivePool variant (quote, fee
  unit = quote mint, required accounts incl. global/fee config,
  T22-supported); AMMv4 status/open-time swap gate; restored
  `fee_unit_mint` (concurrent refactor had inlined input mint — DLMM
  OnlyY/DAMM output-fee reporting corrected again) + tests.
- `live-probe/src/discovery.rs`: bounded PumpSwap program scan
  (getProgramAccounts, disc memcmp, dataSlice 0, cap 60 after soak perf
  finding).
- `live-probe/src/main.rs` (build): `build_pump_live_pools` (vaults +
  config/fee resolution + epoch T22 terms + snapshot recording when
  single-slot) wired at initial, uncached-hydration, and fresh-fetch
  sites; PumpSwap scan merged into initial snapshot target list.
- `live-probe/src/tx_builder.rs`: PumpSwap sell / buy_exact_quote_in
  encoders (discriminators verified vs Anchor derivation);
  `SwapLegSpec.pump_base_is_input` plumbing; builder dispatch.
- `live-probe/src/main.rs` (tx): PumpSwap make_pool_metas branch
  (23/21 accounts per IDL, PDAs derived, direction sentinel consumed at
  leg push).
- Tests added: pure PumpSwap vectors, Orca core-formula vectors incl.
  price-variant dust case, CLMM inverse program-variant case, PumpSwap
  decode offsets + tier selection, Orca decode offsets, AMMv4 gate ×7
  statuses, live PumpSwap quote, DLMM fee-unit (restored), WS tracker
  lifecycle + diff bounds.

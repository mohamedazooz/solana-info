# WSOL-Anchored Universal Arbitrage — Implementation Report
Date: 2026-12-24
Scope: `C:\Users\azoozz\Projects\solana-info\arbitrage-lab` only.

## Strategy contract

- Borrow asset: canonical WSOL from the Kamino WSOL reserve only.
- Every candidate route must start with WSOL and close back to WSOL.
- Intermediate mints are not allow-listed: any mint present in discovered supported pools can be a route node.
- Profit is measured only in WSOL raw units:
  `net = final_wsol_out - borrowed_wsol - flash_fee - network_costs - priority_fee - Jito_tip`.
- REST/API prices are discovery hints only. Profit eligibility requires exact on-chain quotes and a complete same-source, same-slot snapshot of all quote dependencies.
- This does not mean every Solana token/program is executable yet; inventory discovery is broader than exact-quote adapter coverage.

## Implemented in arbitrage-lab

1. **Meteora DAMM v2 discovery schema**
   - Parse `token_x.address` / `token_y.address` (with legacy-field fallbacks).
   - Parse `current_price` and `pool_config.base_fee_pct`.
   - Remove the arbitrary USD 5,000 pool-liquidity floor from broad inventory discovery; zero-liquidity and blacklisted pools are still excluded.
   - Keep bounded pagination to avoid unbounded API/RPC work.

2. **WSOL-only Kamino borrowing**
   - Removed the USDC Kamino reserve from the borrow path and report.
   - USDC remains a normal intermediate/route token, not a borrow asset.
   - The active reserve is checked against the canonical WSOL mint.

3. **Unified quote and accounting safety**
   - Reject zero-output hops; zero raw output is not a valid executable quote.
   - Do not convert a later-hop fee into WSOL by dividing raw amounts from unrelated mints. Later-hop swap fees are already reflected in exact quote output; only separately payable costs are deducted again.
   - Unknown intermediate-token decimals are represented as unknown, not silently treated as zero decimals.
   - Search for a quote-valid minimum loan amount by increasing the probe when a small raw amount rounds to zero or the flash fee consumes the entire probe.
   - The selected direct route must be net-profitable; negative routes are no longer returned as the best executable route.

4. **Atomic route snapshot dependencies**
   - A DLMM quote now carries its BinArray addresses as required snapshot accounts.
   - A Raydium CLMM quote carries its AMM config as a required snapshot account.
   - The route snapshot check includes pool state, DLMM BinArrays, CLMM config, and the Kamino WSOL reserve.
   - Profit eligibility is denied when the required accounts are incomplete, come from multiple sources, or have non-zero slot spread.
   - The Jito EV decision can use a profitable exact multi-hop route when no direct two-hop route is available.

5. **Build hygiene**
   - Fixed the lazy-decay heap peek/pop borrow conflict.
   - Test-only watchlist helpers are compiled only for tests.

## Validation

- `cargo test --all-targets`: 42 tests passed.
- `cargo clippy --all-targets -- -D warnings`: passed.
- `cargo build --release --bin live-probe --target-dir target\wsol-verify`: passed.
- A live mainnet **read-only** scan ran with `--max-hops 3`.
- No signer was enabled, no transaction was broadcast, and no Mainnet Live execution was attempted.

## Latest read-only scan

| Metric | Result |
|---|---:|
| Unique graph tokens | 9,902 |
| Directed graph edges | 25,008 |
| Meteora DAMM v2 pools | 5,000 |
| Raydium Standard/CPMM inventory entries | 2,558 |
| Raydium CLMM pools | 2,422 |
| Volatile multi-pool pairs | 384 |
| Negative-cycle candidates discovered | 40 |
| Multi-hop verification records | 27 |
| Snapshot checks complete | 19 |
| Snapshot checks incomplete | 8 |
| Profitable candidates | 0 |
| Best executable route | None |
| Unsigned transaction benchmark | Not produced |
| Dynamic Jito tip | 0 lamports |

Candidate registry terminal counts:
- 13 insufficient BinArray liquidity.
- 11 invalid/non-WSOL-closing routes.
- 14 negative spot-spread candidates.
- 2 unsupported pool routes.
- 0 profitable candidates.

The eight snapshot warnings consisted of four routes with a 49-slot spread and four routes whose required accounts came from two sources.

Kamino WSOL reserve observation:
- Available: 290,402.836549497 WSOL.
- Flash-loan fee: approximately 0.1 bps (0.001%).

Pipeline timing:
- Pool discovery: 46.729 s.
- Snapshot fetch: 1.093 s.
- Decode: 5.444 s.
- Optimization: 0.173 s.
- Total: 71.523 s.

## What the negative result means

The scan has **not demonstrated a profitable cycle**. It also has **not proved that no profitable cycle exists**.

Most candidates were rejected before a complete exact quote:
- Some cycles did not close to WSOL.
- Some had negative API spot spread.
- Some could not be quoted because the current on-chain BinArray coverage was insufficient or the pool/mint orientation did not match.
- Two routes used pool types without a complete exact-quote path.
- Eight routes did not have a complete atomic snapshot.

Therefore the previous REST/API positive spread must not be interpreted as profit. The decision remains exact on-chain output minus every modeled cost, in WSOL.

## Remaining engineering blockers

1. **Per-hop quote diagnostics:** the verifier still collapses some quote failures into a generic “insufficient BinArray liquidity or mismatched mint orientation” note. Preserve the exact failing hop, pool address, input/output mint, and adapter error.
2. **Adaptive DLMM BinArray coverage:** candidate discovery currently fetches a small active-bin window. Use the pair bitmap and quote-driven expansion to fetch enough populated arrays for the tested loan size, while preserving source/slot metadata.
3. **Route-atomic account fetch:** where pool state, BinArrays, and CLMM config are fetched in separate batches, use a per-route account batch (or a warmed WS account set) so all quote dependencies can be proven to share one source and slot.
4. **Exact adapter coverage:** complete and differential-test Raydium CPMM/Standard quote support. Do not let unsupported pool types enter a positive-profit decision.
5. **Token-2022:** decode mint extensions, transfer-fee schedules, and transfer-hook requirements before claiming support for Token-2022 mints. Until implemented, such mints must fail closed rather than be quoted as ordinary SPL tokens.
6. **Inventory reporting:** the current `discovered_dlmm=3` field describes the small direct warm-up set, not the entire DLMM inventory used in the graph. Add a separate total-DLMM-inventory count to the report.
7. **Transaction V1 validation:** after a route passes exact quotes and atomicity, verify account count, account metas, instruction ordering, WSOL repayment, and transaction-size limits before any simulation or submission.

## Safety boundary

This implementation remains a read-only research/probe workflow. Do not enable live submission based on discovery signals, API spreads, or a route that has not passed exact quote, complete atomic snapshot, full cost ledger, and Transaction V1 validation.

## Addendum (2026-12-24): zero-loan root cause fixed — blockers 1–2 resolved

Diagnosis of a live run that reported `optimal_loan=0 / gross=0 / net=0` with
`InsufficientLiquidity` for all 12 SPFA candidates (on-chain read-only scan +
code trace):

- **Not a Kamino/wallet/extension failure.** Kamino SOL reserve held
  `289,737 SOL` (`flashLoanFeeSf` = 0.1 bps); all candidate centers were inside
  the inline bitmap range and had no bitmap-extension account.
- **Phantom discovery:** SPFA edges were built from REST prices on pools that
  are empty on-chain. Of the 16 unique SPFA pools, 11 had zero populated bin
  arrays (inline bitmap empty, no extension) and 5 were one-sided
  (`amount_y = 0` in populated bins). Every cycle contained an empty or
  wrong-direction leg.
- **Terminal probe bug:** `verify_multi_hop_cycle` aborted on the first
  non-`zero output`/non-`fee` quote error by setting `min_loan = hi_cap + 1`,
  then burned 49 sweep evaluations above the liquidity cap
  (`search_evaluations = 50` = 1 + 49 for all 12), and hardcoded
  `loan/gross/net/max_reachable = 0` with the quote error discarded.

Implemented fixes (skill `meteora-flashloan-live-profit`, locked scope updated):

1. **Per-hop quote diagnostics (blocker 1, resolved):** every hop failure is
   wrapped as `hop {i} pool {addr} input_mint {mint}: {error}` and stored in
   `quote_error` on both `MultiHopVerification` and `RouteEvaluation`.
   `gross/net = 0` now unambiguously means "quote did not complete".
2. **Adaptive directional BinArray coverage (blocker 2, resolved):**
   `directional_bin_array_indices` fetches the contiguous window around the
   active array plus the nearest populated arrays in each swap direction the
   pool is actually used in (inline bitmap + always-probed
   `BinArrayBitmapExtension`), replacing "16 closest by absolute distance".
   The live quote walker jumps over bins absent from the fetched map to the
   next fetched bin in the swap direction (bitmap-style traversal) and fails
   with an explicit boundary-bin incomplete-liquidity error.
3. **Reachable-loan probing:** shared `probe_reachable` sizes up for
   small-size (zero-output/fee) errors and down (halving to a dust floor) for
   terminal liquidity errors, then binary-refines the ceiling. The true
   `max_reachable_loan_raw` is always reported; the `0.01 SOL` floor remains
   a profitability gate only.
4. **Liveness gate:** elite DLMM pools with zero populated arrays (inline +
   extension) are dropped before SPFA edge construction and counted in
   `CandidateRegistry.liveness_dropped_pools` (pool-level, outside candidate
   reconciliation). RPC/decode failures fail open.
5. **Unified net ledger, flash always:** both optimizer paths now use
   `net = (final_out − loan) − flash_fee − base_fee − cu_fee(mode) − dynamic_tip`,
   with the Kamino flash fee charged unconditionally (wallet inventory no
   longer selects a zero-fee source or extends the cap) and the Jito tip
   charged only as the dynamic profit share on profitable routes. The old
   `base + priority + tip_floor` double-count (`28,306` lamports) is gone;
   the Jito-mode network cost is `5,000 + 1,000 = 6,000` lamports.

Verification: `cargo test` in `live-probe` — 47 passed (3 new optimizer tests +
2 new main tests), 0 warnings (`cargo build --release`); offline
`arbitrage-lab` tests pass. Live read-only re-run (`EXIT=0`): liveness gate
dropped **24** empty DLMM pools; graph shrank 35 tokens/80 edges → 16/32;
SPFA candidates 12 → 3 (1 invalid WSOL-anchored route, 2 directional
liquidity failures with propagated `quote_error` at 15 evaluations each —
no above-cap burn); warmup SOL/USDC routes quote to reachable ceilings of
`358.6 / 504.3 SOL` with unified net (e.g. `1 SOL` loan: gross `-693,496`,
flash `10,000`, network `6,000`, tip `0` ⇒ net `-709,496` lamports) — still
no profitable cycle, now with an honest reason attached to every rejection.

## Addendum 2 (2026-12-24): DW-B Decay-Window Backrun + DAMM quote scaling fix

Online research (Firecrawl + Solana MCP + local captures; websearch tool
returned HTTP 402) and the documented record — Helius Solana MEV Report
(Jito data: 90.4M successful arbitrages/yr, avg profit $1.58, total
$142.8M), arXiv:2410.10797 on time-advantaged arbitrage, and the DLMM fee
regimes in `02-METEORA/dlmm-formulas.md:86-109` — identify the one-shot
REST-scan architecture itself as the blocker: opportunities are slot-scale
events, while the probe spent 55–90s discovering and priced phantom cycles
from stale REST prices on dead pools, with the variable fee (not the spot
spread) rejecting every quoted cycle at execution time.

**DW-B (Decay-Window Backrun) implemented** in `live-probe` (skill
`meteora-flashloan-live-profit`, locked defaults: Kamino flash always, Jito
dynamic-tip EV, 0.01 SOL viability floor, shadow telemetry only):

- Two-phase watch: phase 1 (≤3s, confirmed) seeds overlay state and initial
  exact verifications; phase 2 (rest of `--watch-secs`, `processed`) streams
  in 500ms batches (`stream_account_updates_batched`) — any leg update
  evicts scheduled decay candidates (`ShadowWatchlist::evict_pools` over all
  cycle legs), dependency-index-affected cycles reprice incrementally, and
  both immediate in-memory profits and due decay triggers require a fresh
  single-source slot-consistent requote before replacing the recorded
  verification (registry counters adjusted; audit trail in
  `stream_requotes` + `ws_stream_summary_phase2`).
- Scheduling (`optimizer::find_decay_breakeven`): only quoted cycles with
  gross > 0, net ≤ 0, a variable-fee-bearing DLMM leg, a ≥1bp fee drop at
  the boundary, and projected trigger net ≥
  `max(min_jito_tip, 2× fixed costs)` are scheduled. DLMM fee-in-time is a
  3-level step function of on-chain params, so only the
  `last_update+filter_period` / `+decay_period` boundaries are evaluated;
  bins are held unchanged for the projection and discharged by the fresh
  requote at trigger time. Unit-tested end-to-end (net ≤ 0 now, profitable
  at `t_filter`).

**Load-bearing bug found by live verification and fixed:** the DAMM v2
exact-in quote treated the stored sqrt price as Q64.64 (`/2^64` shifts),
while DAMM stores it raw (IDL field order + `damm-v2-formulas.md:142-143`:
`A0 = L/√P`, `B0 = L·√P/2^128`). Live symptom: constant saturated output
(`4,197,699,198,092` lamports for every input size, `sp−next_sp` quantized
to 1) — 11× the pool's real 366 SOL vault — and a false "profitable" route.
Rewritten with the raw-S identities (`S' = L·S/(L+net·S)`;
`out_b = L·(S−S')/2^128`; `S' = S + net·2^128/L`;
`out_a = L·(S'−S)/(S·S')`), U256-safe helpers, and a regression test at the
real pool's scale (monotonic, vault-bounded outputs both directions). The
liveness gate also gained multi-endpoint failover after a 429 on the single
selected RPC silently fail-opened it back to phantom cycles in one live run.

Verification: `cargo test` 72 passed; release build warning-free; three
live shadow runs (`EXIT=0`): gate dropped 23–24 empty pools; graph shrank
to 16–19 tokens; registry reconciled every run; phase-2 streaming confirmed
52–220 subscriptions with hundreds of account updates and zero stream
errors; DAMM routes now quote sane monotonic losses. No decay trigger fired
live in these windows (no quoted-but-subcost cycle with a decaying variable
fee occurred — every surviving cycle was empty/wrong-direction liquidity),
so DW-B scheduling is unit-proven but not yet live-triggered; the funnel
telemetry (`lazy_decay_detected/evicted/triggered`, `stream_requotes`) is
the instrument to measure it over longer shadow windows. Still no
profitable cycle is claimed anywhere: every rejection now carries its
exact hop/pool/boundary reason.

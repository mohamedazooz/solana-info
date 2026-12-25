# Test Results — arbitrage-lab (2026-12-24)

## Latest verification after ATA PnL correction

| Check | Command | Result |
|---|---|---|
| Pure crate tests | `cargo test --all-targets` from `arbitrage-lab/` | PASS — 71 passed, 0 failed |
| Live-probe tests | `cargo test --all-targets` from `arbitrage-lab/live-probe/` | PASS — 91 passed, 0 failed |
| Pure crate Clippy | `cargo clippy --all-targets -- -D warnings` from `arbitrage-lab/` | PASS — 0 warnings |
| Live-probe Clippy | `cargo clippy --all-targets -- -D warnings` from `arbitrage-lab/live-probe/` | PASS — 0 warnings |
| Formatting | `cargo fmt -- --check` in both crates | PASS |
| Release build | `cargo build --release` from `arbitrage-lab/live-probe/` | PASS |
| Whitespace validation | `git diff --check` | PASS; Git emitted LF/CRLF normalization warnings only |

## Mainnet read-only remeasurement

Command: `target/release/live-probe.exe --simulate-positive --simulate-anyway --watch-secs 5`.

- Mode: `READ_ONLY_LIVE_PROBE_NO_BROADCAST`; no signing or broadcast.
- Pipeline: 167,697.95 ms; discovery: 130,726.36 ms; optimizer: 295.84 ms.
- Best DLMM → DAMM v2 quote: loan `0.010000004 SOL`, gross `-334,402` lamports, Kamino fee `100`, network costs `6,000`, ATA deduction `0`, net `-340,502` lamports (`-0.000340502 SOL`).
- Reverse DAMM v2 → DLMM: net `-376,707` lamports (`-0.000376707 SOL`).
- `profitable_count=0`; `best_route=null`.
- Snapshot synchronization was false (3-slot spread; configured maximum 0). The SPFA route lacked 7 required accounts and was rejected fail-closed.
- An unsigned diagnostic simulation of the losing two-leg route failed at Kamino flash repayment with Tokenkeg `insufficient funds`; this was not a profitable-route simulation. No funds moved.

Full measurement and raw logs: `mainnet-scan-2026-12-24-1723-ata-excluded.md` and `arbitrage-lab/live-probe/runtime-readonly.20261224-ata-zero-known.{stdout,stderr}.log`.

## Fail-closed diagnostic before the final correction

The first post-change attempt passed `ata_borrow_raw: None`. The optimizer treats `None` as an unknown cost component and correctly rejected both directions before search (`search_evaluations=0`). This run is not a profit measurement. The final implementation passes `Some(0)` to represent a known zero PnL expense and the successful measurement above uses that binary.

## Devnet execution

NOT ATTEMPTED by design. This repo remains read-only and has no devnet signer or funded payer configuration. No signing capability was added.

## Interpretation

The ATA deduction is removed, but the best quoted route remains negative even before fixed fees (`gross_profit_raw=-334,402`). The current scan does not prove a profitable or execution-ready route: snapshot synchronization is incomplete, the multi-hop route is missing required accounts, and the diagnostic simulation of the losing route failed at repayment. Payer SOL affordability for any missing ATA remains a separate execution precondition, not a PnL deduction.

## Continuation — DLMM directional and atomic-snapshot verification (2026-12-24)

- Core crate: 71 passed; live-probe: 95 passed.
- Both Clippy suites passed with `-D warnings`; both fmt checks passed; release build and `git diff --check` passed.
- Read-only runtime produced two route-specific snapshots, both complete from one provider at slot 485454941 (slot spread 0; no missing required accounts).
- Both candidates were rejected by exact directional DLMM liquidity checks: first route left 8,531,475,608 raw input after one bin; second left 615,492 raw input after zero bins. Optimal loan, gross, and net profit were zero for both; no profitable route was found.
- The global MarketSnapshot still contains unrelated warm-up accounts with a wider slot spread; route-specific snapshot checks are the relevant atomicity gate for the two evaluated cycles.
- No transaction build, signing, broadcast, or Devnet execution occurred.

Detailed report: `LIVE-READONLY-DLMM-ATOMIC-2026-12-24.md`.


## Follow-up — route-bounded DLMM snapshot remediation (2026-12-24)

- Live Probe: 100/100 tests passed; Clippy -D warnings passed; 
ustfmt --check src/main.rs src/optimizer.rs passed; release build passed.
- Core crate: 86/86 tests passed; Clippy -D warnings passed.
- A live Mainnet remeasurement was running at report time; results are not included here until captured. No signing or broadcast.
- Details: DLMM-ATOMIC-SNAPSHOT-REMEDIATION-2026-12-24.md.

Runtime caveat: two concurrent read-only probe processes remained active at final inspection; their output was not captured and working sets were approximately 1.43 GB and 579 MB and continued growing at the last check. No additional probe was started. A fresh Mainnet route-acceptance result is still pending; inspect watch-mode memory growth before continuous operation.

## Part 2 (2026-12-24 continuation) — baseline re-verification + soak

Baseline re-verified before Part 2 work: fmt clean both crates, clippy
`-D warnings` clean both, tests pure 71 / live 109 (Part 1 numbers held;
concurrent session edits observed throughout, tree green at each check).

Final Part 2 gates (observed): pure **86 passed** (7 lib + 35 borrow/venues
incl. PumpSwap + Orca pure tests + 11 dlmm + 9 engine + 5 optimize + 8 math
+ 4 + 7 snapshot), live-probe **103 passed** (dynamic-subscription tracker
×2, fee-unit restored, PumpSwap live quote, AMMv4 gate, PumpSwap decode,
Orca decode; concurrent session simultaneously removed/added other tests —
live count moved 109 → 95 → 100 → 101 → 103 during the session, all green
at each observation). fmt + clippy `-D warnings` clean both crates finally.

### Bounded soak (Part 2, exact parameters)

- Command: `cargo run -- --simulate-positive --watch-secs 30` (one run,
  ~606s wall). Discovery remains the dominant stage.
- Funnel (observed JSON): `candidate_registry.profitable_count=0`,
  `evaluated_count=0`, `exclusion_reasons={insufficient_bin_liquidity: 2}`,
  `rejected_quote_failure=2`, all other rejection buckets 0;
  `routes_evaluated=2`, `spfa_onchain_verification=2` (both rejected
  insufficient directional DLMM liquidity, verbatim quote_error in log);
  `route_snapshot_checks=2`; `best_route=null`;
  `tx_v1_build_benchmark=null`.
- Snapshot: pools slot 485462322, bin-arrays 485462346, **spread 24**
  (synchronized=false vs max_allowed=0; eligibility correctly withheld).
- Kamino reserve (live): available 286,094.522319002 SOL, fee_sf
  11529215046068 (~0.1 bps) — WSOL reserve gate passed.
- WS phase 2 (dynamic subscriptions live): subscribed 949, confirmed 937,
  account_updates 17 (6 unique), **dynamic_unsubscribe_requests=12,
  dynamic_subscribe_requests=0, failed_subscriptions=0**,
  active_end=937, listen 27,890ms, error null. Phase 1: 303/303 confirmed.
  Zero-subscribe is consistent with no reload introducing new accounts
  this run; unsubscribe path exercised and clean.
- Lazy decay: detected/evicted/triggered = 0/0/0.
- Stderr verbatim: `simulate-positive: no profitable route with a built wire; simulation gate inactive`
  — no wire built, no simulation attempted, nothing fabricated.
- Timings (measured this run): total 588,822ms; pool_discovery 121,027ms;
  **snapshot_fetch 406,248ms** (regression vs Part 1's ~2s: the ≤300-account
  PumpSwap scan merged into the synchronized snapshot batch triggered slow
  RPC failover retries; scan cap reduced to 60 post-soak — mitigation
  applied but NOT re-soaked, labeled unmeasured); ws_probe 21,033ms;
  ws_stream 31,166ms; decode 7,430ms; optimize 668ms.
- PumpSwap presence: `WSOL-PUMPSWAP` pool name appears in live set; zero
  `PUMP_SWAP` kind occurrences in final verifications (no pump route was
  evaluated to a verification this run — funnel above).
- Devnet: still blocked by design (no authorized signer in this repo);
  not attempted, no funds touched.

### Supply-chain (Part 2 re-check)

`cargo audit` → `error: no such command: audit`; `cargo deny` →
`error: no such command: deny`. Still not installed; NOT installed by this
audit (decision left to operator; standard install would be
`cargo install cargo-audit` / `cargo install cargo-deny` from crates.io —
not executed here). No new dependencies were added in Part 2 (Cargo.toml
unchanged), so no `cargo tree` dedup review was triggered.

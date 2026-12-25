# Final Readiness Report — arbitrage-lab (2026-12-24)

## Engineering handoff

- Scope: `C:\Users\azoozz\Projects\solana-info\arbitrage-lab` only.
- Branch: `feat/arbitrage-lab-and-knowledge-updates`; HEAD at inspection: `e4202d91c90cbf7627060fee73f65d5e44048226`.
- The working tree already contained many user/agent changes. They were preserved; no reset, clean, commit, or push was performed.
- The current accounting excludes recoverable ATA rent from trading PnL. ATA creation instructions remain in the transaction builder; payer SOL affordability for missing ATAs is a separate execution precondition.
- Current Mainnet read-only scan found no profitable route. The best two-leg quote remains negative; no claim of execution readiness or realized profit is made.

## Main engineering corrections represented in this tree

- DAMM v2 B→A clamp bound uses the correct 2^128 scaling and two-step ceiling; regression coverage added.
- CLMM limit-order inverse pricing corrected for non-unit prices; dynamic-fee tail walk continues across spacing boundaries.
- External Token-2022 fee treatment is aligned between two-leg objective and authoritative net ledger; swap fees embedded in quotes are not deducted twice.
- Multi-hop profitability now enforces the required-net-profit gate and fails closed on unrepresentable thresholds.
- Snapshot validation expands to required route accounts; mixed-slot or incomplete snapshots are rejected.
- Kamino reserve decoding validates decimals and classic SPL WSOL token program; epoch lookup uses `getEpochInfo`.
- WebSocket phase-2 invalidation/reload path refreshes affected pools and invalidates stale verifications.
- ATA rent was initially modeled as a worst-case PnL charge, then removed in the 2026-12-24 follow-up as recoverable account capital. The pure optimizer uses explicit `ata_borrow_raw: Some(0)`; `None` remains unknown and fails closed.

## Current test and build verdicts

| Check | Result |
|---|---|
| Pure crate tests | PASS — 71/71 |
| Live-probe tests | PASS — 91/91 |
| Pure crate Clippy | PASS — `-D warnings` |
| Live-probe Clippy | PASS — `-D warnings` |
| Formatting | PASS — both crates `cargo fmt -- --check` |
| Live-probe release build | PASS |
| `git diff --check` | PASS; only LF/CRLF normalization warnings |

Detailed test record: `TEST-RESULTS.md`.

## Mandatory architecture verdicts

| Rule | Verdict | Evidence / caveat |
|---|---|---|
| Kamino KLend only lender | PASS | Single lender path in this probe |
| Borrow only SOL/WSOL; closed WSOL cycles | PASS | Reserve mint gate and WSOL cycle anchor |
| Dynamic borrow optimizer | PASS | Integer search over quote/liquidity boundaries; no fabricated positive size |
| Profit accounting | PASS with caveat | ATA rent excluded as recoverable capital; payer funding must be checked separately |
| Expected value | PASS with caveat | EV requires explicit success probability and failure cost; landing heuristic is uncalibrated |
| Transaction V1 | PASS for construction | Wire verifier tests; no V0 fallback; this does not prove a landed transaction |
| Snapshot consistency | FAIL for latest observed route | Runtime spread 3 slots against max 0; SPFA route lacked 7 required accounts and was rejected |
| Token-2022 fees | PASS for supported decoded terms | Malformed/unavailable terms fail closed |
| Read-only operation | PASS | No signing, broadcast, or live submission |
| Exact integer math | PASS in quote/optimizer paths | Human-facing report fields may use floats only for display |

## Latest Mainnet remeasurement — ATA excluded

- RPC/WS: `HELIUS_RPC_URL` / `SOLANA_MAINNET_PUBLIC_WS`.
- Pool/bin slots: `485447180` / `485447183`; spread `3`; configured maximum `0`; snapshot not synchronized.
- Kamino available WSOL: `285,897.86607256 SOL`; flash fee approximately `0.1 bps`.
- Best direction: DLMM → DAMM v2; loan `0.010000004 SOL`.
- Gross quote: `-334,402` lamports; Kamino fee `100`; modeled network costs `6,000`; ATA PnL deduction `0`.
- **Best net quote: `-340,502` lamports (`-0.000340502 SOL`, approximately `-$0.0210`).**
- Reverse DAMM v2 → DLMM net: `-376,707` lamports.
- `profitable_count=0`; `best_route=null`.
- Unsigned diagnostic simulation of the losing route failed at Kamino flash repayment with Tokenkeg `insufficient funds`; no funds moved.

Authoritative report: `mainnet-scan-2026-12-24-1723-ata-excluded.md`.

## Remaining risks / open items

1. No profitable route was found; no profitable route has been simulated or landed.
2. Earlier snapshot runs failed the strict same-slot gate. The latest two route-specific DLMM snapshots now pass at one provider/slot with no missing required accounts; the global snapshot still contains unrelated warm-up records with a 104-slot spread, and other venue combinations remain unproven.
3. The latest bounded run dropped 24 pools during DLMM liveness checks. Two candidate cycles were found and both failed exact directional-liquidity quoting; broader pool coverage and profitable route discovery remain unproven.
4. Payer SOL affordability and ATA existence are not proven by this read-only probe. Keep these as execution-funding checks, not PnL deductions.
5. CLMM maker-fill side semantics remain unverified; live maker capacity stays disabled until a same-slot differential simulation proves it.
6. AMMv4 offsets still need simulation differential.
7. WebSocket subscription list is fixed at stream start; wholly new accounts after reload may require restart.
8. Jito landing/tip heuristic is uncalibrated; no measured landing statistics are claimed.
9. `cargo-audit` / `cargo-deny` were unavailable locally and were not run.
10. Existing concurrent-session WIP remains in the working tree; review diffs before any commit.

## Confirmed vs inference

- Confirmed: test/Clippy/fmt/build results; the exact read-only report fields; the negative quote values; snapshot spread and missing-account list; simulation failure at Kamino repayment.
- Inference: the losing route cannot repay principal plus modeled fees at the quoted output; simulation logs support this, but no funds moved.
- Not established: profitability in other undiscovered pools, a profitable multi-hop route, landing probability, or realized profit.

## Continuation — DLMM directional liquidity and route-atomic snapshots (2026-12-24)

The cycle-verification path now performs a final single-response refresh of LbPair, BitmapExtension, and selected BinArrays. Final pool/extension state is re-decoded from that response; only successfully decoded BinArrays are included in required accounts. Sparse arrays are traversed as zero-liquidity only when the bitmap proves they are unpopulated. A missing bitmap-populated array or incomplete extension coverage remains a hard failure.

Latest bounded read-only Mainnet run: both candidate route snapshots were complete from one provider at slot 485454941, with zero route-level slot spread and no missing accounts. Both candidates were still rejected for insufficient directional DLMM liquidity (8,531,475,608 raw input left after one bin; 615,492 raw input left after zero bins). Candidate registry: 2 discovered, 2 quote failures, 0 profitable; both optimal loan sizes and net profits were zero. The high API spread on the first cycle (8,840.6494 bps) was not executable liquidity.

Core tests 71/71; live-probe tests 95/95; both Clippy suites with `-D warnings`, both format checks, live-probe release build, and `git diff --check` passed. No transaction was built, signed, or broadcast. Positive-route simulation and soak testing remain outstanding; Mainnet Live is not ready.

Detailed evidence: `LIVE-READONLY-DLMM-ATOMIC-2026-12-24.md`.

## Part 2 update (2026-12-24 continuation)

Todo: (1) WS dynamic subscriptions DONE (unit + live-soak exercised:
12 unsubscribes, 0 failures, 937 active at end). (2) CLMM maker side
semantics PROVEN from primary program+SDK source (see
ONLINE-RESEARCH-SOURCES Part 2) — maker capacity re-enabled live with
program-aligned inverse pricing + regression tests. (3) AMMv4 offsets
PROVEN against official program source (state.rs/processor.rs/math.rs);
status/open-time gate gap found and fixed; simulation differential NOT
run (no AMMv4 route in soak funnel) — labeled source-proven, not
simulation-proven. (4) Venues: PumpSwap COMPLETE read-only slice
(discovery scan → decode → exact quote → required accounts → unsigned
tx metas/encoding → graph/optimizer eligibility; soak reached live set
but evaluated no pump route); Orca PURE SLICE only (route + decode,
not wired to eligibility/tx); Phoenix ABSENT (CLOB tree/seat model
documented, no code). (5) Soak DONE honest null (funnel in
TEST-RESULTS Part 2; simulation gate inactive, nothing fabricated).
(6) cargo-audit/deny still unavailable (exact errors recorded; not
installed).

Readiness unchanged in kind: decision layer consistent/fail-closed;
still not claimable as executable-profit/live-ready. New top risks:
snapshot-fetch latency with merged scans (406s observed; cap reduced,
unmeasured), CLMM mixed-side tick settlement semantics (taker quote
matches program regardless; maker settlement is program-side), AMMv4
simulation differential outstanding, Orca/Phoenix live wiring absent.

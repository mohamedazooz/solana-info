# Transaction V1 (SIMD-0385) Verification (2026-12-24)

## Wire format (verified in code + tests)

- Version byte `0x81`, header, config mask `0x1F` (all four config values
  present — unset CU/loaded-data limits would be 0 and fail immediately),
  blockhash, instruction count, inline addresses (≤64), signatures at the
  TAIL as zero placeholders (this repo never signs).
- Limits enforced: total ≤ 4096B, no ALT (V1 has no address-table concept
  in this builder; `uses_alt=false` in benchmark report), priority fee =
  TOTAL lamports in `transactionConfig.priority_fee_total_lamports`
  (explicit; never micro-lamports/CU, never unset).
- No ComputeBudget instructions emitted (no-ops in V1 burn CU); CU limit
  and heap/loaded-data limits live in `TxV1Config`.
- Structural verifier `verify_v1_wire_payload` exercised in tests
  (multi-hop 3/4-leg builds, tip omission at zero tip, invalid budgets).

## Kamino atomic sequence (unsigned)

ATA idempotent creates → `flashBorrowReserveLiquidity` (discriminator
recomputed-verified, 12 accounts, dynamic borrow index) → venue swaps
(per-venue discriminators verified by sha256 recomputation: DLMM swap2,
DAMM v2 swap2, CPMM swap_base_input, CLMM swap_v2, AMMv4 SwapBaseInV2) →
`flashRepayReserveLiquidity` (mirrored accounts + index) → optional Jito
tip transfer (only when dynamic tip > 0).

Build-time benchmark (`benchmark_tx_v1_build_with_legs`) measures build
latency in-process; in the two audit live runs no route was built
(`tx_v1_build_benchmark: null`) because no route was profitable/feasible —
no build-time numbers are claimed from audit runs.

## Simulation boundary (read-only)

- `simulateTransaction` via `rpc.rs::simulate_v1_transaction`
  (sigVerify=false, replaceRecentBlockhash=true): the maximum outbound
  action this repo performs. Failures are reported verbatim and the route
  is NOT marked verified.
- `--simulate-positive`: simulate only profitable built wires.
  `--simulate-anyway`: also simulate the least-bad evaluated route
  (labeled unprofitable everywhere).
  `--simulate-fixed A B`: fetch exactly A→B fresh, quote+build+simulate
  that route; post-audit it (a) actually reaches the simulation call
  without `--simulate-positive`, (b) refuses to substitute another route
  when A/B cannot be loaded, (c) builds from the same fetched snapshot it
  quoted (replace-in-place in `live_pools`).
- Audit live evidence: `SIMULATION_NOT_ATTEMPTED (no unsigned wire could
  be built; fail-closed)` — honest null, zero fabricated results.

## Jito boundary (this repo vs SOLANA-HFT)

This repo builds/measures only. Bundle submission, leader awareness, and
landing feedback live in SOLANA-HFT. The bid model here
(`estimate_landing_aware_jito_tip`) chooses an unsigned-build tip from an
uncalibrated logistic heuristic capped by `max_tip_share_bps` of
pre-tip profit and gated on retained profit ≥ configured minimum; its
probability output is NOT measured landing statistics and confers no tip
advantage on non-Jito leaders. Tip account validation: base58/32-byte
checked with fallback to the known tip account constant in main.rs.

## Explicit non-goals (by design)

No signing, no `sendTransaction`, no bundle submission, no v0/legacy
fallback (1232B rules do not apply to V1 paths and are never silently
substituted).

## Part 2 addendum — PumpSwap encoding (2026-12-24)

`encode_pump_swap_leg_data`: sell disc `[51,230,133,164,1,127,131,173]`
+ base_in u64 + min_quote_out u64 (24B); buy_exact_quote_in disc
`[198,46,21,82,180,217,232,112]` + spendable_quote_in u64 +
min_base_out u64 + track_volume OptionBool{bool} byte 0 (25B).
Discriminators match Anchor sha256 derivation (same method as Part 1
verification) and the official pump_amm IDL. Metas follow IDL account
order (23 buy / 21 sell) with PDAs derived in-code (global_config,
fee_config under fee program, creator_vault authority/ATA, volume
accumulators buy-only, event authority). No Kamino/TxV1 changes; no
simulation of a PumpSwap leg was achieved in the Part 2 soak (no
evaluated pump route), so encoding is construction-verified only.

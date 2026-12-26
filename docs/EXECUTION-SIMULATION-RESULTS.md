# Execution & Simulation Results (2026-12-24)

Read-only record. Quoted profit, simulation success, and realized mainnet
profit are three different claims; this repo can only ever produce the
first two, and only the first was observed today.

## Today's live attempt (verbatim outcome)

Command (from `arbitrage-lab/live-probe/`):

```text
cargo run --release -- --watch-secs 5 --simulate-positive
```

Observed tail of stdout JSON (head of the stream was truncated by capture;
timings below are from the observed footer):

```json
"quote_error": null,
"note": "no positive arbitrage spread after all live fees"
...
"best_route": null,
"tx_v1_build_benchmark": null,
"timings": {
  "env_load_ms": 1.3109,
  "rpc_probe_ms": 4004.6,
  "ws_probe_ms": 21049.9,
  "ws_stream_ms": 6113.9,
  "pool_discovery_ms": 163122.0,
  "snapshot_fetch_ms": 408037.3,
  "decode_ms": 7930.3,
  "optimize_ms": 522.2,
  "tx_v1_build_us": 0.0,
  "total_pipeline_ms": 612949.5
}
```

Interpretation: the full pipeline ran (RPC/WS probe, discovery, snapshot
fetch+decode, sizing across discovered routes in 522 ms of optimizer time),
found **no route with positive net after all live fees**, therefore built
no unsigned wire and correctly did NOT call `simulateTransaction`
(`tx_v1_build_benchmark: null`, gate prints
`SIMULATION_NOT_ATTEMPTED (no unsigned wire could be built; fail-closed)`
when no candidate exists — `main.rs` simulate-positive block).
Example losing curve points in the same output show deeply negative nets
at oversized loans (e.g. loan 1,020 SOL → net −890.78 SOL) — the search
correctly rejects them; they are requote diagnostics, not candidates.

This matches the prior same-day attempts recorded in
`docs/KAMINO-FLASH-LOAN-VERIFICATION.md` and
`docs/MAINNET-NEGATIVE-RESULT-ONLINE-RESEARCH-2026-12-24.md`
(`best_route: null`, `profitable_count: 0`). No simulation success is
claimed for today.

## What IS proven (offline construction, unit-tested)

- Unsigned Tx V1 build: 0x81 version byte, signatures at tail as zeroed
  placeholders, ≤4096 B, ≤64 inline accounts, NO ALT, NO ComputeBudget
  instructions (explicit `transactionConfig`; unset CU/loaded-data = 0 =
  fail), priority fee = total lamports, base64 wire (`tx_builder.rs`
  `compile_v1_transaction_unsigned` + wire-verifier tests).
- Kamino borrow/repay account order and discriminators =
  sha256("global:flash_borrow_reserve_liquidity") etc., borrow-index
  recomputed after ATA creations (unit tests; see KAMINO doc).
- Per-venue swap encodings (DLMM swap2, DAMM v2 swap2, CPMM
  SwapBaseInput, CLMM SwapV2, AMMv4 SwapBaseInV2, PumpSwap buy/sell)
  asserted by discriminator/account-count tests.
- Simulation path is read-only `simulateTransaction`
  (sigVerify:false, replaceRecentBlockhash) behind `--simulate-positive` /
  `--simulate-anyway` / `--simulate-fixed`; failures are reported verbatim,
  never as verified profit.

## What is NOT proven

- No Kamino-borrowing transaction reached a successful simulation in
  today's run (no profitable candidate → no wire → no simulation). Prior
  same-day sessions recorded simulations reaching Kamino/swap handlers
  (skill history); this pass does not claim them.
- No devnet execution (no authorized devnet signer/reserve exists in this
  repo by design; read-only boundary).
- No realized profit measurement exists here by construction — that lives
  in SOLANA-HFT on landed transactions.

## Rejection reasons summary (why no size was executable today)

Every discovered route's best size failed at least one of: quoted net ≤ 0
after flash + network + embedded pool/T22 fees (`no positive arbitrage
spread after all live fees`), required-profit gate, or snapshot/coverage
consistency. The optimizer returning `profitable=false` / `best_route:
null` is the correct fail-closed outcome — not a search failure: offline
benchmarks (`docs/BORROW-SIZE-BENCHMARK.md`) show the same optimizer
matches step-1 exhaustive optima on controlled fixtures.

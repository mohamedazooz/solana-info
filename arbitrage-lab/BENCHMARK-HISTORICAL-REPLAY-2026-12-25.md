# Benchmark & Historical Data Attempt — 2026-12-25

## Scope

- Project: `arbitrage-lab` only.
- Release benchmark binary: `target/release/examples/borrow_benchmark.exe`.
- Benchmark fee assumption changed from the old 0.1% example to **0.001% U68F60**, per the agreed scenario. This is not substituted for the live reserve's `flashLoanFeeSf`.
- Costs intentionally isolated: fixed external cost = 0, ATA PnL cost = 0, Jito disabled, EV disabled.
- 31 independent release-process runs per route/strategy. P50/P95 are empirical quantiles of the program's per-strategy elapsed timer; not full process startup latency.

## Repeated release benchmark

Artifacts:
- `benchmarks/repeated-2026-12-25.csv`
- `benchmarks/repeated-2026-12-25.json`
- Runner: `benchmarks/run_benchmark_repeated.ps1`

| Route | Strategy | P50 ms | P95 ms | Exact quote evaluations | Net raw |
|---|---|---:|---:|---:|---:|
| CPMM → CPMM | Adaptive | 0.113 | 0.191 | 230 | 2,436 |
| CPMM → CPMM | Exhaustive step-1 | 18.440 | 25.971 | 199,001 | 2,436 |
| DLMM → DLMM | Adaptive | 0.965 | 1.568 | 140 | 2,573 |
| DLMM → DLMM | Exhaustive step-1 | 15.513 | 22.304 | 4,000 | 2,573 |
| DLMM gap | Adaptive | 0.874 | 1.218 | 139 | 967 |
| DLMM gap | Exhaustive step-1 | 6.826 | 9.284 | 4,000 | 967 |
| DAMM v2 clamp | Adaptive | 1.414 | 1.798 | 255 | -2 |
| DAMM v2 clamp | Dense 5,000-step grid | 14.748 | 17.118 | 5,002 | -2 |
| Raydium CLMM | Adaptive | 1.166 | 1.556 | 255 | -2 |
| Raydium CLMM | Dense 5,000-step grid | 12.100 | 15.935 | 5,002 | -2 |
| Synthetic two-peak | Adaptive | 0.622 | 1.054 | 238 | 2,499 |
| Synthetic two-peak | Exhaustive step-1 | 0.206 | 0.353 | 20,000 | 2,499 |

### Interpretation

- Adaptive CPMM is about 163.2x faster than step-1 exhaustive at P50 on this fixture and returns the same net objective; the chosen raw loan differs because the integer objective has a profit plateau.
- Adaptive DLMM → DLMM is about 16.1x faster at P50 and matches the exhaustive best net in this fixture.
- The missing-bin DLMM fixture is about 7.8x faster at P50 and correctly stops at the available active-bin depth.
- DAMM v2 is about 10.4x faster and Raydium CLMM about 10.4x faster at P50 than their dense reference grids, but both remain negative. The 5,000-step reference is not a proof of global optimality; do not infer a profitable trade.
- The synthetic two-peak route is a counterexample to assuming adaptive is always faster: its small exhaustive domain is faster to scan. Adaptive still finds the narrow best peak that fixed-grid misses.

## SOL denomination

The raw fixture numbers were converted as `raw / 1,000,000,000` **only as an illustrative WSOL-lamport equivalent**. The fixture data does not carry verified mint/decimal provenance, so these are not actual SOL trading profits.

| Route fixture | Adaptive net raw | SOL equivalent if raw = WSOL lamports |
|---|---:|---:|
| CPMM → CPMM | 2,436 | +0.000002436 SOL |
| DLMM → DLMM | 2,573 | +0.000002573 SOL |
| DLMM gap | 967 | +0.000000967 SOL |
| Synthetic two-peak | 2,499 | +0.000002499 SOL |
| DAMM v2 clamp | -2 | -0.000000002 SOL |
| Raydium CLMM | -2 | -0.000000002 SOL |

These amounts are tiny because the benchmark fixtures use small integer domains. They are algorithm test values, not capital-sized pool opportunities. No USD conversion or capital scaling was applied.

## Historical dataset acquisition

Downloaded a public Bitquery Solana DEX-pools Parquet sample:

- Source documentation: https://docs.bitquery.io/docs/cloud/solana/
- File URL: https://bitquery-blockchain-dataset.s3.us-east-1.amazonaws.com/solana/dex_pools/390740000_390740049.parquet
- Local path: `historical-data/dex_pools_390740000_390740049.parquet`
- Size: 1,427,276 bytes
- SHA-256: `F2AC53F1EFA9D0FE632C1B015FE90EF6CE3FD547BCBE513CA5829527B0ED0478`
- This is a 50-slot public sample file, not a complete long-period history.

### Historical replay status: not yet run

The original 50-slot `dex_pools` Parquet file was downloaded and hash-verified, but the local environment did not have a Parquet reader available. A DuckDB installation attempt did not complete, so that file has not been parsed or replayed.

A second, broader free sample was identified from Bitquery's official Solana DEX Trades and Pools dataset page. Its documented sample contains 622 `all_dex_trades` rows and 503 `all_dex_pools` rows across one day, capped at 20 rows per DEX program. The official schema includes slot/time, transaction and instruction ordering, program and market addresses, token mints/decimals, pool post-event balances, trade amounts/prices, success status, and transaction fee in SOL. It does **not** provide the full uncapped event stream or a general per-pool swap-fee field in the published pool schema.

The new local download attempt created `historical-data/bitquery-all-dex-sample-2026-06/all_dex_trades_423000000_424000000.parquet`, but transfer stalled at 237,568 bytes and its final four bytes were `rade`, not the Parquet `PAR1` footer. It is therefore an incomplete file and was not parsed. The pool sample and DuckDB CLI were not verified as downloaded. Do not treat the partial file as usable data.

The free sample is useful for schema/venue coverage and parser smoke tests, but its 20-row-per-program cap makes it unsuitable for measuring opportunity frequency, route hit-rate, or historical SOL PnL. Therefore **no historical route count, win rate, or historical SOL PnL is claimed**.

Even after parsing, a valid WSOL-anchored historical replay must:
1. Filter successful state-changing pool events and order them by slot plus transaction/instruction index.
2. Reconstruct both sides of each candidate route at the same slot; do not pair reserves from different times.
3. Obtain venue-specific state required by the quote engine (DLMM BinArrays/bitmap, CLMM tick arrays and fee state, DAMM v2 pool/config state, CPMM vault and fee counters).
4. Join the historical Kamino reserve availability and exact `flashLoanFeeSf` at that slot.
5. Apply network fee / priority fee assumptions separately and include only costs with a documented conversion to WSOL.
6. Run the exact quote optimizer on the reconstructed snapshots and report gross/net SOL, drawdown, opportunity frequency, and data coverage.

OHLC candles or USD-priced swap rows alone cannot recreate those protocol states or prove executable arbitrage. Helius `getTransactionsForAddress` supports chronological historical transaction backfills, while historical account state requires an account-archive provider or a reserve-change dataset with enough decoded state. Bitquery's public cloud sample and dataset docs describe slot-ranged Parquet exports; full historical ranges are separately provisioned.

## Validation and safety

- `cargo fmt --all -- --check`: clean.
- `cargo test --all-targets`: 102 passed, 0 failed.
- Release benchmark completed with exit code 0.
- No signing, broadcast, live trading, commit, or push.

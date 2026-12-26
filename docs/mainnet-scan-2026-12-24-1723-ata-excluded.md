# Mainnet remeasurement after excluding ATA rent from PnL — 2026-12-24

## Scope and provenance

- Project: `arbitrage-lab/live-probe` only.
- Branch: `feat/arbitrage-lab-and-knowledge-updates`.
- HEAD: `e4202d91c90cbf7627060fee73f65d5e44048226` (working tree already had unrelated user/agent changes; no reset/clean/commit/push).
- Command: `target/release/live-probe.exe --simulate-positive --simulate-anyway --watch-secs 5`.
- Run window: 17:23:20–17:26:15 (+02:00); wall runtime 175.57 s; measured pipeline 167,697.95 ms.
- Mode: `READ_ONLY_LIVE_PROBE_NO_BROADCAST`. No signing, submission, or broadcast.
- The earlier first attempt with `ata_borrow_raw: None` was invalid: `None` means unknown cost and the pure optimizer correctly failed closed. The final run uses `Some(0)`, the explicit zero-cost value.

## ATA accounting change

ATA rent is no longer deducted from quoted net PnL in either the route cost ledger or the pure borrow optimizer. `FeeInputs` no longer has an ATA rent expense field; the pure optimizer receives `ata_borrow_raw: Some(0)` so the component is known rather than unknown. Base transaction fee, Jito-mode CU fee, Kamino flash-loan fee, and swap fees remain included. ATA creation instructions remain in the transaction builder.

## Market snapshot

| Field | Observed |
|---|---:|
| RPC / WS | `HELIUS_RPC_URL` / `SOLANA_MAINNET_PUBLIC_WS` |
| Pool snapshot slot | 485447180 |
| BinArray snapshot slot | 485447183 |
| Slot spread / allowed | 3 / 0 |
| `snapshot_meta.synchronized` | `false` |
| Snapshot reason | `slot spread 3 exceeds max_allowed=0` |
| Kamino available WSOL | 285,897.86607256 SOL |
| Kamino flash fee | ~0.1 bps |
| SOL reference price | $61.77522855 |
| Priority fee quote | 1,208 lamports |
| Jito tip floor | 1,024 lamports |
| Actual modeled network cost in route | 6,000 lamports (5,000 base + 1,000 Jito-mode CU fee) |
| DLMM liveness drops | 27 |

## Best two-leg quote — ATA excluded

**Result: still negative.** The best direction was DLMM → DAMM v2:

- Pool 1 (DLMM): `6WgCjNzuV4r3jXSiF3ge8oFnvKFpuKa7Q8sgncTCwBhw`
- Pool 2 (DAMM v2): `7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS`
- Borrow: `0.010000004 SOL` (`10,000,004` lamports; optimizer selected the minimum viable region).
- Gross quote profit: `-334,402` lamports.
- Kamino flash fee: `100` lamports.
- Modeled network costs: `6,000` lamports.
- ATA rent deduction: `0`.
- **Net quote profit: `-340,502` lamports = `-0.000340502 SOL` (~`-$0.0210`).**
- `profitable=false`; 252 search evaluations; `quote_error=null`.

Exact reconciliation: `-334,402 - 100 - 6,000 = -340,502`.

Reverse direction DAMM v2 → DLMM at `0.01 SOL`:

- Gross: `-370,607` lamports.
- Net: `-376,707` lamports (`-0.000376707 SOL`).
- `profitable=false`; 252 evaluations.

The best-direction liquidity curve remained negative and worsened with size:

| Borrow | Net quote result |
|---:|---:|
| 0.010000004 SOL | -0.000340502 SOL |
| 0.1 SOL | -0.003417258 SOL |
| 1 SOL | -0.037229416 SOL |
| 10 SOL | -0.918811545 SOL |
| 50 SOL | -14.520934266 SOL |
| 100 SOL | -48.016143887 SOL |
| 104.572183869 SOL | -52.103638775 SOL |

`best_route` was `null`; `candidate_registry.profitable_count` was `0`.

## Atomicity and simulation limits

- `snapshot_meta.synchronized=false`; spread 3 exceeded the configured zero-slot tolerance.
- The SPFA WSOL cycle was not on-chain verified: its route snapshot lacked 7 required accounts. It was rejected fail-closed; this is not an executable multi-hop proof.
- `--simulate-anyway` built and simulated an unsigned V1 diagnostic transaction for the losing two-leg route. Simulation failed at Kamino `FlashRepayReserveLiquidity` with Tokenkeg `insufficient funds` (126,441 compute units). This is consistent with a route whose quoted output cannot repay principal plus fees; no funds moved.
- No route was profitable, atomically verified, or broadcast.

## Conclusion

Removing ATA rent improved the accounting exactly as intended: the best quote now includes only the `6,000` lamport modeled network cost plus the `100` lamport Kamino flash fee, not ATA rent. **The current best net remains `-340,502` lamports (`-0.000340502 SOL`), so this scan found no profitable route.** The snapshot atomicity gap also prevents treating the quote as execution-proven.

## Verification

After the final `Some(0)` correction: `cargo fmt`, `cargo test --all-targets` (91/91), `cargo clippy --all-targets -- -D warnings`, and `cargo build --release` all passed.

Raw outputs: `arbitrage-lab/live-probe/runtime-readonly.20261224-ata-zero-known.stdout.log` and `.stderr.log`.
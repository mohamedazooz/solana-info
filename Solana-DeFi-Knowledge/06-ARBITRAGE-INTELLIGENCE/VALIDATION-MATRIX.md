# Validation Matrix

## Evidence standard

A feature is complete only when its source provenance, implementation, and test evidence are linked. Compilation alone is insufficient.

| Layer | Required checks | Evidence |
|---|---|---|
| Source provenance | Immutable commit/tag, package version, IDL hash, deployed program identity | Source/version manifest |
| Account decoder | Owner, discriminator, layout, enum/version, malformed/truncated bytes | Unit + fixture tests |
| Quote math | Exact-in/out, integer rounding, overflow, fee semantics | Unit + differential vectors |
| Dynamic liquidity | DLMM bin traversal/bitmap, CLMM tick traversal/bitmap, partial fills | Boundary fixtures + SDK parity |
| Token behavior | Token-2022 transfer fee, cap, epoch, transfer hooks, token program | Mint fixtures + integration tests |
| Fee ledger | Each fee once, correct denomination, no unknown-as-zero | Property tests + reconciliation |
| Route search | Cycle validity, dependency invalidation, bounded route count | Deterministic graph tests |
| Optimizer | Discrete breakpoints, integer units, monotonicity assumptions | Property and regression tests |
| Flash loan | Reserve state, fee, account order, borrow index, atomic repay | Instruction tests + LiteSVM |
| Transaction | Account metas, remaining accounts, ALTs, message size, CU | Compile + simulation |
| Live ingestion | Reconnect, lag, duplicate/out-of-order, slot regression, fork/dead slot | Soak + fault-injection tests |
| Execution | Simulated vs landed deltas, failed tx fee accounting | Devnet and capped canary reports |
| Reliability | Provider outage, failover, backpressure, kill switch | Fault-injection and operational reports |

## Mandatory quote fixtures

At minimum, preserve vectors for:

- Small and large exact-in amounts.
- Exact-out where supported.
- Fee-on-input and fee-on-output.
- Dynamic fee low/high volatility and schedule boundaries.
- DLMM active-bin crossing, empty-bin gaps, multiple arrays, bitmap extension, both directions.
- CLMM initialized tick crossing, tick-array transition, bitmap extension.
- CPMM effective reserves, protocol/fund/creator allocations.
- Token-2022 transfer fee with and without max-fee cap, epoch transition, and transfer hook.
- Decimal edge cases, zero amount, insufficient liquidity, overflow boundary.
- Flash loan borrow/repay with instruction-index changes caused by inserted setup/compute-budget instructions.

## Quote parity policy

Compare the project's Rust adapter against the pinned official SDK and, where practical, executable program behavior. Record absolute and relative difference in raw units, expected rounding direction, slot/state fixture hash, and source revisions. A tolerance must be justified; never introduce a broad tolerance to hide a rounding or state-model bug.

## Release gates

1. No unresolved critical correctness or security issue.
2. All required tests pass in the target environment.
3. No stale or mixed-slot quote path.
4. Quote and fee ledger reconcile against simulation.
5. Transaction compiles within size/account/CU constraints.
6. Devnet execution evidence is isolated from mainnet claims.
7. Shadow soak and reconnect/fork fault tests pass.
8. Mainnet canary has strict caps and explicit stop conditions.
9. Independent review completed before production signing.

## Status reporting

Use explicit values: `PASS`, `FAIL`, `BLOCKED`, `NOT_RUN`, `NOT_APPLICABLE`. Include command, commit, environment, timestamp, test count, and artifact/report reference. Never report a test as green if it was not run on the exact commit.

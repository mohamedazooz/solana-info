# Unified Borrow Search — Implementation Record (2026-12-25)

## Scope and safety

- Scope: `arbitrage-lab` only.
- Funding remains Kamino KLend; borrow asset remains canonical WSOL/SOL.
- Quotes and PnL remain exact integer arithmetic.
- ATA rent remains excluded from PnL.
- Read-only/shadow only: no signing, transaction broadcast, or live trading.
- No commit or push.

## Strategy locked

Both 2-leg and N-hop routes must use one sizing implementation:

`LivePoolExactRoute[] -> venues::MultiHopRoute -> ExternalCostExactRoute -> optimize_borrow`

The route adapters provide exact-in quotes. `MultiHopRoute` composes each hop sequentially and maps later-hop boundaries back into borrow units by exact prefix inversion. The shared optimizer owns the search budget, objective, tie-breaking, fee model, EV gate, and required-profit gate.

The search objective is:

- Quoted net: `P_net(L) = Q(L) - L - flash_fee(L) - fixed_external(L) - external_T22(L) - JitoTip(L)`.
- If explicit execution terms are supplied: `EV(L) = p_success * P_net(L) - (1 - p_success) * failure_cost(L)`.
- Pool fees and transfer fees already included by venue quote implementations are not deducted a second time.
- Recoverable ATA rent is not a recurring PnL expense.
- Unknown costs fail closed.
- The configured minimum loan is an admission/viability gate, not an artificial search floor; the optimizer may report a feasible below-floor quote as non-profitable.

## Changes implemented

### 1. Live protocol adapter

Added `LivePoolExactRoute` in `live-probe/src/optimizer.rs`:

- Inputs: decoded `LivePool`, input mint, timestamp, and exact input amount.
- Output: `Option<u128>` final output; invalid/incomplete quote returns `None`.
- Boundary inputs: currently emits DLMM bin-exhaustion boundaries from decoded `LbPair` and bins.
- Other protocol boundaries are intentionally not fabricated.

### 2. Shared multi-hop composition

Both `optimize_route` (2-leg) and `verify_multi_hop_cycle` (N-hop) now use `arbitrage_lab::venues::MultiHopRoute`.

This removes the separate local 2-leg quote-fold adapter and the independent 49-point log sweep / local ternary refinement from the live multi-hop sizing path.

### 3. External-cost parity

Added `ExternalCostExactRoute`:

- Applies explicitly configured external input-denominated Token-2022 cost to the optimizer's final borrow-token output, so the pure optimizer objective matches the authoritative ledger's cost treatment.
- Delegates boundaries, analytical candidates, constant-product metadata, and liquidity ceiling to the composed route.
- The detailed post-selection evaluator still builds the authoritative `CostLedger`; the external fee is not also removed from the detailed output.

### 4. Shared cost and objective inputs

Multi-hop now passes the same `NetCostTerms` contract as 2-leg:

- Live Kamino flash fee scale.
- Base + mode-specific network fee converted to WSOL raw units.
- ATA PnL cost explicitly `Some(0)`.
- Jito profit-share terms only in Jito mode.
- Optional EV only when execution probability and failure cost are explicitly supplied.
- Required net profit gate.
- Default hard quote budget: 256.

The selected loan is re-evaluated once through the detailed multi-hop evaluator to populate HopTrace and CostLedger; this post-selection quote is added to the reported evaluation count.

### 5. No-feasible-quote reporting

When the shared optimizer finds no feasible quote, the reported reachable maximum is zero rather than the optimizer's hard search ceiling. The diagnostic error is recovered from the detailed quote path when possible, preserving hop and pool context.

## Boundary coverage still incomplete

- DLMM bin-exhaustion boundaries are available from the live adapter.
- `MultiHopRoute` maps downstream boundaries into borrow units.
- DAMM v2 clamp boundaries and Raydium CLMM tick boundaries still need live decoded-state adapters.
- Do not claim complete boundary-aware search for DAMM v2 or CLMM until those adapters are implemented and differential-tested.
- CPMM analytical candidate metadata is not yet exposed by `LivePoolExactRoute`; therefore the live adapter does not claim the closed-form CPMM fast path.

## Validation

- `live-probe cargo test --all-targets`: **116 passed, 0 failed** after the shared-route refactor.
- `live-probe rustfmt --edition 2021 --check src/optimizer.rs`: clean.
- `live-probe cargo clippy --all-targets -- -D warnings`: clean.
- `arbitrage-lab cargo test --all-targets`: **102 passed, 0 failed**.
- `arbitrage-lab cargo clippy --all-targets -- -D warnings`: clean.
- Root `cargo fmt --all -- --check`: clean.
- Full `live-probe cargo fmt --all -- --check` remains blocked by formatting differences in pre-existing dirty files `env_loader.rs`, `helius_api.rs`, and `main.rs`; those unrelated files were not reformatted. The changed `optimizer.rs` was formatted and checked individually.

These tests validate local quote/search behavior only. They do not prove a profitable mainnet opportunity, simulation success, or transaction landing.

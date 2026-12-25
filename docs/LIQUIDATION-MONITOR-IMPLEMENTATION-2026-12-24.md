# Liquidation Monitor Implementation — 2026-12-24

## Accepted scope

- Strategy: permissionless liquidation.
- Funding: multi-asset flash-loan source registry.
- Protocol scope: Kamino first; adapter boundary is protocol-neutral so Marginfi/Save can follow.
- Execution boundary: this repository remains read-only / unsigned. No key loading, signing, or transaction submission is added.

## Local implementation

### Pure liquidation engine

File: arbitrage-lab/src/liquidation.rs

- Normalized per-reserve collateral/debt inputs in integer quote units.
- Snapshot gates: one source/slot, bounded slot age, verified oracle inputs.
- Health recomputation: collateral liquidation thresholds and debt borrow factors.
- Pair selection: collateral liquidation-LTV priority and debt borrow-factor priority, with separate small-value skip thresholds.
- Collateral-specific min/max/bad-debt bonus and protocol liquidation fee.
- Close-factor, full-close threshold, per-instruction debt cap, dust/full-liquidation threshold, and collateral capacity.
- Multi-provider / multi-mint funding candidates.
- Exact route interface models flash-asset -> debt and collateral -> flash-asset quotes.
- Fail-closed on unknown network costs, missing routes, unavailable liquidity, stale sources, or non-positive net profit.

The current candidate-size search is bounded (128 coarse points plus exact route boundaries, at most 256 evaluations). It is a first implementation, not yet a proof of global optimality for arbitrary multimodal routes. The next integration should reuse the existing adaptive borrow_optimizer refinement around all local peaks rather than rely only on a coarse grid.

### Kamino discovery monitor

Files:
- arbitrage-lab/live-probe/src/liquidation_monitor.rs
- arbitrage-lab/live-probe/src/main.rs
- arbitrage-lab/live-probe/Cargo.toml

Command:

    cargo run --manifest-path arbitrage-lab/live-probe/Cargo.toml -- --liquidation-monitor

Optional market override:

    --market <LENDING_MARKET_PUBKEY>

The monitor:
1. Reads only configured public RPC endpoints from the existing redacted EnvConfig.
2. Calls getProgramAccounts for the Kamino KLend program, filtering by the pinned 0.12.0 Obligation account size and lending-market field.
3. Requests base64+zstd and falls back to base64 if the provider does not support zstd.
4. Decodes accounts with the official klend-interface 0.12.0 Obligation parser.
5. Validates the decoded lending market against the requested market.
6. Reports all decoded obligations, debt-bearing obligations, unique referenced reserves, and cached liquidatable prefilter candidates.

The report explicitly labels cached health as a prefilter. Obligation aggregate values can be stale. The monitor does not mark a cached candidate as freshly liquidatable or executable.

## Current limitations / next gates

1. Fetch each candidate obligation plus every referenced Reserve in one getMultipleAccounts snapshot.
2. Fetch and validate each configured oracle source (Pyth, Switchboard, Scope) and recompute health using current reserve risk configuration, including elevation-group rules.
3. Map exact reserve-level liquidation parameters, close-factor transitions, small-value priority skips, bad-debt bonus, and protocol fee from the deployed program / current reserve state.
4. Use ObligationContext::liquidate to build unsigned V2 liquidation instructions with correct refresh accounts.
5. Build the full transaction plan: flash borrow -> debt acquisition -> liquidation -> collateral sale -> flash repay.
6. Reuse exact DEX quote implementations and adaptive borrow optimizer; all legs must use one coherent slot.
7. Simulate the full unsigned transaction and require successful flash repayment, zero residual debt, positive net output, and all transaction/account/compute limits.
8. Add Marginfi / Save adapters only after their state decoders, risk calculations, and instruction contracts have independent tests.

### Marginfi adapter is not a Kamino parameterization

Marginfi V2 uses Maintenance Health = sum(asset value × maintenance asset weight) − sum(liability value × maintenance liability weight), with confidence-adjusted oracle bounds. Liquidation eligibility is Maintenance Health <= 0, subject to bank state and the selected liquidation method. Receivership uses `start_liquidation` / `end_liquidation`, requires the end instruction last, and validates the final account state and permitted premium. The adapter must independently model classic versus receivership fees, tags, oracle circuit breakers, bank restrictions, and the allowed instruction bracket. Do not reuse Kamino's LTV / borrow-factor / close-factor formula for Marginfi.

Official Marginfi references:
- https://docs.marginfi.com/protocol-overview/risk-engine
- https://docs.marginfi.com/protocol-overview/liquidation
- https://docs.marginfi.com/guides/liquidating-accounts
- https://github.com/0dotxyz/marginfi-v2/blob/main/guides/RISK_AND_LIQUIDATORS/RECEIVERSHIP_LIQUIDATION.md

No mainnet broadcast or signing is permitted by this project boundary.

## Primary sources checked

- Kamino official liquidation bot tutorial: https://docs.kamino.com/build/tutorials/borrow/liquidation-bot
- Kamino official liquidation docs: https://docs.kamino.com/curators/markets/liquidations
- Kamino official obligation data: https://docs.kamino.com/build/developers/borrow/data/user-position-data
- Kamino official Rust user-position and borrow docs: https://docs.kamino.com/build/developers/borrow
- Kamino klend-interface 0.12.0 API: https://docs.rs/klend-interface/0.12.0/klend_interface/
- Exact Obligation layout: https://docs.rs/klend-interface/0.12.0/klend_interface/state/struct.Obligation.html
- Exact collateral layout: https://docs.rs/klend-interface/0.12.0/klend_interface/state/struct.ObligationCollateral.html
- Exact borrow layout: https://docs.rs/klend-interface/0.12.0/klend_interface/state/struct.ObligationLiquidity.html
- Official helper source for obligation/reserve discovery: https://docs.rs/klend-interface/0.12.0/src/klend_interface/helpers/info.rs.html
- Official helper source for V2 liquidation instruction construction: https://docs.rs/klend-interface/0.12.0/src/klend_interface/helpers/liquidate.rs.html

## Validation record

- `cargo fmt --all -- --check`: passed for both crates after formatting.
- `git diff --check`: passed.
- `cargo test --manifest-path arbitrage-lab/Cargo.toml --all-targets`: 96 passed, 0 failed (includes the strict equality-boundary regression test).
- `cargo test --manifest-path arbitrage-lab/live-probe/Cargo.toml --all-targets`: 105 passed, 0 failed.
- `cargo clippy --manifest-path arbitrage-lab/Cargo.toml --all-targets -- -D warnings`: passed.
- `cargo clippy --manifest-path arbitrage-lab/live-probe/Cargo.toml --all-targets -- -D warnings`: passed.
- Release-mode Mainnet discovery attempt: process started and reached the RPC request, but produced no completed response or scan counters after 302 seconds; it was terminated to avoid leaving a stalled process. No obligation count, reserve count, or liquidation-candidate count is claimed. The provider's large `getProgramAccounts` response path remains an operational blocker; retry with a dedicated/private RPC or an indexed account feed before treating discovery as live-verified.

## On-chain / Off-chain ownership

See `LIQUIDATION-ONCHAIN-OFFCHAIN-BOUNDARY-2026-12-24.md` for the complete architecture contract. In this repository, `arbitrage-lab/src/liquidation.rs` is deterministic off-chain decision logic and `live-probe/src/liquidation_monitor.rs` is read-only network ingestion. Neither is an on-chain executor. Signing, broadcasting, and any custom on-chain guard remain outside this repository under the root `AGENTS.md` hard boundary.

# Liquidation Architecture — On-chain / Off-chain Boundary (2026-12-24)

## Scope and hard repository boundary

This repository is a **read-only research and decision lab**. It must not load keypairs, sign, broadcast, or submit transactions. The executable transaction/signing boundary belongs to the separately governed execution repository. This document specifies the interface between the two layers; it does not authorize moving execution into `solana-info`.

## 1. Off-chain: discovery, decision, and transaction preparation

All expensive, stateful, and exploratory work stays off-chain:

1. **Market discovery** — enumerate Kamino markets and reserves; later add Marginfi banks/markets through a separate adapter.
2. **Obligation ingestion** — batch/indexed discovery plus WebSocket account updates. A full `getProgramAccounts` scan is a bootstrap/reconciliation path, not the steady-state hot path.
3. **Snapshot coordinator** — fetch each candidate obligation, every referenced reserve, lending-market configuration, elevation-group configuration, oracle accounts, and token metadata at one coherent slot/source. Reject missing accounts, mixed slots, stale prices, oracle disagreement, and unknown Token-2022 transfer-fee state.
4. **Protocol risk adapters** — Kamino and Marginfi must calculate health independently. Never feed Marginfi weighted maintenance health into Kamino LTV/BF formulas.
5. **Pair selector** — choose debt reserve and seizeable collateral according to protocol priority rules; reject zero-LTV/non-seizeable collateral and unsupported reserve states.
6. **DEX route engine** — exact-input / exact-output quotes over real pool state, depth-aware impact, all pool/protocol/token fees, and executable account lists. No spot-price-only profit estimates.
7. **Borrow optimizer** — optimize repay/flash amount over close-factor, per-instruction debt caps, available flash liquidity, pool depth, token integer boundaries, and route discontinuities. Re-quote exact candidate sizes.
8. **Profit and risk gate** — compute integer net profit in the flash-loan asset; include flash fee, DEX fees, protocol liquidation fee, priority/base fee converted with a verified rate, tip, slippage, and expected failure cost. Unknown cost means reject.
9. **Unsigned transaction planner** — create an ordered instruction plan, derive the exact account set, enforce the target transaction format/size/account/CU limits, and simulate it. This repository may inspect and simulate only; no signer or sender is added here.
10. **Feedback loop** — reconcile simulation/landed results, slot age, quote drift, CU, account locks, failure reason, and realized net profit into the off-chain models.

## 2. On-chain: atomic settlement, not discovery

The transaction invokes existing deployed programs. For a flash-funded Kamino liquidation, the intended top-level order is:

```text
[optional ATA setup / compute+message configuration]
Kamino flash borrow (debt mint, exact principal, borrow instruction index)
DEX route: acquire the debt token if the flash asset differs
Kamino refresh + liquidate obligation V2 (repay debt, seize collateral)
DEX route: sell seized collateral back to the flash asset
Kamino flash repay (same reserve, principal + exact fee)
[optional on-chain minimum-profit guard]
```

All mandatory legs must fit in **one transaction**. Do not split flash borrow, liquidation, collateral sale, and repay across transactions: atomic rollback is the safety property. The flash lender must validate the repay leg and its instruction relationship. If any swap, liquidation, or repayment fails, the transaction must revert as a whole (network transaction fees can still be charged).

The on-chain programs are responsible for facts they can authoritatively enforce at execution time: account ownership/discriminators, reserve and obligation constraints, oracle checks, token transfers, liquidation eligibility, close-factor/bonus limits, swap minimum outputs, and flash-loan repayment. Off-chain estimates are never a substitute for these checks.

### Optional custom guard program

A custom guard is **not currently implemented** and must not be implied by the off-chain profit estimate. If a strict realized minimum-profit guarantee is required, a separately audited on-chain guard can be placed after flash repayment. It should read the designated token account(s), compare final balance with a transaction-provided baseline plus minimum profit, and fail the transaction if the threshold is not met. It must validate token-program ownership, mint, authority, account identity, and replay/context assumptions. Do not add this program to this read-only repository.

## 3. Instruction ordering and composition invariants

- Flash borrow and repay are top-level instructions in the same transaction where required by the lender; calculate the borrow instruction index only after the final instruction vector is assembled.
- Refresh instructions required by the protocol must precede the liquidation instruction; use the pinned SDK/interface builder rather than hand-encoding account metas.
- Debt acquisition must complete before liquidation; collateral disposal must happen after collateral is received; repayment must happen after all required swaps.
- Do not assume a Jupiter/KSwap quote is composable just because it is quoteable. The route must expose compatible instructions, account metas, token programs, and lookup/account requirements.
- ATA creation is transaction setup only when the destination account is absent. Model rent and account-creation cost only if the transaction actually creates it; do not charge hypothetical ATA rent.
- The final transaction must be simulated against a fresh blockhash and a coherent state snapshot. Any changed obligation/reserve/oracle/pool state invalidates the candidate and requires a fresh build.
- Use the repository's selected Transaction-V1 path and its message-config budget semantics. Do not mix legacy/v0 ComputeBudget assumptions into V1. Enforce byte, account, instruction-trace, loaded-data, and compute limits before accepting a plan.

## 4. Module ownership in this repository

| Area | Location | Allowed responsibility |
|---|---|---|
| Pure liquidation math and decision | `arbitrage-lab/src/liquidation.rs` | Deterministic math, eligibility, pair selection, optimizer inputs; no RPC, keys, or I/O |
| Network discovery and decode | `arbitrage-lab/live-probe/src/liquidation_monitor.rs` | Read-only RPC, account decoding, candidate prefilter |
| CLI orchestration | `arbitrage-lab/live-probe/src/main.rs` | Read-only invocation, diagnostics, output |
| Architecture and protocol evidence | `docs/LIQUIDATION-*.md` | Contract, invariants, source links, validation record |

No on-chain program, signer, transaction sender, private key, or production executor belongs in this repository. Do not edit the separate execution repository from this task.

## 5. Data contracts between stages

- `DiscoveredObligation`: pubkey, owner, market, account-data hash, slot, source, decoded deposit/borrow reserve addresses.
- `VerifiedPositionSnapshot`: obligation + all reserves + market/eMode/elevation config + oracle observations + token extensions, all with slot/source/freshness metadata.
- `LiquidationCandidate`: protocol, obligation, debt reserve, collateral reserve, repay bounds, collateral receive bounds, health proof inputs, and explicit rejection/eligibility reason.
- `ExecutableQuote`: exact amount-in/out, route instructions or a verified route identifier, pool accounts, slot, token fee state, price impact, and all fees.
- `UnsignedLiquidationPlan`: ordered instructions, flash borrow/repay indices, account set, message version/config, expected CU/loaded bytes, minimum outputs, flash fee, cost ledger, and required minimum profit. This is a plan only, never a signed transaction.

Each contract is immutable once passed to the next stage. Any slot drift or account hash mismatch invalidates downstream artifacts.

## 6. Delivery gates

1. Discovery: private/indexed RPC scan reconciles total accounts and reports pagination, decode, missing-account, and stale-data counts.
2. Snapshot: all obligation-referenced reserves and oracle feeds are fetched coherently; independent tests cover freshness and oracle failure cases.
3. Risk: Kamino golden vectors match the pinned KLend implementation; Marginfi has independent golden vectors and no shared health formula.
4. Route/optimizer: exact quotes at boundaries and around local optima; all costs accounted once; unknown cost rejects.
5. Transaction plan: instruction order, borrow index, refresh accounts, account count, message bytes, compute, and loaded data validated.
6. Simulation: no state changes; success, failure, and min-profit behavior verified with captured logs and post-simulation balances.
7. Execution: remains outside this repository and requires separate code review, explicit authorization, key management, staged Devnet validation, and operational kill switches.

## 7. Source references

- Kamino liquidation bot workflow, fresh-price revalidation, reserve fetch, pair selection, and V2 builder: https://docs.kamino.com/build/developers/borrow/liquidations/liquidation-bot
- Kamino liquidation parameters and close-factor/bonus rules: https://docs.kamino.com/curators/markets/liquidations
- Kamino oracle freshness/TWAP controls: https://docs.kamino.com/curators/markets/configuring-oracles
- Solana transaction atomicity and limits: https://solana.com/developers/docs/core/transactions
- Solana compute and Transaction-V1 budget semantics: https://solana.com/developers/docs/core/fees/compute-budget
- CPI cost model: https://solana.com/developers/docs/core/cpi/cpi-cost-model

## Current implementation status

This is the target architecture and explicit separation contract. The pure liquidation engine and read-only Kamino discovery monitor exist. Fresh coherent reserve/oracle snapshots, exact DEX route adapters, a composed unsigned flash-liquidation transaction, and simulation parity are **not yet implemented**. Mainnet discovery is still blocked on a private/indexed RPC path. No on-chain executor or profit-guard program exists in this repository.

# Solana Arbitrage — End-to-End Lifecycle

This is the operational dependency map. Each stage consumes versioned state and produces evidence for the next stage.

## 1. Discover candidate markets

**Inputs**
- Pool/program identity and supported protocol.
- Mint pair, token program IDs and decimals.
- Pool configuration and required account layout.
- Pool state and slot/write-version provenance.

**Work**
- Discover accounts using protocol discriminators and supported filters.
- Resolve pool-to-mint relationships and associated bin arrays, tick arrays, bitmap extensions or config accounts.
- Deduplicate pools by canonical identity; reject unknown layouts and unsupported token extensions.

**Output:** candidate pool registry with account dependencies and provenance.

**Gate:** account owner, discriminator, data length and required relationships must validate. A discovered account is not proof that the pool is active or tradable.

## 2. Ingest and normalize state

- Subscribe to account updates and maintain a coherent local state view.
- Track slot, write version where available, commitment, update order and fork/dead-slot signals.
- Reject stale, duplicate, out-of-order or mixed-snapshot state.
- Fetch missing accounts only through a policy that preserves snapshot consistency; do not silently combine unrelated RPC snapshots.

**Output:** immutable quote snapshot containing all pool, reserve, mint and auxiliary accounts required by the route.

## 3. Quote each venue

Every adapter must quote the protocol's actual curve and fee rules—not a generic AMM approximation.

Normalized quote fields:
- `mint_in`, `mint_out`, exact-in/exact-out mode and requested raw amount.
- Consumed input, gross output and net user-received output.
- Pool fee and fee denomination; fee mode and precision.
- Token-2022 transfer fee and transfer-hook requirements.
- Price impact, end price and slippage constraint.
- Required account metas, writable flags and remaining accounts.
- Snapshot slot/state version and pinned SDK/program provenance.

Never combine quote results from incompatible snapshots or subtract fees already embedded in net output a second time.

## 4. Compose routes and detect cycles

For a cycle A → B → A:
`B_out = Q1(A_in, S1)` and `A_out = Q2(B_out, S2)`.

A route is not profitable merely because the displayed spot prices differ. Compose exact integer quotes for every leg, preserving each intermediate mint's raw units. Search only routes whose account and instruction requirements can be satisfied.

Existing catalogued algorithm names include `marginal_rate`, `bellman_best_cycle` and `compose_quotes`. These are catalog/algorithm identifiers; check the relevant implementation source before treating a named function as present in a particular codebase.

## 5. Size the route

Objective:
[
Pi(x)=V(\text{cycleOutput}(x)-x-\text{flashFee}(x))-C_{network}(x)-C_{tip}(x)-C_{other}(x)-R(x)
]

- Use integer raw amounts and checked wide intermediates.
- Bound size by lender liquidity, each leg's depth, token constraints, transaction size, account count, CU and risk caps.
- DLMM bin and CLMM tick transitions create piecewise behavior. Evaluate boundary candidates; do not apply one smooth Newton/gradient optimizer across discontinuities.
- A single-bin closed-form warm start is not a general multi-bin or multi-hop optimizer.
- Re-quote every candidate against the same snapshot and exact protocol math.

## 6. Build atomic transaction

For Kamino KLend flash loans, the documented design is one transaction with borrow, swaps and repay. The repay instruction references the actual top-level borrow instruction index in the final instruction vector.

Typical construction sequence:
1. Compute-budget instructions.
2. Required ATA/token setup instructions.
3. Flash borrow.
4. Swap legs.
5. Flash repay.
6. Other permitted instructions only after checking exact program semantics and account constraints.

Recompute the borrow index after the complete instruction list is finalized. Do not split the loan across transactions or Jito bundle members. Validate account order and required remaining accounts against the pinned builder/IDL.

## 7. Simulate and admit

Before signing/submitting:
- Simulate the exact final instruction list and account metas.
- Check program errors, logs, CU, account locks, packet size and lookup-table behavior.
- Verify repayment coverage and conservative net profit after all known costs.
- Reject partial fills, stale state, missing accounts, unknown fees and any quote/simulation mismatch beyond explicit tolerance.

Simulation success is not a landing guarantee and is not proof of realized profitability.

## 8. Submit and observe

- Choose the configured transaction delivery path and fee policy.
- Keep Solana base fee, priority fee and Jito tip separate.
- Record signature, slot, confirmation status, logs and actual pre/post token balances.
- Handle processed failures as costs; atomic rollback does not refund the network fee.

## 9. Reconcile actual P&L

For each mint, compute raw token-account deltas separately. Convert costs to the quote currency using a conservative same-snapshot valuation. Do not add raw units from different mints.

`net_profit = realized_value_delta - base_fee - priority_fee - tip - flash_fee - transfer_fees - other_costs`

Avoid double subtraction: a pool fee already reflected in a net quote/output must not be charged again. Keep residual intermediate tokens explicit; do not count pre-existing wallet inventory as route profit.

## 10. Audit trail

Persist:
- snapshot slots and account hashes;
- protocol/SDK/IDL revisions;
- route and raw quote inputs/outputs;
- fee ledger and rounding decisions;
- final ordered instruction list and borrow index;
- simulation result, CU and logs;
- signature/landing state and actual balance deltas;
- decision/rejection reason.

A strategy is not validated until differential quote tests, simulation, controlled execution and balance reconciliation agree for the pinned version.

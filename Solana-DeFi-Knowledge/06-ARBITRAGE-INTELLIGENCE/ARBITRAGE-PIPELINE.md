# Arbitrage Pipeline and Economic Admission

## 1. Pool universe and graph

Represent each supported pool as a directed pair of token edges with protocol identity, state dependencies, fee model, and liquidity model. A negative-log marginal-rate cycle is only a candidate-generation technique; it is not an executable profit result.

Start with two-pool A→B→A cycles for the initial supported DEX pair. Expand to more legs only after exact quotes, account budgets, compute, and transaction size are validated.

## 2. Exact quote chain

For input amount x:

```text
amount_1 = quote_exact_in(pool_1, x, snapshot)
amount_2 = quote_exact_in(pool_2, amount_1.net_output, snapshot)
...```

Use the actual net output semantics from each adapter. If the transaction composer cannot pass the actual first-leg token delta into the next leg, use a conservative guaranteed amount or an audited on-chain executor. Never allow pre-existing wallet inventory to silently subsidize an underfunded route.

## 3. Sizing

The objective is maximum conservative net profit, not maximum gross output.

- Bound input by lender liquidity, route depth, mint constraints, transaction account count, message size, compute, and configured risk caps.
- For DLMM, evaluate bin and bin-array breakpoints; for CLMM, evaluate tick boundaries; for CPMM, use exact integer quotes.
- Evaluate both sides of discrete breakpoints.
- Use deterministic integer search and exact protocol quote functions.
- Do not apply a smooth Newton/gradient optimizer across discontinuous bin/tick/fee transitions.
- Requote the final candidate from one coherent snapshot.

## 4. Fee ledger

Track raw token deltas by mint; never add raw units from different mints.

Separate:

- Pool trade fee.
- Flash-loan fee.
- Token-2022 transfer fee and withheld amount.
- Base signature fee.
- Priority fee.
- Jito/provider tip.
- ATA/setup/rent funding and actual non-refundable costs.
- Any other route-specific cost.

Do not double-subtract fee allocations already reflected in net quote output. Convert network costs into the profit denomination using a documented conservative valuation from the same decision snapshot. Unknown costs are not zero.

## 5. Candidate admission gates

Reject unless all conditions pass:

- Required account state is present, validated, and sufficiently fresh.
- All legs use a consistent snapshot.
- Exact-in quote chain is valid for the candidate amount.
- Available depth and lender liquidity cover the route.
- All fee components are known and accounted for.
- Conservative net profit exceeds configured minimum plus risk buffer.
- Required accounts, transaction size, compute budget, and lookup-table resolution fit constraints.
- Token programs/extensions and transfer hooks are supported.
- No unsupported partial fill or unhandled residual inventory.
- Risk limits and kill switch permit evaluation/submission.

## 6. Execution lifecycle

```text
Candidate -> exact re-quote -> size -> fee ledger -> risk admission
          -> compose final instruction list -> resolve accounts/ALTs
          -> simulate exact compiled message -> final freshness check
          -> sign/submit -> confirm -> reconcile actual token deltas
```

For a lender requiring atomic flash loans, borrow, swaps, and repay belong in the same transaction. Compute the repay instruction index only after the full top-level instruction list is finalized. Simulation must use the exact compiled transaction intended for submission.

## 7. Operating modes

- Research: no live state dependency.
- Shadow: live state and quote evaluation; no signing/submission.
- Devnet: disposable wallet and capped funds only.
- Mainnet canary: explicit cap, runtime limit, kill switch, and no implicit retry.
- Production: only after repeated evidence, independent review, and explicit operator authorization.

Never claim profitability from gross spread, a quote, a backtest, or a single Devnet transaction.

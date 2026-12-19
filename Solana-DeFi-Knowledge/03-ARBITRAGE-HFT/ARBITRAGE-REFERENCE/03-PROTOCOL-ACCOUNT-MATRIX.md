# Protocol and Account Dependency Matrix

This matrix summarizes the repository's current captured knowledge. It is not a substitute for the pinned IDL and exact SDK builder.

| Venue / primitive | State required for quote | Boundary / auxiliary accounts | Fee concerns | Reference in repository |
|---|---|---|---|---|
| Raydium CPMM | pool state, vault balances, config, mint/token program data | exact swap account contract and any token extensions | pool fee, protocol/fund allocation, Token-2022 transfer fee | `knowledge/raydium/products/cpmm/`, function catalog |
| Raydium CLMM | pool state, sqrt price, liquidity, current tick | ordered tick arrays, bitmap extension as applicable, mint/token state | swap fee, dynamic fee where applicable, transfer fee | `knowledge/raydium/products/clmm/`, function catalog |
| Raydium AMM v4 | AMM state, vaults, market/orderbook state as required by path | market accounts and exact instruction metas | venue fee semantics; Token-2022 support differs from CPMM/CLMM | `knowledge/raydium/products/amm-v4/` |
| Meteora DLMM | pair state, active bin, bin step, volatility/fee state | required bin arrays and bitmap extension when crossing boundaries | base + variable fee, collect-fee mode, token transfer fee | `02-METEORA/dlmm-accounts.md`, `dlmm-instructions.md`, `dlmm-formulas.md` |
| Meteora DAMM v2 | pool/config, price/range and fee scheduler state | exact swap accounts and token extension data | base/dynamic/protocol/referral and transfer fees | `02-METEORA/damm-v2-accounts.md`, `damm-v2-formulas.md` |
| Meteora DBC | curve/config, virtual reserves or active segment, activation state | exact-in/out path accounts and migration-related state | scheduled/dynamic fees and transfer fees | `02-METEORA/dbc-formulas.md`, `dbc-sdk-reference.md` |
| Meteora DLMM Pro | pool/tick state and product-specific config | tick arrays, bitmap and typed remaining-account slices | product-specific dynamic fee and transfer extensions | `03-ARBITRAGE-HFT/DLMM-PRO-*` |
| Kamino KLend flash loan | reserve state, available liquidity, status and fee configuration | exact reserve/token accounts; borrow/repay account order | current fixed-point lender fee and repayment validation | `01-KAMINO/flash-loans.md`, `KAMINO-FLASH-LOAN-INSTRUCTION-CONTRACT.md` |
| Jito delivery | selected provider endpoint and current bundle contract | tip account and ordered transaction payload | tip separate from priority fee | `knowledge/jito/block-engine/low-latency-transaction-send.md` |

## Account-state validation

For each account, validate:
- owner program and discriminator;
- expected data length/layout for the pinned version;
- mint and vault relationships;
- token program and extension compatibility;
- required writable/signer flags and remaining-account ordering;
- state freshness and coherent context slot;
- any bitmap/tick/bin array boundary requirements.

A pool address alone is insufficient to quote safely. Missing required accounts must produce a typed rejection, not a partial quote.

## Flash-loan instruction invariants

The repository's Kamino design and instruction-contract references state:
- borrow and repay are top-level instructions in the same transaction;
- repay references the borrow's actual top-level instruction index;
- index is calculated after final instruction ordering;
- reserve, principal and account ordering must match the borrow contract;
- unsupported reserve state, insufficient liquidity or stale state must reject.

See `KAMINO-FLASH-LOAN-INSTRUCTION-CONTRACT.md` for the detailed captured contract.

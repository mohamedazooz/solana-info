# Runtime errata for atomic arbitrage — 2026-12-20

This index covers runtime facts needed by atomic arbitrage. It does **not** rewrite the 1229 Agave Rust files or the 4342 `.firecrawl` captures.

Overlapping copies:

- `C:\Users\azoozz\Projects\solana-info\knowledge`
- `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge\knowledge`

## Transaction versions

| Fact | legacy / v0 | v1 |
| --- | --- | --- |
| Max serialized size | 1232 bytes | 4096 bytes |
| Address lookup tables | v0 yes; legacy no | no |
| Resource limits | ComputeBudget instructions | message `transactionConfig` |
| Priority fee | micro-lamports per CU | total lamports |
| ComputeBudget instructions | configure resources | successful no-ops for resource accounting |
| Unset CU / loaded-accounts limits | runtime defaults | 0; transaction fails unless set |
| base58 send | 1232 | still 1232; use base64 for v1 |

Activation: `txv1` mainnet 2026-09-15, epoch 1035. Sources re-fetched 2026-12-20:

- https://solana.com/upgrades/larger-transaction-sizes
- https://solana.com/developers/docs/core/transactions/versioned-transactions
- https://raw.githubusercontent.com/solana-foundation/solana-improvement-documents/main/proposals/0385-transaction-v1.md

Local evidence: `Anza-Docs/agave/rpc/src/rpc.rs` keeps base58 at the 1232-byte packet size and raises the base64 cap to cover 4096-byte v1 transactions.

On 2026-12-20 the curated Raydium pages were rewritten in place so the body itself states the versioned limits: 1232 for legacy/v0 and base58 send, 4096 for v1, no ALT on v1, and v1 priority fee as total lamports.

## Raydium facts resolved on 2026-12-20

- AMM v4 has **no fund share**. Split is 88% LP / 12% protocol. https://docs.raydium.io/products/amm-v4/fees
- Stable AMM prices from a **lookup table**, not a closed-form stableswap curve. https://docs.raydium.io/products/stable/math
- `priority-fee-tuning.md` CU numbers are estimates. Live CPI page measurement date **2026-09-09**: CPMM `swap_base_input` ~23,000 CU. https://docs.raydium.io/integration-guides/cpi-integration
- `cpmm/math.md` documents rounding direction. The identifiers `mul_div_floor` / `mul_div_ceil` are **not** named in this Raydium capture.

## What was left intact

- Raw `.firecrawl` captures
- Agave Rust sources, except reading `rpc/src/rpc.rs` as local evidence
- Historical Anza page `pages/proposals/versioned-transactions.md` now states both the historical 1232-byte v0/packet limit and the current v1 4096-byte runtime in the body

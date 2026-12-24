# Knowledge correction log — 2026-12-20

Overlapping curated copies:

- `solana-info/Solana-DeFi-Knowledge`
- `SOLANA-HFT/main-knowledge/Solana-DeFi-Knowledge`

Plan: `solana-info/docs/research/MAIN-KNOWLEDGE-CORRECTION-PLAN.md`

## Unique files kept unique

- `03-ARBITRAGE-HFT/HFT-FUNCTION-CATALOG.md` — solana-info only
- `00-INDEX/CODE-COMPARISON-2026-12-15.md` — main-knowledge only

## Corrections applied to both copies

- Kamino flash fee: 0.001% is a market example. Live fee is `flashLoanFeeSf` U68F60. `u64::MAX` disables flash loans. CPI is forbidden. `flash_ixs.rs` checks constraints and does not compute the fee.
- DAMM v1: official off-chain IDL is present at `04-REFERENCES/MeteoraAg-damm-v1-sdk-ts-client-src-amm-idl.json`. No IDL was fabricated. On-chain Anchor IDL PDA absence remains a separate fact.
- DBC captures cite moving `main`. No commit pin exists in the manifest. None was invented.
- Mintlify JSON tails were removed from curated Kamino/Meteora pages after confirming the Markdown body remained. Formula bodies were preserved.
- Transaction v1 runtime facts were written into the body of `03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`.
- Follow-up on 2026-12-20: corrections were applied in the file bodies, not only as sidecar errata blocks.
- Follow-up execution on 2026-12-20: Raydium `products/routing/overview.md`, `products/routing/fees.md`, and `protocol-overview/architecture.md` now state Stable lookup-table pricing in the body. The vendored `SOLANA-HFT/Solana-DeFi-Knowledge/01-KAMINO/flash-loans.md` body now matches the corrected live `flashLoanFeeSf` fact.

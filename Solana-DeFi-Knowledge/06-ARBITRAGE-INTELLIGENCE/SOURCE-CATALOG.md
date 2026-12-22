# Source Catalog and Knowledge Map

## Purpose

Provide one navigable map of the existing knowledge base. Do not copy raw captures into this folder: the original source files remain canonical, avoiding divergent duplicates. Add new captures to their existing protocol folders and register them here and in [00-INDEX/COVERAGE.md](../00-INDEX/COVERAGE.md).

## Primary synthesis documents

| Topic | Canonical file |
|---|---|
| Function inventory and code-match notes | [03-ARBITRAGE-HFT/HFT-FUNCTION-CATALOG.md](../03-ARBITRAGE-HFT/HFT-FUNCTION-CATALOG.md) |
| Protocol quote math | [03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md](../03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md) |
| Atomic arbitrage and fee ledger | [03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md](../03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md) |
| Kamino + DLMM execution design | [03-ARBITRAGE-HFT/KAMINO-DLMM-FLASH-LOAN-EXECUTION-DESIGN.md](../03-ARBITRAGE-HFT/KAMINO-DLMM-FLASH-LOAN-EXECUTION-DESIGN.md) |
| Rust algorithms and workspace design | [03-ARBITRAGE-HFT/RUST-HFT-WORKSPACE-AND-ALGORITHMS.md](../03-ARBITRAGE-HFT/RUST-HFT-WORKSPACE-AND-ALGORITHMS.md) |
| Quote/simulation/execution test plan | [03-ARBITRAGE-HFT/QUOTE-SIMULATION-EXECUTION-TEST-PLAN.md](../03-ARBITRAGE-HFT/QUOTE-SIMULATION-EXECUTION-TEST-PLAN.md) |
| SOLANA-HFT integration blueprint | [03-ARBITRAGE-HFT/SOLANA-HFT-INTEGRATION.md](../03-ARBITRAGE-HFT/SOLANA-HFT-INTEGRATION.md) |
| Current next steps and evidence status | [00-INDEX/NEXT-STEPS.md](../00-INDEX/NEXT-STEPS.md) |
| Capture coverage ledger | [00-INDEX/COVERAGE.md](../00-INDEX/COVERAGE.md) |
| Source/version/commit manifest | [04-REFERENCES/SOURCE-VERSION-MANIFEST.md](../04-REFERENCES/SOURCE-VERSION-MANIFEST.md) |

## Protocol source areas

| Protocol / product | Existing knowledge area | Initial role |
|---|---|---|
| Kamino KLend | [01-KAMINO](../01-KAMINO/) | Flash-loan reserve state, fee calculation, borrow/repay contract |
| Meteora DLMM | [02-METEORA](../02-METEORA/) | Bin liquidity, active bin, arrays, bitmap, dynamic fees |
| Meteora DAMM v2 | [02-METEORA](../02-METEORA/) | Constant-product/range constraints, fee modes, Token-2022 |
| Meteora DBC | [02-METEORA](../02-METEORA/) | Bonding curve, virtual reserves, migration and fee schedule |
| Meteora DLMM Pro | [02-METEORA](../02-METEORA/) | Distinct program/SDK/account contract; do not assume DLMM compatibility |
| Raydium products | [knowledge/raydium](../knowledge/raydium/) | CPMM, CLMM, AMM v4, stable, routing and Token-2022 |
| Jito | [knowledge/jito](../knowledge/jito/) | Bundle submission and tip/auction behavior |
| Solana / Anza | [Anza-Docs](../../Anza-Docs/) | Runtime, transaction, compute and fee semantics |

## Official source repositories

Use the exact pinned revisions in [SOURCE-VERSION-MANIFEST.md](../04-REFERENCES/SOURCE-VERSION-MANIFEST.md) where available. Repository names below are navigation roots, not a claim that every branch or release has been audited.

- [MeteoraAg](https://github.com/MeteoraAg)
- [Raydium](https://github.com/raydium-io)
- [Kamino Finance](https://github.com/Kamino-Finance)
- [Orca](https://github.com/orca-so)
- [Jito Labs](https://github.com/jito-labs)
- [Anza](https://github.com/anza-xyz)
- [Solana](https://github.com/solana-labs)

## Evidence labels

- `OFFICIAL_DOCUMENTED`: behavior or formula stated in official documentation.
- `SOURCE_CODE_VERIFIED`: behavior confirmed in the relevant source code or generated IDL at a pinned revision.
- `DERIVED_FORMULA`: a derivation or accounting composition, not necessarily the program's exact implementation.
- `ENGINEERING_RECOMMENDATION`: architecture or safety guidance.
- `UNVERIFIED_VERSION_SENSITIVE`: must be rechecked against the deployed program and pinned dependencies.

## Coverage truthfulness

The coverage ledger records mapped URLs separately from pages actually captured. A mapped page is not a captured page; a captured page is not proof of current deployment behavior. Keep scrape failures, missing pages, stale sources, and unresolved provenance explicit.

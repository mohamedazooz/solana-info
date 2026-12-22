# Solana Arbitrage Intelligence

**Status:** Architecture and knowledge-organization specification  
**Scope:** Research, protocol knowledge, function registry, live market-state ingestion, quote validation, route discovery, and execution-readiness evidence.  
**Primary implementation target:** `mohamedazooz/SOLANA-HFT`

## Purpose

Turn the existing Solana DeFi knowledge base into a traceable engineering system that developers and agents can use without re-researching or silently re-implementing protocol behavior.

This folder is an **index and operating specification**, not a replacement for the existing source captures. Existing Markdown, IDLs, SDK snapshots, source excerpts, manifests, reports, and test evidence remain in their original locations. The documents here link to and normalize that material; they do not delete, overwrite, or claim to reproduce every upstream page.

## Architecture

```text
Official docs / SDKs / IDLs / program source
                  |
                  v
        Knowledge Source Registry
                  |
                  v
       Function & Account Registry
                  |
          version / provenance
                  |
                  v
       Protocol Adapter Contracts
                  |
                  +----------------------------+
                  |                            |
                  v                            v
       Live Account Ingestion          Offline fixtures
       WebSocket + bootstrap RPC       SDK/source test vectors
                  |                            |
                  +-------------+--------------+
                                v
                    Slot-consistent snapshots
                                |
                                v
                   Exact protocol quote engine
                                |
                                v
                  Route search + integer sizing
                                |
                                v
                  Fee ledger + risk admission
                                |
                                v
                  Transaction composer/simulator
                                |
                                v
                 Shadow / Devnet / controlled live
```

## Documents

| File | Responsibility |
|---|---|
| [SOURCE-CATALOG.md](./SOURCE-CATALOG.md) | Canonical map of existing knowledge, evidence, and source repositories |
| [FUNCTION-REGISTRY.md](./FUNCTION-REGISTRY.md) | Function inventory fields, status model, and evidence requirements |
| [PROTOCOL-ADAPTER-CONTRACT.md](./PROTOCOL-ADAPTER-CONTRACT.md) | Common adapter boundary without flattening protocol-specific math |
| [MARKET-STATE-INGESTION.md](./MARKET-STATE-INGESTION.md) | Live account state, snapshots, freshness, and update flow |
| [ARBITRAGE-PIPELINE.md](./ARBITRAGE-PIPELINE.md) | Quote, route discovery, sizing, fee accounting, and execution gates |
| [VALIDATION-MATRIX.md](./VALIDATION-MATRIX.md) | Required correctness, differential, integration, and operational tests |
| [IMPLEMENTATION-ROADMAP.md](./IMPLEMENTATION-ROADMAP.md) | Phased adoption plan and ownership boundaries |

## Non-negotiable rules

1. A captured document is evidence, not executable truth. Verify the pinned SDK and deployed program version before relying on it.
2. Every protocol-sensitive fact must carry a provenance label: `OFFICIAL_DOCUMENTED`, `SOURCE_CODE_VERIFIED`, `DERIVED_FORMULA`, `ENGINEERING_RECOMMENDATION`, or `UNVERIFIED_VERSION_SENSITIVE`.
3. Preserve integer arithmetic, fixed-point formats, and protocol-specific rounding. No floating-point token accounting.
4. Unknown fee or account fields remain unknown; never silently coerce them to zero.
5. Every route quote must use one coherent, immutable, slot-consistent state snapshot.
6. Discovery and research are off the trading hot path. No scraping, broad HTTP discovery, or SDK loading in the quote/submit path.
7. A negative-log graph cycle is only a candidate. Exact amount quotes, depth, all fees, transaction constraints, and simulation decide admission.
8. Atomic execution must borrow, swap, and repay in one Solana transaction where the lender requires it. Recompute instruction indices after final instruction assembly.
9. A quote or simulation is not proof of repeatable profitability. Keep shadow, Devnet, and mainnet canary evidence distinct.
10. Never place secrets, private keys, provider credentials, or funded wallet material in this repository.

## Current scope boundary

Initial implementation should focus on the already documented path: Meteora DLMM + Raydium CPMM/CLMM, with Kamino KLend flash-loan integration where appropriate. Add protocols only after their account layouts, quote math, SDK versions, instruction contracts, and tests are evidenced.

This architecture does not claim that all Solana DeFi protocols are covered or that the current repository is production-ready.

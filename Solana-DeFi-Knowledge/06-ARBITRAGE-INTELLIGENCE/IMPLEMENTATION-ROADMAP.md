# Implementation Roadmap

## Phase 0 — Inventory and baseline

- Read the knowledge-base README, AGENTS.md, KNOWLEDGE_INDEX, coverage ledger, and source/version manifest.
- Enumerate existing Markdown, IDLs, SDK manifests, raw captures, scripts, and reports.
- Deduplicate only the index/catalog view; do not delete or rewrite original captures.
- Establish current SOLANA-HFT main SHA and test baseline independently.
- Output: source catalog, coverage gaps, and a baseline report.

## Phase 1 — Source and version registry

- Normalize official repository, commit, tag, crate/package, IDL hash, program ID, and deployment provenance.
- Record stale, unknown, failed, or incomplete sources honestly.
- Add scheduled/offline source refresh; never run scraping in the trading process.
- Output: reproducible source manifest and refresh report.

## Phase 2 — Function and account registry

- Extract function signatures, account layouts, instruction discriminators, account ordering, remaining accounts, fee fields, and rounding rules.
- Match each upstream function to its SOLANA-HFT implementation path.
- Track status using FUNCTION-REGISTRY.md.
- Output: per-protocol function/account registry and implementation gap matrix.

## Phase 3 — Protocol adapter verification

Recommended initial order:
1. Meteora DLMM.
2. Raydium CPMM.
3. Raydium CLMM.
4. Kamino KLend flash-loan builder and reserve fee parity.

For each adapter, pin the upstream SDK and validate exact quote and instruction behavior before enabling route discovery.

## Phase 4 — Live state correctness

- Trace WebSocket ingestion through decoder, AccountStore, dependency index, snapshot builder, and quote worker.
- Enforce owner/layout checks, freshness, slot consistency, reconnect, and fork invalidation.
- Keep RPC bootstrap/recovery outside the quote hot path.
- Output: reproducible live-state and fault-injection evidence.

## Phase 5 — Arbitrage discovery and sizing

- Start with two-pool A→B→A.
- Add exact amount quotes, route depth, integer sizing, discrete boundary evaluation, and complete fee ledger.
- Add longer cycles only when transaction constraints and quote chaining are proven.
- Output: deterministic candidate reports with reject reasons.

## Phase 6 — Simulation and execution

- Compose borrow/swap/repay atomically when using a flash loan.
- Simulate the exact compiled message and record accounts, ALTs, CU, logs, slot, and blockhash.
- Reconcile quote, simulation, and actual token deltas.
- Output: controlled Devnet and shadow/canary evidence.

## Phase 7 — Expansion

Only after initial routes are verified, evaluate Orca Whirlpool, additional Raydium/Meteora products, and other protocols. Each addition needs its own source pin, account registry, adapter, differential tests, and execution constraints.

## Repository boundaries

- This knowledge repository owns source captures, research, registries, architecture, and validation specifications.
- SOLANA-HFT owns production Rust adapters, live ingestion, quote/routing/optimizer, transaction building, simulation, and runtime execution.
- Do not scaffold duplicate production crates in this knowledge repository.
- Do not merge changes into SOLANA-HFT as part of a knowledge-only PR.

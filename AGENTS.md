# solana-info — Agent Router

This repo is a research/knowledge platform plus a **read-only** arbitrage
lab. It never signs or submits transactions. Live execution lives only in
`C:\Users\azoozz\Projects\SOLANA-HFT` behind its own gates (mainnet live
is hard-disabled in code there).

## Knowledge hierarchy (do not merge or hand-edit generated trees)

- `Solana-DeFi-Knowledge/` — curated rules + protocol captures (source
  discipline in its `AGENTS.md`).
- `knowledge/` — bot-generated mirror (Raydium/Jito); regenerated daily by
  `.github/workflows/knowledge.yml`. Do not hand-edit.
- `Anza-Docs/` — Agave archive: `Anza-Docs/source/src` = original docs
  (historical snapshots stay byte-identical), `Anza-Docs/pages/` =
  curated corrected copies, `Anza-Docs/agave/` = client code at a pinned
  commit. Runtime facts:
  `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md`.
- `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge\` — separate repo's
  copies; never edit from here.

## Code map

- `arbitrage-lab/` — pure offline decision crate (no network, no keys).
- `arbitrage-lab/live-probe/` — read-only Mainnet probe: discovery, exact
  quotes, fee ledger, unsigned Transaction-V1 build, optional simulate.
- Plan of record: `docs/FLASHLOAN-ARBITRAGE-MODERN-PLAN-2026-12-24.md`.

## Hard rules in this repo

- No signing, no broadcasting, no keypairs, no `sendTransaction`.
- Exact integer math for quotes/fees/profit; unknown cost = reject.
- One same-source, same-slot snapshot per route; never merge slots.
- Transaction V1: 4096B, no ALT, priority fee = total lamports in
  message config (legacy/v0 1232B rules do not apply to v1 paths).
- Token-2022 terms must be fetched or the quote fails closed.
- Never print or commit secret values. `.env` key *names* only in reports.

## Defaults

- Ingestion default is WebSocket. Yellowstone/Geyser gRPC exists in
  SOLANA-HFT only as an opt-in `geyser` feature, off the production
  quote path — referenced here for awareness, not built here.
- "Supervisor: execute directly" waives the factory Phase-1 halt.
- Select work skills from `C:\Users\azoozz\.cursor\skills\` by frontmatter
  trigger (`solana-*`, `meteora-*`, `run14-*`, ...); project subagents in
  `.cursor/agents/`.

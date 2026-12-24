# Anza / Agave runtime errata for atomic arbitrage — 2026-12-20

The 128 published pages under `pages/` are overlapping curated captures. The 1229 Agave Rust files were **not** rewritten function-by-function.

## Facts needed by atomic arbitrage

- Packet / legacy / v0 serialized size remains 1232 bytes. The curated page `pages/proposals/versioned-transactions.md` now states that historical limit and the current v1 4096-byte runtime in the body.
- Transaction v1 raises the size to 4096 bytes, removes ALT, and moves resource limits into message config. SIMD-0385 status: Activated. Mainnet activation 2026-09-15 epoch 1035.
- Local client evidence: `agave/rpc/src/rpc.rs` documents that base58 encoding was not increased for v1 and remains capped at the 1232-byte packet size; base64 is capped for 4096-byte v1 transactions.
- Runtime constants previously inventoried from `agave/program-runtime/src/execution_budget.rs` remain the local source for CU / heap / loaded-accounts ceilings. They were not re-derived in this correction pass.

## Copies

- `C:\Users\azoozz\Projects\solana-info\Anza-Docs`
- `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge\Anza-Docs`

See also `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md`.

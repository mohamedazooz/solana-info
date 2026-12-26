# Knowledge Base Index — arbitrage-lab audit (2026-12-24)

Index of the knowledge/code sources this audit verified against. Generated
trees were not hand-edited (`knowledge/` mirror, `Anza-Docs/source/`
snapshots). Live execution knowledge lives in SOLANA-HFT and was only read
as reference, never edited from this repo.

## Hierarchy (per AGENTS.md)

| Tree | Role | Discipline |
|---|---|---|
| `Solana-DeFi-Knowledge/` | Curated rules + protocol captures (source of truth for formulas/layouts) | Edit only with source discipline in its `AGENTS.md` |
| `knowledge/` | Bot-generated mirror (Raydium/Jito), daily regen via `.github/workflows/knowledge.yml` | Do not hand-edit |
| `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md` | Runtime facts overriding stale docs (Tx V1, CU, priority) | Errata discipline |
| `Anza-Docs/source/src` | Original Agave docs (historical, byte-identical) | Never edit |
| `Anza-Docs/pages/` | Curated corrected copies | Edit with care |
| `Anza-Docs/agave/` | Client code at pinned commit (runtime limits source) | Pinned snapshot |
| `docs/FLASHLOAN-ARBITRAGE-MODERN-PLAN-2026-12-24.md` | Plan of record (Arabic) | Superseded only by newer dated plan |
| `docs/ARBITRAGE-C4.md` | Architecture record (C4) | Append dated addenda |

## Protocol captures used (Solana-DeFi-Knowledge)

- DLMM formulas/fees: `02-METEORA/dlmm-formulas.md` (fee denominator 1e9,
  variable fee, split_fee semantics, collect_fee_mode).
- DAMM v2 (cp-amm): `02-METEORA/damm-v2-formulas.md` (raw sqrt price
  identities A=L/S, B=L·S/2^128; FeeMode matrix; fee caps by version).
- Kamino KLend: `01-KAMINO/flash-loans.md` + audit notes (U68F60 fee,
  `u64::MAX` disabled sentinel, reserve layout offsets).
- Raydium CLMM/CPMM: `knowledge/raydium/products/clmm/` (math.md decay
  rule, ticks-and-positions.md) + dated Anchor IDLs referenced in
  `docs/ARBITRAGE-C4.md`.
- Fee ledger/atomicity rules: `03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`,
  `03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md`.
- IDLs (account orders/discriminators): `Solana-DeFi-Knowledge/04-REFERENCES/`
  (meteora-dlmm-idl.json incl. swap2 memo_program, cp-amm IDL).

## Code map (verified by exploration, 2026-12-24)

- Pure crate `arbitrage-lab/` (zero deps, u128/i128 only):
  `src/borrow_optimizer.rs` (sizing engine), `src/venues.rs` (DLMM/DAMM v2/
  CLMM/CPMM/AMMv4 ExactRoute adapters + MultiHopRoute), `src/dlmm.rs`,
  `src/math.rs` (Kamino fee, T22 fees), `src/ledger.rs`, `src/policy.rs`,
  `src/engine.rs` (live-signing hard gate).
- Read-only probe `arbitrage-lab/live-probe/`: `src/main.rs` (pipeline,
  WS phase-2, tx benchmark, simulation gate), `src/optimizer.rs`
  (LivePool quotes, CostLedger, 2-leg + multi-hop verification),
  `src/decode.rs` (account layouts, Kamino reserve, mint TLV),
  `src/raydium.rs`, `src/tx_builder.rs` (unsigned V1 build, Kamino
  borrow/repay, Jito tip bidding model), `src/rpc.rs`, `src/snapshot.rs`,
  `src/ws_stream.rs`, `src/graph.rs`, `src/dep_index.rs`,
  `src/lazy_decay_sniper.rs` (DW-B decay-window shadow strategy).

## Contradictions found and resolved this audit

1. DAMM B→A clamp bound: comment said /2^128, code divided /2^64
   (pure + live). Code fixed to match the documented 2^128 scale.
2. CLMM limit-order inverse pricing multiplied where it must divide
   (invisible at price 1.0). Fixed; non-unit-price tests added.
3. `lz` TLV header truncation returned zero T22 fees. Fixed fail-closed.
4. RPC epoch fetch used non-existent `getEpoch` method. Fixed to
   `getEpochInfo`/`result.epoch`.
5. Catalog wording "T22 fee rounds down" superseded earlier by SPL
   source (`ceil`); math.rs already implements ceil — no change.
6. `DlmmCycleRoute` doc suggested swapping fwd/bwd pools fixes flipped
   token orientation. It does not; doc corrected.

## Addenda (2026-12-24, borrow-optimization pass)

- `docs/BORROW-OPTIMIZATION-RESEARCH.md` — data-flow map, fix-vs-replace
  decision (keep `optimize_borrow`), fee-accounting table, online sources
  + pinned-version check (Meteora DLMM formulas/accounts, Kamino flash
  loans + klend `reserve.rs`).
- `docs/LIQUIDITY-DEPTH-ANALYSIS.md` — directional depth per protocol
  (DLMM/DAMM v2/CLMM/CPMM present; AMMv4/PumpSwap via constant-product
  depth; DLMM Pro distinct model and Orca/Jupiter absent in this repo).
  Code: `arbitrage-lab/src/liquidity.rs`.
- `docs/OPTIMIZER-IMPLEMENTATION.md` — objectives/bounds/search phases,
  tie-break fix (smaller loan on equal profit), fail-closed matrix,
  parallel-eval deferral rationale with measurements.
- `docs/BORROW-SIZE-BENCHMARK.md` + raw data
  `arbitrage-lab/benchmarks/borrow-optimization-2026-12-24.{json,csv}`
  (harness: `arbitrage-lab/examples/borrow_benchmark.rs`).
- `docs/EXECUTION-SIMULATION-RESULTS.md` — today's verbatim live attempt
  (`best_route: null`, simulation not attempted, no wire built).

## Skills applied

`code-explorer`, `rust-reviewer` (mission override: fix, don't stop),
`adaptive-borrow-optimizer`, `solana-dex-arb-audit`,
`meteora-flashloan-live-profit`, principal-engineering rules, repo
`AGENTS.md` hard rules (read-only, integer math, same-slot snapshots,
Tx V1 4096B/no-ALT, T22 fail-closed, no secret values in reports).

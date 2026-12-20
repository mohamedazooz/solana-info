# Solana Arbitrage Reference — Knowledge-Base Entry Point

**Basis:** `main` at `9226d41e98b15421129184dc7956f48fd50c42dd` (2026-12-20 review snapshot).  
**Purpose:** consolidate the repository's existing Solana DeFi knowledge into a traceable engineering reference for arbitrage research and implementation. This is a documentation layer; it does not modify or claim to implement a trading bot.

## Source-of-truth policy

1. Protocol behavior is taken from the captured official documentation, IDLs and pinned source snapshots under this repository.
2. Exact integer behavior must be verified against the matching pinned SDK/program version. Conceptual equations are not sufficient for production quoting.
3. A formula catalog entry is not proof that the formula is implemented in a local adapter.
4. Every implementation decision must preserve raw token units, fixed-point precision, rounding direction, epoch/slot dependence and account requirements.
5. If a fee, account dependency, version or state input is unknown, mark it unknown and reject execution rather than treating it as zero.

## Navigation

| Document | Role |
|---|---|
| [Lifecycle map](01-ARBITRAGE-LIFECYCLE.md) | End-to-end pipeline from discovery to settlement |
| [Math and function registry](02-MATH-AND-FUNCTION-REGISTRY.md) | Named functions, formulas, units and evidence classes |
| [Protocol and account matrix](03-PROTOCOL-ACCOUNT-MATRIX.md) | Venue-specific state, account and quote requirements |
| [Coverage and evidence](04-COVERAGE-AND-EVIDENCE.md) | What is captured, what is mapped only, and remaining gaps |

## Existing primary references

- `../HFT-FUNCTION-CATALOG.md`
- `../PROTOCOL-QUOTE-MATH.md`
- `../ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`
- `../KAMINO-DLMM-FLASH-LOAN-EXECUTION-DESIGN.md`
- `../KAMINO-FLASH-LOAN-INSTRUCTION-CONTRACT.md`
- `../QUOTE-SIMULATION-EXECUTION-TEST-PLAN.md`
- `../RUST-HFT-WORKSPACE-AND-ALGORITHMS.md`
- `../../00-INDEX/COVERAGE.md`

## Non-goals

- No claim that all Kamino or Meteora documentation has been scraped.
- No claim that every catalogued formula is independently reimplemented or production-validated.
- No claim of mainnet profitability or guaranteed transaction landing.
- No changes to the repository's `main` branch; this reference is proposed on a separate branch for review.

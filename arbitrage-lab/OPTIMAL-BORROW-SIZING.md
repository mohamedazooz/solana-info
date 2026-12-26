# Optimal Borrow Sizing — implementation notes

Date: 2026-12-24

Scope: this document and code belong to `solana-info/arbitrage-lab` only.
Borrow/repay asset remains WSOL through Kamino. This optimizer does not sign
or submit transactions and does not enable Mainnet live execution.

## Implemented source tree

```text
arbitrage-lab/
├── src/
│   ├── borrow_optimizer.rs   # Exact integer objective, bounded adaptive search
│   ├── closed_form.rs        # Smooth two-leg CPMM stationary-point seed
│   ├── venues.rs             # Protocol quote adapters and MultiHopRoute composition
│   ├── liquidity.rs          # Directional depth curves and liquidity boundaries
│   ├── dlmm.rs               # DLMM bin-walk quote model
│   ├── math.rs               # Checked arithmetic and Kamino fee math
│   ├── ledger.rs              # Fee normalization into borrow-token raw units
│   ├── engine.rs              # Snapshot and admission gates
│   └── policy.rs              # Hard limits and execution policy
└── tests/
    ├── arbitrage_closed_form.rs
    ├── arbitrage_borrow_optimizer.rs
    ├── arbitrage_borrow_benchmark.rs
    ├── arbitrage_liquidity.rs
    ├── arbitrage_dlmm.rs
    ├── arbitrage_engine.rs
    ├── arbitrage_math.rs
    ├── arbitrage_optimize.rs
    └── arbitrage_snapshot.rs
```

## Search pipeline

1. Establish the feasible range from policy cap, live Kamino reserve, and
   route liquidity ceiling. Unknown reserve or costs fail closed.
2. Probe quote feasibility and evaluate endpoints.
3. Run bounded integer-geometric coarse subdivision.
4. Ask the route for optional analytical seeds. Seeds are hints only.
5. Evaluate protocol liquidity boundaries (DLMM bin exhaustion, CLMM tick
   crossings, DAMM clamp, and mapped multi-hop boundaries).
6. Refine every sampled local-peak bracket; do not assume global concavity.
7. Evaluate a small exact integer neighborhood and report the best evaluated
   objective under the hard quote-evaluation budget.
8. Re-evaluate the selected size through the live authoritative quote and
   transaction simulation path before any execution admission.

## Closed-form CPMM seed

For two constant-product legs A->B->A, normalized directional reserves
`x1,y1,y2,x2`, proportional fee factors `g1,g2`, and Kamino repayment
factor `R`:

```text
q* = (sqrt(x1*x2*y1*y2*g1*g2/R) - x1*y2)
     / (g1*y2 + g1*g2*y1)
```

The implementation in `src/closed_form.rs` uses f64 only to generate this
initial candidate. The candidate is never trusted as a quote or a profit
calculation. It is exact-quoted by the existing integer venue adapter and
competes in the same optimizer cache, fee ledger, and profitability gate.
Integer floor/ceil rounding can create broad equal-profit plateaus, so the
best raw loan amount may differ from the continuous stationary point while
producing the same or better exact net profit.

The seed is available to a two-leg `MultiHopRoute` only when both legs expose
a supported proportional constant-product model:
- Raydium CPMM with uncapped/no Token-2022 transfer fee.
- Raydium AMM v4 with its directional net reserves and configured fee ratio.

It is intentionally disabled for Token-2022 fee schedules, capped transfer
fees, DLMM, CLMM, DAMM v2, PumpSwap, Orca Whirlpool, and arbitrary multi-hop
routes. Those continue to use exact protocol quotes, liquidity boundaries,
and adaptive search. No constant-product approximation is used for DLMM bins
or concentrated-liquidity ticks.

## Profit and fee accounting

The exact objective remains denominated in WSOL raw units:

```text
net = exact_final_wsol_out
    - loan_wsol
    - live_kamino_flash_fee
    - network_and_priority_cost_in_wsol
    - configured_jito_tip_in_wsol
    - explicitly nonrecoverable costs
```

DEX trade fees and Token-2022 transfer fees already embedded in exact quote
outputs must not be subtracted a second time. Recoverable ATA rent is tracked
as transaction funding/capital, not recurring trading PnL. The Kamino fee is
read from the actual reserve's `flashLoanFeeSf`; 0.001% is not hardcoded as a
universal reserve fee. Disabled or unknown fee state rejects the candidate.

## Safety and limits

- All final quote outputs and PnL use checked integer arithmetic.
- The closed-form floating-point result is a candidate only.
- Every distinct exact quote is cached and counted against a hard budget.
- Incomplete BinArray/TickArray coverage returns infeasible/unknown, never
  zero liquidity or fabricated output.
- Mixed or stale snapshots are rejected by the live snapshot barrier.
- The optimizer cannot sign or broadcast. The runtime remains read-only /
  simulation-only until separately authorized.

## Online and open-source references checked

- Meteora DLMM BinArray / Bin layout:
  https://github.com/MeteoraAg/docs/blob/main/developer-guides/dlmm/program/accounts.mdx
- Meteora DLMM SDK exact-in / exact-out quote semantics:
  https://github.com/MeteoraAg/docs/blob/main/developer-guides/dlmm/typescript-sdk/reference.mdx
- Meteora DLMM bin traversal and active-bin model:
  https://docs.meteora.ag/core-products/dlmm/what-is-dlmm
- Raydium CLMM math and tick lattice:
  https://docs.raydium.io/algorithms/clmm-math
- Raydium CLMM program swap implementation:
  https://github.com/raydium-io/raydium-clmm/blob/master/programs/amm/src/instructions/swap.rs
- Solana priority fee calculation:
  https://solana.com/developers/docs/core/fees/fee-structure

No SDK version or IDL pin was changed as part of this patch. Any new protocol
adapter still requires a pinned-IDL/account-layout check and differential
tests against the official SDK/program implementation before use.

- Solana `simulateTransaction` RPC (unsigned simulation is supported when
  `sigVerify=false`; use base64 for large v1 wire payloads):
  https://solana.com/developers/docs/rpc/http/simulatetransaction
- Jito bundle atomicity, simulation, and tip/CU auction:
  https://docs.jito.wtf/lowlatencytxnsend/
- CFMM fee/equilibrium research (background, not an execution quote model):
  https://tik-db.ee.ethz.ch/file/a75fd46e731c9c47d58074bd4c4493b2/Optimal_Fees_for_CFMMs.pdf

The academic CFMM fee paper is context for fee competition and liquidity
allocation; the executable sizing implementation is grounded in protocol
swap math and exact quote parity, not in the paper's fee-equilibrium model.

## Verification performed on the Windows worktree

- `cargo test --all-targets` in `arbitrage-lab` after the analytical-seed priority regression was added: 102 passed, 0 failed.
- `cargo clippy --all-targets -- -D warnings` in `arbitrage-lab`: clean.
- `cargo test` in `live-probe`: 115 passed, 0 failed.
- `cargo build` in `live-probe`: successful.
- `cargo clippy --all-targets -- -D warnings` in `live-probe`: clean.
- `cargo test --release --test arbitrage_closed_form`: 2 passed.
- `git diff --check`: clean.

The live-probe compile pass also exposed a stale field access in DAS mint
enrichment: `DiscoveredPool` exposes optional `token_x/token_y`, not
`token_a_mint/token_b_mint`. The read-only enrichment loop now inserts only
present optional mints. This is a schema-correctness fix; it does not change
pool discovery or transaction behavior.

These are code/test verification results, not a claim of a profitable live
Mainnet opportunity.

### Revalidation — 2026-12-24 (analytical seed ordering)

A regression test, `every_analytical_seed_is_evaluated_before_its_stencil`,
now tracks exact quote inputs and asserts that the second analytical seed
(9,999) is evaluated. This protects against sorted-set ordering starving
later seeds under the 24-quote analytical allowance.

Post-change verification:
- `cargo test --all-targets`: 102 passed, 0 failed.
- `cargo test --test arbitrage_closed_form --test arbitrage_borrow_benchmark`
  before adding the regression: 9 passed, 0 failed.
- The new analytical-seed regression test: 1 passed.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.
- `git diff --check`: clean (Git emitted only working-tree LF/CRLF notices).

Release benchmark output (single observed run; these are not P95/median
statistics):
| Fixture | Adaptive loan / net | Adaptive evaluations | Reference loan / net | Reference evaluations |
|---|---:|---:|---:|---:|
| Synthetic two-peak | 7,777 / 2,492 | 238 | 7,777 / 2,492 | 20,000 |
| DLMM → DLMM | 4,000 / 2,570 | 140 | 4,000 / 2,570 | 4,000 |
| DLMM gap / missing bin | 1,500 / 967 | 139 | 1,500 / 967 | 4,000 |
| CPMM → CPMM | 34,348 / 2,403 | 209 | 34,348 / 2,403 | 199,001 |
| DAMM v2 B→A near clamp | 86 / -2 | 255 | 13,744 / -15 | 5,002-point grid |
| Raydium CLMM multi-tick | 12 / -2 | 255 | 36,694 / -38 | 5,002-point grid |

The CPMM and DLMM fixtures match their reference best net values with fewer
exact quotes. The synthetic two-peak fixture also matches its exhaustive
reference. DAMM v2 and CLMM remain **unprofitable** in these fixtures: the
best adaptive net is still negative. Their reference is a 5,000-step grid,
not a proof of the global optimum. The benchmark prints one timing per case;
it does not calculate P50/P95, so no percentile latency claim is made.

No signing, submission, commit, or push was performed.

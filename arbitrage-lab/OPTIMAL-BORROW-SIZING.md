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

### Revalidation — 2026-12-26 (search-shape correction)

The shared optimizer was corrected after reviewing the actual borrow-bound scale:

- Coarse interval subdivision now prioritizes the largest **relative/logarithmic span**, not the largest absolute raw-amount gap. The previous rule could spend most of a fixed quote budget near a very large reserve/policy cap and undersample small but viable loan sizes.
- Geometric probe placement uses floating point only to select candidate integer inputs. Every route quote, fee, cost and profit comparison remains exact integer arithmetic.
- The narrowly gated proportional two-leg CPMM path now uses discrete golden-section narrowing (618034 / 1000000) with exact quote evaluations. Its analytical closed-form seed remains a hint, not a trusted quote.
- DLMM, CLMM, DAMM v2, Jito/EV paths do not use global golden-section search. They retain multi-peak adaptive refinement and exact protocol liquidity-boundary candidates because bins, ticks, clamps, dynamic fees and integer rounding can make the objective piecewise or non-unimodal.
- Added regressions for a small-scale peak under a 1e12 raw cap and for golden-section convergence on a smooth unimodal exact-quote objective.

Validation on the Windows worktree:
- arbitrage-lab cargo test --all-targets: 104 passed, 0 failed.
- arbitrage-lab cargo clippy --all-targets -- -D warnings: clean.
- live-probe cargo test --all-targets: 129 passed, 0 failed.
- live-probe cargo clippy --all-targets -- -D warnings: clean.

This corrects the search allocation and adds a valid golden-section path for the smooth CPMM family. It does not certify a global optimum for an arbitrary piecewise route: that still depends on complete boundary discovery, exact quote parity, and sufficient evaluation budget. No transaction was signed or submitted.
### Live read-only validation — 2026-12-26 v20 (WSOL/USDC)

The live-probe now calls the shared sizing engine with a 1,024 distinct-quote budget per route (the library default remains 256 for other callers). The exact size ladder runs after selection against the same decoded route state and uses the authoritative route evaluator/CostLedger; ladder probes are separately counted diagnostics and do not change the optimizer winner.

Run mode: READ_ONLY_LIVE_PROBE_NO_BROADCAST, targeted WSOL/USDC, strict atomic route snapshots, Jito cost model, no transaction signing or broadcast.

Observed:
- 17 SPFA candidate cycles; 11 passed strict on-chain quote verification; 6 failed closed before a completed exact quote.
- 11 verified routes used an average of about 997 evaluations; maximum was 1,024 (hard budget).
- 139 exact size-ladder points were evaluated across verified routes. Every point had a complete cost ledger; none had positive gross or positive net profit.
- Best reported optimizer candidate was still a loss: 402 raw WSOL lamports borrowed, gross -18 lamports, net -6,019 lamports. This is a least-loss diagnostic result, not a trade.
- All 11 verified routes were rejected as NegativeSpotSpread; no profitable route was admitted.
- Discovery was intentionally limited to the WSOL/USDC pair. The on-chain WSOL index returned zero addresses in this run, while the API candidate inventory supplied 13 pools. This is not a whole-market search and cannot prove that no other Solana pair is profitable.
- Runtime log URL redaction was repaired and verified: provider query credentials no longer appear in the WSOL discovery error messages.

Interpretation:
- The previous 256-budget run saturated its search budget on most verified routes. The 1,024-budget run retained negative exact results and found no positive size in the tested ladder.
- The active Jito objective has a min-tip activation discontinuity, so the global CPMM Golden Section shortcut remains disabled for this live mode. The live Jito path uses log-span-balanced, boundary-aware, multi-peak adaptive refinement instead.
- No global-optimum claim is made for arbitrary piecewise liquidity: the result remains bounded by discovered BinArray/TickArray coverage and the hard 1,024 quote budget.

Validation after the changes:
- live-probe: 129 tests passed; Clippy clean.
- shared arbitrage-lab optimizer: 104 tests passed; Clippy clean (validated after the Golden/log-span changes).

## Devnet sizing validation — 2026-12-26

A dedicated read-only mode was added to the live-probe binary and exercised against the configured Helius Devnet endpoint:

```powershell
cargo run -- --devnet-probe
```

This mode does not sign or broadcast. It discovers the WSOL Kamino reserve by mint under the Kamino KLend program, verifies the reserve's SPL vault owner/mint/balance, discovers WSOL Meteora DLMM LbPairs from on-chain program accounts, and then re-reads both route pools, both BitmapExtensions, selected directional BinArrays, and the Kamino reserve/vault in one `getMultipleAccounts` request (maximum 100 accounts) before constructing each two-leg DLMM quote.

Observed Devnet snapshot:
- Kamino WSOL reserve: `12d1nchZHTfirGfYPms4Txod173QUPze4F6LEwDjxXHT`.
- Reserve available amount and SPL vault balance both reported `21,088,815,991` raw WSOL units (21.088815991 SOL).
- `flash_loan_fee_sf = 0` on this Devnet reserve; this is the on-chain decoded Devnet value and must not be assumed to match Mainnet.
- WSOL DLMM scan returned 9,247 unique LbPair accounts; 9,210 decoded with active status, across 6,981 counterpart mints.
- A bounded sample of 12 candidate two-pool cycles was evaluated. Two completed exact quotes; zero produced positive net profit at or above the Devnet probe floor of 0.001 WSOL.
- One completed route had only 138 raw lamports of quote reachability. Its optimizer's dust result was below the 0.001 WSOL viability floor and is not an opportunity.
- Another completed route was quoteable through 20,000,000 raw WSOL (0.02 SOL), but returned net `-2,083,227` lamports at that size after the 5,000-lamport base fee; larger probes were rejected because additional populated BinArrays beyond the bounded snapshot coverage were not fetched. This is a conservative coverage rejection, not proof that the pool has no deeper liquidity.

Interpretation: the observed Kamino reserve cap (21.09 SOL) is much larger than the executable depth of the sampled DLMM routes. The immediate bottleneck is route-side directional BinArray liquidity and/or negative round-trip price edge, not the Kamino reserve. The optimizer must report reserve cap, fetched quote-coverage cap, and true route liquidity separately; never present the optimizer's least-loss dust point as a profitable loan.

The current Devnet probe is intentionally bounded to the top four WSOL counterpart-mint groups and at most four pools per group. It is a validation harness, not full-market coverage. It does not simulate the Kamino flash-borrow/repay transaction, so even a positive quote would remain diagnostic until the complete unsigned transaction is simulated against Devnet.

## Directional-depth repair + Devnet revalidation — 2026-12-26 (later slice)

Root-cause fixes implemented and measured on the same bounded Devnet harness (now top-8 counterpart groups × up to 6 pools/group):

1. **Coverage-proven bin walking (`live-probe/src/optimizer.rs`, `quote_dlmm_live`).** The MM quote walker previously jumped over ANY bin absent from the fetched map — including bitmap-populated BinArrays that were simply never fetched — silently consuming the wrong bins. It now jumps only over arrays the bitmap proves unpopulated (or absent bins inside fetched arrays); a populated-but-unfetched array or a missing BitmapExtension beyond the inline range fails closed as `incomplete directional coverage`, distinct from insufficient liquidity. Regression tests: populated-but-unfetched fails closed, proven-unpopulated gap jumps, missing extension fails closed.
2. **Explicit directional depth (`arbitrage-lab/src/liquidity.rs`, `calculate_directional_depth`).** New `DirectionalDepth` summary per leg: active bin, direction, reachable bins/arrays, input capacity supported by the snapshot (input-token raw), estimated output capacity (output-token raw — never compared across units), first unloaded bin, `coverage_complete`, and a machine-readable `failure_reason`. The walk skips bitmap-unpopulated arrays (including a stale-price unpopulated active array) and stops at the first populated-but-unfetched array.
3. **Atomic snapshot completeness (`live-probe/src/devnet_probe.rs`).** The final ≤100-account snapshot now also carries both pool mints, the Kamino fee vault, both bitmap extensions, reserve and supply vault (9 fixed + ≤45 directional arrays/pool). Token-2022 transfer-fee terms are decoded from the snapshot mint accounts (epoch-selected; SPL mints proven by owner) instead of an assumed `(0, u128::MAX)`; transfer hooks are detected and reported. Snapshot rejections are printed and counted instead of silently skipped.
4. **Optimizer budget allocation (`arbitrage-lab/src/borrow_optimizer.rs`).** Multi-peak refinement now selects the bracket with the largest logarithmic span (tie-break absolute width), matching the coarse phase: with a reserve-scale cap, absolute-width selection starved small/medium peaks behind one huge upper bracket.
5. **No dust winners (`live-probe/src/optimizer.rs`).** Kamino/priority zero costs are recorded explicitly in the unified ledger (a proven zero is shown, an unknown stays fail-closed). Non-profitable results are labeled `NO_PROFITABLE_BORROW_SIZE`; the misleading "reachable only below floor" note now distinguishes *reachability* below the floor from a below-floor least-loss pick while the ceiling is above it.
6. **Fail-closed Kamino authority (`live-probe/src/tx_builder.rs`).** `try_lending_market_authority_pda` returns `Err` on bad input; the atomic builder propagates it instead of silently substituting the market address.

Devnet before → after (same reserve 21.088815991 SOL, `flash_loan_fee_sf = 0` on Devnet):

| Metric | Before | After |
|---|---:|---:|
| Counterpart groups × pools/group | 4 × 4 | 8 × 6 |
| Routes tested (atomic snapshots) | 12 | 48 |
| Exact quotes completed | 2 | 4 |
| Positive-net candidates | 0 | 0 |
| Best reachable ceiling | 21,665,923 (0.0217 SOL) | 567,801,880 (0.5678 SOL) |
| Best-route ladder gross | −10.4% at every size | negative at every size incl. 0.5 SOL |
| Rejection accounting | silent skips | typed funnel (coverage / liquidity / no-feasible / below-floor / no-profitable-size) |
| Unsigned tx simulation | none | built (1,273 B, 30 accounts, 6 ixs) and simulated |

Simulation outcome (best completed route, diagnostic loan 49 raw): the unsigned V1 transaction (ATA creates → Kamino flash borrow → DLMM swap → DLMM swap → flash repay) was simulated on Devnet with `sigVerify=false`: **162,073 compute units consumed; ATA creation, flash borrow and both swaps executed; flash repay failed with Token `insufficient funds`** because the round trip returns less than the borrowed principal — the atomic protection rejecting a losing trade, exactly as designed. No profitable Devnet route exists in the sampled set, so no successful-repay simulation was possible; signing/broadcast remain disabled and were not performed.

Interpretation: the reserve cap (21.09 SOL) still does not bind. Completed routes now prove their directional ceilings with complete bitmap coverage (94/94 leg-depth lines `coverage_complete=true` in the final run, with the active-array-skip correction), and every completed ladder point has negative gross spread — the binding constraint is negative round-trip price edge after DLMM fees on sampled Devnet pools, not quote coverage. `max_reachable_loan_raw` remains a *snapshot-coverage* ceiling and is now reported alongside `DirectionalDepth.available_input_raw` so the two are never conflated.

Validation after this slice: `arbitrage-lab` 109 tests passed + Clippy clean; `live-probe` 136 tests passed + Clippy clean; touched files rustfmt-clean. No transaction was signed or broadcast; the only external state touch was a Devnet faucet *attempt* (Helius HTTP 500, public faucet HTTP 410 — both failed, no funds received); the successful simulation used an existing funded system account pubkey as fee payer inside the cloned simulation bank only.

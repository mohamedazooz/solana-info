# Architecture Audit — arbitrage-lab + live-probe (2026-12-24)

## Exploration: atomic arbitrage pipeline (code-explorer format)

### Entry Points
- Offline decision CLI: `arbitrage-lab/src/bin/arbitrage-lab.rs` → `engine::evaluate_route` (hard `LIVE_SIGNING_FORBIDDEN` gate).
- Live read-only probe: `live-probe/src/main.rs::main` — env load → RPC/WS probe → REST discovery → synchronized snapshot (snap1 pools + snap2 bin arrays) → decode → SPFA graph → exact verification (`verify_multi_hop_cycle` / `optimize_route`) → optional DW-B WS phase-2 → unsigned V1 benchmark → optional read-only `simulateTransaction`.

### Execution Flow
1. Discovery (REST top-volume/TVL, trending buckets, targeted pairs) → elite pool selection + DLMM bitmap liveness gate.
2. Snapshot fetch (single RPC source preferred; slot spread recorded; `max_allowed=0` strictness for profit eligibility).
3. Decode (LB pair/bin arrays, DAMM pool, CLMM pool+ticks, CPMM config/vaults, AMMv4, Kamino WSOL reserve, mint T22 terms per epoch).
4. Graph SPFA negative-cycle detection (WSOL-anchored rotations only) + 2-leg shared-mint pairs.
5. Exact quotes per leg (integer) → pure `optimize_borrow` sizing → authoritative ledger re-evaluation (`CostLedger` multi-hop / `evaluate_once` 2-leg).
6. Profitability gates: ledger complete + net > 0 + ≥ required + loan ≥ viability floor (+ pure EV gate when enabled) + snapshot consistency (expanded to required accounts after this audit).
7. Unsigned Tx V1 build (benchmark only) + optional simulation (never signed/broadcast).

### Architecture Insights
- One sizing engine: both 2-leg and multi-hop delegate to pure `optimize_borrow`; live-probe re-evaluates the chosen size through its own ledger (now decomposition-identical after audit fixes).
- Fail-closed everywhere: unknown fee → `UnknownCost`; missing reserve → `MissingReserve`; T22 terms unfetched → pool skipped; incomplete ticks → `None` quote.
- Read-only boundary is structural: no signer/keypair/`sendTransaction` code paths exist (grep-verified); simulation is the maximum outbound action.

### Key Files
| File | Role |
|---|---|
| `arbitrage-lab/src/borrow_optimizer.rs` | Pure adaptive sizing (budget 256, multi-peak) |
| `arbitrage-lab/src/venues.rs` | Pure ExactRoute adapters (DLMM/DAMM/CLMM/CPMM + MultiHop) |
| `arbitrage-lab/src/math.rs` | Kamino U68F60 fee, T22 fee/gross-up |
| `live-probe/src/optimizer.rs` | LivePool quotes + CostLedger + verification |
| `live-probe/src/tx_builder.rs` | Unsigned V1 + Kamino borrow/repay + Jito bid heuristic |
| `live-probe/src/main.rs` | Pipeline orchestration, WS phase-2, simulation gate |

### Dependencies
- External crates (live-probe only): ureq 2.10, tungstenite 0.24, serde/serde_json, base64 0.22, bs58 0.5, sha2 0.10, curve25519-dalek 4.1 (locked versions in Cargo.toml; pure crate zero-dep).
- Internal: live-probe depends on pure crate by path; pure crate has no network/keys.

### Recommendations for New Development
- Follow: decomposition-identical objective vs authoritative ledger; expand snapshot checks via `required_accounts()`.
- Reuse: `probe_reachable`, `MultiHopRoute` boundary inversion, CostLedger patterns.
- Avoid: pool-address-only snapshot checks; headline-status docs claiming unbuilt venues.

## Findings (severity-ordered; details in IMPLEMENTATION-CHANGELOG.md)

### HIGH (fixed)
1. DAMM v2 B→A clamp bound /2^64 instead of /2^128 (pure `venues.rs clamp_net_needed`, live `decode.rs`): partially-consumed inputs quoted as fully consumed → overstated output for large sizes. Fixed two-step ceil /2^128 both places + regression test.
2. CLMM limit-order inverse pricing inverted (multiply/divide swapped): maker-fill input understated at non-unit prices → overstated output. Fixed + non-unit-price tests (0.25 / 4.0).
3. 2-leg authoritative net omitted external T22 fee that the pure objective charged: reported net overstated. Fixed in `evaluate_once`; objective parity completed for external T22. ATA rent was initially included in PnL, then explicitly removed in the 2026-12-24 follow-up because it is recoverable account capital, not a consumed trading expense.
4. Multi-hop `profitable` ignored `required_net_profit_raw` gate. Fixed (AND pure optimizer gate).
5. Snapshot consistency checked pool addresses only (bin arrays/vaults/ticks unchecked): mixed-slot routes could be profit-eligible. Fixed by expanding via `required_accounts()` at both call sites.
6. RPC epoch fetch called non-existent `getEpoch`: every call failed → T22 pools silently skipped live. Fixed to `getEpochInfo`.
7. Simulate-fixed quoted fetched pools but built transactions from stale `live_pools` copies. Fixed (replace-in-place; same snapshot for quote+build).

### MEDIUM (fixed)
8. DAMM `liquidity_max_in` not grossed up for T22 input fee (ceiling understated). Fixed.
9. CLMM dynamic-fee walk stopped updating the accumulator after the last fetched tick (`complete=true` tail used one constant rate). Fixed with spacing-bounded tail sub-steps.
10. DLMM `fee_unit_mint` ignored collect_fee_mode (OnlyY X→Y fee mis-denominated as input mint; hop-0 ledger conversion wrong unit). Fixed + test.
11. WS phase-2: invalidated pools left stale profitable verifications selected downstream, and had no reload path. Fixed (fresh reload + dependency re-registration; incomplete reload invalidates recorded verification with registry adjustment). Subscription list itself remains fixed at stream start (documented limit).
12. ATA rent accounting: the initial worst-case PnL charge was superseded on 2026-12-24. Current policy excludes recoverable ATA rent from PnL; the builder still creates ATAs idempotently, and payer SOL affordability must be checked separately before execution.
13. Tx V1 benchmark build searched only `live_pools`: verified multi-hop pools living in `pool_cache` silently failed to build. Fixed (`find_route_pool` consults both).

### LOW (fixed)
14. T22 mint TLV: truncated trailing header returned zero fees. Fixed fail-closed (all-zero padding still accepted).
15. CLMM live effective-volatility helper added stale tick-reference distance after decay expiry. Fixed (returns 0; matches program `update_reference` reset). Helper is currently test-only; pure walk already reset correctly.
16. Kamino reserve decode: `mint_decimals as u8` truncation + no token-program validation for WSOL reserve. Fixed (reject >18; WSOL reserve must name classic SPL token program).
17. Ledger: `lamports_to_quote` unchecked multiply (panic/wrap on overflow); `explicit_total_raw` plain sum. Fixed checked/saturating + test.
18. `--simulate-fixed` without `--simulate-positive` never reached the simulation call; failed fixed-pool load silently substituted the best auto route. Fixed (gate widened; substitution refused fail-closed).
19. DB persist events: selected multi-hop simulation lost its evaluation linkage when not in `routes_evaluated`. Fixed (register benchmark route exactly once).
20. Report-only DLMM liquidity profile (concurrent-session WIP): extension coverage claimed complete when extension state unknown; per-layer capacity rounding collapsed. Fixed (loaded-only completeness; per-layer ceil summed). Profile wiring completed by concurrent session during audit; fixture address in its test corrected (invalid base58 length).
21. `DlmmCycleRoute` doc claimed swapping fwd/bwd pools fixes flipped orientation. Corrected (unsupported; swapping does not fix).

### Protocol completeness (honest gaps — NOT implemented, do not claim)
| Venue | Decode | Exact quote | Boundary/ceiling | Tx accounts+encoding | Freshness | CU est. | Verdict |
|---|---|---|---|---|---|---|---|
| Meteora DLMM | yes | yes (multi-bin, layered fill, T22) | yes | swap2 (+memo, hook slices) | same-slot batches | simulated units when simulated | COMPLETE (read-only) |
| Meteora DAMM v2 | yes | yes (fee matrix, schedulers, dynamic, T22) | yes (fixed) | swap2 | yes | simulated | COMPLETE (read-only) |
| Raydium CPMM | yes | yes (creator fee both sides, T22) | smooth | SwapBaseInput | yes | simulated | COMPLETE (read-only) |
| Raydium CLMM | yes | multi-tick + dynamic fee + fee_on; maker fills modeled pure-only | yes | SwapV2 + tick arrays | yes | simulated | PARTIAL: live maker capacity zeroed (side semantics unverified, ONLINE-RESEARCH-SOURCES #8); dynamic tail fixed |
| Raydium AMM v4 | derived offsets | yes (documented math) | smooth | SwapBaseInV2 | yes | simulated | PARTIAL: offsets DERIVED_FORMULA, needs simulation differential |
| Orca Whirlpools | NO | NO | NO | NO | NO | NO | ABSENT — not integrated |
| Phoenix | NO | NO | NO | NO | NO | NO | ABSENT |
| PumpSwap | NO | NO | NO | NO | NO | NO | ABSENT |

Routes: 2-leg, 3-leg and multi-hop (SPFA rotations to 6 hops in graph tests) are supported, always anchored start/end in canonical WSOL mint; intermediate mints unrestricted; unclosed cycles rejected.

## Venue completeness v2 (2026-12-24 Part 2)

| Venue | Decode | Exact quote | Boundary/ceiling | Tx accounts+encoding | Freshness | CU est. | Verdict |
|---|---|---|---|---|---|---|---|
| Meteora DLMM | yes | yes | yes | swap2 | yes | simulated | COMPLETE (read-only) |
| Meteora DAMM v2 | yes | yes | yes | swap2 | yes | simulated | COMPLETE (read-only) |
| Raydium CPMM | yes | yes | smooth | SwapBaseInput | yes | simulated | COMPLETE (read-only) |
| Raydium CLMM | yes | multi-tick + dynamic + maker fills (program-proven side rule, Part 2) | yes | SwapV2 + tick arrays | yes | simulated | COMPLETE (read-only), maker fills re-enabled |
| Raydium AMM v4 | yes (program-source-verified offsets) | yes (processor-verified) + status/open-time gate | smooth | SwapBaseInV2 | yes | simulated | COMPLETE (read-only) pending simulation differential |
| PumpSwap | yes (IDL layouts) | yes (SDK exact-in formulas, T22 in/out) | smooth (probed) | buy_exact_quote_in/sell metas+encoding | snapshot batch + WS dynamic subs | simulated | COMPLETE (read-only slice); soak saw pool in live set, no evaluated route yet |
| Orca Whirlpools | yes (generated types) | pure route only (core-formula mirror) | yes (pure) | NO | NO (not fetched live) | NO | PURE SLICE ONLY — not wired to eligibility |
| Phoenix | NO | NO | NO | NO | NO | NO | ABSENT (CLOB: in-account RedBlackTree book, seat PDAs, self-CPI log events; see ONLINE-RESEARCH-SOURCES) |

New architecture notes: WS subscriptions are now dynamic (diff-based,
bounded 256/flush in main, 512/flush hard cap in stream, 10s confirm
expiry → fail-closed invalidation); PumpSwap discovery is an on-chain
program scan merged into the initial snapshot (perf cost measured in
soak, cap reduced 300→60).

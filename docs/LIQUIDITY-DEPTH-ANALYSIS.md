# Liquidity Depth Analysis (2026-12-24)

Directional (entry-side) liquidity only — never TVL. All analysis is on ONE
decoded snapshot shared across evaluations. New pure-crate module:
`arbitrage-lab/src/liquidity.rs` (exports `dlmm_depth_curve`, `damm_depth`,
`clmm_depth_curve`, `cpmm_net_reserves`, `constant_product_depth_points`).

## Presence matrix (implemented vs absent, with evidence)

| Protocol | Pure route | Live pool | Depth analysis | Notes |
|---|---|---|---|---|
| Meteora DLMM | `DlmmCycleRoute` + `dlmm::quote_exact_in` | `LivePool::Dlmm` + `DlmmLiquidityProfile` | `dlmm_depth_curve` (new) + live profile | Walk stops at first missing bin (`IncompleteState` in quote) |
| Meteora DAMM v2 | `DammV2Route` | `LivePool::DammV2` | `damm_depth` (new): clamp gross + exact out at clamp | Single concentrated range; `amount_left>0` beyond clamp → `None` |
| Raydium CLMM | `RaydiumClmmRoute` (active) + `RaydiumClmmMultiTickRoute` | `LivePool::RaydiumClmm` (+fetched ticks) | `clmm_depth_curve` (new) from route `boundary_inputs()` | Beyond fetched ticks fail-closed unless `complete=true` asserted by caller |
| Raydium CPMM | `RaydiumCpmmRoute` | `LivePool::RaydiumCpmm` | `cpmm_net_reserves` + `constant_product_depth_points` (new) | Constant product on net vaults; ceiling probed, no regime boundaries |
| Raydium AMM v4 | `RaydiumAmmV4Route` | `LivePool::RaydiumAmmV4` | Via `constant_product_depth_points` on net reserves | Net = vault − need_take_pnl (caller-computed at snapshot build) |
| PumpSwap | `PumpSwapRoute` | `LivePool::PumpSwap` | Via `constant_product_depth_points` | Fees resolved at snapshot build (GlobalConfig/FeeProgram) |
| Meteora DLMM Pro | Program admitted (`policy.rs:17`); sqrt-price helper `dlmm_pro_sqrt_price_q64` used inside CLMM tick pricing | No separate `LivePool` variant | NOT implemented as its own quote/depth model | Absent as distinct venue; do not claim coverage |
| Orca Whirlpool / Jupiter | — | — | NOT implemented in this repo | Absent (SOLANA-HFT scope); no code paths reference them in `arbitrage-lab/` |

Routes actually composable today: DLMM→DLMM (`DlmmCycleRoute`), DAMM→DAMM and
mixed pairs via `MultiHopRoute` legs, CPMM→CPMM, CLMM legs, AMMv4/Pump legs,
and multi-hop (≤ `Policy.max_route_hops = 4` in pure admission) — bounded in
live-probe by fetched bin/tick coverage and Tx V1 account/size limits.

## DLMM depth curve (`liquidity.rs::dlmm_depth_curve`)

Walk from `active_id`: X→Y = descending bin ids consuming `amount_y`;
Y→X = ascending consuming `amount_x`. Per row: bin id, Q64.64 price
(`bin_price_q64`), MM output capacity, direction-matching limit-order
capacity (processed+open, only in `limit_order_mode` on the correct ask
side — exactly the layers `quote_exact_in` consumes), fee rate at that bin
(`volatility_at` snapshot recursion + `dlmm_total_fee_rate`, cap 10%),
cumulative gross input to exhaust the bin (derived inverse, same method as
`venues::dlmm_forward_boundaries`), cumulative output.

Boundary semantics (all regression-tested in `tests/arbitrage_liquidity.rs`):

- Sizes consuming exactly the active bin: derived cumulative input
  `c0`; quote at `c0` drains ≈ bin capacity, at `c0−5` strictly less.
- Crossing bins/bin arrays: cumulative inputs are strictly increasing;
  the walk stops at the first absent bin (`stopped_at_gap=true`) and the
  quote fails closed beyond fetched depth — missing account is never
  treated as zero liquidity.
- Fee changes: per-bin rate recomputed from decayed volatility reference
  (toward-reference distance ×10⁴, capped), not frozen at entry.
- Direction asymmetry is first-class: X→Y and Y→X curves differ
  (test fixture: 6,500 vs 9,700 raw reachable on the same snapshot).

Limitation (stated): the cumulative-input inverse uses the per-bin fee rate
at snapshot volatility (DERIVED). The quote engine remains authoritative;
the curve supplies boundary candidates to the optimizer, which re-quotes
exactly. Live `DlmmLiquidityProfile` (live-probe `optimizer.rs`) additionally
reports reserve totals, bitmap coverage, populated-bin counts and per-bin
rows with limit-order splits for the fetched snapshot.

## DAMM v2 depth (`damm_depth`)

`max_in_gross_raw` = `liquidity_max_in()` = `boundary_gross()` (pool-fee
gross-up, then Token-2022 input-fee gross-up, mirroring `final_out`);
`out_at_max_in_raw` = exact `final_out(max)` (may be `None` if gross-up
rounding lands one raw unit past the clamp — reported as-is, never clamped
into existence). One raw unit past the clamp: `final_out = None`
(`amount_left > 0` on-chain).

## CLMM depth (`clmm_depth_curve`)

Points = sorted/deduped route `boundary_inputs()` (multi-tick: cumulative
gross inputs crossing each fetched tick; active-range: the single
next-tick boundary gross) each with exact `final_out`. Liquidity changes at
crossings (`liquidity_net` signs per direction) and limit-order maker fills
at crossed ticks are inside the multi-tick quote; beyond the last fetched
tick the quote fails closed unless the caller asserts bitmap-complete
coverage. Known approximation (documented in skill history): dynamic-fee
accumulator updates per spacing sub-step in the pure walk; very large swaps
remain sensitive to intra-swap accumulator modeling.

## CPMM / AMM v4 / PumpSwap depth

Net reserves = raw vault − pending protocol/fund/creator fees
(`cpmm_net_reserves`, mirroring `quote_cpmm_base_input`; underflow → `None`).
No regime boundaries: depth points at ¼, ½, 1× net input reserve via exact
`final_out`. Price impact is implicit in the curve (output/input ratio
declines monotonically); the optimizer probes the reachable ceiling under
the composed route instead of assuming a TVL-based cap.

## Bounds derivation summary (where depth meets sizing)

`hi = min(policy_cap, Kamino reserve available, route liquidity ceiling)`
then further limited by composed-route feasibility (later-leg ceilings
mapped back to borrow units via prefix inverse quotes in `MultiHopRoute`),
fetched bin/tick coverage, and — at build time — Tx V1 ≤4096 B / ≤64 inline
accounts / CU config. No fixed `MAX_BORROW` is used in the live path
(callers pass `u128::MAX` policy cap; the binding constraints are reserve +
reachable liquidity). `Policy::default().max_flash_loan_principal_raw =
1_000_000_000_000` exists only as the pure-crate default policy value.

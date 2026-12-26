# Kamino KLend Flash-Loan Verification (2026-12-24)

Scope: embedded implementation vs deployed KLend semantics. This repo is
read-only: everything below is construction + read-only simulation
evidence only. No signing/broadcast exists in this repo.

## Verdict summary

| Item | Verdict | Evidence |
|---|---|---|
| Sole provider (no MarginFi/Solend/etc.) | PASS | Grep: single lending program in code paths (`policy.rs KAMINO_KLEND_PROGRAM = KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD`); no other lender identifiers in `arbitrage-lab/` |
| Borrow asset SOL/WSOL only | PASS | `KAMINO_SOL_RESERVE_MAIN = d4A2prbA2whesmvHaL88BH6Ewn5N4bTSU2Ze8P6Bc4Q` (decode.rs:20); call sites require `reserve.mint_pubkey == WSOL_MINT && available > 0 && flash_loan_fee_sf != u64::MAX` |
| Reserve decode (offsets) | PASS with hardening | lendingMarket@32, mint@128, supplyVault@160, feeVault@192, totalAvailable@224, mintDecimals@272, tokenProgram@408, flashLoanFeeSf@4904 (`decode_kamino_reserve`, decode.rs:451). Audit added: decimals >18 rejected (was `as u8` truncation); WSOL-mint reserve must name classic SPL token program |
| Fee math (U68F60, half-away-from-zero, min 1 raw, MAX=disabled, fee≥principal → BorrowTooSmall) | PASS | `math.rs:318 kamino_flash_loan_fee`; tests `kamino_flash_fee_matches_u68f60_half_away_from_zero` |
| Borrow/repay discriminators | PASS | Locally recomputed sha256("global:flash_borrow_reserve_liquidity")=[135,231,52,167,7,52,212,193], repay=[185,117,0,203,96,245,180,186] — match `tx_builder.rs:21-22` |
| Account order (12 accounts, mirrored borrow/repay) | PASS (construction) | userTransferAuthority(signer), lendingMarketAuthority PDA ["lma", market] under KLend, lendingMarket, reserve, reserveLiquidityMint, supplyVault, userDestination/Source ATA, feeVault, referrer None=program ×2, instructions sysvar, tokenProgram (`tx_builder.rs:639-703`). LMA PDA derivation fail-soft fallback documented (simulation fails closed) |
| Borrow index dynamic | PASS | `borrow_idx` recomputed after ATA creations (`tx_builder.rs`, multihop builder); repay data = disc + amount u64 LE + borrow_idx u8 |
| Atomic ordering | PASS (construction) | ATA creates (idempotent) → flashBorrow → swaps → flashRepay → optional tip. Any leg failure reverts whole tx on-chain (atomicity is a runtime property; no partial settlement possible) |
| Exact repay amount | PASS | Repay instruction carries same principal; KLend pulls principal+fee from borrower ATA — profit assertion is implicit (tx fails if balance < principal+fee). No separate min-profit instruction in this repo (profit-balance assertion program lives in SOLANA-HFT scope) |
| Reserve liquidity bound | PASS | Every sizing path caps `hi ≤ reserve_available_raw` from live decoded reserve; `evaluate_once`/`eval_cycle` reject loan > available |
| Token-2022 WSOL reserve | N/A | WSOL reserve settles via classic SPL token program; decode now enforces for WSOL mint. Native SOL never equated with WSOL at instruction level: borrow credits WSOL ATA; wrap/unwrap is an explicit user-side concern outside this lab (no wrap/unwrap instructions are emitted) |

## What was NOT verified live

- No mainnet simulation of a Kamino-borrowing transaction was achieved in
  this audit: both bounded live runs found zero profitable routes
  (`best_route: null`, `profitable_count: 0`), so no unsigned wire was
  built and `simulateTransaction` was correctly NOT attempted
  (`SIMULATION_NOT_ATTEMPTED (no unsigned wire could be built; fail-closed)`).
  Construction correctness is therefore unit-test proven, not
  simulation proven, for the Kamino leg specifically. (Prior same-day
  sessions recorded successful read-only simulations reaching the Kamino
  and swap handlers — see skill history — but this audit does not claim
  them; only its own runs are reported in TEST-RESULTS.md.)
- Devnet execution: not attempted. No authorized devnet signer/reserve
  configuration exists in this repo by design (read-only boundary).
  Missing dependency, stated exactly: a devnet KLend WSOL reserve +
  funded devnet payer + pools with WSOL liquidity, none of which this
  repo is permitted to create or sign for.

## Tests

- Unit: fee math vector tests (math.rs tests), reserve decode guards
  (`kamino_reserve_decode_guards_decimals_and_wsol_token_program`:
  canonical OK, decimals 300 rejected, WSOL-over-T22 rejected, generic
  T22 reserve still decodes), tx construction (borrow index after ATAs,
  per-venue encodings, V1 wire verifier) in live-probe test suite.
- Construction ≠ simulation ≠ devnet: labels kept distinct in all reports.

## Part 2 addendum (2026-12-24)

No verbatim Kamino simulation was run in Part 2 either: the bounded soak
found zero profitable routes (`best_route=null`, simulation gate
inactive), so no unsigned wire containing a Kamino borrow was built.
Kamino construction evidence remains Part 1's (discriminators, account
order, dynamic borrow index, reserve gating). Live reserve observed in
soak: available 286,094.522319002 SOL, fee_sf 11529215046068
(~0.1 bps), mint = canonical WSOL — gate inputs healthy; absence of
simulation is a routing/opportunity outcome, not a Kamino defect.

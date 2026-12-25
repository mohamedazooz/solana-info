# Borrow Optimization Research (2026-12-24)

Scope: read-only/shadow only. No signing, no broadcast, no keypairs anywhere
in this repo (`AGENTS.md` hard rules). All quote/sizing/profit math is exact
integer (`u128`/`i128`); floats appear only in human display fields.

## 1. Data-flow map (verified in code, 2026-12-24)

```text
RPC/WS snapshot (one slot, live-probe snapshot.rs / main.rs)
  -> decode (LbPair/BinArray, DAMM pool, CLMM tick arrays, CPMM vaults,
     Kamino reserve incl. flashLoanFeeSf + available)   [live-probe decode.rs]
  -> LivePool enum (Dlmm/DammV2/RaydiumClmm/RaydiumCpmm/RaydiumAmmV4/PumpSwap)
  -> pure ExactRoute::final_out(L) per venue            [arbitrage-lab venues.rs]
  -> borrow_optimizer::optimize_borrow (bounds -> search -> objective)
  -> live authoritative re-evaluation (evaluate_once / eval_cycle,
     CostLedger fee decomposition)                       [live-probe optimizer.rs]
  -> admission gate (required-profit + EV when enabled)
  -> unsigned Tx V1 build (0x81, <=4096B, <=64 inline, no ALT,
     priority fee = total lamports in transactionConfig) [live-probe tx_builder.rs]
  -> read-only simulateTransaction (sigVerify:false)     [live-probe rpc.rs/main.rs]
```

One immutable snapshot per comparison set: bins/vaults/ticks are decoded
once into `BTreeMap`/structs and shared by reference across every borrow-size
evaluation; the pure searcher caches each distinct quote (`BTreeMap` feasible
+ `BTreeSet` infeasible, `borrow_optimizer.rs` `Searcher::evaluate`). No RPC
call happens per borrow size anywhere in the sizing path.

## 2. Fix-vs-replace decision: FIX (keep) the existing optimizer

Evidence for keeping `arbitrage-lab/src/borrow_optimizer.rs::optimize_borrow`:

- It already implements the required semantics: bounds
  `hi = min(policy_cap, reserve_available, liquidity_max)`, fail-closed
  unknown costs (`UnknownCost`, never coerced to 0), hard counted evaluation
  budget, liquidity-boundary candidates, multi-peak subdivision, exhaustive
  ±4 neighborhood, EV objective `E[P]=p_s·P_net−(1−p_s)·C_f` with floor
  division, required-profit admission gate.
- Venue adapters exist and are differential-tested for DLMM, DAMM v2,
  Raydium CLMM (active + multi-tick), Raydium CPMM, AMM v4, PumpSwap and
  multi-hop composition (`venues.rs`, 2340 lines; `ExactRoute` trait).
- The legacy `optimize.rs::maximize_integer` (128-linear-grid + ternary) is
  kept ONLY as the fixed-grid baseline; its own header already directs
  net-of-costs sizing to `optimize_borrow`. Benchmarks below show ternary
  refinement misses narrow boundary peaks (by construction of the test).

One real defect was fixed this pass (evidence in
`docs/DYNAMIC-BORROW-OPTIMIZER.md` known-limitations, now corrected):
equal objective + equal net previously preferred the LARGER loan; it now
prefers the smaller (identical profit, less capital at risk).

A second finding is environmental, not algorithmic: at session start
`live-probe` did not compile (missing/duplicate `pump_base_is_input` field,
then non-exhaustive `LivePool::PumpSwap` match, then undefined
`SYSTEM_PROGRAM_ID`/`ASSOCIATED_TOKEN_PROGRAM_ID`) because a concurrent
session was actively editing `main.rs`/`tx_builder.rs` (file mtimes minutes
apart, error set changing between builds). That session landed its PumpSwap
wiring during this pass; final state compiles and passes 100 live tests
(see `docs/OPTIMIZER-IMPLEMENTATION.md` §Verification). The corrupt backup
`live-probe/src/optimizer.rs.corrupt-20261224-164728.bak` is a 191,056-byte
all-NUL file (verified byte-wise) — unrestorable and correctly ignored; the
live `optimizer.rs` is intact.

## 3. Fee accounting (all converted to borrow-token raw units)

| Component | Treatment | Evidence |
|---|---|---|
| Kamino flash fee | Per-reserve live `flashLoanFeeSf` (U68F60, half-away-from-zero, min 1 raw, `u64::MAX`=disabled→reject). The often-quoted 0.001% is ONE reserve's example value (Kamino docs USDC/SOL-BTC market), never hardcoded. | `math.rs::kamino_flash_loan_fee`; `docs/KAMINO-FLASH-LOAN-VERIFICATION.md` |
| DLMM pool fee | Base + variable (volatility), cap 10% (`MAX_FEE_RATE`), side per `collect_fee_mode` — embedded in quote output, never subtracted twice. Read live (`protocol_share` from LbPair, never hardcoded). | `dlmm.rs`, `math.rs::dlmm_total_fee_rate` |
| DAMM v2 fee | Base schedulers + dynamic accumulator, cap by `fee_version` (50%/99% of 1e9), fee-side matrix — embedded. | `venues.rs::DammV2Route` |
| Raydium CLMM fee | Trade fee 1e6 + dynamic-fee surcharge (cap 10%), `fee_on` side branching, per-step output-fee deduction — embedded. | `venues.rs::RaydiumClmmMultiTickRoute` |
| Raydium CPMM fee | Trade+creator (input or output per `creator_on_input`), protocol/fund splits on net vaults — embedded. | `venues.rs::quote_cpmm_base_input` |
| Token-2022 transfer fee | Epoch-selected `(bps, maximum_fee)` per mint from live `TransferFeeConfig`; unknown terms = pool skipped / quote `None`. SPL `calculate_fee` = `min(ceil(amount·bps/10^4), max)` (ceil verified against spl-token-2022-interface 3.1.1). | `venues.rs::transfer_fee_terms_for_epoch`, `math.rs::capped_t22_fee` |
| Base + priority fee | Lamports converted via same-snapshot Q64.64 SOL price; unknown price = unknown cost = reject. Tx V1: priority fee is TOTAL lamports in message config. | `ledger.rs::ExecutionCosts::in_quote_raw` |
| Jito tip | Profit-share from pre-tip profit when enabled (`tip=max(min_tip, share·pre_tip/10000)`), caller CLI terms, never a protocol constant. | `borrow_optimizer.rs::JitoTerms` |
| ATA rent | Recoverable deposit — EXCLUDED from recurring PnL (tracked as reserved capital / builder funding need only). | `docs/PROFIT-ACCOUNTING-SPEC.md`, `docs/PROFIT-WITHOUT-ATA-RENT-2026-12-24.md` |

Objective (borrow asset = SOL/WSOL only, Kamino):

- Quoted net: `P_net(L) = Q(L) − L − flash(L) − fixed_external − ATA_PnL(=0 known) − jito(L)`
- Executable EV (only with explicit caller terms):
  `E[P](L) = p_s·P_net(L) − (1−p_s)·C_f`, `C_f` = base+priority actually paid
  on failure. `p_s` is NEVER invented in this repo: the tx-build landing
  estimator (`tx_builder.rs::estimate_landing_aware_jito_tip`,
  `estimated_landing_prob: f64`) is an uncalibrated tip-bidding heuristic for
  an unsigned build and is explicitly not `P(success)` for EV accounting.
  EV admission requires both terms explicit, else fail-closed.

## 4. Online research used (2026-12-24) and version check

Pinned SDKs in-repo (`policy.rs::VERIFIED_ONLINE_SDK_VERSIONS`, online check
2026-12-23): `@meteora-ag/dlmm 1.9.17`, `@meteora-ag/dlmm-pro-sdk 0.2.0`,
`@meteora-ag/cp-amm-sdk 1.6.0`, `@kamino-finance/klend-sdk 14.1.1`. Nothing
newer was adopted without a pinned-IDL discriminator/account cross-check.

| Source | Fact applied | Local cross-check |
|---|---|---|
| docs.meteora.ag DLMM Formulas | base fee `base_factor·bin_step·10·10^power` (1e9), variable fee `ceil(control·(acc·bin_step)²/10^11)`, cap 10%, accumulator `min(ref+|idx−bin|·10⁴, max)` with filter/decay/reduction | Matches `math.rs` + `LbPairParams::{base_fee_rate, volatility_at, decayed_volatility_reference}` exactly |
| docs.meteora.ag DLMM Program Accounts | `StaticParameters`/`VariableParameters` layout, `collect_fee_mode` 0=InputOnly/1=OnlyY, protocol_share ≤2500 bps | Matches `decode.rs` offsets + `fee_on_input_for` |
| docs.kamino.com Flash Loans | `flashLoanFeeSf` per reserve (0.001% cited for USDC on SOL/BTC market only), Exclusive fee calc, min fee 1, repay = principal+fee in same tx | Matches `math.rs::kamino_flash_loan_fee` + live reserve decode (@4904) |
| github Kamino-Finance/klend `reserve.rs` | `calculate_flash_loan_fees` Exclusive, `Fraction::from_bits(u64::MAX)` = disabled | Matches disabled→`FlashLoanDisabled` path |
| github MeteoraAg/cp-amm (via local capture) | DAMM v2 fee-side matrix, clamp semantics, fee caps by version | `venues.rs::DammV2Route::{fees_on_input, clamp_net_needed}` |

Optimization-theory framing (no new dependency): the profit curve over
exact-in walking quotes is piecewise (bin/tick/clamp regimes) and generally
multimodal, so global ternary/golden search is unsound; the implemented
coarse-to-fine geometric subdivision + boundary candidates + per-peak
refinement + exhaustive local scan is the standard robust pattern, with the
evaluation budget as the measurable stopping rule (no global-optimality
claim without the exhaustive reference — see benchmark doc).

## 5. What was NOT done in research

- No SOLANA-HFT code was read-copied this pass (scope constraint: this repo
  only); venue I/O already present was re-verified against local knowledge
  trees + the online sources above.
- No new SDK version was adopted; `knowledge/` (bot-generated mirror) was
  not hand-edited per `AGENTS.md`.

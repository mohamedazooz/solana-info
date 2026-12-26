# Profit Accounting Specification (2026-12-24)

## Definitions (borrow-token raw units unless noted)

| Term | Meaning | Where |
|---|---|---|
| `Q(L)` / final_out | Exact integer output after all pool fees and T22 transfer fees embedded in venue quotes | venue `ExactRoute::final_out` |
| gross | `final_out − L` (principal excluded; principal is never profit) | optimizer/ledger |
| flash fee | Kamino U68F60 fee on principal (min 1 raw; MAX sf = disabled → reject) | `math.rs kamino_flash_loan_fee` |
| swap fees (per pool) | Embedded in `Q(L)`; recorded informationally with fee mint + rate; **never subtracted again** (`already_deducted_in_quote=true`) | HopTrace/CostLedger |
| external T22 fee | Caller-declared bps on loan amount, charged once in borrow units (only when NOT already in quotes) | both live paths (audit-aligned) |
| base + CU fee | Jito mode: base + `min_cu_fee`; RPC mode: base + priority. Never both priority+tip double-count | ledger |
| ATA rent | Recoverable account deposit / tied capital, **not a consumed trading expense**; excluded from quoted and executable PnL. Builder may still need payer SOL when an ATA is absent; track that separately as an execution-funding requirement, not as profit cost. Rent remains in the user-owned account until it is closed/reclaimed. | transaction builder ATA instructions; no CostLedger entry |
| Jito tip (quote) | Profit-share from pre-tip profit (see DYNAMIC-BORROW-OPTIMIZER.md) | pure + live ledgers |
| quoted net | `gross − flash − base/CU − extT22 − tip` (ATA rent excluded) | reported `net_profit_raw` |
| executable net | Same decomposition as quoted net (authoritative re-evaluation); the two must be identical by construction — audit enforced decomposition parity | `evaluate_once` / `eval_cycle` |
| expected net (EV) | `p_s·P_net − (1−p_s)·C_f` — computed ONLY when caller supplies both `p_s` (bps) and `C_f` (borrow raw). No invented probability exists in this repo's accounting: the tx-build landing model (`estimate_landing_aware_jito_tip`) is a separate UNCALIBRATED heuristic for tip sizing of an unsigned build, its `estimated_landing_prob` is not measured execution statistics and must not be read as P(success) | pure `expected_net_raw`; live `expected_net_raw` |
| realized net | Does not exist in this read-only repo (no execution). Any downstream system (SOLANA-HFT) must measure it from landed transactions | — |

## Invariants (all regression-tested)

1. Principal never counted as profit; `final_out = L` ⇒ gross 0.
2. No fee subtracted twice (embedded flags audited in ledger build).
3. Higher non-recoverable external cost never raises reported net (monotonicity tests:
   T22 delta exact on 2-leg path; ATA rent is not a PnL cost input).
4. Closed route only: cycles must start/end in canonical WSOL mint;
   intermediate may be any mint; unclosed/incomplete → reject.
5. Unknown cost component ⇒ reject (`UnknownCost`/`IncompleteLedger`),
   never zero-coerced. Lamport↔WSOL-raw conversion is exact 1:1 only for
   canonical WSOL with 9 decimals; any other borrow mint → `None` → fail.
6. `profitable` requires ALL of: feasible quote, ledger complete,
   authoritative net > 0 (quoted mode), net/objective ≥ required gate,
   loan ≥ viability floor, snapshot consistency (full required accounts),
   pure EV gate when EV enabled.
7. Fee denomination follows collect_fee_mode/direction (DLMM OnlyY fix);
   hop-0 fee converted to borrow units only when its fee mint IS the
   borrow mint, otherwise informational in its own mint.

## Audit fixes in this area

- `evaluate_once` charges external T22; recoverable ATA rent is excluded from PnL (funding requirement remains separate).
- `TwoLegRoute::final_out` subtracts external T22 (objective parity);
  quoted-mode authoritative net re-gated in `optimize_route`.
- Multi-hop `profitable` ANDs pure required-profit/EV gate.
- ATA rent removed from all PnL paths; pure optimizer uses explicit `ata_borrow_raw: Some(0)` so it is known-zero, not unknown. Builder still emits idempotent ATA creation instructions.
- DLMM `fee_unit_mint` follows `fee_on_input_for`.
- Failure-branch `network_costs` no longer fabricated as `u128::MAX`.

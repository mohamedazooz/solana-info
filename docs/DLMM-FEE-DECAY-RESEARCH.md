# DLMM Fee-Decay Research (DW-B) (2026-12-24)

Status: EXPERIMENTAL shadow-only strategy (DW-B). No simulation/broadcast
in the probe; triggers require a fresh single-source requote before any
verification is replaced. Live evidence in this audit: 0 profitable
routes found in either bounded run, so no decay trigger fired live —
unit-proven only. Do not treat projected decay profit as executable.

## Observer fields (decoded from LbPair `v_parameters` @40 in snapshot)

- `volatility_accumulator`, `volatility_reference`,
  `reference_not_used`/`index_reference` (per decoded layout in
  `decode.rs`), `active_id`, `bin_step`, `filter_period`,
  `decay_period`, `reduction_factor`, `variable_fee_control`,
  `max_volatility_accumulator`, base fee rate — all from the same fetch
  batch/slot as the quote (no cross-slot mixing).
- Quote-time fee uses the documented step rule only:
  elapsed < filter ⇒ reference accumulator; filter ≤ elapsed < decay ⇒
  accumulator decayed by `reduction_factor`; elapsed ≥ decay ⇒ reference
  resets (pure `dlmm.rs`/`venues.rs` walk recomputes per bin from the
  decayed reference + |index_ref − bin|·10⁴, capped at max fee 10%).
  No predicted decay is ever quoted: projections exist only to *schedule*
  a future fresh requote at the boundary timestamp.

## DW-B scheduling (`optimizer.rs find_decay_breakeven`, `lazy_decay_sniper.rs`)

- Candidates: quoted cycles with gross > 0, net ≤ 0, ≥1 DLMM leg with
  `variable_fee_control > 0`, ≥1bp total-fee drop at a boundary
  (`last_update + filter_period` / `+ decay_period` — the fee-in-time
  function is a 3-level step function of on-chain params, so only these
  boundaries matter), projected net at trigger ≥ max(min tip, 2× fixed).
- Bins are held unchanged for the projection (stated assumption),
  discharged by the mandatory fresh requote (`fresh_requote_cycle`) at
  trigger time; WS updates to any leg evict the candidate immediately.
- Telemetry: `lazy_decay_detected/evicted/triggered`, `stream_requotes`,
  per-event fee/loan/gross/net at trigger. No fixed 200ms/slot timing is
  assumed anywhere (boundaries derive from on-chain periods; the 300ms
  pre-fire offset in `build_decay_candidate` is a transport lead, not a
  fee-model assumption).

## Audit changes affecting DW-B

- WS phase-2 invalidation now reloads invalidated pools and re-registers
  dependencies (see ARCHITECTURE-AUDIT #11); incomplete reload
  invalidates the recorded verification fail-closed instead of leaving a
  stale profitable result selectable.
- Snapshot consistency for requotes now expands to full required accounts.

## Remaining gaps

- No live trigger evidence (needs a `variable_fee_control > 0` DLMM leg
  with gross > 0 ≥ net inside a watch window, then a requote).
- Decay projection holds bins fixed; a same-slot requote at trigger is
  the only authoritative fee. Treat all projected numbers as scheduling
  heuristics, never as expected profit.

# Mainnet read-only benchmark — 2026-12-24

## Scope and safety

- `arbitrage-lab/live-probe` only; no keypair was loaded, no transaction was
  signed, submitted, or broadcast.
- Target: WSOL/USDC (`--pair`), strict atomic snapshots, ten-second watch,
  no broad/trending inventory (`--targeted-only --trending-limit 0`).
- This is an operational-readiness result, **not** evidence of profitability.

## Observations

| Classification | Observation | Evidence |
|---|---|---|
| OBSERVED | The initial run discovered 290 WSOL DLMM candidates, then exceeded the intended short measurement window while broad discovery continued. | Console output: `unique_candidates=290`; process was manually stopped without a transaction action. |
| OBSERVED | The bounded rerun reached snapshot acquisition but found no healthy configured RPC provider; it fell back to the public endpoint, whose DNS lookup failed in this environment. | `Fatal: all RPC candidates failed` and `Dns Failed ... api.mainnet-beta.solana.com`. |
| OBSERVED | Offline core tests passed (96) and live-probe tests passed (111) before the run. | `cargo test` commands on 2026-12-24. |
| ENGINEERING_RECOMMENDATION | A benchmark must distinguish targeted diagnostics from global inventory and enforce a request deadline. | Implemented below; it prevents a single advisory Data API from making a finite run unbounded. |

## Remediation implemented

1. Discovery HTTP now has a four-second connect/write limit and an eight-second
   total request deadline.
2. `--targeted-only` skips the WSOL-wide and 5,000-pool inventories and skips
   trending expansion. It is intended for an explicit-pair diagnostic run;
   normal production discovery remains unchanged by default.
3. The CLI parser test covers the new flag.

## Remaining blocker

The operator must restore at least one functioning Mainnet HTTPS RPC endpoint
in `.env` (or provide network DNS egress). The probe intentionally fails closed
when the provider probe finds none; it must not silently quote from mixed or
unavailable sources. Re-run only after a successful provider health check:

```powershell
cargo run --release --manifest-path arbitrage-lab/live-probe/Cargo.toml -- `
  --pair So11111111111111111111111111111111111111112 EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v `
  --targeted-only --trending-limit 0 --watch-secs 10 --strict-atomic
```

Use a private, rate-limit-appropriate RPC provider rather than the public
endpoint for the full inventory mode. The next valid report must capture the
selected provider label, same-provider/same-slot route snapshot, exact integer
quote failures or fee ledger, and any unsigned simulation result.

## Helius rerun (same day)

The operator supplied a working Helius HTTP/WS endpoint, stored locally in
`.env` without exposing its value. The bounded run completed in read-only mode:

- Helius RPC health: 665 ms; Helius WebSocket connect/first-slot: 620/940 ms.
- Helius WS phase 1: 24 confirmed subscriptions, 15 slot updates, 7 account
  updates, zero duplicate/out-of-order updates.
- The requested ten-second watch was **not** an end-to-end deadline: phase 2
  consumed 74.8 seconds and the total pipeline took 151.5 seconds because
  repeated fail-closed fresh-snapshot reloads were allowed to finish. This is
  a bounded-work defect, not a market result.
- The best exact two-leg observations were negative after fees: `-0.000011064`
  SOL and `-0.000019212` SOL. No route was eligible or simulated.
- Kamino WSOL reserve available: 287,455.058437025 SOL; live flash-loan fee:
  approximately 0.1 bps. This liquidity is a ceiling, not evidence of a
  profitable borrow size.
- Strict atomicity correctly rejected every candidate route. The initial global
  snapshot had a five-slot spread; later route checks saw 21--111 slots, and
  fresh reloads observed pool changes during dependency discovery.

One report correctness defect was also fixed after the run: Jito-mode route
accounting charged the configured minimum CU fee while the unsigned-message
field received the observed market-priority estimate. The message now uses the
same Jito minimum as the ledger; the market estimate is retained as telemetry.
The regression test proves Jito and RPC mode select their respective costs.

## Senior-engineering priorities

1. Add an explicit preflight mode that exits before discovery when no RPC probe
   is healthy, reporting labels and error categories only.
2. Add a whole-run deadline/budget to discovery (not just per-request limits),
   with stage counters and cancellation propagated to every paginated API call.
3. Persist structured run telemetry (provider label, stage duration, request
   count, timeout/429 count, slot spread, route rejection bucket) and alert on
   provider health separately from opportunity detection.
4. Keep executable-profit admission gated on one provider and one slot; REST
   prices may rank candidates but cannot admit a route.

## Sources consulted

- [Solana `simulateTransaction` RPC documentation](https://solana.com/developers/docs/rpc/http/simulatetransaction), retrieved 2026-12-24: supports simulation configuration including `replaceRecentBlockhash`.
- [Solana `getMultipleAccounts` RPC documentation](https://solana.com/developers/docs/rpc/http/getmultipleaccounts), retrieved 2026-12-24: supports batched account acquisition with commitment.
- [Raydium REST API surface](https://docs.raydium.io/sdk-api/rest-api), retrieved 2026-12-24: API v3 is the current read surface; public hosts use rate limiting.

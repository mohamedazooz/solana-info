# Helius Full Integration + 9-Decimal Net-Profit Search — 2026-12-24

Scope: `arbitrage-lab/live-probe` only. Read-only; no signing, no broadcast.

## User-locked scope (2026-12-24)

1. **WSOL borrowing + any-token intermediates** (unchanged): every discovered
   mint can be a route node; the flash loan stays canonical WSOL from Kamino.
2. **Full 9-decimal search granularity**: minimum-loan floor lowered from
   0.01 SOL (10,000,000 lamports) to **1 lamport (1e-9 SOL)** everywhere.
3. **Every available Helius usage** wired: mainnet RPC, Z2 route, Enhanced
   LaserStream WebSocket, devnet endpoints, DAS `getAssetBatch`,
   `getPriorityFeeEstimate`. (Webhooks excluded: no public HTTP endpoint on
   this machine; the WS stream covers the same read-only signal.)
4. **Borrow size on net profit, not a bid**: the optimizer maximizes
   `net(L) = final_out(L) - L - flash_fee - base - CU-fee(mode) - dynamic_tip`.
   The Jito tip is a profit-share output of a profitable quote, never an
   input that inflates the loan size.

## Helius facts verified online (docs.helius.dev llms.txt, 2026-12-24)

- One API key serves every product: `?api-key=KEY` query param.
- Mainnet `https://mainnet.helius-rpc.com`; Z2 route
  `https://mainnet.global.z2.helius-rpc.com` (same methods; may be faster far
  from a Helius edge — both are measured in the report); Devnet
  `https://devnet.helius-rpc.com`; WSS `wss://mainnet.helius-rpc.com`
  (LaserStream WebSocket: standard subscriptions on all plans, Helius
  extensions Developer+, ~200 ms faster than standard Agave WS, 2 credits
  per 0.1 MB + 1 credit per connection, 10-minute inactivity timeout —
  the existing batched stream already pings).
- DAS `getAssetBatch`: 10 credits/request, max 1,000 ids, authoritative
  `token_info.decimals`/symbol for fungible mints.
- `getPriorityFeeEstimate`: 1 credit, `includeAllPriorityFeeLevels` returns
  min/low/medium/high/veryHigh/unsafeMax lamports-per-CU; scope by
  `accountKeys` (venue programs) — global estimates are not a fee to pay;
  non-priced transactions count as zero-fee samples.
- Jito/Helius MEV context (Solana MEV Report): 90.4M successful arbitrages
  over the year, average profit $1.58, 88.7% of arb profits denominated in
  SOL — supports maximizing net in WSOL raw units and the sub-cent search
  granularity.

## Implemented

### New module `live-probe/src/helius_api.rs`
- `helius_health_check` — `getEpochInfo` latency/epoch/slot per endpoint
  (mainnet, Z2, every configured devnet URL + derived Helius devnet).
- `das_get_asset_batch` — enriches every discovered graph mint with
  authoritative decimals/symbol/interface (capped at 1,000 ids/request).
- `get_priority_fee_estimate` — all six fee levels scoped to the venue
  programs a route actually locks (DLMM + DAMM v2 program ids).
- `redact_helius_url` — the API key never appears in any report or log.
- 3 unit tests (URL derivation/redaction, batch limit, empty-batch noop).

### `env_loader.rs`
- `devnet_endpoints: Vec<(String, String)>` (Helius/Solana/Shyft devnet URLs;
  never part of the mainnet RPC pool or snapshot path).
- `helius_api_key: Option<String>` (from `HELIUS_API_KEY` >
  `HELIUS_API_KEY_VERIFIED` > `HELIUS_API`; value never printed).

### `main.rs`
- Step 2c: Helius measurements (3+ health checks, venue-scoped priority-fee
  levels) run right after the RPC/WS probes and serialize into the report as
  `helius_health_checks` / `helius_das_mints` / `helius_priority_fee`.
- Step 3d: DAS enrichment of all discovered mints after discovery.
- `--min-loan-lamports` clamp lowered `10_000 -> 1`; default
  `10_000_000 -> 1`.

### `optimizer.rs` (net-profit sizing, full 9-decimal granularity)
- `verify_multi_hop_cycle` viability floor: `.max(10_000)` -> `.max(1)`.
- `optimize_route` floor: `.max(1_000)` -> `.max(1)`.
- `probe_reachable` dust floor: `1_000` -> `1`.
- The objective stays `argmax net(L)` (multi-peak integer ternary over
  [first-ok, reachable-max]) — never an auction/bid heuristic.
- New regression test `one_lamport_floor_admits_sub_cent_profits_with_full_9_decimal_precision`:
  a genuinely profitable sub-0.01-SOL route (5M-lamport liquidity ceiling, 5%
  spread) is now admitted and marked `profitable=true` instead of dust-gated.

## Verification

- `cargo test` (pure lab): 101 passed.
- `cargo test` (live-probe): **116 passed** (113 existing + 3 helius_api +
  1 lamport-floor regression), 0 failed.
- `cargo clippy --all-targets -- -D warnings`: clean in live-probe.
- `.env.example` updated with the Helius key names (values stay local).
- Skill `meteora-flashloan-live-profit` updated with the locked scope.

## Live run results (2026-12-24, read-only, exit=0)

Full-report JSONL: `docs/helius-run-2026-12-24.jsonl`.

### Helius health checks (all ok)

| Endpoint | Latency | Slot | Epoch |
|---|---:|---:|---:|
| Helius MAINNET | **612 ms** | 485,544,059 | 1123 |
| Helius Z2 (Cloudflare) | 1,037 ms | 485,544,064 | 1123 |
| Devnet[SOLANA_DEVNET_RPC_URL] | 1,356 ms | 536,717,101 | 1242 |
| Devnet[SHYFT_DEVNET_RPC_URL] | 1,022 ms | 536,717,107 | 1242 |
| Devnet (Helius derived) | 1,847 ms | 536,717,111 | 1242 |

Helius mainnet (612 ms) beat every other probed RPC in that run (next best
2,422 ms). The default Gatekeeper route is faster than Z2 from this machine —
keep Z2 as a measured fallback only.

### Priority Fee API (scoped to DLMM + DAMM v2 program keys)

min=0, low=0, medium=500, high=50,000, veryHigh=1,948,629,
unsafeMax=6,668,480,000 µlamports/CU (1453 ms). Note min/low=0 because
non-priced transactions count as zero-fee samples (documented Helius
behavior); a global estimate is never used as a payable fee.

### LaserStream WebSocket

`HELIUS_WS_URL` selected automatically; 26/26 subscriptions confirmed,
9 slot notifications in the ~5 s phase-2 window (avg slot gap 231 ms,
p95 913 ms), zero stream errors, zero failed subscriptions.

### Discovery + pools + economics (honest negative result)

- Pools discovered: 291 DLMM + 1 DAMM v2 + 12 Raydium Standard + 7 CLMM;
  40 empty DLMM pools dropped by the liveness gate.
- Kamino WSOL reserve: 288,146.87 SOL available, flash fee 0.1 bps
  (`flashLoanFeeSf` 11,529,215,046,068).
- DAS getAssetBatch: first call timed out at the old 8 s read timeout with
  191 mints; the read timeout was raised to 20 s and a targeted verify run
  confirmed the fix — `requested=2 returned=2 latency=5874ms` with correct
  authoritative metadata (USDC decimals=6, WSOL decimals=9,
  `docs/helius-das-verify.jsonl`).
- **0 profitable cycles** at the full 1-lamport search floor — consistent
  with every previous read-only scan. The search now covers the sub-0.01-SOL
  regime that was previously dust-gated; the honest conclusion is unchanged:
  no profitable cycle found, every rejection carries its exact reason.

### Pipeline timings

env 1.5 ms; rpc probe 4,259 ms; ws probe 5,558 ms; ws stream 9,897 ms;
pool discovery 428 s (some provider timeouts retry across the fan-out);
snapshot 54.5 s; decode 14.9 s; optimize 0.04 ms; total ~561 s.


## Safety boundary

Read-only as before: no keypairs, no signing, no `sendTransaction`, no
broadcast. Devnet is used for connectivity health checks only.

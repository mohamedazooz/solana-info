# Online / External Research Sources (2026-12-24)

Web tools were available in this environment (CodeRabbit review surfaced
upstream links; discriminator recomputation done locally with SHA-256).
Claims below were cross-checked against pinned local sources first;
anything not locally verifiable is marked UNVERIFIED rather than asserted.

| # | Fact used | Source | Version/SHA | Verified? | Code impact |
|---|---|---|---|---|---|
| 1 | Kamino flashBorrow/flashRepay Anchor discriminators | Recomputed locally: sha256("global:flash_borrow_reserve_liquidity")[0..8] = [135,231,52,167,7,52,212,193]; repay = [185,117,0,203,96,245,180,186] | Anchor derivation (version-independent) | YES (local recomputation, 2026-12-24) | Matches `tx_builder.rs:21-22` constants; no change |
| 2 | DLMM swap2 discriminator [65,75,63,76,235,91,91,136], CPMM swap_base_input [143,190,90,218,196,30,51,222], CLMM swap_v2 [43,4,237,11,26,201,30,98] | Recomputed locally via sha256("global:<snake>") | Anchor derivation | YES (local recomputation) | Matches skill/pinned IDL notes; no change |
| 3 | DLMM swap2 has `memo_program` account after token_y_program, before event_authority | Official DLMM IDL 0.13.1 (raw.githubusercontent.com/MeteoraAg/dlmm-sdk) + local `meteora-dlmm-idl.json` | IDL 0.13.1 | YES (local IDL in repo agrees) | Already implemented in `make_pool_metas` (main.rs DLMM metas); no change |
| 4 | Raydium CLMM `update_reference` resets tick reference + volatility on decay expiry | raydium-io/raydium-clmm `programs/amm/src/states/poolfee.rs` (upstream, cited by CodeRabbit round 1) | Upstream master at review time | PARTIAL (upstream citation + pure-route SDK simulator behavior already implemented the reset; live helper aligned) | `raydium.rs clmm_effective_volatility` returns 0 beyond decay (was adding stale-index distance) |
| 5 | Solana RPC epoch method is `getEpochInfo` returning `result.epoch` (no `getEpoch` method) | Official Solana RPC docs (solana.com/developers/docs/rpc/http) | Current docs 2026-12 | YES | `rpc.rs get_current_epoch` fixed; T22 epoch selection now reachable live |
| 6 | ATA rent-exempt minimum = 2,039,280 lamports (165-byte token account) | Solana runtime rent formula `(bytes+128)*6960`; official token docs | Protocol constant | YES (standard value; independently derivable) | Funding/capital requirement only when ATA is absent; excluded from trading PnL as recoverable rent |
| 7 | Jito bundle tip floor/minimums and tip-account rules | Local knowledge (`knowledge/` Jito mirror) + skill notes | 2026 captures | YES (local) | Tip logic unchanged except documentation of heuristic status |
| 8 | Raydium CLMM TickState `orders` fill-side semantics for limit orders | No local primary source settles side/direction of the aggregate `orders` counter | — | UNVERIFIED | Live CLMM quotes pass zero maker capacity (fail-closed) until a same-slot simulation differential proves the side rule |
| 9 | Tx V1 (SIMD-0385) limits: 4096B, no ALT, ≤64 inline accounts, priority = total lamports in config | `Anza-Docs/agave` pinned source + `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md` | Pinned Agave commit in repo | YES (local) | Already enforced in tx_builder/policy; verified, no change |

## Not researched / not claimed

- No invented landing-probability curves, CU savings, or success rates.
  The live Jito bid model's logistic P(landing|tip) is an UNCALIBRATED
  engineering heuristic (see PROFIT-ACCOUNTING-SPEC.md), not measured data.
- No benchmark claims: the only performance numbers reported are the two
  live runs executed in this audit (TEST-RESULTS.md).
- Orca Whirlpools / Phoenix / PumpSwap: no adapters exist in this repo;
  no external implementation was copied (see ARCHITECTURE-AUDIT.md).


## DLMM active-bin, direction, and liquidity coverage — continuation (2026-12-24)

| Fact used | Primary source | Verified fact | Implementation consequence |
|---|---|---|---|
| Active bin is the current price bin; bins above/below form the price ladder | https://docs.meteora.ag/core-products/dlmm/what-is-dlmm | One active bin; swaps traverse adjacent bins as input-side liquidity is consumed | Start quote traversal at `LbPair.active_id`; do not infer usable depth from active-bin presence alone |
| BinArray geometry and per-bin liquidity | https://docs.meteora.ag/developer-guides/dlmm/program/accounts | 70 bins per array; `amount_x`/`amount_y` are market-making token amounts; BinArray carries parent `lb_pair` | Validate parent/index, then measure directional depth from the input-side token balance in each traversed bin |
| Inline bitmap and extension boundary | https://docs.meteora.ag/developer-guides/dlmm/program/accounts | Inline range is −512…511; `BinArrayBitmapExtension` is required beyond it; PDA seeds are `bitmap` + `lb_pair` | Load/validate extension before treating out-of-range populated arrays as quoteable; include extension account in swap metas when needed |
| Swap direction | https://github.com/MeteoraAg/docs/blob/main/developer-guides/dlmm/rust-integration/library.mdx | `swap_for_y=true` is X→Y; `false` is Y→X; SDK helper walks bitmap in that direction | X→Y selects lower bin IDs; Y→X selects higher bin IDs; exact quote must use mint identity and direction |
| Swap event semantics | https://docs.meteora.ag/developer-guides/dlmm/program/events | Event includes `swap_for_y`, start/end bin IDs, input/output, fees and `amount_left` | Use event fields as future differential-test evidence; never treat a quote that leaves input unconsumed as a completed fill |

Sources accessed on 2026-12-24. The official docs are version-sensitive; the repository's pinned IDL/source and the deployed program remain authoritative for exact layouts and account metas. The local change validates same-RPC/same-slot extension hydration, but a positive-route simulation differential is still required before declaring execution parity.

## Part 2 primary-source entries (2026-12-24)

| # | Fact | Source (repo/file/function) | Version/SHA | Verified? | Impact |
|---|---|---|---|---|---|
| 10 | CLMM limit-order fill rule: program matches aggregate unfilled at reached tick in swap direction, no maker-side parameter; open-side validity (sell0 above current / sell1 below) bounds cohorts | raydium-io/raydium-clmm `programs/amm/src/states/tick_array.rs` `TickState::match_limit_order_with_sqrt_price`, `instructions/limit_order/open_limit_order.rs` `check_tick_index`, `instructions/swap.rs` call site; fetched raw.githubusercontent master 2026-12-24 | master @ fetch date (unpinned upstream; deployed-program equivalence not re-verified by solana-verify this session) | YES (primary source, both program + SDK agree) | Live maker capacity re-enabled; inverse price variant aligned to program (same token_0_price rounding for forward+inverse) |
| 11 | SDK simulator mirrors program matching exactly | raydium-io/raydium-sdk-V2 `src/raydium/clmm/libraries/swapSimulator.ts` + `tickArrayUtil.ts` `TickUtil.matchLimitOrder/getLimitOrderInput` (master, fetched 2026-12-24) | master @ fetch | YES | Cross-check of entry 10 |
| 12 | AMM v4 AmmInfo/Fees/StateData offsets: swap_fee@176/184, need_take@192/200, pool_open_time@224, vaults@336/368, mints@400/432; swap gate statuses {1,6,7+open_time}; fee=ceil(in*swap_num/den) deducted pre-curve; out=floor(out_res*after/(in_res+after)) on net reserves | raydium-io/raydium-amm `program/src/state.rs` (AmmInfo/Fees/StateData/AmmStatus::swap_permission), `processor.rs` swap_base_in gate+fee, `math.rs` Calculator (master, fetched 2026-12-24) | master @ fetch | YES (primary source) | Offsets confirmed; missing status gate implemented |
| 13 | PumpSwap program pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA (mainnet+devnet), Pool/GlobalConfig layouts, fee tiers via fee program pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ, buy/sell/buy_exact_quote_in discriminators+accounts; exact-in formulas (aggregate-bps effective on buy; per-component ceil fees on raw output on sell; creator fee zero for default creator) | pump-fun/pump-public-docs `idl/pump_amm.json` + `docs/PUMP_SWAP_README.md`; @pump-fun/pump-swap-sdk@1.15.0 jsdelivr `src/sdk/{fees,buy,sell,pda,util}.ts` (fetched 2026-12-24) | IDL main @ fetch; SDK 1.15.0 | YES for layouts/formulas/accounts; program execution of those formulas not simulation-verified this session | PumpSwap complete read-only slice implemented |
| 14 | Orca Whirlpools layouts (Whirlpool 653B generated, FixedTickArray 9988B, Tick 113B) and core swap math (per-step floor fee in millionths, single-division U256 deltas, crossing L∓net) | orca-so/whirlpools `rust-sdk/client/src/generated/accounts/{whirlpool,fixed_tick_array}.rs`, `rust-sdk/core/src/quote/swap.rs` compute_swap, `math/token.rs` deltas (main, fetched 2026-12-24) | main @ fetch | YES for layouts/formulas | Pure slice only (route+decode); adaptive-fee pools excluded |
| 15 | Phoenix Legacy program PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY; single market account (576B header + in-account RedBlackTree bids/asks/traders, ≤4096 orders/side), seat/vault/log-authority PDAs, self-CPI Log events, no crank | Ellipsis-Labs/phoenix-v1 (MIT relicensed, sources unchanged since c16694d per typesol case study) + phoenix-cli README (fetched via search 2026-12-24) | phoenix-v1 master / c16694d-equivalent | YES (research only) | Phoenix deferred absent: quote needs in-account tree traversal + seat account model; pitfalls recorded in ARCHITECTURE-AUDIT v2 |

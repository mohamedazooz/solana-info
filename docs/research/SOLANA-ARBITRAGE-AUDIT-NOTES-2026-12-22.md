# Solana Arbitrage Audit Notes (2026-12-22)

Scope: cross-repo notes supporting `C:\Users\azoozz\Projects\SOLANA-HFT\docs\research\SOLANA-ARBITRAGE-AUDIT-2026-12-22.md` (defaults 1A/2A/3A/4A/5A). No live RPC/API keys, no trading.

## Verified 2026 facts (official sources)

- **Jupiter Swap API v1 is legacy/deprecated in practice**: Metis docs mark `/swap/v1/*` (`https://api.jup.ag/swap/v1`, including `/quote`, `/swap`, `/swap-instructions`, `/program-id-to-label`) as "no longer actively maintained and has been superseded by [Swap V2]".  
  Sources: https://dev.jup.ag/docs/api/swap-api/quote, https://dev.jup.ag/docs/api/swap-api/swap-instructions, https://dev.jup.ag/llms.txt (fetched 2026-12-22).
- **Jupiter Swap API v2**: base `https://api.jup.ag/swap/v2` with `/order` + `/execute` (or `/build` for custom tx/CPI composition), plus `/program-id-to-label`. API key/rate limits apply per docs.  
  Sources: https://dev.jup.ag/docs/swap/build, https://dev.jup.ag/docs/swap/order-and-execute, https://dev.jup.ag/llms.txt (fetched 2026-12-22).
- **Jito ShredStream sunset**: Jito docs state ShredStream is being deprecated and shut down on **September 5, 2026**; migration to DoubleZero is recommended.  
  Source: https://docs.jito.wtf/lowlatencytxnfeed/ (fetched 2026-12-22).
- **Jito bundles (Low Latency Block Engine)**: bundles are up to 5 transactions, executed sequentially/atomically, require tip to a Jito tip account; minimum tip 1000 lamports stated; methods include `sendBundle`, `getBundleStatuses`, `getInflightBundleStatuses`, `getTipAccounts`; Block Engine endpoint path `/api/v1/bundles`.  
  Sources: https://docs.jito.wtf/lowlatencytxnsend/, https://github.com/jito-labs/mev-protos/blob/master/bundle.proto (fetched 2026-12-22).
- **Raydium official versioned IDL archive**: `https://docs.raydium.io/reference/idl` publishes dated, immutable Anchor IDLs for CPMM, CLMM and LaunchLab at `https://raydium-io.github.io/raydium-docs-v1/idl/<program>/<version>/`. **AMM v4, Stable AMM, AMM Routing and Farm are not Anchor programs and have no IDL**; their layouts live in program source / SDK. Fetched 2026-12-22: `clmm/2026-10-22/raydium_clmm.json` (`swap_v2` discriminator `[43,4,237,11,26,201,30,98]`, 13 fixed accounts) and `cpmm/2026-10-30/raydium_cp_swap.json` (`swap_base_input` discriminator `[143,190,90,218,196,30,51,222]`, 13 accounts) both match `SOLANA-HFT/crates/arb-raydium`.
- **Raydium AMM v4 source-aligned**: verified against `raydium-io/raydium-amm` master `program/src/{state,instruction,processor,math}.rs`: `AmmInfo` 752-byte packed layout, `SwapBaseInV2` tag 16 / 8 accounts, `ceil(amount_in * swap_fee_num / swap_fee_den)` + `floor(out_reserve * after_fee / (in_reserve + after_fee))`, reserves = vault balances − `need_take_pnl_*`, `AUTHORITY_AMM = b"amm authority"`. Docs changelogs confirm 2026-07-22 OpenBook removal kept `AmmInfo` byte-stable and recommends V2 swaps; 2026-09-09 Solana 3.0 rebuild added admin-only tag 18 without changing swap layouts/math. Sources: https://docs.raydium.io/reference/changelog/2026-07-22-amm-v4-openbook-removal, https://docs.raydium.io/reference/changelog/2026-09-09-amm-v4-solana-3-and-excess-lamports, https://github.com/raydium-io/raydium-amm/tree/master/program/src.

## KB gaps / cautions

- `knowledge/jupiter/` mirror is not present in this `solana-info` working copy (only other domain folders found). Any future Jupiter integration should be documented against Swap API v2, not v1.
- `knowledge/jito/shredstream/` already contains the sunset notice (good). Keep ShredStream marked discontinued; avoid new dependencies.
- Orca Whirlpools official docs/API details were not fully mirrored in this pass; SOLANA-HFT currently has no `arb-orca*` adapter, so no code claim was made.

## Open items

- Raydium CLMM/CPMM versioned IDL paths and AMM v4 source anchors verified (2026-12-22); for future instruction-builder changes, pin the exact dated IDL version from `https://docs.raydium.io/reference/idl` (or AMM v4 program source commit, since AMM v4 has no Anchor IDL).
- Confirm operator/Jito contract for any DBI route used for >1232-byte v1 bundles (public docs fetched did not document this route).
- If adding Jupiter to SOLANA-HFT, use `/swap/v2` and treat v1 as legacy compatibility only.

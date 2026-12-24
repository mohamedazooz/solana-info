# SDK & Program Pin Manifest (verified online 2026-12-23)

Machine-readable version: [`sdk-pins.json`](sdk-pins.json).

## Why this file exists
`Solana-DeFi-Knowledge/04-REFERENCES/SOURCE-VERSION-MANIFEST.md` pins the
**2026-12-10** research baseline. Online registry verification on **2026-12-23**
shows newer releases, so every captured constant in the Rust lab is labelled
`UNVERIFIED_VERSION_SENSITIVE` until differential-tested against a pinned SDK
and a same-slot account snapshot.

| Package | Captured baseline (2026-12-10) | Latest verified online (2026-12-23) |
|---|---|---|
| `@meteora-ag/dlmm` | `dlmm-sdk` commit `60a7606…` not yet captured | **1.9.17** (`sha512-sqiYobm5…`) |
| `@meteora-ag/dlmm-pro-sdk` | 0.1.4 @ `908b1d8…` | **0.2.0** (`sha512-ACINcu9v…`) |
| `@meteora-ag/cp-amm-sdk` | (DAMM v2 IDL captured) | **1.6.0** (`sha512-5AOOLfNl…`) |
| `@meteora-ag/dynamic-amm-sdk` | 2.0.0 (DAMM v1) | **2.0.0** (unchanged) |
| `@meteora-ag/dynamic-bonding-curve-sdk` | (source files, mutable `main`) | **2.0.1** (`sha512-TiUO/qvX…`) |
| `@kamino-finance/klend-sdk` | 13.0.3 @ `6a26d6f…` | **14.1.1** (`gitHead 78520720…`) |

## Critical DLMM HEAD change (2026-12-23)
`MeteoraAg/dlmm-sdk@60a7606d20dce8235679512a974482cef71836df`
("feat: add findBinsBelowMinimumLiquidity (#339)"):
- Program **0.13.1** rejects deposits whose position liquidity share stays below
  `MINIMUM_LIQUIDITY`; `findBinsBelowMinimumLiquidity` counts the active-bin
  **composition fee** and must be called before strategy deposits.
- The SDK test suite now uses `@solana/kit` + `LiteSVM` (`MINIMUM_LIQUIDITY`
  error `0x17b4` = `INVALID_MINIMUM_LIQUIDITY`).

## Rules when consuming these pins
1. Pin Git dependencies by full commit SHA, never `main`/`master`.
2. Store exact npm integrity + lockfile; keep SDK version, IDL bytes and deployed
   program version pinned **separately**.
3. Re-run IDL/codegen + differential quote tests whenever any pin changes.
4. A documentation capture is NOT proof that the deployed program matches it.
5. Keep the `arbitrage-lab` Rust crate dependency-free; these pins are for the
   future `SOLANA-HFT` adapters and differential quote harness.

## Production Rust reference pins (from 99-file knowledge audit, 2026-12-23)
| Component | Exact pin | Why |
|---|---|---|
| Classic `lb_clmm` Rust commons | `MeteoraAg/dlmm-sdk@1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1` | `SOLANA-HFT` production `commons::quote::quote_exact_in` reference (`03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md:49`, `HFT-FUNCTION-CATALOG.md:941`) |
| Classic IDL | `lb_clmm 0.12.0` (`04-REFERENCES/dlmm.md:1-12`), **moving `main`, blob SHA missing** | 73 instructions / 12 accounts / 30 events / 111 errors; pin exact bytes before production |
| Kamino `klend-interface` | `Kamino-Finance/klend@686913ee421e0c5f3dc44c4c8344461ee0e4fb89` (`0.12.0`) | `SOLANA-HFT` production flash-fee/borrow-repay parity |
| DLMM Pro Rust commons | `6c8ab97c3451f6801bce623a887e9add80b78d4e` (`0.1.1`, program IDL `0.1.0`) | Isolate Anchor 1.x / Agave 4.1.x / LiteSVM 0.15.2 graph |

## Corrections applied to `arbitrage-lab` after full 99-file audit
1. **`protocol_share` read live** from `LbPair.parameters.protocol_share` (IDL default `500` bps vs docs `1000`/`2000` bps; max `2500`).
2. **`MAX_BIN_PER_ARRAY = 70`** (ignore stale IDL docstring "600"); inline bitmap window `-512…511`, beyond requires `BinArrayBitmapExtension` (error `6036`).
3. **Missing bin array → `DlmmError::IncompleteState`**, never zero liquidity.
4. **`amountLeft` disambiguation**: DLMM Pro `QuoteExactInResult.amountLeft` vs classic `SwapQuote.consumedInAmount` / `Swap2Evt.amount_left`; `NormalizedQuote.amount_left_raw` normalises both and requires `0`.
5. **`So111…1112` = standard WSOL**, not the Token-2022 native SOL mint `9pan9bMn5HatX4EJdBwg9VgCa7Uz5HL8N1m5D3NdXejP`.
6. **Product-specific fee caps**: classic 10%, DLMM Pro/DBC/DAMM v2 V1 99%, DAMM v2 V0 50%, DAMM v1 denominator `100_000`.
7. **Transaction V1 authoritative** in current `SOLANA-HFT` path (older v0+ALT design notes are superseded).
8. **Evidence labels** distinguish the 46 captured official pages from unverified online HEAD changes.

## Sources
- `https://registry.npmjs.org/<package>/latest` (fetched 2026-12-23)
- `https://api.github.com/repos/MeteoraAg/dlmm-sdk/commits/HEAD`
- `Solana-DeFi-Knowledge/` (all 99 `.md` files audited 2026-12-23)
- `Solana-DeFi-Knowledge/04-REFERENCES/SOURCE-VERSION-MANIFEST.md`

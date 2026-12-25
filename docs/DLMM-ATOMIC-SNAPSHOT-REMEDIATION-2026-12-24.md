# DLMM Route Snapshot and BinArray Budget Remediation — 2026-12-24

## Scope

`arbitrage-lab/live-probe` only. Mainnet access remained read-only; no signing, submission, or broadcast was enabled. Existing working-tree changes from other sessions were preserved; no reset, clean, commit, or push was performed.

## Root cause

The route-specific DLMM loader previously requested up to 64 populated BinArrays in each direction, in addition to the contiguous active-bin window. With multiple DLMM legs, the resulting account set could exceed Solana `getMultipleAccounts`' 100-account request limit. The helper then split the read into sequential RPC calls. Those calls can observe different slots, so the route could not satisfy the strict same-source/same-slot snapshot gate even when the individual account decodes succeeded.

The global discovery snapshot is intentionally broad and can also span multiple batches. It is now treated as a coarse prefilter only; a positive candidate with a non-atomic global snapshot must be fetched and re-quoted as a route-specific snapshot before it can be admitted.

## Implemented changes

1. Added `dlmm_route_array_budget(total_pool_count, dlmm_pool_count, extension_count)`. It allocates a contiguous window up to five BinArrays on either side of the active array, then divides the remaining account budget between directional populated-array discovery. It reserves the pool accounts and one BitmapExtension PDA per DLMM leg and guarantees the final key set does not exceed 100. If even one active array per DLMM leg cannot fit, it returns `None` and the route fails closed.
2. Replaced the fixed 64-per-direction cap in `fetch_live_pools_fresh` with the computed route budget.
3. The final atomic read now includes every route pool account (including DAMM v2 legs), each decoded DLMM leg's BitmapExtension PDA, and every selected BinArray in one `getMultipleAccounts` response. It accepts only a complete response with `min_slot == max_slot`.
4. It verifies that pool account owner/data and the initial/final BitmapExtension state did not change while dependencies were being discovered. A changed pool/bitmap invalidates the attempt rather than mixing an old dependency list with a new pool state.
5. It checks that each active BinArray was requested and decoded, and that every selected populated BinArray is present and owned by the Meteora DLMM program. Missing or malformed state remains a hard rejection.
6. DLMM `LivePool` objects are withheld if the final one-slot snapshot was not accepted. This prevents a failed refresh from falling back to cached/mixed-slot DLMM state.
7. The candidate loop may use the global quote only as a prefilter. If that quote is positive but the global snapshot is non-atomic, it performs a fresh route fetch and only the fresh quote plus its route snapshot check can determine eligibility.
8. Added a regression test for account-budget bounds, including a two-DLMM-plus-DAMM-v2 route and an impossible oversized route.

## Budget examples

| Route shape | Pools | DLMM legs | Extension PDAs reserved | Contiguous window | Extra populated arrays per direction / DLMM | Maximum final keys |
|---|---:|---:|---:|---:|---:|---:|
| DLMM → DLMM | 2 | 2 | 2 | 5 each side | 18 | 98 |
| DLMM → DAMM v2 → DLMM | 3 | 2 | 2 | 5 each side | 18 | 99 |
| Four DLMM legs | 4 | 4 | 4 | 5 each side | 6 | 100 |

The actual number is often lower because the directional selector returns only arrays present in the bitmap. Quotes still fail if the selected depth cannot satisfy the requested input; unrequested arrays are not treated as zero-liquidity proof.

## Snapshot scope and remaining limits

- DLMM + DAMM v2 route dependencies are covered by the final pool/extension/BinArray batch because `required_accounts()` for DAMM v2 is its pool account.
- Raydium CLMM/CPMM/AMM v4 and PumpSwap expose additional config, vault, observation, or token accounts in `required_accounts()`. Those dependencies are not all added to this final route batch yet. Their routes remain fail-closed when the existing `MarketSnapshot` cannot prove the same source and slot; this change does not claim complete atomic support for every venue combination.
- If a pool or BitmapExtension changes between dependency discovery and the final atomic read, the current attempt is rejected and retried by a later scan. A second-pass re-derivation against the changed pair is not yet implemented.
- The broad discovery liveness gate was not weakened. One sampled Mainnet LbPair had all 16 inline bitmap words zero and no BitmapExtension account; this is insufficient evidence to declare all previously dropped pools dead, so no blanket override was introduced.

## Verification

- Live Probe: `cargo test --all-targets` — 100 passed, 0 failed.
- Live Probe: `cargo clippy --all-targets -- -D warnings` — passed.
- Live Probe: `rustfmt --edition 2021 --check src/main.rs src/optimizer.rs` — passed.
- Live Probe release build: `cargo build --release` — passed.
- Core crate: `cargo test --all-targets` — 86 passed, 0 failed.
- Core crate: `cargo clippy --all-targets -- -D warnings` — passed.
- The Orca Whirlpool reference test was corrected to reproduce the two integer truncations in the core amount-delta calculation; it now passes (9968 raw units, not 9969).

## Runtime remeasurement

A post-change read-only Mainnet probe was started with `--watch-secs 5 --simulate-positive`; another 30-second debug probe was also observed running in the same working environment. Their completion/output was not yet captured at the time this report was written. No claim is made here that a profitable route was found or that the new snapshot path has passed a fresh live-market acceptance test. No signing or broadcast occurred.
### Runtime resource note

At the final check, two concurrent read-only `live-probe` processes were still active (`--watch-secs 5 --simulate-positive` release and `--watch-secs 30 --simulate-positive` debug). Their stdout/stderr was not accessible from this session. Latest observed working sets were approximately 1.43 GB and 579 MB, respectively, and both were still active. No third probe was launched to avoid compounding RPC and memory load. The fresh market result and route-snapshot acceptance counters therefore remain pending capture; investigate memory growth before treating long-running watch mode as operationally stable.

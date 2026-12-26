# Live read-only DLMM directional and atomic-snapshot verification — 2026-12-24

## Scope and safety

- Repository: `C:\Users\azoozz\Projects\solana-info`.
- Component: `arbitrage-lab/live-probe`.
- Mode: read-only Mainnet probe with `ARB_MODE=simulate`, bounded watch, no forced/synthetic candidate.
- No transaction was built, signed, or broadcast. `tx_v1_build_us=0`.
- No Mainnet Live or Devnet execution was attempted.

## Code changes in this continuation

1. The cycle-verification path now treats the first pool/BitmapExtension read as dependency discovery only. It then fetches the route's pool accounts, BitmapExtension accounts, and selected BinArrays in one final `getMultipleAccounts` response (bounded to the RPC 100-account limit).
2. Final LbPair and BitmapExtension bytes are decoded from that final response. Active-bin changes during warm-up are handled by re-decoding the final pool state instead of rejecting every state change or quoting against stale active_id.
3. Final BinArray bytes are decoded from the same final response and replace warm-up BinArray state. The MarketSnapshot is advanced only when the final response is single-slot, pool/extension decode is valid, and every requested bitmap-populated BinArray is present and decodable.
4. The same final-refresh logic was added to the reusable fresh-pool path. That path compiled and passed tests; this bounded run did not emit its fresh-path atomic-acceptance log, so runtime exercise of that branch is not claimed here.
5. BinArray fetch now records only accounts actually returned with the Meteora DLMM owner and successfully decoded. Missing unpopulated arrays are not falsely inserted into transaction-required account lists. Missing bitmap-populated arrays remain hard failures.
6. Limit-order quoting now respects sparse bitmap coverage: arrays whose bitmap bits prove them unpopulated may be traversed as zero-liquidity placeholders; a bitmap-populated array without account data, incomplete BitmapExtension coverage, or unconsumed input at the directional coverage boundary fails closed.
7. Added regression tests for sparse empty-array traversal, missing populated-array rejection, and Token-2022 transfer-fee rounding/cap behavior.

## Runtime result

Two candidate cycles were checked. Both received complete route-specific snapshots from one provider and one slot:

| Route | API-estimated spread | Route snapshot | Exact quote result |
|---|---:|---|---|
| `Em52UHbTVYdsCdSYwLhVDBQ5933xuSWR6gBJkehqUJ1b` → `928XhExeqyuKA6GZMK1aiWSQJwXTZEKWm1vAoM9TSVPn` | 8,840.6494 bps | complete; slot 485454941; spread 0; no missing accounts | Insufficient directional DLMM liquidity; 8,531,475,608 raw input remains after 1 bin |
| `HcCbiQqc55uHtP2MJu7BYdVPi9s4j45R4zXcwRmJgCXX` → `HYHXVGvwDSJC27iyirQUJjG3zFyHRy3UdB6bBfMhbeon` | 57.1474 bps | complete; slot 485454941; spread 0; no missing accounts | Insufficient directional DLMM liquidity; 615,492 raw input remains after 0 bins |

- Candidate registry: 2 discovered, 2 rejected for quote failure, 0 profitable.
- Both routes: optimal loan 0, gross profit 0, net profit 0.
- DLMM liveness dropped 24 pools for insufficient directional liquidity.
- The API spread is not executable profit. The exact quote rejected both candidates before optimization.
- The global MarketSnapshot still includes unrelated warm-up account records with a 104-slot spread. The route-specific checks above are the authoritative atomicity result for these two cycles; they are complete with zero spread.
- Pipeline: 99,056.59 ms; discovery: 50,262.24 ms; decode: 4,491.43 ms; transaction build: 0 µs.

## Verification

- Core crate: 71 tests passed.
- Live-probe: 95 tests passed.
- Core and live-probe Clippy: passed with `-D warnings`.
- Core and live-probe format checks: passed.
- Live-probe release build: passed.
- `git diff --check`: passed.
- No commit, push, reset, or checkout was performed.

## Readiness conclusion

The two observed route snapshots are now atomic and complete. The candidate routes still do not have enough liquidity in the required swap direction, so there is no verified profitable opportunity. This is a correctness improvement, not a profitability result. Positive-route simulation, Kamino repayment proof, and a sustained soak test remain outstanding; Mainnet Live remains disabled.

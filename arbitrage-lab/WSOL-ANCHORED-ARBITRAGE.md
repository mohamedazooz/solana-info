# WSOL-Anchored Arbitrage Strategy

## Scope and invariant

This strategy is implemented and tested only inside arbitrage-lab/live-probe.
The canonical borrow asset is the standard SPL WSOL mint
So11111111111111111111111111111111111111112 (9 decimals). Native SOL is not a
separate SPL mint for the Kamino flash-loan instruction; the reserve and all
route accounting use WSOL raw units.

Every candidate cycle must satisfy:

WSOL -> token_1 -> token_2 -> ... -> WSOL

The intermediate mints are unrestricted by a hard-coded token list. The
route's final output, principal, flash fee, and network costs are all measured
in WSOL raw units. A route that does not begin and end in the canonical WSOL
mint is rejected before quote evaluation.

## Sizing and profitability

The optimizer searches the reachable loan interval using the actual decoded
Kamino reserve availability as a hard upper bound. It does not inflate a low
reserve to a synthetic minimum. A small technical starting amount is used to
avoid fee-rounding / zero-output dust; exact net profit determines whether a
candidate is economically valid.

For each exact-in hop, the protocol adapter returns output after pool and
configured token transfer fees. The final ledger therefore treats those
swap fees as informational entries and does not subtract them again.

net_profit_raw = final_wsol_raw - principal_raw - kamino_flash_fee_raw - network_costs_wsol_raw

Lamports convert exactly 1:1 to WSOL raw units because both use 9 decimals.
The strategy intentionally has no generic FX fallback: non-WSOL borrowing is
rejected rather than converted using a guessed USD price.

Loan sizing evaluates a log-spaced liquidity curve and refines multiple local
peaks. The winning amount is the amount with the highest exact integer net
profit, not the largest borrow and not the largest REST API spread.

## Candidate discovery

The candidate index is broadened across the official paginated Meteora DLMM,
Meteora DAMM v2, and Raydium pool-list APIs. It is a bounded high-liquidity /
high-volume inventory, not a literal guarantee that every pool on Solana is
enumerated. API prices and fees are only discovery hints. They never authorize
a trade or determine final profitability.

Targeted any-pair discovery (2026-12-24): configured mint pairs — repeatable
CLI `--pair <mintA> <mintB>` (wins) or env `DISCOVERY_PAIRS=mintA/mintB,...`,
with **no default pair** — are queried on all four venue types (Meteora DLMM,
Meteora DAMM v2, Raydium Standard, Raydium CLMM), both mint orientations,
merged and deduped by pool address. Symbol-search fallbacks and known DLMM
fallback addresses apply only when the configured pair is exactly
{SOL, USDC}. The broad inventory above is unchanged; configured pools merge
into the same candidate lists. The JSON report records the configured pairs
in `discovery_pairs`.

Automatic any-token trending/new discovery (2026-12-24): independent of
configured pairs, the probe seeds pairs from each venue's top-1000 pools by
24h volume (DLMM, DAMM v2, Raydium all), groups them by unordered mint pair,
and buckets them by youngest pool age — `new` (<=24h), `trending` (<=72h),
`top_performer` (older/unknown) — requiring combined seed TVL >= $1,000 and
24h volume >= $10,000. Candidates round-robin across buckets up to the
trending limit (CLI `--trending-limit N` wins over env
`DISCOVERY_TRENDING_LIMIT`, default 20, `0` disables). Each selected pair is
then queried only on venues where it was not already discovered in the run
(`DLMM`, `DAMM_V2`, `RAYDIUM_STD`, `RAYDIUM_CLMM`), both orientations where
the venue API needs it, merging seed pools (top 2 per venue) and cross-venue
pools into the same candidate lists by address dedup. The JSON report
records every selected pair in `trending_discovery` with category, age,
seed TVL/volume/turnover, and per-venue pool counts plus `quote_supported`
flags (Raydium Standard/CPMM remains discovery-only). Targeted pair queries
use a $1,000 TVL floor so brand-new pools are not filtered before quoting.

The execution verifier fetches candidate pool state from RPC and uses
protocol-specific exact-in math. Missing, stale, unsupported, incomplete, or
non-atomic state must fail closed.

## Profit strategies retained

- Directed negative-cycle discovery over both swap directions.
- Multi-hop cycle enumeration and exact on-chain re-quoting.
- Dynamic DLMM fee decay from live pool state.
- Multi-peak borrow-size optimization over reachable liquidity.
- Multi-pool split-routing analysis (candidate research only).
- Backrun spread threshold estimation (signal only; not a live backrun engine).
- Landing-aware Jito tip expected-value gating; a tip is never forced onto a
  non-positive route.

## Current implementation boundaries (do not overstate)

- Exact quote adapters currently cover Meteora DLMM, Meteora DAMM v2, and
  Raydium CLMM.
- Raydium CPMM math exists in raydium.rs, but its full pool/config/vault
  state is not yet wired into LivePool; it must remain unsupported at exact
  verification until that integration is completed.
- Raydium AMM v4 / Standard is not an exact-quote adapter here.
- The transaction V1 builder is a structural unsigned benchmark, not a
  production transaction encoder for arbitrary protocols or arbitrary hop
  counts. It must not be treated as an executable swap transaction.
- No signing, broadcasting, or Mainnet Live submission is enabled by this
  strategy implementation.

## Safety and evidence rules

- No fallback flash fee or synthetic reserve liquidity.
- No non-WSOL reserve substitution.
- No API price used for final ranking.
- No mixed raw-token fee sums.
- No double deduction of fees already applied by exact quotes.
- No success claim without same-snapshot exact quotes and route-state checks.
- SDK, IDL, and deployed-program versions remain separate pins. The captured
  online package versions are not proof of deployed-program compatibility.

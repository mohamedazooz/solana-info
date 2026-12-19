# Math and Function Registry

**Interpretation rule:** names below are taken from the existing HFT function catalog and related synthesis documents. They are not all protocol-exported symbols. A name may be a conceptual operation, derived accounting helper or engineering algorithm. Verify implementation and source version before use.

## Shared integer and accounting operations

| Function / operation | Purpose | Units / precision | Evidence and caveat |
|---|---|---|---|
| `mul_div_floor(a,b,d)` | floor of product/division | integer raw units; checked wide intermediate | Common integer primitive; overflow must be checked |
| `mul_div_ceil(a,b,d)` | ceiling of product/division | integer raw units | Ensure `a*b + d-1` cannot overflow |
| `token2022_transfer_fee(amount, epoch)` | calculate mint transfer fee | raw token units; bps/10,000 and max-fee cap | Epoch selects older/newer schedule; transfer-hook accounts are separate |
| `priority_fee_lamports` | priority fee from CU price and requested CU limit | micro-lamports/CU → lamports | `ceil(price_micro * cu_limit / 1_000_000)` |
| `signature_fee_lamports` | base signature fee | lamports | Runtime/version and signature count dependent |
| `nearest_rank_percentile` | percentile from observed fee samples | sample's native unit | Engineering statistic; define sample window and outlier policy |
| `net_profit` | reconcile economic P&L | quote currency after valuation | Subtract each cost once; never add raw units across mints |
| `required_final_leg_output` | output threshold for target profit | final mint raw units | Derived from target and costs; document conversion snapshot |
| `build_double_entry_journal` | auditable accounting entries | per-mint raw units plus valued costs | Accounting design, not a Solana protocol function |

Priority fee:
[
F_{priority}=\left\lceil\frac{P_{microLamports/CU}\times CU_{limit}}{1,000,000}\right\rceil
]
Use requested CU limit for fee calculation; consumed CU is a resource/diagnostic measurement.

Token-2022 transfer fee:
[
fee=\min\left(\left\lfloor\frac{amount\times bps}{10,000}\right\rfloor,maxFee\right)
]
Apply it to each actual transfer as specified by the mint extension and current epoch. Do not treat pool trading fees as transfer fees.

## Raydium CPMM / AMM / CLMM

| Function / operation | Role | Important boundary |
|---|---|---|
| `spot_price` | reserve price reference | Not an executable quote |
| `cpmm_exact_in` | exact-input constant-product quote | Include fee semantics and integer rounding |
| `cpmm_exact_out` | exact-output input requirement | Round required input upward |
| `curve_balance` | invariant/accounting helper | Must match pool variant |
| `cpmm_observation_twap` | time-weighted observation | Oracle/observation state and window required |
| `get_sqrt_price_at_tick` / `get_tick_at_sqrt_price` | tick-price conversion | Fixed-point representation and tick bounds |
| `amounts_from_liquidity` | token amounts for liquidity/range | Range position and rounding |
| `compute_swap_step` | CLMM swap step | Tick boundary, fee and liquidity crossing |
| `clmm_dynamic_fee` | dynamic fee calculation | Version/config/state dependent |
| `fee_growth_inside` | fee growth accounting | Tick and global fee-growth state |
| `match_limit_orders_at_tick` | limit-order fill path | Only when venue/implementation supports it |

Constant product conceptual model:
[
xy=k,\quad \Delta y=\left\lfloor\frac{y\Delta x_{net}}{x+\Delta x_{net}}\right\rfloor
]
This is not a substitute for exact deployed-program fee, transfer-fee and rounding behavior.

CLMM tick relation:
[
P(t)=1.0001^t,\quad sqrtPriceX64\approx\sqrt{P(t)}\times 2^{64}
]
The approximation is explanatory; exact conversion must use the pinned implementation.

## Meteora DLMM

| Function / operation | Role | Important boundary |
|---|---|---|
| `bin_price` | price for bin ID | bin step, direction and Q64.64 |
| `bin_liquidity` | available liquidity in bin | token-side composition and raw units |
| `swap_bin` | fill within one bin | must traverse bins when liquidity is exhausted |
| `dlmm_total_fee_rate` | base + variable fee with cap | volatility accumulator and fee mode |
| `dlmm_fee_amount` | fee amount | gross-in vs net-in semantics differ |
| `liquidity_share` | LP/liquidity share calculation | pool-specific accounting |
| `composition_fee` | composition-related fee | applicable only to relevant path |
| `price_impact_guard` | reject excessive impact | guard policy, not protocol quote |
| `optimal_single_bin_borrow` | warm-start borrow estimate | engineering-only single-bin simplification |
| `dlmm_boundary_candidates` | candidate sizes around bin transitions | derived optimizer aid |

Conceptual price:
[
P_i=(1+binStep/10,000)^i
]
Existing synthesis records fee precision denominator (10^9), with a documented cap of (100,000,000) (ten percent) for the referenced version. Recheck constants against the exact pinned SDK/program before implementation.

## Meteora DAMM v2, DBC, LaunchLab and DLMM Pro

- DAMM v2 catalogued operations: `swap_concentrated`, `swap_compounding`, `fee_on_amount`, `fee_in_period`, `split_lp_and_protocol`. Pool range, scheduler, dynamic fee and Token-2022 effects must be represented.
- DBC: segmented virtual-curve quote, exact-in/exact-out and partial-fill behavior. Official Rust SDK exposes separate quote modules; do not assume a single CPMM equation.
- LaunchLab: curve types include virtual-reserve CPMM, fixed-price and linear/quadratic Q128.128 paths. Curve type is a required discriminator for quote selection.
- DLMM Pro: tick-based concentrated liquidity is a separate product from classic DLMM. Do not reuse the classic DLMM adapter or constants without source-level equivalence proof.

## Route and optimizer algorithms

| Name | Classification | Use / limitation |
|---|---|---|
| `marginal_rate` | derived/engineering | route edge ranking; marginal rate is not final profit |
| `bellman_best_cycle` | engineering algorithm | cycle discovery; validate negative-log assumptions and fee handling |
| `compose_quotes` | engineering | chain exact quotes and preserve intermediate raw amounts |
| `optimize_amount` | engineering | bounded integer amount search |
| `optimize_loan_amount` | engineering | optimize net objective under lender and route limits |
| `optimize_analytical_route` | engineering | only valid where assumptions hold |
| `clmm_boundary_candidates` | engineering | include tick-crossing discontinuities |
| `decision_score` | engineering | ranking heuristic; not a proof of profit |
| `expected_value` | derived/engineering | include landing probability and failure cost only with measured inputs |
| `RiskGate` / `KillSwitch` | engineering controls | deterministic caps, freshness and loss limits |

## Jito / delivery

Catalogued names include `TipTransfer`, `clamp_tip_to_floor` and `JitoBundleDispatcher`. A Jito tip is a separate payment from the Solana priority fee. Bundles and delivery behavior are version/provider dependent; confirm current provider contract rather than treating a historical timing/limit as timeless.

## Required metadata for every implementation

Record exact source file, upstream repository and commit/tag, program ID/deployment provenance, SDK/IDL version, input/output types, units, fixed-point scale, rounding direction, overflow behavior, account dependencies, slot/epoch dependencies, test vector and status (`documented`, `source-verified`, `implemented`, `differential-tested`, `execution-verified`).

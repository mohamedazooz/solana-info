<!-- Source: https://docs.meteora.ag/core-products/dbc/formulas
Retrieved: 2026-12-10T20:34:05.596Z
Classification: OFFICIAL_DOCUMENTATION -->

[Skip to main content](https://docs.meteora.ag/core-products/dbc/formulas#content-area)

DBC

# DBC Formulas

Copy pageCopy page

Understand the product math behind DBC price movement, universal curve segments, migration thresholds, trading fees, surplus, protocol migration fees, and leftover tokens.

Copy pageCopy page

DBC uses concentrated-liquidity style math to create a customizable bonding curve. You do not need to understand every implementation detail to use the product, but the formulas below explain the main economic levers behind a launch.On-chain fee numerators use a denominator of `1,000,000,000`. For example, `2,500,000` is `0.25%`, and `990,000,000` is `99%`.

## Curve Segment Formula

Each DBC curve segment behaves like a constant-product price range.x×y=kx \\times y = k
x×y=kIn DBC product terms:

- `x` represents the base token side of the curve.
- `y` represents the quote token side of the curve.
- `L` represents virtual liquidity.
- `sqrt_price` represents the square root of the token price.

The curve is built from one or more price ranges. Each range has a lower price, an upper price, and a liquidity value.

## Base Tokens Sold Through a Segment

The amount of base token available across a curve segment is:Base Amount=L×(1Plower−1Pupper)\\text{Base Amount} = L \\times \\left(\\frac{1}{\\sqrt{P\_\\text{lower}}} - \\frac{1}{\\sqrt{P\_\\text{upper}}}\\right)
Base Amount=L×(Plower​​1​−Pupper​​1​)In product terms, this tells you how much launched token can be sold while the price moves through that segment.If a segment has more liquidity, more quote tokens are needed to move price through the segment. If it has less liquidity, price moves faster.

## Quote Tokens Collected Through a Segment

The amount of quote token needed to move through a segment is:Quote Amount=L×(Pupper−Plower)\\text{Quote Amount} = L \\times (\\sqrt{P\_\\text{upper}} - \\sqrt{P\_\\text{lower}})
Quote Amount=L×(Pupper​​−Plower​​)In product terms, this tells you how much buying demand is needed to move from one curve price to the next.

## Migration Quote Threshold

The migration quote threshold is the amount of quote reserve needed before the launch can graduate.For a multi-segment curve, the total quote amount is the sum of the quote amount across each segment up to the migration price:Migration Quote Threshold=∑iLi×(Pi−Pi−1)\\text{Migration Quote Threshold} =
\\sum\_i L\_i \\times (\\sqrt{P\_i} - \\sqrt{P\_{i-1}})
Migration Quote Threshold=i∑​Li​×(Pi​​−Pi−1​​)The pool becomes migration-ready when:Quote Reserve≥Migration Quote Threshold\\text{Quote Reserve} \\ge \\text{Migration Quote Threshold}
Quote Reserve≥Migration Quote Threshold

## Migration Price

The migration price is the price reached when the quote reserve hits the migration threshold. DBC derives this price from the curve and uses it to initialize the migrated DAMM pool.Migration Price=(Pmigration)2\\text{Migration Price} = \\left(\\sqrt{P\_\\text{migration}}\\right)^2
Migration Price=(Pmigration​​)2This matters because the post-migration DAMM pool should open around the price discovered by the bonding curve, not an unrelated price chosen after the fact.

## Total Trading Fee

DBC trading fees have two layers:Total Trading Fee=Base Fee+Dynamic Fee\\text{Total Trading Fee} = \\text{Base Fee} + \\text{Dynamic Fee}
Total Trading Fee=Base Fee+Dynamic FeeThe base fee is always present. The dynamic fee is optional and becomes zero when disabled.The total fee numerator is capped at `990,000,000`, or `99%`.

## Base Fee

The base fee is the default trading fee behavior. DBC supports fee scheduler and rate limiter behavior:

| Base Fee Mode | Product Meaning |
| --- | --- |
| Fee scheduler | Fee can stay fixed, decrease linearly, or decrease exponentially by schedule. |
| Rate limiter | Fee increases with buy size during the configured launch window. |

A fixed-fee launch can be represented as a scheduler that does not decay.

## Dynamic Fee

The dynamic fee responds to volatility.Dynamic Fee=⌈(Volatility Accumulator×Bin Step)2×Variable Fee Control100000000000⌉\\text{Dynamic Fee} =
\\left\\lceil
\\frac{(\\text{Volatility Accumulator} \\times \\text{Bin Step})^2 \\times \\text{Variable Fee Control}}{100000000000}
\\right\\rceil
Dynamic Fee=⌈100000000000(Volatility Accumulator×Bin Step)2×Variable Fee Control​⌉In product terms, the dynamic fee rises when price movement becomes more intense and decays when trading calms down.

## Fee Split

DBC first splits the total trading fee into protocol and non-protocol portions.Protocol Fee=Trading Fee×20%\\text{Protocol Fee} = \\text{Trading Fee} \\times 20\\%
Protocol Fee=Trading Fee×20%If a referral is included, the referral receives a share of the protocol fee.Referral Fee=Protocol Fee×20%\\text{Referral Fee} = \\text{Protocol Fee} \\times 20\\%
Referral Fee=Protocol Fee×20%The remaining trading fee is shared between partner and creator according to the config.Creator Fee=LP Fee×Creator Trading Fee Percentage\\text{Creator Fee} = \\text{LP Fee} \\times \\text{Creator Trading Fee Percentage}
Creator Fee=LP Fee×Creator Trading Fee PercentagePartner Fee=LP Fee−Creator Fee\\text{Partner Fee} = \\text{LP Fee} - \\text{Creator Fee}
Partner Fee=LP Fee−Creator Fee

## Migration Fee

DBC can take a configured migration fee from the quote reserve at graduation.That fee can be split between partner and creator.Creator Migration Fee=Migration Fee×Creator Migration Fee Percentage\\text{Creator Migration Fee} =
\\text{Migration Fee} \\times \\text{Creator Migration Fee Percentage}
Creator Migration Fee=Migration Fee×Creator Migration Fee PercentagePartner Migration Fee=Migration Fee−Creator Migration Fee\\text{Partner Migration Fee} =
\\text{Migration Fee} - \\text{Creator Migration Fee}
Partner Migration Fee=Migration Fee−Creator Migration FeePartner and creator migration-fee withdrawals are available after the curve is complete because the program can then confirm the launch reached its migration quote threshold.The quote amount used for migration is calculated by removing the configured migration fee from the migration threshold, rounded up:Migration Quote Amount=⌈Migration Quote Threshold×100−Migration Fee Percentage100⌉\\text{Migration Quote Amount} =
\\left\\lceil
\\text{Migration Quote Threshold} \\times \\frac{100 - \\text{Migration Fee Percentage}}{100}
\\right\\rceil
Migration Quote Amount=⌈Migration Quote Threshold×100100−Migration Fee Percentage​⌉Migration Fee=Migration Quote Threshold−Migration Quote Amount\\text{Migration Fee} =
\\text{Migration Quote Threshold} - \\text{Migration Quote Amount}
Migration Fee=Migration Quote Threshold−Migration Quote Amount

A fixed 0.2% protocol liquidity migration fee also applies during migration. It is separate from the configurable partner and creator migration fee, and it reduces the base and quote liquidity deposited into the migrated pool.

## Pool Creation Fee

Partners can configure a pool creation fee that is paid when a creator launches from the config.Protocol Pool Creation Fee=Pool Creation Fee×10%\\text{Protocol Pool Creation Fee} = \\text{Pool Creation Fee} \\times 10\\%
Protocol Pool Creation Fee=Pool Creation Fee×10%Partner Pool Creation Fee=Pool Creation Fee−Protocol Pool Creation Fee\\text{Partner Pool Creation Fee} = \\text{Pool Creation Fee} - \\text{Protocol Pool Creation Fee}
Partner Pool Creation Fee=Pool Creation Fee−Protocol Pool Creation FeePool creation fee claims are tied to virtual pool creation, not to curve completion or migration.If configured, the pool creation fee must be between `0.001 SOL` and `100 SOL`, denominated in lamports.

## Surplus

Surplus is extra quote reserve above the migration threshold.Total Surplus=Quote Reserve−Migration Quote Threshold\\text{Total Surplus} = \\text{Quote Reserve} - \\text{Migration Quote Threshold}
Total Surplus=Quote Reserve−Migration Quote ThresholdDBC allocates 80% of surplus to partner and creator, then splits that share using the creator trading fee percentage. The remaining 20% is protocol surplus.Partner and Creator Surplus=⌊Total Surplus×80%⌋\\text{Partner and Creator Surplus} = \\left\\lfloor\\text{Total Surplus} \\times 80\\%\\right\\rfloor
Partner and Creator Surplus=⌊Total Surplus×80%⌋Protocol Surplus=Total Surplus−⌊Total Surplus×80%⌋\\text{Protocol Surplus} = \\text{Total Surplus} - \\left\\lfloor\\text{Total Surplus} \\times 80\\%\\right\\rfloor
Protocol Surplus=Total Surplus−⌊Total Surplus×80%⌋

## Leftover

Leftover applies to fixed-supply launches.Leftover=Remaining Base Vault Amount−Protocol and Trading Base Fees−Protocol Migration Base Fee\\text{Leftover} =
\\text{Remaining Base Vault Amount}
\- \\text{Protocol and Trading Base Fees}
\- \\text{Protocol Migration Base Fee}
Leftover=Remaining Base Vault Amount−Protocol and Trading Base Fees−Protocol Migration Base FeeIn product terms, leftover is the unused base token supply that remains after the migrated pool is created and claimable base-token fee balances are excluded.

## Transfer Fees

A Token 2022 transfer fee is charged by the token program on the transfer. The curve and the DBC trading-fee numerator use the post-fee amount.On an exact-in swap, the curve input is the amount left after the input mint’s transfer fee. The amount the user receives is the curve output after the output mint’s transfer fee. On an exact-out swap, the curve output is grossed up so the user still receives the requested amount after the output mint’s fee, and the input is grossed up by the input mint’s fee.Curve Input=Amount In−Input Transfer Fee\\text{Curve Input} = \\text{Amount In} - \\text{Input Transfer Fee}
Curve Input=Amount In−Input Transfer FeeAmount Received=Curve Output−Output Transfer Fee\\text{Amount Received} = \\text{Curve Output} - \\text{Output Transfer Fee}
Amount Received=Curve Output−Output Transfer FeeA fee is zero when its basis points are `0` or its maximum fee is `0`. The base mint fee is the config’s `transfer_fee_basis_points` with a maximum fee of `u64::MAX`. The quote mint fee is the `TransferFeeConfig` epoch fee.At migration, version `1` configs on the transfer-fee path deposit the transfer-fee-excluded amount of each mint. The side whose fee takes the larger fraction of its budget is deposited at that post-fee amount. The other side is scaled by the same ratio. Scaled base rounds up. Scaled quote rounds down. The liquidity that reaches DAMM v2 is lower by the larger of the two fees. The part of the scaled side that is not deposited is added to the protocol migration fee.

Was this page helpful?

YesNo

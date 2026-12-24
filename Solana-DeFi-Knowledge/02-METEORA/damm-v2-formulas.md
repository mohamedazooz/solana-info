<!-- Source: https://docs.meteora.ag/core-products/damm-v2/formulas
Retrieved: 2026-12-10T20:10:24.176Z
Classification: OFFICIAL_DOCUMENTATION; verify current SDK/program versions before implementation. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.meteora.ag/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.meteora.ag/core-products/damm-v2/formulas#content-area)

Assistant

Responses are generated using AI and may contain mistakes.

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

Search...

Ctrl KAsk AssistantCtrl+I

- [App](https://app.meteora.ag/)
- [Blog](https://blog.meteora.ag/)
- [Support](https://discord.com/invite/meteora)

Search...

Navigation

DAMM v2

DAMM v2 Formulas

[Get Started](https://docs.meteora.ag/get-started)
Developer Guides

[Invent](https://docs.meteora.ag/invent/actions) [Agents](https://docs.meteora.ag/agents/overview) [Protocol](https://docs.meteora.ag/protocol/protocol-revenues) [Resources](https://docs.meteora.ag/resources/audits/overview)

- [Welcome to Meteora](https://docs.meteora.ag/get-started)
- [The Foundation of DeFi](https://docs.meteora.ag/get-started/why-are-liquidity-pools-important)
- [Pushing the Boundaries of DeFi](https://docs.meteora.ag/get-started/pushing-the-boundaries-of-defi)

### User Guides

- [Getting Started with Meteora](https://docs.meteora.ag/user-guides/getting-started-with-meteora)
- [Staying Safe on Meteora](https://docs.meteora.ag/user-guides/staying-safe-on-meteora)
- [Becoming a Liquidity Provider](https://docs.meteora.ag/user-guides/becoming-a-liquidity-provider)
- [Creating a Liquidity Pool](https://docs.meteora.ag/user-guides/creating-a-liquidity-pool)
- [Swapping Tokens on Meteora](https://docs.meteora.ag/user-guides/swapping-tokens-on-meteora)
- How to use DLMM?

- How to use DAMM v2?


### Core Products

- DLMM ProBeta

- DLMM

- DAMM v2



  - [Concentrated Liquidity](https://docs.meteora.ag/core-products/damm-v2/concentrated-liquidity)
  - [Compounding Liquidity](https://docs.meteora.ag/core-products/damm-v2/compounding-liquidity)
  - DAMM v2 Fees

  - [NFT Positions](https://docs.meteora.ag/core-products/damm-v2/nft-positions)
  - [Liquidity Mining](https://docs.meteora.ag/core-products/damm-v2/liquidity-mining)
  - [Token 2022 Support](https://docs.meteora.ag/core-products/damm-v2/token-2022-support)
  - [Formulas](https://docs.meteora.ag/core-products/damm-v2/formulas)
- DBC


### Helper Products

- Presale Vault

- Alpha Vault

- Dynamic Fee Sharing

- Zap


### Legacy Products

- DAMM v1

- Dynamic Vault

- Stake2Earn


## On this page

Back to top

- [Constant Product](https://docs.meteora.ag/core-products/damm-v2/formulas#constant-product)
- [Price and Square-Root Price](https://docs.meteora.ag/core-products/damm-v2/formulas#price-and-square-root-price)
- [Concentrated Liquidity](https://docs.meteora.ag/core-products/damm-v2/formulas#concentrated-liquidity)
- [Compounding Liquidity](https://docs.meteora.ag/core-products/damm-v2/formulas#compounding-liquidity)
- [Trading Fees](https://docs.meteora.ag/core-products/damm-v2/formulas#trading-fees)
- [Dynamic Fee](https://docs.meteora.ag/core-products/damm-v2/formulas#dynamic-fee)
- [Liquidity Mining Rewards](https://docs.meteora.ag/core-products/damm-v2/formulas#liquidity-mining-rewards)

DAMM v2

# DAMM v2 Formulas

Copy pageCopy page

Understand the product math behind DAMM v2 prices, liquidity, fees, compounding, and rewards.

Copy pageCopy page

DAMM v2 is designed around constant-product liquidity. The formulas below explain the product math and the implementation details users most often need to reason about. On-chain values use integer math, so rounding matters.

## [Navigate to header: Constant Product](https://docs.meteora.ag/core-products/damm-v2/formulas\#constant-product) Constant Product

The basic AMM idea is simple:x×y=kx \\times y = k
x×y=k`x` is the token A reserve, `y` is the token B reserve, and `k` is the pool’s liquidity invariant. In compounding mode this is reserve-based. In concentrated mode, the same idea is bounded by the pool’s configured square-root price range.

## [Navigate to header: Price and Square-Root Price](https://docs.meteora.ag/core-products/damm-v2/formulas\#price-and-square-root-price) Price and Square-Root Price

DAMM v2 stores price as a square-root price:P=token B amounttoken A amount\\sqrt{P} = \\sqrt{\\frac{\\text{token B amount}}{\\text{token A amount}}}
P​=token A amounttoken B amount​​This format makes liquidity math more precise and efficient on-chain. Product users can still think of it as the pool price expressed in a form that is easier for the program to update during swaps and liquidity changes.

## [Navigate to header: Concentrated Liquidity](https://docs.meteora.ag/core-products/damm-v2/formulas\#concentrated-liquidity) Concentrated Liquidity

In concentrated liquidity mode, a DAMM v2 pool has a fixed lower and upper square-root price:Pmin⁡≤P≤Pmax⁡\\sqrt{P\_{\\min}} \\le \\sqrt{P} \\le \\sqrt{P\_{\\max}}
Pmin​​≤P​≤Pmax​​For a liquidity amount `L`, the token amounts are:ΔA=L×(1P−1Pmax⁡)\\Delta A = L \\times \\left(\\frac{1}{\\sqrt{P}} - \\frac{1}{\\sqrt{P\_{\\max}}}\\right)
ΔA=L×(P​1​−Pmax​​1​)ΔB=L×(P−Pmin⁡)\\Delta B = L \\times (\\sqrt{P} - \\sqrt{P\_{\\min}})
ΔB=L×(P​−Pmin​​)The program rounds required deposit amounts up and withdrawal or swap output amounts down. Token A calculations also guard against values larger than `u64::MAX`.

## [Navigate to header: Compounding Liquidity](https://docs.meteora.ag/core-products/damm-v2/formulas\#compounding-liquidity) Compounding Liquidity

In compounding mode, DAMM v2 uses full-range constant-product liquidity and prices the pool from reserves:token A reserve×token B reserve=k\\text{token A reserve} \\times \\text{token B reserve} = k
token A reserve×token B reserve=kP=token B reservetoken A reserveP = \\frac{\\text{token B reserve}}{\\text{token A reserve}}
P=token A reservetoken B reserve​At initialization, compounding mode derives reserves from liquidity and square-root price:A0=⌈LP⌉A\_0 = \\left\\lceil \\frac{L}{\\sqrt{P}} \\right\\rceil
A0​=⌈P​L​⌉B0=⌈L×P2128⌉B\_0 = \\left\\lceil \\frac{L \\times \\sqrt{P}}{2^{128}} \\right\\rceil
B0​=⌈2128L×P​​⌉The first position receives:Lposition=L−(100≪64)L\_{\\text{position}} = L - (100 \\ll 64)
Lposition​=L−(100≪64)because `100 << 64` is kept as dead liquidity in the pool.

## [Navigate to header: Trading Fees](https://docs.meteora.ag/core-products/damm-v2/formulas\#trading-fees) Trading Fees

DAMM v2 fee rates are stored as numerators over `1,000,000,000`:Total Fee Numerator=min⁡(Base Fee Numerator+Dynamic Fee Numerator,Pool Fee Cap)\\text{Total Fee Numerator} = \\min(\\text{Base Fee Numerator} + \\text{Dynamic Fee Numerator}, \\text{Pool Fee Cap})
Total Fee Numerator=min(Base Fee Numerator+Dynamic Fee Numerator,Pool Fee Cap)For fees taken from an amount that already includes the fee, the program rounds the fee up:Trading Fee=⌈Included Amount×Fee Numerator1,000,000,000⌉\\text{Trading Fee} = \\left\\lceil \\frac{\\text{Included Amount} \\times \\text{Fee Numerator}}{1{,}000{,}000{,}000} \\right\\rceil
Trading Fee=⌈1,000,000,000Included Amount×Fee Numerator​⌉For fees added to an amount that excludes the fee:Included Amount=⌈Excluded Amount×1,000,000,0001,000,000,000−Fee Numerator⌉\\text{Included Amount} = \\left\\lceil \\frac{\\text{Excluded Amount} \\times 1{,}000{,}000{,}000}{1{,}000{,}000{,}000 - \\text{Fee Numerator}} \\right\\rceil
Included Amount=⌈1,000,000,000−Fee NumeratorExcluded Amount×1,000,000,000​⌉After the trading fee is calculated, DAMM v2 splits it:Protocol Fee=⌊Trading Fee×Protocol Fee Percent100⌋\\text{Protocol Fee} = \\left\\lfloor \\text{Trading Fee} \\times \\frac{\\text{Protocol Fee Percent}}{100} \\right\\rfloor
Protocol Fee=⌊Trading Fee×100Protocol Fee Percent​⌋LP Fee Before Compounding=Trading Fee−Protocol Fee\\text{LP Fee Before Compounding} = \\text{Trading Fee} - \\text{Protocol Fee}
LP Fee Before Compounding=Trading Fee−Protocol FeeIf the pool uses compounding mode, the LP fee can be split again:Compounding Fee=⌊LP Fee Before Compounding×Compounding Fee Bps10,000⌋\\text{Compounding Fee} = \\left\\lfloor \\text{LP Fee Before Compounding} \\times \\frac{\\text{Compounding Fee Bps}}{10{,}000} \\right\\rfloor
Compounding Fee=⌊LP Fee Before Compounding×10,000Compounding Fee Bps​⌋Claimable Fee=LP Fee Before Compounding−Compounding Fee\\text{Claimable Fee} = \\text{LP Fee Before Compounding} - \\text{Compounding Fee}
Claimable Fee=LP Fee Before Compounding−Compounding Fee`compounding_fee_bps` of `0` makes the compounding fee `0`, so the claimable fee is the whole LP fee. The pool is still in compounding mode.If a referral is present, the referral fee is taken from the protocol fee:Referral Fee=⌊Protocol Fee×Referral Fee Percent100⌋\\text{Referral Fee} = \\left\\lfloor \\text{Protocol Fee} \\times \\frac{\\text{Referral Fee Percent}}{100} \\right\\rfloor
Referral Fee=⌊Protocol Fee×100Referral Fee Percent​⌋DAMM v2’s default protocol fee percent is `20`, and the referral fee percent is `20` of the protocol fee when a referral account is used.

## [Navigate to header: Dynamic Fee](https://docs.meteora.ag/core-products/damm-v2/formulas\#dynamic-fee) Dynamic Fee

Dynamic fees use a volatility accumulator. When price changes quickly, the accumulator rises. When the market calms down, it decays.Dynamic Fee Numerator=⌈(Volatility Accumulator×Bin Step)2×Variable Fee Control100,000,000,000⌉\\text{Dynamic Fee Numerator} =
\\left\\lceil
\\frac{(\\text{Volatility Accumulator} \\times \\text{Bin Step})^2 \\times \\text{Variable Fee Control}}{100{,}000{,}000{,}000}
\\right\\rceil
Dynamic Fee Numerator=⌈100,000,000,000(Volatility Accumulator×Bin Step)2×Variable Fee Control​⌉In the current implementation, dynamic fee `bin_step` must be `1` bps and `bin_step_u128` must match the default 1 bps fixed-point value. `filter_period` must be lower than `decay_period`, and both `variable_fee_control` and `max_volatility_accumulator` are capped at `0xffffff`.

## [Navigate to header: Liquidity Mining Rewards](https://docs.meteora.ag/core-products/damm-v2/formulas\#liquidity-mining-rewards) Liquidity Mining Rewards

DAMM v2 liquidity mining distributes reward tokens by position liquidity:Reward Per Liquidity=Elapsed Time×Reward RateTotal Pool Liquidity\\text{Reward Per Liquidity} = \\frac{\\text{Elapsed Time} \\times \\text{Reward Rate}}{\\text{Total Pool Liquidity}}
Reward Per Liquidity=Total Pool LiquidityElapsed Time×Reward Rate​Position Reward=Position Liquidity×Reward Per Liquidity Since Last Checkpoint\\text{Position Reward} = \\text{Position Liquidity} \\times \\text{Reward Per Liquidity Since Last Checkpoint}
Position Reward=Position Liquidity×Reward Per Liquidity Since Last CheckpointThis means LPs earn rewards in proportion to their share of pool liquidity. Unlocked, vesting, and permanently locked liquidity can all count toward rewards because the position’s total liquidity is used for reward accounting.The reward rate is stored as a fixed-point value scaled by `2^64`. Reward-per-liquidity growth is a `U256` in `reward_per_token_stored`, scaled by `2^128`. That field wraps when a step does not fit. A position takes the wrapped difference and clamps a pending reward above `u64::MAX`. `fee_a_per_liquidity` and `fee_b_per_liquidity` wrap the same way, and a pending fee above `u64::MAX` is clamped. Integer division truncates the remainder.

Was this page helpful?

YesNo

[DAMM v2 Token 2022 Support\
\
Previous](https://docs.meteora.ag/core-products/damm-v2/token-2022-support) [What is DBC?\
\
Next](https://docs.meteora.ag/core-products/dbc/what-is-dbc)

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Meteora](https://app.meteora.ag/) [Terms of Service](https://docs.meteora.ag/resources/legal/terms-of-service)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=meteora)

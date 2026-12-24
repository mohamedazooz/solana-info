# damm v1 formulas

> Official source: https://docs.meteora.ag/legacy-products/damm-v1/damm-v1-formulas
> Retrieved: 2026-12-10
> Evidence: official documentation capture. Check current program deployment and pinned SDK before production use.

[Skip to main content](https://docs.meteora.ag/legacy-products/damm-v1/damm-v1-formulas#content-area)

DAMM v1

# DAMM v1 Formulas

Copy pageCopy page

Understand the product math behind DAMM v1 constant-product pools, stable pools, fees, LP shares, virtual price, vault yield, and farming rewards.

Copy pageCopy page

DAMM v1 is a full-range AMM with two main curve designs: constant-product pools for volatile assets, and stable-swap pools for assets that should trade close together. The formulas below explain how the product behaves without turning this page into an integration guide.

## Constant-product pools

The basic volatile-pool formula is:x×y=kx \\times y = k
x×y=kWhere:

- `x` is the amount of token A in the pool.
- `y` is the amount of token B in the pool.
- `k` is the pool invariant.

When a trader adds token A and removes token B, `x` rises and `y` falls. The pool reprices the trade so the relationship between both reserves stays balanced.For users, this means:

- Larger pools usually create lower price impact.
- Larger trades move price more than smaller trades.
- The pool supports a continuous price range from very low to very high prices.

## Constant-product swap output

Before fees, a simplified output calculation looks like this:new source reserve=source reserve+input amount\\text{new source reserve} = \\text{source reserve} + \\text{input amount}
new source reserve=source reserve+input amountnew destination reserve=knew source reserve\\text{new destination reserve} = \\frac{k}{\\text{new source reserve}}
new destination reserve=new source reservek​output amount=destination reserve−new destination reserve\\text{output amount} = \\text{destination reserve} - \\text{new destination reserve}
output amount=destination reserve−new destination reserveDAMM v1 uses safe on-chain integer math, so tiny rounding differences can happen at the smallest token unit. Product-wise, the idea is straightforward: every buy makes the bought token scarcer in the pool, which raises its price for the next trade.

## Stable pools

Stable pools are designed for assets that should trade near a target relationship, such as USDC/USDT or SOL/LST markets. Instead of using only `x × y = k`, DAMM v1 stable pools use a StableSwap-style invariant with an amplification factor.A simplified StableSwap invariant can be represented as:A⋅nn⋅∑xi+D=A⋅nn⋅D+Dn+1nn⋅∏xiA \\cdot n^n \\cdot \\sum x\_i + D = A \\cdot n^n \\cdot D + \\frac{D^{n+1}}{n^n \\cdot \\prod x\_i}
A⋅nn⋅∑xi​+D=A⋅nn⋅D+nn⋅∏xi​Dn+1​Where:

- `A` is the amplification factor.
- `n` is the number of assets in the pool. DAMM v1 pools are two-token pools.
- `x_i` represents normalized token balances.
- `D` is the stable pool invariant.

In plain English: amplification makes the pool behave as if it has deeper liquidity near the target price. That helps reduce slippage when both assets are close to their expected relationship.

A higher amplification factor concentrates more liquidity near the target relationship, but it also makes the pool less forgiving when the assets move far away from that relationship.

## Token normalization

Stable pools normalize token amounts before applying the curve. This matters when two tokens have different decimals.normalized amount=raw amount×token multiplier\\text{normalized amount} = \\text{raw amount} \\times \\text{token multiplier}
normalized amount=raw amount×token multiplierThe goal is to compare both assets on a consistent precision scale before calculating swaps, deposits, and withdrawals.

## LST depeg adjustment

For supported LST pools, DAMM v1 can account for the changing value of the staking token relative to SOL. The program stores and updates a base virtual price for the LST side of the pool.Conceptually:pegged LST amount=LST amount×LST virtual price\\text{pegged LST amount} = \\text{LST amount} \\times \\text{LST virtual price}
pegged LST amount=LST amount×LST virtual priceThis lets the pool reason about an LST’s value instead of treating one LST as always equal to one SOL. That is important because LSTs generally increase in SOL terms as staking rewards accrue.

## LP share ownership

LP tokens represent a share of the pool. A simplified LP ownership formula is:LP ownership share=LP tokens heldpool.lp\_mint\_supply\\text{LP ownership share} = \\frac{\\text{LP tokens held}}{\\text{pool.lp\\\_mint\\\_supply}}
LP ownership share=pool.lp\_mint\_supplyLP tokens held​The denominator is `pool.lp_mint_supply`. It changes when the program mints or burns pool LP. Burning LP through the token program does not reduce it.The value of that share depends on the pool’s underlying token value:LP share value=ownership share×total pool value\\text{LP share value} = \\text{ownership share} \\times \\text{total pool value}
LP share value=ownership share×total pool valueDAMM v1 pools route token balances through Dynamic Vaults. The pool converts its vault LP balance into underlying tokens with the vault LP supply for that vault’s version: `vault.total_lp_supply` when `version` is `1`, and the vault LP mint supply when `version` is `0`.

## Virtual price

Virtual price is a useful way to understand whether a pool share is becoming more valuable over time.virtual price=Dpool.lp\_mint\_supply\\text{virtual price} = \\frac{D}{\\text{pool.lp\\\_mint\\\_supply}}
virtual price=pool.lp\_mint\_supplyD​`D` is the curve invariant computed from the pool’s vault-backed token amounts. For constant-product pools, DAMM v1 uses `sqrt(x * y)`. For stable pools, it uses the StableSwap invariant.Virtual price can rise when:

- Swaps generate fees that remain in the pool.
- Eligible vault assets earn yield.
- Rewards or yield increase the underlying value backing pool shares.

For LPs, virtual price is the bridge between pool activity and share value.

## Trading fees

DAMM v1 charges trading fees on swaps. A simplified fee calculation is:trading fee=input amount×trade fee numeratortrade fee denominator\\text{trading fee} = \\text{input amount} \\times \\frac{\\text{trade fee numerator}}{\\text{trade fee denominator}}
trading fee=input amount×trade fee denominatortrade fee numerator​DAMM v1 also supports protocol fees:protocol fee=trading fee×protocol fee numeratorprotocol fee denominator\\text{protocol fee} = \\text{trading fee} \\times \\frac{\\text{protocol fee numerator}}{\\text{protocol fee denominator}}
protocol fee=trading fee×protocol fee denominatorprotocol fee numerator​The protocol fee is computed from the total trading fee. The remaining fee value benefits LPs because it stays with the pool and increases the value backing LP tokens.

DAMM v1’s fee math has a minimum-fee behavior for non-zero trades when the calculated fee would otherwise round down to zero. This prevents tiny trades from bypassing fees entirely.

## Base APY from virtual price

DAMM v1 APY can be estimated from virtual price growth over a time window:base APY=((Virtual Price2Virtual Price1)1 yeartimeframe−1)×100\\text{base APY} = \\left(\\left(\\frac{\\text{Virtual Price}\_{2}}{\\text{Virtual Price}\_{1}}\\right)^{\\frac{\\text{1 year}}{\\text{timeframe}}} - 1\\right) \\times 100
base APY=((Virtual Price1​Virtual Price2​​)timeframe1 year​−1)×100Where:

- `Virtual Price 1` is the earlier virtual price.
- `Virtual Price 2` is the later virtual price.
- `timeframe` is the time between the two measurements.

This base APY can include the effect of trading fees and eligible vault yield because both can increase the value backing each LP token.

## 365-day fee over TVL

A simple fee efficiency metric annualizes recent swap fees against pool liquidity:365d fee / TVL=24h fees×365pool TVL\\text{365d fee / TVL} = \\frac{\\text{24h fees} \\times 365}{\\text{pool TVL}}
365d fee / TVL=pool TVL24h fees×365​This helps LPs compare how much fee activity a pool is generating relative to the amount of liquidity supplied.

## External farm rewards

External DAMM v1 farms distribute reward tokens to staked LP tokens over time. Farming is a separate reward layer around the AMM LP token, not core swap logic inside the AMM program. A simplified reward rate is:reward rate=funded reward amountreward duration\\text{reward rate} = \\frac{\\text{funded reward amount}}{\\text{reward duration}}
reward rate=reward durationfunded reward amount​Reward per staked LP token grows as time passes:reward per token=previous reward per token+elapsed time×reward ratetotal staked LP tokens\\text{reward per token} = \\text{previous reward per token} + \\frac{\\text{elapsed time} \\times \\text{reward rate}}{\\text{total staked LP tokens}}
reward per token=previous reward per token+total staked LP tokenselapsed time×reward rate​A user’s pending reward is based on their staked balance:user reward=staked LP tokens×reward per token since last update\\text{user reward} = \\text{staked LP tokens} \\times \\text{reward per token since last update}
user reward=staked LP tokens×reward per token since last updateDAMM v1 farm integrations have historically supported up to two reward tokens. Check the farm program and campaign configuration for exact reward-accounting behavior.

## LM APR

Liquidity mining APR estimates the annualized value of farm emissions relative to farm TVL:LM APR=((1+farm reward per dayfarm TVL)365−1)×100\\text{LM APR} = \\left(\\left(1 + \\frac{\\text{farm reward per day}}{\\text{farm TVL}}\\right)^{365} - 1\\right) \\times 100
LM APR=((1+farm TVLfarm reward per day​)365−1)×100Where:

- `farm reward per day` is the daily token emission value in USD.
- `farm TVL` is the value of LP tokens staked in the farm.
- `pool TVL` is the value of all token A and token B liquidity in the pool.

Was this page helpful?

YesNo

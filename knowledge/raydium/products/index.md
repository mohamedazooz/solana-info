---
source: https://docs.raydium.io/products
markdown_source: https://docs.raydium.io/products/index.md
title: "Products"
section: products
nav: "Products / Products"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «Products»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. من عناوينها: Product comparison، Product references.
# Products

> Quick comparison of Raydium product surfaces and when to use each one.

Raydium is a set of product surfaces built around independent Solana programs and integrations. Start here to choose the right product, then use the product pages for accounts, math, instructions, fees, and code examples.

## Product comparison

| Product | Market type | Token-2022 | OpenBook dependency | When to use |
| - | - | - | - | - |
| **AMM v4** | Constant-product (xy=k) | No | Inert (originally yes; OpenBook integration deactivated) | Existing pools and integrations that depend on the v4 market layout. New pools default to CPMM. |
| **CPMM** | Constant-product (xy=k) | Yes | No | New constant-product pools. Supports transfer-fee tokens. Lower gas than v4. |
| **CLMM** | Concentrated liquidity (sqrt price, ticks) | Yes | No | Stable pairs, tight-range market making, capital-efficient LP positions. |
| **Farm / Staking** | Reward distribution | Partial | No | Incentivizing LP positions or single-asset staking. |
| **Perps** | Perpetual futures | N/A | No | Leveraged trading through Raydium Perps, powered by Orderly Network. |
| **Stable AMM** | Stablecoin-correlated AMM | No | Inert AMM v4-style wiring | Existing stable pools and integrations; not the default for new pools. |
| **AMM Routing** | Multi-pool routing | Depends on routed pool | Depends on routed pool | Composing multiple Raydium AMM pools in one route. |

LaunchLab has its own `Launch tools` tab because token launches need a dedicated user and builder flow.

## Product references

> [card] [AMM v4](https://docs.raydium.io/products/amm-v4.md)
>
> The original Raydium constant-product AMM. Originally hybrid against OpenBook; that integration has been deactivated, so it operates today as a pure AMM.

> [card] [CPMM (Standard AMM)](https://docs.raydium.io/products/cpmm.md)
>
> Pure constant-product AMM, no orderbook. Supports Token-2022 transfer fees. Recommended for new constant-product pools.

> [card] [CLMM](https://docs.raydium.io/products/clmm.md)
>
> Concentrated-liquidity AMM. Liquidity is provided into price ranges; positions earn fees only when price is in range.

> [card] [Farm / Staking](https://docs.raydium.io/products/farm-staking.md)
>
> Reward distribution program for LP tokens and single-asset staking. Supports multiple reward mints and custom schedules.

> [card] [Perps](https://docs.raydium.io/products/perps.md)
>
> Perpetual futures: leverage, order types, collateral, funding, and API integration notes.

> [card] [Stable AMM](https://docs.raydium.io/products/stable.md)
>
> Stablecoin-correlated pools and legacy Stable AMM account/instruction references.

> [card] [AMM Routing](https://docs.raydium.io/products/routing.md)
>
> Multi-pool routing account, math, instruction, fee, and code references.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

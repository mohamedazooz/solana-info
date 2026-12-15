---
source: https://docs.raydium.io/products/cpmm
markdown_source: https://docs.raydium.io/products/cpmm/index.md
title: "CPMM (Standard AMM)"
section: products
nav: "Products / Products / CPMM"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «CPMM (Standard AMM)»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. الصفحة تتناول Token-2022 إلى جانب سلوك المنتج. من عناوينها: What it is، Chapter contents، When to read this.

# CPMM (Standard AMM)

> Pure constant-product AMM. No OpenBook dependency. Token-2022 compatible. The recommended program for new constant-product pools.

## What it is

CPMM is Raydium's standard constant-product AMM. It is the successor to AMM v4 and has no OpenBook dependency, lower gas, first-class Token-2022 support (including transfer-fee tokens), and a cleaner account layout.

**Program ID:** see [reference/program-addresses](https://docs.raydium.io/reference/program-addresses.md).

**Token-2022:** supported, including transfer-fee, permanent delegate, and default-account-state extensions. See [algorithms/token-2022-transfer-fees](https://docs.raydium.io/algorithms/token-2022-transfer-fees.md) for how transfer fees affect swap math.

## Chapter contents

> [card] [Overview](https://docs.raydium.io/products/cpmm/overview.md)
>
> What CPMM is, why it was built, and how it differs from AMM v4.

> [card] [Accounts](https://docs.raydium.io/products/cpmm/accounts.md)
>
> PoolState, AmmConfig, LP mint, token vaults, observation (oracle) account. Seeds, field layouts.

> [card] [Math](https://docs.raydium.io/products/cpmm/math.md)
>
> xy=k invariant, SwapBaseIn vs. SwapBaseOut math, oracle observation update rule, transfer-fee adjustment.

> [card] [Instructions](https://docs.raydium.io/products/cpmm/instructions.md)
>
> Initialize, Deposit, Withdraw, SwapBaseInput, SwapBaseOutput, CollectFundFee, CollectProtocolFee, UpdatePoolStatus.

> [card] [Fees](https://docs.raydium.io/products/cpmm/fees.md)
>
> LP fee, protocol fee, fund fee, creator fee; how fees are collected and withdrawn.

> [card] [Code demos](https://docs.raydium.io/products/cpmm/code-demos.md)
>
> Create pool, deposit, withdraw, swap — in TypeScript (raydium-sdk-v2) and Rust CPI.

## When to read this

* You are creating a new constant-product pool.
* You need an AMM that supports Token-2022 tokens.
* You are routing and want to include CPMM liquidity.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

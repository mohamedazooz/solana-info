---
source: https://docs.raydium.io/integration-guides
markdown_source: https://docs.raydium.io/integration-guides/index.md
title: "Integration Guides"
section: developer-guide
nav: "Developer Guide / Integration guides"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «Integration Guides»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. من عناوينها: Who this chapter is for، Chapter contents، Writing brief.

# Integration Guides

> Recipes for common integration scenarios: aggregators, wallets, program-to-program CPI, routing, and performance tuning.

## Who this chapter is for

Teams building *on top of* Raydium — aggregators, wallets, custom trading programs, bots. If you are a Raydium end user, go to [User Flows](https://docs.raydium.io/user-flows.md) instead.

## Chapter contents

> [card] [Aggregator integration](https://docs.raydium.io/integration-guides/aggregator.md)
>
> How aggregators fetch Raydium pool state, quote swaps, and construct cross-DEX routes.

> [card] [Wallet integration](https://docs.raydium.io/integration-guides/wallet-integration.md)
>
> What a wallet needs to display Raydium positions, farms, and transaction simulations correctly.

> [card] [CPI from a custom program](https://docs.raydium.io/integration-guides/cpi-integration.md)
>
> Invoking Raydium programs from your own Solana program — account lists, signer seeds, error propagation, common mistakes.

> [card] [Routing and MEV](https://docs.raydium.io/integration-guides/routing-and-mev.md)
>
> Split routing across AMM/CLMM, Jito bundles, sandwich-resistance patterns, MEV-share considerations.

> [card] [Priority fees and compute budget](https://docs.raydium.io/integration-guides/priority-fee-tuning.md)
>
> How to size compute-unit requests and priority fees for each Raydium instruction; tuning under mainnet congestion.

## Writing brief

* Every guide starts with "this is the problem" (e.g., "my swap transactions fail under load") and ends with a validated recipe.
* Include benchmarks where meaningful (e.g., typical CU usage for a CPMM swap vs. a CLMM swap).
* Link into SDK & API for the underlying primitives; don't redefine them.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

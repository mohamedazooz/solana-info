---
source: https://docs.raydium.io/products/farm-staking
markdown_source: https://docs.raydium.io/products/farm-staking/index.md
title: "Farm / Staking"
section: products
nav: "Products / Products / Farm / Staking"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «Farm / Staking»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. من عناوينها: What it is، Chapter contents، When to read this.

# Farm / Staking

> Reward distribution program for LP tokens and single-asset staking.

## What it is

The Farm / Staking program distributes reward tokens to accounts that stake an input token (typically an LP token from AMM v4 / CPMM / CLMM, but also supports single-asset staking). Each farm can emit up to multiple reward mints on independent schedules.

**Program ID:** see [reference/program-addresses](https://docs.raydium.io/reference/program-addresses.md). Multiple farm versions are in production (v3, v5, v6) and differ in reward slots and admin primitives — the [versions-and-migration](https://docs.raydium.io/protocol-overview/versions-and-migration.md) page documents which to use for which deployments.

## Chapter contents

> [card] [Overview](https://docs.raydium.io/products/farm-staking/overview.md)
>
> Conceptual model: stake accounts, per-second emission rate, reward-per-stake accounting.

> [card] [Accounts](https://docs.raydium.io/products/farm-staking/accounts.md)
>
> Farm, UserStake (ledger), reward vaults, admin PDAs. Seeds and field layouts per farm version.

> [card] [Instructions](https://docs.raydium.io/products/farm-staking/instructions.md)
>
> CreateFarm, Deposit, Withdraw, Harvest, AddReward, SetRewards, RestartRewards, WithdrawReward.

> [card] [Code demos](https://docs.raydium.io/products/farm-staking/code-demos.md)
>
> Create a farm, stake LP tokens, harvest, and top up reward vaults.

## When to read this

* You are setting up incentives for your project's LP.
* You are building a staking UI or aggregator that displays farm APRs.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

---
source: https://docs.raydium.io/products/launchlab
markdown_source: https://docs.raydium.io/products/launchlab/index.md
title: "LaunchLab"
section: launch-tools
nav: "Launch tools / LaunchLab"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «LaunchLab»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. الموضوع منحنى ترابط قبل التخرج، ثم انتقال السيولة إلى مجمع. من عناوينها: What it is، Chapter contents، When to read this.

# LaunchLab

> Bonding-curve token-launch venue that graduates into a Raydium AMM pool once funding targets are met.

## What it is

LaunchLab is Raydium's token-launch program. A project deploys a token against a bonding curve; buyers trade against the curve until a funding threshold is reached, at which point the remaining curve supply and collected quote tokens are migrated into a Raydium AMM pool (CPMM or CLMM) and trading continues there.

**Program ID:** see [reference/program-addresses](https://docs.raydium.io/reference/program-addresses.md).

## Chapter contents

> [card] [Overview](https://docs.raydium.io/products/launchlab/overview.md)
>
> Lifecycle of a launch: pre-graduation trading, graduation trigger, post-graduation AMM pool.

> [card] [Bonding curve](https://docs.raydium.io/products/launchlab/bonding-curve.md)
>
> The curve formula(s) supported by LaunchLab, worked price examples, and how the graduation threshold is computed.

> [card] [Accounts](https://docs.raydium.io/products/launchlab/accounts.md)
>
> LaunchConfig, LaunchState, vaults, authority PDAs; account states through the launch lifecycle.

> [card] [Instructions](https://docs.raydium.io/products/launchlab/instructions.md)
>
> Initialize, Buy, Sell, Graduate, CollectFees, SetParams. Includes migration-to-pool instruction.

> [card] [Code demos](https://docs.raydium.io/products/launchlab/code-demos.md)
>
> End-to-end: deploy a launch, buy/sell, trigger graduation, verify resulting pool.

> [card] [Platforms](https://docs.raydium.io/products/launchlab/platforms.md)
>
> Third-party Platform PDAs — how external teams run their own branded launch environment on top of LaunchLab.

> [card] [Creator fees](https://docs.raydium.io/products/launchlab/creator-fees.md)
>
> Pre-migration vault, post-migration Fee Key NFT, the 0.1% token-share referral, and how splits are configured per platform.

## When to read this

* You are launching a new token on Raydium.
* You are building a launch-tracking UI or aggregator.
* You need to understand price formation pre-graduation vs. post-graduation.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

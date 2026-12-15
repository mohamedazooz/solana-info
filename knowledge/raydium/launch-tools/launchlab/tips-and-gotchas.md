---
source: https://docs.raydium.io/products/launchlab/tips-and-gotchas
markdown_source: https://docs.raydium.io/products/launchlab/tips-and-gotchas/index.md
title: "Tips & Gotchas"
section: launch-tools
nav: "Launch tools / Tips & Gotchas"
collected: 2026-12-15
---

> **ملخص:** هذه الصفحة «Tips & Gotchas». ثم تتناول العناوين: Related pages. الصفحة تقول إنها شرح آلية وليست نصيحة مالية أو قانونية.

# Tips & Gotchas

> Operational notes for LaunchLab platforms: fee lifecycle, LP distribution, CPMM fee configs, creator fees, and fee redistribution.

Use these pages when you are configuring a LaunchLab platform or debugging post-migration economics. They focus on settings that materially affect token creators, platform operators, and Fee Key NFT holders.

> [!WARNING]
>
> These pages describe protocol and SDK mechanics only. They are not financial, legal, tax, or investment advice. Review platform settings before signing because fee routing, LP distribution, and creator-fee custody can materially affect user expectations.

> [card] [LaunchLab & CPMM fee reference](https://docs.raydium.io/products/launchlab/tips-and-gotchas/launchlab-cpmm-fee-reference.md)
>
> End-to-end fee lifecycle from bonding curve trading through CPMM migration.

> [card] [LP fee distribution](https://docs.raydium.io/products/launchlab/tips-and-gotchas/lp-fee-distribution.md)
>
> How `migrateCpLockNftScale` splits migrated LP tokens across platform, creator, and burn shares.

> [card] [CPMM fees](https://docs.raydium.io/products/cpmm/fees.md)
>
> How CPMM `AmmConfig` accounts define trade, protocol, fund, creator, and creation fees.

> [card] [Redistribute creator fees](https://docs.raydium.io/products/launchlab/tips-and-gotchas/redistribute-creator-fees.md)
>
> How platforms can redirect CPMM creator fees to a platform wallet or PDA.

## Related pages

* [Platform config](https://docs.raydium.io/products/launchlab/platform-config.md) — field-level platform configuration reference.
* [Creator fees](https://docs.raydium.io/products/launchlab/creator-fees.md) — technical creator-fee reference.
* [Burn & Earn](https://docs.raydium.io/user-flows/burn-and-earn.md) — user-facing permanent liquidity lock explanation.
* [How creator fees work](https://docs.raydium.io/user-flows/how-creator-fees-work.md) — creator-facing explanation of fee rights and Fee Key NFTs.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

---
source: https://docs.raydium.io/user-flows/launchlab-platforms
markdown_source: https://docs.raydium.io/user-flows/launchlab-platforms.md
title: "LaunchLab platforms"
section: user-guide
nav: "User Guide / For Token Creators"
collected: 2026-12-15
---

> **ملخص:** هذه الصفحة «LaunchLab platforms». ثم تتناول العناوين: What a platform can control، What creators should check، What traders should check، Pointers.

# LaunchLab platforms

> How third-party platform configurations shape LaunchLab launches, fees, branding, and post-migration settings.

> [!NOTE]
>
> A LaunchLab platform is an on-chain configuration used by a launch surface or community. Platform settings can affect fees, branding, creator-fee support, and post-migration pool behavior.

LaunchLab supports third-party launch environments through Platform PDAs. A platform can offer its own branded token launch experience while using LaunchLab program infrastructure and Raydium pool migration.

## What a platform can control

| Setting | Why it matters |
| - | - |
| Creator fees | Sets the bonding-curve creator fee and can select the CPMM creator-of-record. |
| Platform fees | Sets where platform-level fee revenue is sent. |
| Branding metadata | Gives the platform a name, description, and logo that can be displayed in app surfaces. |
| Launch grouping | Lets the UI show tokens launched under the same platform. |
| Post-migration pool settings | Can define CPMM fee configuration when the platform migrates launches to CPMM. |
| LP distribution | Sets the burned share and the platform-owned locked-LP share. The retained creator scale is combined into the platform share. |
| Global config allowlist | Can restrict launches to `GlobalConfig` accounts explicitly allowed by the platform admin. |

## What creators should check

Before launching under any platform, confirm:

* Which wallet receives platform fees.
* Whether creator fees are enabled.
* Which CPMM fee config and creator-of-record the platform uses after graduation.
* How LP tokens are split after graduation.
* Whether a platform Fee Key NFT will be minted.
* Whether the platform has its own terms, policies, or eligibility rules.

> [!WARNING]
>
> Platform settings can materially change creator economics and user expectations. Review them before signing the launch transaction. This page explains mechanics only and is not legal, financial, or investment advice.

## What traders should check

When buying a LaunchLab token, the platform can affect the fee path and post-migration liquidity handling. Before trading:

* Check the token's platform and launch settings.
* Confirm the CPMM fee tier if the UI displays it.
* Check whether LP is burned, locked, or assigned.
* Verify the token mint from the token page, not from social media text alone.

## Pointers

* [LaunchLab overview](https://docs.raydium.io/user-flows/launchlab-overview.md) — user-facing launch lifecycle.
* [Creating a LaunchLab token](https://docs.raydium.io/user-flows/creating-a-launchlab-token.md) — creator setup flow.
* [How creator fees work](https://docs.raydium.io/user-flows/how-creator-fees-work.md) — creator-fee paths versus platform Fee Key rights.
* [LaunchLab platform config](https://docs.raydium.io/products/launchlab/platform-config.md) — technical configuration reference.
* [LaunchLab platforms reference](https://docs.raydium.io/products/launchlab/platforms.md) — protocol-level platform details.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

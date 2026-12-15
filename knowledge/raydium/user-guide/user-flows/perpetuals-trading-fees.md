---
source: https://docs.raydium.io/user-flows/perpetuals-trading-fees
markdown_source: https://docs.raydium.io/user-flows/perpetuals-trading-fees.md
title: "Perpetuals trading fees"
section: user-guide
nav: "User Guide / For Traders / Perpetuals"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة رسوم بعنوان «Perpetuals trading fees». تشرح من يأخذ كل جزء من الرسم ومتى يُحصَّل، والنسب والمقامات في جداول الصفحة لا في هذا الملخص. تفاصيل التقسيم في المتن. الصفحة تفصل واجهة العقود الدائمة عن مجمعات Raydium، وتقول إن Orderly تشغّل دفتر الأوامر.

# Perpetuals trading fees

> Trading and withdrawal fees on Raydium Perps, including maker fees, taker tiers, and Orderly infrastructure fees.

> [!NOTE]
>
> Raydium Perps fees are separate from Raydium spot AMM fees. Perps trading fees are tied to the Orderly-powered venue.

## Trading fees

* **Maker orders:** 0 bps.
* **Taker orders:** volume-tiered.
* **Orderly infrastructure:** included in the taker fee. Orderly takes a 1 bps cut from taker volume.

## Withdrawal fee

Withdrawals have a flat fee charged by Orderly Network. The referenced Raydium page lists this as **1 USDC per withdrawal**.

## Taker fee tiers

Taker fees are based on trailing 30-day trading volume.

| Tier | 30-day volume | Taker fee |
| - | -: | -: |
| 1 | Below 500k USDC | 4.5 bps |
| 2 | At least 500k USDC | 4.0 bps |
| 3 | More than 2M USDC | 3.5 bps |
| 4 | More than 5M USDC | 3.0 bps |
| 5 | More than 25M USDC | 2.5 bps |
| 6 | More than 50M USDC | 2.25 bps |
| 7 | More than 80M USDC | 2.0 bps |

Check the live app before trading because venue parameters can change.

## User checks

Before placing a trade:

* Check whether your order is likely to be maker or taker.
* Confirm the fee estimate in the order preview.
* Account for withdrawal fees when moving funds out.
* Check whether higher volume changes your taker tier.

## Where to go next

* [`user-flows/perpetuals`](https://docs.raydium.io/user-flows/perpetuals) — start trading Raydium Perps.
* [`user-flows/perpetuals-order-types`](https://docs.raydium.io/user-flows/perpetuals-order-types) — order behavior.
* [`user-flows/perpetuals-multi-collateral-deposit`](https://docs.raydium.io/user-flows/perpetuals-multi-collateral-deposit) — deposits.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

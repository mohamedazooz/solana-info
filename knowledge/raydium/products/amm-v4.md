---
source: https://docs.raydium.io/products/amm-v4
markdown_source: https://docs.raydium.io/products/amm-v4/index.md
title: "AMM v4"
section: products
nav: "Products / Products / AMM v4"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «AMM v4»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. الصفحة تقول إن ربط OpenBook أُزيل من البرنامج، والمبادلة تمضي على منحنى المجمع فقط. من عناوينها: What it is، Chapter contents، When to read this.

# AMM v4

> Constant-product AMM. Originally a hybrid design that shared liquidity to OpenBook; the OpenBook dependency has since been removed from the program.

> [!WARNING]
>
> **AMM v4's OpenBook / Serum dependency has been removed (2026-07 program upgrade).** All swaps execute on the AMM-only path. The order-book CPIs and market-making instructions (`MonitorStep`, `MigrateToOpenBook`, `WithdrawSrm`, etc.) have been **removed from the program** and now revert if called. The v1 `SwapBaseIn` / `SwapBaseOut`, `Deposit`, and `Withdraw` instructions keep their old account layouts for backwards compatibility — the market accounts are still accepted positionally but are **no longer validated or used**. New integrations should use the `SwapBaseInV2` / `SwapBaseOutV2` entrypoints. See the [2026-07-22 changelog entry](https://docs.raydium.io/reference/changelog/2026-07-22-amm-v4-openbook-removal.md).

## What it is

AMM v4 is Raydium's first-generation pool. It maintains a constant-product invariant (xy=k). The pool was originally designed as a **hybrid AMM**: alongside the curve, it posted a Fibonacci-spaced grid of limit orders onto a bound OpenBook market so that pool liquidity was visible to orderbook takers. **That OpenBook integration has since been removed from the program** (see warning above); AMM v4 today is a pure constant-product AMM. On-chain `AmmInfo` accounts retain their `market` / `open_orders` reference fields for layout compatibility, but the program no longer reads or acts on them.

It is still the highest-liquidity product on Raydium for many legacy pairs but is **no longer recommended for new pools** — see [CPMM](https://docs.raydium.io/products/cpmm.md) for new deployments.

**Program ID:** see [reference/program-addresses](https://docs.raydium.io/reference/program-addresses.md).

**Token-2022:** not supported. AMM v4 pools only accept classic SPL tokens.

## Chapter contents

> [card] [Overview](https://docs.raydium.io/products/amm-v4/overview.md)
>
> Conceptual model: how AMM v4 couples a constant-product curve to an OpenBook market, and why the design exists.

> [card] [Accounts](https://docs.raydium.io/products/amm-v4/accounts.md)
>
> AmmInfo, TargetOrders, OpenOrders, LP mint, token vaults, market vault signer. Seeds, field layouts, invariants.

> [card] [Math](https://docs.raydium.io/products/amm-v4/math.md)
>
> xy=k invariant, price calculation. The reserve formula is now vault-only; the OpenBook limit-order grid math is retained as historical context.

> [card] [Instructions](https://docs.raydium.io/products/amm-v4/instructions.md)
>
> Initialize2, Deposit, Withdraw, SwapBaseIn / V2, SwapBaseOut / V2, SetParams, WithdrawPnl. (Order-book instructions such as MonitorStep are removed.)

> [card] [Fees](https://docs.raydium.io/products/amm-v4/fees.md)
>
> LP fee, protocol fee, trade fee split. Historical PnL handling for orderbook fills (retired).

> [card] [Code demos](https://docs.raydium.io/products/amm-v4/code-demos.md)
>
> TypeScript (raydium-sdk-v2) and Rust CPI examples for deposit, withdraw, and swap.

## When to read this

* You are auditing or integrating against existing AMM v4 pools.
* You are building a router that must support v4 liquidity.
* You are planning a migration from v4 to CPMM — see also [user-flows/migrate-amm-v4-to-cpmm](https://docs.raydium.io/user-flows/migrate-amm-v4-to-cpmm.md).

If you are creating a **new** pool, read [CPMM](https://docs.raydium.io/products/cpmm.md) instead.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

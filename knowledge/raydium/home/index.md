---
source: https://docs.raydium.io
markdown_source: https://docs.raydium.io/index.md
title: "Raydium Documentation"
section: home
nav: "Home / Home"
collected: 2026-12-15
---

> **ملخص:** هذه بوابة الوثائق لا شرح منتج. تجمع روابط الدليل وواجهة API وسجل التحديثات، وتذكر أن الموقع يغطي برامج AMM v4 وCPMM وCLMM وFarm وLaunchLab على Solana. الشرح يبدأ من قسم المقدمة.
# Raydium Documentation

> Reference and guides for Raydium's AMM v4, CPMM, CLMM, Farm, and LaunchLab programs on Solana.

[![Raydium Docs](https://mintcdn.com/raydium/YfhgQCAxRmaSYtrQ/images/logo/dark.png?fit=max\&auto=format\&n=YfhgQCAxRmaSYtrQ\&q=85\&s=c33ed41058720bb2dfc270e8caf62da2)](https://docs.raydium.io/index.md)

[Docs](https://docs.raydium.io/introduction.md)
[API](https://docs.raydium.io/sdk-api.md)
[Updates](https://docs.raydium.io/reference/changelog.md)
[Bug Bounty](https://immunefi.com/bug-bounty/raydium/information/)

⌕

⌘K

🌐EN⌄

[English](https://docs.raydium.io/index.md)
[简体中文](https://docs.raydium.io/zh.md)
[繁體中文](https://docs.raydium.io/zh-Hant.md)
[日本語](https://docs.raydium.io/ja.md)
[한국어](https://docs.raydium.io/ko.md)
[Русский](https://docs.raydium.io/ru.md)
[Español](https://docs.raydium.io/es.md)
[Deutsch](https://docs.raydium.io/de.md)
[Français](https://docs.raydium.io/fr.md)
[Português](https://docs.raydium.io/pt.md)
[Türkçe](https://docs.raydium.io/tr.md)
[Tiếng Việt](https://docs.raydium.io/vi.md)
[Bahasa Indonesia](https://docs.raydium.io/id.md)
[العربية](https://docs.raydium.io/ar.md)

[Launch App ↗](https://raydium.io)

Build, integrate, and trade\
on Raydium.
===========

The complete reference for AMM v4, CPMM, CLMM, Farm, LaunchLab, and Perps —\

on-chain accounts, math, instructions, fees, SDK, and runnable code.

⌕

⌘K

Try:
[Quick start](https://docs.raydium.io/quick-start.md)
[Create a CPMM pool](https://docs.raydium.io/user-flows/create-cpmm-pool.md)
[CLMM math](https://docs.raydium.io/algorithms/clmm-math.md)
[Aggregator integration](https://docs.raydium.io/integration-guides/aggregator.md)
[Token-2022 support](https://docs.raydium.io/reference/token-2022-support.md)

[Quick start (5 min) →](https://docs.raydium.io/quick-start.md)
[Browse all docs](https://docs.raydium.io/introduction.md)

Choose your track

## Three audiences. One source of truth.

[Developers
Build and integrate. Quick start, SDK, REST API, Anchor IDL, Rust CPI patterns, Python.
Open SDK & API →](https://docs.raydium.io/sdk-api.md)

[Researchers
Audit and analyze. Architecture, algorithms, account state machines, fee economics, risk surface.
Read protocol overview →](https://docs.raydium.io/protocol-overview.md)

[End users
Use Raydium safely. Wallet setup, your first swap, providing liquidity, claiming rewards.
Get started →](https://docs.raydium.io/getting-started.md)

Six on-chain programs

## Every program. Every instruction. Every account.

Each chapter follows the same template — overview, accounts, math, instructions, fees, runnable code.

AMM v4
Stewardship

Hybrid AMM with OpenBook integration. Deepest liquidity for many pairs.
Instructionsswap · deposit · withdraw
Read AMM v4 reference →

[Open](https://docs.raydium.io/products/amm-v4.md)

CPMM
Default

Standard constant-product. Token-2022 native. Recommended for new pools.
Instructionsinitialize · swap · deposit · withdraw
Read CPMM reference →

[Open](https://docs.raydium.io/products/cpmm.md)

CLMM
v1

Concentrated liquidity. Capital-efficient market making across price ranges.
InstructionsopenPosition · increaseLiquidity · swapV2
Read CLMM reference →

[Open](https://docs.raydium.io/products/clmm.md)

Farm / Staking
v6

Reward distribution. Up to 5 streams. Token-2022 staking on v6.
Instructionsdeposit · harvest · withdraw
Read Farm / Staking reference →

[Open](https://docs.raydium.io/products/farm-staking.md)

LaunchLab
New

Bonding-curve token launches. Configurable curves, creator fees, graduation.
Instructionsinitialize · buy · sell · graduate
Read LaunchLab reference →

[Open](https://docs.raydium.io/products/launchlab.md)

Perps
Beta

Perpetual futures via Orderly Network. REST + WebSocket + Ed25519 signing.
Instructionsdeposit · placeOrder · cancelOrder
Read Perps reference →

[Open](https://docs.raydium.io/products/perps.md)

Quick start

## Run a real swap in five minutes.

Install the SDK, fund a Devnet wallet, and execute a swap end-to-end. Then drill into the SDK & API chapter for the full builder reference.

[Open Quick Start →](https://docs.raydium.io/quick-start.md)
[View on GitHub](https://github.com/raydium-io/raydium-sdk-V2-demo)

quick-start.ts

<pre>
  `// SDK v0.2.64-alpha · mainnet · verified 2026-09 · abridgedimport { Raydium, TxVersion, Router } from "@raydium-io/raydium-sdk-v2";import { Connection, Keypair } from "@solana/web3.js"; const connection = new Connection(process.env.RPC_URL!);const owner = Keypair.fromSecretKey(/* ... */); const raydium = await Raydium.load({ connection, owner }); // best route across AMM v4 / Stable / CLMM / CPMM poolsconst [best] = raydium.tradeV2.getAllRouteComputeAmountOut(routeArgs); const { execute } = await raydium.tradeV2.swap({  swapInfo:     best,  routeProgram: Router,  ownerInfo:    { associatedOnly: true, checkCreateATAOwner: true },  txVersion:    TxVersion.V0,}); const { txIds } = await execute({ sequentially: true });console.log("signature:", txIds[0]);`
</pre>

Built for coding agents

## MCP server · llms.txt · per-page copy menu

Wire Raydium docs into Claude Code, Cursor, Windsurf, ChatGPT, or your own RAG pipeline. Every page exposes a copy menu and a stable JSON-LD slug.

[Claude](https://docs.raydium.io/sdk-api/ai-integration.md)
[Cursor](https://docs.raydium.io/sdk-api/ai-integration.md)
[Windsurf](https://docs.raydium.io/sdk-api/ai-integration.md)
[ChatGPT](https://docs.raydium.io/sdk-api/ai-integration.md)
[MCP](https://docs.raydium.io/sdk-api/ai-integration.md)

Open source

## Community-maintained. PRs welcome.

Spotted a stale code sample, a wrong program ID, or a confusing explanation? Open an issue or send a PR. Translators welcome — Chinese skeleton is in place.

### [Issues](https://github.com/raydium-io/raydium-docs-v1/issues/new)

Report stale samples, wrong IDs, broken links.

### [Pull requests](https://github.com/raydium-io/raydium-docs-v1/compare)

Fix prose, add examples, contribute new pages.

### [Translations](https://github.com/raydium-io/raydium-docs-v1/blob/main/CONTRIBUTING.md#translations)

Help build the Chinese (and future) tree.

### [Bug bounty](https://immunefi.com/bug-bounty/raydium/information/)

Protocol issues go through Immunefi, not here.

[![Raydium Docs](https://mintcdn.com/raydium/YfhgQCAxRmaSYtrQ/images/logo/dark.png?fit=max\&auto=format\&n=YfhgQCAxRmaSYtrQ\&q=85\&s=c33ed41058720bb2dfc270e8caf62da2)](https://docs.raydium.io/index.md)

Open-source documentation for Raydium's on-chain programs on Solana. MIT licensed.

[GitHub](https://github.com/raydium-io)
[X](https://x.com/Raydium)
[Discord](https://discord.gg/raydium)

Products
[AMM v4](https://docs.raydium.io/products/amm-v4.md)
[CPMM](https://docs.raydium.io/products/cpmm.md)
[CLMM](https://docs.raydium.io/products/clmm.md)
[Farm / Staking](https://docs.raydium.io/products/farm-staking.md)
[LaunchLab](https://docs.raydium.io/products/launchlab.md)
[Perps](https://docs.raydium.io/products/perps.md)

Build
[Quick start](https://docs.raydium.io/quick-start.md)
[TypeScript SDK](https://docs.raydium.io/sdk-api/typescript-sdk.md)
[REST API](https://docs.raydium.io/sdk-api/rest-api.md)
[Anchor IDL](https://docs.raydium.io/sdk-api/anchor-idl.md)
[Rust CPI](https://docs.raydium.io/sdk-api/rust-cpi.md)
[Python](https://docs.raydium.io/sdk-api/python-integration.md)

Reference
[Program addresses](https://docs.raydium.io/reference/program-addresses.md)
[Error codes](https://docs.raydium.io/reference/error-codes.md)
[Fee comparison](https://docs.raydium.io/reference/fee-comparison.md)
[Token-2022 support](https://docs.raydium.io/reference/token-2022-support.md)
[Glossary](https://docs.raydium.io/reference/glossary.md)
[Changelog](https://docs.raydium.io/reference/changelog.md)

Resources
[Architecture](https://github.com/raydium-io/raydium-docs-v1/blob/main/ARCHITECTURE.mdx)
[Contributing](https://github.com/raydium-io/raydium-docs-v1/blob/main/CONTRIBUTING.md)
[Brand kit](https://docs.raydium.io/resources/brand-kit.md)
[Bug bounty](https://immunefi.com/bug-bounty/raydium/information/)
[License](https://docs.raydium.io/resources/license.md)
[Discord](https://discord.gg/raydium)

[Products›](https://docs.raydium.io/products.md)
[Build›](https://docs.raydium.io/sdk-api.md)
[Reference›](https://docs.raydium.io/reference.md)
[Resources›](https://docs.raydium.io/resources.md)
[🌐 English›](https://docs.raydium.io/index.md)
[🌐 简体中文›](https://docs.raydium.io/zh.md)
[🌐 繁體中文›](https://docs.raydium.io/zh-Hant.md)
[🌐 日本語›](https://docs.raydium.io/ja.md)
[🌐 한국어›](https://docs.raydium.io/ko.md)
[🌐 Русский›](https://docs.raydium.io/ru.md)
[🌐 Español›](https://docs.raydium.io/es.md)
[🌐 Deutsch›](https://docs.raydium.io/de.md)
[🌐 Français›](https://docs.raydium.io/fr.md)
[🌐 Português›](https://docs.raydium.io/pt.md)
[🌐 Türkçe›](https://docs.raydium.io/tr.md)
[🌐 Tiếng Việt›](https://docs.raydium.io/vi.md)
[🌐 Bahasa Indonesia›](https://docs.raydium.io/id.md)
[🌐 العربية›](https://docs.raydium.io/ar.md)

© 2026 Raydium Docs contributors · MIT License


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

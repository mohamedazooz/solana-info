---
source: https://docs.raydium.io/protocol-overview
markdown_source: https://docs.raydium.io/protocol-overview/index.md
title: "Protocol Overview"
section: protocol-overview
nav: "Overview / Protocol Overview"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «Protocol Overview»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. من عناوينها: Who this chapter is for، Chapter contents، Writing brief.
# Protocol Overview

> The end-to-end architecture of Raydium across all four product lines, the infrastructure they share, and how versions have evolved.

## Who this chapter is for

Developers, researchers, and operators who want the 30,000-foot view before diving into a specific product. If you already know which product you need, skip to `/products`.

## Chapter contents

> [card] [Architecture](https://docs.raydium.io/protocol-overview/architecture.md)
>
> A single diagram showing all four programs (AMM v4, CPMM, CLMM, Farm/LaunchLab), their on-chain state, off-chain infrastructure (API, SDK, indexers), and the user/aggregator entry points.

> [card] [Shared infrastructure](https://docs.raydium.io/protocol-overview/shared-infrastructure.md)
>
> Cross-program primitives: authority PDAs, admin/config accounts, fee collection, oracle usage, the REST API surface that fronts all products.

> [card] [Versions and migration](https://docs.raydium.io/protocol-overview/versions-and-migration.md)
>
> Release history per product, deprecations, and the recommended migration paths (notably AMM v4 → CPMM, Farm v3/v5/v6).

## Writing brief

* `architecture.mdx` should have ONE canonical diagram that every other chapter can reuse. Commit the source (Mermaid or draw\.io) alongside the SVG.
* `shared-infrastructure.mdx` is where repeated patterns (e.g., the protocol/fund-fee collection pattern) are *defined once*. Product pages link here.
* `versions-and-migration.mdx` is the chapter to check when something is deprecated — link to it from every page that uses a deprecated primitive.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

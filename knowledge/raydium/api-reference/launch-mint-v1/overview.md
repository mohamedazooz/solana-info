---
source: https://docs.raydium.io/api-reference/launch-mint-v1/overview
markdown_source: https://docs.raydium.io/api-reference/launch-mint-v1/overview.md
title: "LaunchLab Mint API"
section: api-reference
nav: "Api Reference / Overview / LaunchLab APIs"
collected: 2026-12-15
---

> **ملخص:** هذه الصفحة «LaunchLab Mint API». ثم تتناول العناوين: API Endpoints، Authentication، Use Cases، Related Resources.

# LaunchLab Mint API

> Search, leaderboards, per-mint metadata, vesting queries, and mint-creation flows for LaunchLab tokens.

The Mint API provides comprehensive access to LaunchLab token creation, discovery, and management. Query mints by name, symbol, or creator, retrieve leaderboards, and submit new mint creation requests.

## API Endpoints

**Mainnet:** [https://launch-mint-v1.raydium.io](https://launch-mint-v1.raydium.io)\
**Devnet:** [https://launch-mint-v1-devnet.raydium.io](https://launch-mint-v1-devnet.raydium.io)

## Authentication

Read operations require no authentication. Write operations (mint creation) require a `ray-token` header issued by the Auth API after wallet signature verification.

[Auth API Documentation](https://docs.raydium.io/api-reference/launch-auth-v1/overview.md)

## Use Cases

* **Search and discover** tokens by name or symbol
* **View leaderboards** (top mints by market cap, latest, hottest)
* **Retrieve user statistics** (creation and trading volume over time)
* **Query vesting schedules** for token unlock information
* **Submit mint creation** requests with metadata and images
* **Track referrer rewards** from platform referral programs

## Related Resources

[LaunchLab Platform Overview](https://docs.raydium.io/products/launchlab.md)\
[Forum API](https://docs.raydium.io/api-reference/launch-forum-v1/overview.md)\
[History API](https://docs.raydium.io/api-reference/launch-history-v1/overview.md)


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.

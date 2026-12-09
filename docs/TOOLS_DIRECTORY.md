# Tools and research directory

This directory answers “where should I look?” It is a curated starting map, not a claim that every provider is active, free, complete, or authoritative. Confirm current product status, terms, API limits, and data coverage before relying on a provider.

## Protocol and developer research

| Tool/source | Use it for | Important checks |
|---|---|---|
| [Solana Docs](https://solana.com/docs) | protocol concepts, accounts, transactions, programs and developer workflows | match the docs to the deployed client/version |
| [Solana Developers](https://solana.com/developers) | learning paths, tools, examples and ecosystem discovery | check repository activity and version compatibility |
| [Agave](https://github.com/anza-xyz/agave) | validator client implementation and releases | inspect release tags, changelog and migration notes |
| [Solana Improvement Documents](https://github.com/solana-foundation/solana-improvement-documents) | proposal discussion and protocol change lifecycle | proposal status is not the same as activation |
| [Anchor](https://www.anchor-lang.com/) | program framework, IDL, tests and developer workflow | pin CLI, framework and dependency versions |
| [Jito](https://www.jito.wtf/) | block engine, bundles and MEV ecosystem | distinguish documented behavior from third-party claims |

## Network, transactions and on-chain data

| Tool/source | Use it for | Important checks |
|---|---|---|
| [Solana Explorer](https://explorer.solana.com/) | inspect addresses, transactions, blocks and programs | verify cluster and commitment |
| [Solana Status](https://status.solana.com/) | network/service incidents and availability | compare incident timeline with independent telemetry |
| [Helius](https://www.helius.dev/) | RPC, enhanced APIs and developer data workflows | plan limits, data semantics and retention |
| [QuickNode](https://www.quicknode.com/) | RPC and infrastructure services | compare supported methods, limits and region latency |
| [Triton](https://triton.one/) | Solana infrastructure and RPC services | verify service scope and data coverage |
| [Dune](https://dune.com/) | queryable blockchain analytics and dashboards | inspect query logic, labels and refresh time |
| [Flipside](https://flipsidecrypto.xyz/) | blockchain datasets and analytics workflows | inspect schema, coverage and transformation logic |
| [Artemis](https://artemis.xyz/) | ecosystem and chain metrics | verify metric definition and comparison methodology |

## DeFi and market research

| Tool/source | Use it for | Important checks |
|---|---|---|
| [DefiLlama](https://defillama.com/) | protocol and chain TVL, stablecoins and DeFi comparisons | TVL is methodology-dependent; inspect methodology and source coverage |
| [DexScreener](https://dexscreener.com/) | token/pool discovery and market snapshots | treat labels and market metrics as leads; verify pool and mint |
| [Birdeye](https://birdeye.so/) | token and market data | verify API coverage, latency, pricing and rate limits |
| [Jupiter](https://jup.ag/) | swap routing and aggregator ecosystem | distinguish quote estimates from confirmed execution |
| [Raydium](https://raydium.io/) | AMM and liquidity protocol information | verify pool program and current docs |
| [Orca](https://www.orca.so/) | concentrated liquidity and AMM research | check pool state, fee tier and price range |

## NFTs, gaming and ecosystem discovery

| Tool/source | Use it for | Important checks |
|---|---|---|
| [Magic Eden](https://magiceden.io/) | NFT marketplace discovery | verify collection identity and marketplace-specific metrics |
| [Tensor](https://www.tensor.trade/) | NFT market activity and trading interface | check collection verification and volume definitions |
| [Solana Foundation](https://solana.org/) | ecosystem initiatives, grants and official announcements | verify program terms and application windows |

## Security and incident research

- Start with the affected project's original advisory, source repository, audit and postmortem.
- Check GitHub security advisories and remediation commits where available.
- Compare multiple independent security researchers, but distinguish independent analysis from syndicated reports.
- For every incident, record affected program/version, timeline, confirmed impact, remediation, unresolved questions and source timestamps.
- Do not treat a security dashboard or social post as proof by itself.

## How to choose a tool

1. State the question and the data you need.
2. Prefer the primary source for protocol facts and project announcements.
3. Use an explorer or RPC for transaction/account-level verification.
4. Use analytics providers for discovery and aggregation, then inspect query definitions and raw data.
5. Use community sources for early leads, not final confirmation.
6. Record provider, query, filters, cluster, commitment, slot/time window, units and limitations.
7. Cross-check high-impact findings with independent evidence.

## Source status labels

- candidate: discovered, not yet reviewed.
- reviewed: identity, terms and quality inspected.
- active: approved for bounded collection.
- quarantined: suspicious, compromised, low quality or policy concern.
- retired: no longer monitored.

The current runtime's source registry remains authoritative. This human-readable directory is the map for users and researchers.

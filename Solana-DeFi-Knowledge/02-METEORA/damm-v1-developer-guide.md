# damm v1 developer guide

> Official source: https://docs.meteora.ag/developer-guides/damm-v1
> Retrieved: 2026-12-10
> Evidence: official documentation capture. Check current program deployment and pinned SDK before production use.

[Skip to main content](https://docs.meteora.ag/developer-guides/damm-v1#content-area)

# DAMM v1 Developer Guide

Copy pageCopy page

Learn how to build DAMM v1 integrations with the dynamic AMM program, TypeScript SDK, Rust quote helpers, CPI patterns, Data API, and release notes.

Copy pageCopy page

DAMM v1 is Meteora’s legacy dynamic AMM on Solana. It supports constant-product pools, stable pools, LST/depeg pools, Dynamic Vault yield routing, launch-pool activation, LP locks, and farm integrations. To learn the product model before integrating, read the DAMM v1 product docs.

[**Learn more about DAMM v1** \
\
Overview of DAMM v1 pool types, vault yield, locks, farms, fees, and legacy integration limits.](https://docs.meteora.ag/legacy-products/damm-v1/what-is-damm-v1)

[**DAMM v1 Formulas** \
\
Formulas for pool reserves, virtual price, LP share, swaps, deposits, withdrawals, fees, and vault accounting.](https://docs.meteora.ag/legacy-products/damm-v1/damm-v1-formulas)

## Integration

[**Program Accounts** \
\
Account model for pools, configs, locks, operators, vault relationships, PDA seeds, constants, and enums.](https://docs.meteora.ag/developer-guides/damm-v1/program/accounts)

[**Program Instructions** \
\
Instruction families for pool creation, swaps, liquidity, locks, configs, fees, activation, and operator flows.](https://docs.meteora.ag/developer-guides/damm-v1/program/instructions)

[**Program Events** \
\
Anchor events for pool creation, liquidity, swaps, configs, locks, fees, activation, and admin flows.](https://docs.meteora.ag/developer-guides/damm-v1/program/events)

[**Program Errors** \
\
Anchor custom error codes, messages, and common integration causes for DAMM v1 transactions.](https://docs.meteora.ag/developer-guides/damm-v1/program/errors)

[**TypeScript SDK** \
\
Official SDK for pool reads, quotes, swaps, deposits, withdrawals, pool creation, configs, and LP locks.](https://docs.meteora.ag/developer-guides/damm-v1/typescript-sdk/getting-started)

[**Rust Integration** \
\
Rust quote helpers, PDA helpers, account builders, CLI examples, and CPI planning notes.](https://docs.meteora.ag/developer-guides/damm-v1/rust-integration/library)

[**DAMM v1 APIs** \
\
Indexed read-only pool discovery, pool metrics, pool configs, fee configs, alpha vaults, and farm-backed pool data.](https://docs.meteora.ag/developer-guides/damm-v1/api-reference/overview)

## Program IDs

The `amm` program ID is the same on mainnet and devnet:

| Network | Program ID |
| --- | --- |
| Mainnet Beta | `Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB` |
| Devnet | `Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB` |

DAMM v1 pools route token inventory through Dynamic Vault:

| Program | ID |
| --- | --- |
| Dynamic Vault | `24Uqj9JCLxUeoC3hGfh5W3s9FM9uCHDS2SG3LYwBpyTi` |
| Farming | `FarmuwXPWXvefWUeqFAa5w6rifLkq5X6E8bimYvrhCB1` |

[**DAMM v1 SDK** \
\
Public TypeScript SDK, Rust quote crate, Rust common helpers, CLI, and examples.](https://github.com/MeteoraAg/damm-v1-sdk)

[**DAMM v1 IDL** \
\
Bundled Anchor IDL used by the TypeScript SDK.](https://github.com/MeteoraAg/damm-v1-sdk/blob/main/ts-client/src/amm/idl.ts)

[**Pool Fee Configs** \
\
Published config keys used by config-based DAMM v1 launch pools.](https://docs.meteora.ag/developer-guides/damm-v1/pool-fee-configs)

DAMM v1 is a legacy product. For new AMM launches, compare your requirements with DAMM v2 and DBC before choosing DAMM v1.

## Commands

| Task | Command |
| --- | --- |
| Build TypeScript SDK | `cd damm-v1-sdk/ts-client && pnpm install && pnpm run build` |
| Run TypeScript SDK tests | `cd damm-v1-sdk/ts-client && pnpm test` |
| Run Rust quote tests | `cd damm-v1-sdk && cargo t -p dynamic-amm-quote test_quote` |
| Build Rust CLI | `cd damm-v1-sdk && cargo build -p cli` |
| Build AMM program | `cd meteora-dynamic-amm && anchor build -p amm` |
| Run AMM program tests | `cd meteora-dynamic-amm && cargo test -p amm` |

Some SDK and program tests depend on local validator fixtures, deployed vault programs, or account snapshots. For production integrations, simulate transactions and test on devnet before submitting mainnet transactions.

## Stay Updated

[**DAMM v1 Changelog** \
\
Program, SDK, quote, API, lock, and compatibility changes for integration planning.](https://docs.meteora.ag/developer-guides/damm-v1/changelog)

[**DAMM v1 Farming Changelog** \
\
Farming program deprecation, staker exit, and farming SDK changes.](https://docs.meteora.ag/developer-guides/damm-v1/farming-sdk/changelog)

Was this page helpful?

YesNo

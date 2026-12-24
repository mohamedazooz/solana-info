# meteora dlmmpro guide source

> Source: https://docs.meteora.ag/developer-guides/dlmm-pro
> Retrieved: 2026-12-10
> Evidence: official upstream source/documentation capture. See version manifest for immutable refs.

[Skip to main content](https://docs.meteora.ag/developer-guides/dlmm-pro#content-area)

# DLMM Pro Developer Guide

Copy pageCopy page

Program IDs, packages, reference pages and commands for building on DLMM Pro with the TypeScript SDK or the Rust commons crate.

Copy pageCopy page

DLMM Pro is in beta and is subject to breaking changes. Check the [changelog](https://docs.meteora.ag/developer-guides/dlmm-pro/changelog) before upgrading the SDK.

DLMM Pro is Meteora’s tick-based concentrated liquidity AMM with on-chain limit orders. If you are new to it, start with the product pages; the integration pages assume you know how ticks, positions and limit orders work.

[**What is DLMM Pro?** \
\
Ticks, multi-range positions, limit orders, fees and launch controls.](https://docs.meteora.ag/core-products/dlmm-pro/what-is-dlmm-pro)

[**DLMM Pro Formulas** \
\
Prices, liquidity amounts, fee schedules, the fee split and rewards.](https://docs.meteora.ag/core-products/dlmm-pro/formulas)

## Integration

[**TypeScript SDK** \
\
Quote and swap, create pools, manage positions, limit orders and rewards.](https://docs.meteora.ag/developer-guides/dlmm-pro/typescript-sdk/getting-started)

[**Rust Integration** \
\
Account parsers and an exact-in quote that matches the program, for aggregators.](https://docs.meteora.ag/developer-guides/dlmm-pro/rust-integration/library)

[**Rust CPI** \
\
Call DLMM Pro from your own program: bindings, account order and remaining accounts.](https://docs.meteora.ag/developer-guides/dlmm-pro/rust-integration/cpi)

[**Pool Fee Configs** \
\
The 1,848 public static configs, how they are numbered and every config address.](https://docs.meteora.ag/developer-guides/dlmm-pro/pool-fee-configs)

[**Program Accounts** \
\
PDA seeds, account layouts and the dynamic tails of pools, tick arrays and positions.](https://docs.meteora.ag/developer-guides/dlmm-pro/program/accounts)

[**Program Instructions** \
\
Every instruction, its signers and the SDK builder that wraps it.](https://docs.meteora.ag/developer-guides/dlmm-pro/program/instructions)

[**Program Events** \
\
Event fields and how to decode them from transactions.](https://docs.meteora.ag/developer-guides/dlmm-pro/program/events)

[**Program Errors** \
\
Error codes, messages and the usual causes.](https://docs.meteora.ag/developer-guides/dlmm-pro/program/errors)

## Program IDs

The `dlmm_pro` program uses the same address on mainnet and devnet.

| Program | Address |
| --- | --- |
| DLMM Pro | `dPro1D5wiqnGMH8vMDG23jh35btTHoWdyqXjqkqxe8n` |
| Access registry (token badges) | `regUFehW9oycnaV2auYyfqyYjKG1W1uLNT7rtUeemQr` |

The pool authority PDA, which owns every pool’s reserves and signs transfers out of them, is `FSUXyUKbTJ4A5Ccz5M6Uo4J2myc3RsDKTPU9vZwyeXru`.

[**DLMM Pro SDK** \
\
TypeScript SDK, Rust commons crate and the full function reference.](https://github.com/MeteoraAg/dlmm-pro-sdk)

[**npm Package**\
\
`@meteora-ag/dlmm-pro-sdk` releases.](https://www.npmjs.com/package/@meteora-ag/dlmm-pro-sdk)

[**DLMM Pro IDL** \
\
The Anchor IDL for the deployed program, also exported by the SDK.](https://github.com/MeteoraAg/dlmm-pro-sdk/blob/main/src/idl/dlmm-pro/dlmm_pro.json)

[**Rust Commons Crate** \
\
`dlmm-pro-commons` source and README.](https://github.com/MeteoraAg/dlmm-pro-sdk/tree/main/commons)

## Commands

From a clone of `dlmm-pro-sdk`. Both test suites run against program binaries in LiteSVM, so no validator is needed.

| Task | Command |
| --- | --- |
| Install | `pnpm install` |
| Type check | `pnpm typecheck` |
| Run TypeScript tests | `pnpm test` |
| Build the package | `pnpm build` |
| Run Rust tests | `cargo test --workspace --locked` |
| Lint Rust | `cargo clippy --workspace --all-targets --locked -- -D warnings` |

The repository’s CI runs the TypeScript tests on an ARM runner, because LiteSVM’s x86\_64 SBF JIT can crash Node. If `pnpm test` crashes on an x86\_64 machine, run it on ARM.

## Stay Updated

[**DLMM Pro Changelog** \
\
Program, TypeScript SDK and Rust crate releases.](https://docs.meteora.ag/developer-guides/dlmm-pro/changelog)

Was this page helpful?

YesNo

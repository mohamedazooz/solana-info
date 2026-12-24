<!-- Source: https://docs.meteora.ag/developer-guides/dlmm/program/instructions
Retrieved: 2026-12-10T20:07:05.357Z
Classification: OFFICIAL_DOCUMENTATION; confirm version-sensitive details against current source code. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.meteora.ag/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#content-area)

Assistant

Responses are generated using AI and may contain mistakes.

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

Search...

Ctrl KAsk AssistantCtrl+I

- [App](https://app.meteora.ag/)
- [Blog](https://blog.meteora.ag/)
- [Support](https://discord.com/invite/meteora)

Search...

Navigation

Program

DLMM Program Instructions

[Get Started](https://docs.meteora.ag/get-started)
Developer Guides

[Invent](https://docs.meteora.ag/invent/actions) [Agents](https://docs.meteora.ag/agents/overview) [Protocol](https://docs.meteora.ag/protocol/protocol-revenues) [Resources](https://docs.meteora.ag/resources/audits/overview)

- [Overview](https://docs.meteora.ag/developer-guides/dlmm)
- [Changelog](https://docs.meteora.ag/developer-guides/dlmm/changelog)

### Program

- [Accounts](https://docs.meteora.ag/developer-guides/dlmm/program/accounts)
- [Instructions](https://docs.meteora.ag/developer-guides/dlmm/program/instructions)
- [Events](https://docs.meteora.ag/developer-guides/dlmm/program/events)
- [Errors](https://docs.meteora.ag/developer-guides/dlmm/program/errors)

### TypeScript SDK

- [Getting Started](https://docs.meteora.ag/developer-guides/dlmm/typescript-sdk/getting-started)
- [Examples](https://docs.meteora.ag/developer-guides/dlmm/typescript-sdk/examples)
- [Reference](https://docs.meteora.ag/developer-guides/dlmm/typescript-sdk/reference)

### Rust Integration

- [Library](https://docs.meteora.ag/developer-guides/dlmm/rust-integration/library)
- [CPI](https://docs.meteora.ag/developer-guides/dlmm/rust-integration/cpi)

### API Reference

- [Overview](https://docs.meteora.ag/developer-guides/dlmm/api-reference/overview)
- API Endpoints


## On this page

Back to top

- [Pool Creation](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#pool-creation)
- [Bin Arrays](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#bin-arrays)
- [Positions](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#positions)
- [Liquidity](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#liquidity)
- [Swaps](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#swaps)
- [Fees And Rewards](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#fees-and-rewards)
- [Limit Orders](https://docs.meteora.ag/developer-guides/dlmm/program/instructions#limit-orders)

Program

# DLMM Program Instructions

Copy pageCopy page

Explore DLMM lb\_clmm instructions for pool creation, swaps, liquidity, positions, rewards, operators, and limit orders.

Copy pageCopy page

The `lb_clmm` IDL exposes many instructions. Integrators can choose to either use the TypeScript SDK for transaction construction or build through CPI.

## [Navigate to header: Pool Creation](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#pool-creation) Pool Creation

| Instruction | Use |
| --- | --- |
| `initialize_lb_pair` | Legacy permissionless SPL Token pool creation. |
| `initialize_lb_pair2` | Current permissionless v2 pool creation with Token-2022 support and `PresetParameter2`. |
| `initialize_permission_lb_pair` | Operator-controlled pool creation for permissioned launches. |
| `initialize_customizable_permissionless_lb_pair` | Legacy customizable permissionless pool creation for SPL Token pools. |
| `initialize_customizable_permissionless_lb_pair2` | Current customizable permissionless pool creation with Token-2022 support. |

## [Navigate to header: Bin Arrays](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#bin-arrays) Bin Arrays

| Instruction | Use |
| --- | --- |
| `initialize_bin_array` | Creates a bin array and initializes bin prices. |
| `initialize_bin_array_bitmap_extension` | Creates the bitmap extension for far bin array indexes. |
| `close_bin_array` | Closes an empty bin array. |

`initialize_bin_array` is compute-heavy. If you construct it manually, add a compute budget instruction.

## [Navigate to header: Positions](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#positions) Positions

| Instruction | Use |
| --- | --- |
| `initialize_position` | Legacy position initialization. |
| `initialize_position2` | Current idempotent `PositionV2` initialization. |
| `initialize_position_pda` | Initializes a position PDA. |
| `initialize_position_by_operator` | Operator-driven position initialization. |
| `increase_position_length` / `increase_position_length2` | Expands a dynamic position. |
| `decrease_position_length` | Shrinks a dynamic position. |
| `update_position_operator` | Changes the operator authority. |
| `set_permissionless_operation_bits` | Enables selected permissionless position actions. |
| `close_position`, `close_position2`, `close_position_if_empty` | Close position accounts when eligible. |

## [Navigate to header: Liquidity](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#liquidity) Liquidity

| Instruction family | Use |
| --- | --- |
| `add_liquidity*` | Adds liquidity by explicit bin amounts, strategy, weights, or one-sided parameters. |
| `add_liquidity*2` | v2 liquidity flows with Token-2022 and dynamic-position support. |
| `remove_liquidity*` | Removes liquidity by bin amounts, range, or all liquidity. |
| `rebalance_liquidity` | Combines add, remove, claim, resize, and shrink behavior in one flow. |

## [Navigate to header: Swaps](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#swaps) Swaps

| Instruction | Use |
| --- | --- |
| `swap` | Legacy exact-in swap. |
| `swap2` | Current exact-in swap with Token-2022 account support. |
| `swap_exact_out` / `swap_exact_out2` | Exact-out swap flows. |
| `swap_with_price_impact` / `swap_with_price_impact2` | Swap with price-impact controls. |

## [Navigate to header: Fees And Rewards](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#fees-and-rewards) Fees And Rewards

| Instruction | Use |
| --- | --- |
| `claim_fee` / `claim_fee2` | Claims swap fees for a position. |
| `claim_reward` / `claim_reward2` | Claims one reward index for a position. |
| `initialize_reward` | Initializes a reward mint for liquidity mining pools. |
| `fund_reward` | Funds reward emissions. |
| `update_reward_duration` | Updates reward duration. |
| `update_reward_funder` | Updates reward funder. |
| `withdraw_ineligible_reward` | Withdraws undistributable rewards. |

## [Navigate to header: Limit Orders](https://docs.meteora.ag/developer-guides/dlmm/program/instructions\#limit-orders) Limit Orders

| Instruction | Use |
| --- | --- |
| `place_limit_order` | Places an order at one or more bins. |
| `cancel_limit_order` | Cancels an existing order. |
| `close_limit_order_if_empty` | Closes the account after all order bins are empty. |

Was this page helpful?

YesNo

[DLMM Program Accounts\
\
Previous](https://docs.meteora.ag/developer-guides/dlmm/program/accounts) [DLMM Program Events\
\
Next](https://docs.meteora.ag/developer-guides/dlmm/program/events)

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Meteora](https://app.meteora.ag/) [Terms of Service](https://docs.meteora.ag/resources/legal/terms-of-service)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=meteora)

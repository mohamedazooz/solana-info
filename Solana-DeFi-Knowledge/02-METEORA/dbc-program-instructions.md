<!-- Source: https://docs.meteora.ag/developer-guides/dbc/program/instructions
Retrieved: 2026-12-10T20:10:44.768Z
Classification: OFFICIAL_DOCUMENTATION; verify current SDK/program versions before implementation. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.meteora.ag/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.meteora.ag/developer-guides/dbc/program/instructions#content-area)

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

DBC Program Instructions

[Get Started](https://docs.meteora.ag/get-started)
Developer Guides

[Invent](https://docs.meteora.ag/invent/actions) [Agents](https://docs.meteora.ag/agents/overview) [Protocol](https://docs.meteora.ag/protocol/protocol-revenues) [Resources](https://docs.meteora.ag/resources/audits/overview)

- [Overview](https://docs.meteora.ag/developer-guides/dbc)
- [Changelog](https://docs.meteora.ag/developer-guides/dbc/changelog)

### Program

- [Accounts](https://docs.meteora.ag/developer-guides/dbc/program/accounts)
- [Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions)
- [Events](https://docs.meteora.ag/developer-guides/dbc/program/events)
- [Errors](https://docs.meteora.ag/developer-guides/dbc/program/errors)

### TypeScript SDK

- [Getting Started](https://docs.meteora.ag/developer-guides/dbc/typescript-sdk/getting-started)
- [Examples](https://docs.meteora.ag/developer-guides/dbc/typescript-sdk/examples)
- [Transfer Hooks](https://docs.meteora.ag/developer-guides/dbc/typescript-sdk/transfer-hooks)
- [Reference](https://docs.meteora.ag/developer-guides/dbc/typescript-sdk/reference)

### Rust Integration

- [Library](https://docs.meteora.ag/developer-guides/dbc/rust-integration/library)
- [CPI](https://docs.meteora.ag/developer-guides/dbc/rust-integration/cpi)

### Go Integration

- [Reference](https://docs.meteora.ag/developer-guides/dbc/go-integration/reference)

## On this page

Back to top

- [Partner Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions#partner-instructions)
- [Creator And Pool Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions#creator-and-pool-instructions)
- [Swap Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions#swap-instructions)
- [Token Badge Remaining Accounts](https://docs.meteora.ag/developer-guides/dbc/program/instructions#token-badge-remaining-accounts)
- [Migration Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions#migration-instructions)
- [Operator Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions#operator-instructions)

Program

# DBC Program Instructions

Copy pageCopy page

Explore DBC dynamic\_bonding\_curve instructions for partners, creators, transfer-hook pools, swaps, migration, fee claims, operators, and state transitions.

Copy pageCopy page

The `dynamic-bonding-curve` IDL exposes many instructions. Integrators can choose to either use the TypeScript SDK for transaction construction or build through CPI.

## [Navigate to header: Partner Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#partner-instructions) Partner Instructions

| Instruction | Args | SDK path | Purpose |
| --- | --- | --- | --- |
| `create_config2` | `ConfigParameters`, optional `TransferFeeParameters` | `client.partner.createConfig2` | Current config instruction. Pass `transfer_fee_parameters` for a base-mint transfer fee, or none when there is no base fee. Accepts a quote mint with a non-zero transfer fee or a live transfer fee config authority. Rejects `BaseFeeMode::RateLimiter` and `MigrationOption::MeteoraDamm`. Pass a token badge at remaining account index `0` when the quote mint is not permissionless-supported. |
| `create_config` | `ConfigParameters` | `client.partner.createConfig` | Deprecated. Same config body as `create_config2`, with no `transfer_fee_parameters`. Rejects a quote mint with a non-zero transfer fee or a live transfer fee config authority, even with a token badge. |
| `create_config_with_transfer_hook` | `ConfigParameters` | `client.partner.createConfigWithTransferHook` | Create a Token 2022 transfer-hook config with an executable transfer-hook program. Uses the same token-badge remaining account as `create_config`, and rejects the same quote mints. It does not take `transfer_fee_parameters`. |
| `create_partner_metadata` | `CreatePartnerMetadataParameters` | `client.partner.createPartnerMetadata` | Create optional metadata for the partner fee claimer. |
| `claim_trading_fee` | `max_amount_a`, `max_amount_b` | `client.partner.claimPartnerTradingFee`, `claimPartnerTradingFeeToReceiver` | Claim partner trading fees from a standard virtual pool. |
| `claim_trading_fee2` | `max_amount_a`, `max_amount_b`, `TransferHookAccountsInfo` | `client.partner.claimPartnerTradingFee2` | Claim partner trading fees from a transfer-hook pool. |
| `claim_partner_pool_creation_fee` | None | `client.partner.claimPartnerPoolCreationFee` | Claim the partner share of pool creation fees. |
| `partner_withdraw_surplus` | None | `client.partner.partnerWithdrawSurplus` | Withdraw partner quote surplus after migration when allowed. |

## [Navigate to header: Creator And Pool Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#creator-and-pool-instructions) Creator And Pool Instructions

| Instruction | Args | SDK path | Purpose |
| --- | --- | --- | --- |
| `initialize_virtual_pool_with_spl_token` | `InitializePoolParameters` | `client.creator.createPool` | Create a DBC pool with an SPL Token base mint and Metaplex metadata. Rejects rate-limiter and DAMM v1 configs. Pass a token badge at remaining account index `0` when the quote mint is not permissionless-supported. Rejects a legacy config whose quote mint has a non-zero transfer fee or a live transfer fee config authority. |
| `initialize_virtual_pool_with_token2022` | `InitializePoolParameters` | `client.creator.createPool` | Create a DBC pool with a Token 2022 base mint, including a base mint with `TransferFeeConfig` when the config has `transfer_fee_parameters`. Uses the same token-badge and legacy-config rules as the SPL Token initializer. |
| `initialize_virtual_pool_with_token2022_transfer_hook` | `InitializePoolParameters` | `client.creator.createPoolWithTransferHook` | Create a DBC transfer-hook pool with a Token 2022 base mint. Rejects a quote mint with a non-zero transfer fee or a live transfer fee config authority. |
| `create_virtual_pool_metadata` | `CreateVirtualPoolMetadataParameters` | `client.creator.createPoolMetadata` | Create optional metadata for a virtual pool. |
| `claim_creator_trading_fee` | `max_base_amount`, `max_quote_amount` | `client.creator.claimCreatorTradingFee`, `claimCreatorTradingFeeToReceiver` | Claim creator trading fees from a standard virtual pool. |
| `claim_creator_trading_fee2` | `max_base_amount`, `max_quote_amount`, `TransferHookAccountsInfo` | `client.creator.claimCreatorTradingFee2` | Claim creator trading fees from a transfer-hook pool. |
| `creator_withdraw_surplus` | None | `client.creator.creatorWithdrawSurplus` | Withdraw creator surplus after migration when allowed. |
| `transfer_pool_creator` | None | `client.creator.transferPoolCreator` | Transfer creator rights and creator fee claim authority to a new address. |

## [Navigate to header: Swap Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#swap-instructions) Swap Instructions

| Instruction | Args | Modes | Notes |
| --- | --- | --- | --- |
| `swap` | `SwapParameters` | Exact in | Legacy exact-in swap path for standard pools. It emits both `EvtSwap` and `EvtSwap2`. |
| `swap2` | `SwapParameters2` | Exact in, partial fill, exact out | Preferred for standard-pool trading integrations because the args map directly to `SwapMode`. |
| `swap2_with_transfer_hook` | `SwapParameters2`, `TransferHookAccountsInfo` | Exact in, partial fill, exact out | Transfer-hook pool swap path. SDK: `client.pool.swap2WithTransferHook`. |

Swaps account for a Token 2022 transfer fee on either mint. The curve uses the amount received after the input fee. `minimum_amount_out` is checked against the amount the user receives after the output fee. `maximum_amount_in` is checked against the amount the user pays before the input fee. `amount_0` on exact-in and partial-fill is the amount the user pays, including the input transfer fee. `amount_0` on exact-out is the amount the user wants to receive after the output transfer fee.`SwapParameters2` uses these fields:

| Field | Meaning |
| --- | --- |
| `amount_0` | Input amount for exact-in and partial-fill, or requested output amount for exact-out. |
| `amount_1` | Minimum output for exact-in and partial-fill, or maximum input for exact-out. |
| `swap_mode` | `0` exact in, `1` partial fill, `2` exact out. |

Existing rate-limiter pools, or configs with `enable_first_swap_with_min_fee` enabled, require the instructions sysvar in remaining accounts on swap instructions. The SDK adds `SYSVAR_INSTRUCTIONS_PUBKEY` when needed.

## [Navigate to header: Token Badge Remaining Accounts](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#token-badge-remaining-accounts) Token Badge Remaining Accounts

Config and pool creation read `token_badge` from remaining account index `0` when the quote mint is not permissionless-supported.

| Instruction | Remaining account index `0` |
| --- | --- |
| `create_config2` | Required token badge PDA when the quote mint is not permissionless-supported. |
| `create_config` | Same rule. |
| `create_config_with_transfer_hook` | Same rule. |
| `initialize_virtual_pool_with_spl_token` | Same rule. |
| `initialize_virtual_pool_with_token2022` | Same rule. |
| `initialize_virtual_pool_with_token2022_transfer_hook` | Same rule. |

The token badge PDA is derived from `["token_badge", quote_mint]`. It is read-only and not a signer. Permissionless quote mints do not need this account. A missing badge returns `InvalidQuoteMint`. A badge that does not match the quote mint returns `InvalidTokenBadge`.A badge allows a quote mint with a non-zero transfer fee or a live transfer fee config authority on `create_config2` only. `create_config` and `create_config_with_transfer_hook` still reject those mints. A badge does not freeze later fee changes.Transfer-hook swaps also pass extra remaining accounts described by `TransferHookAccountsInfo`.

| Remaining account slice | Meaning |
| --- | --- |
| `TransferHookBase` | Extra accounts for base-token transfer-hook CPIs. |
| `TransferHookBaseReferral` | Extra accounts for base-token referral transfers when a referral account is present. |

Standard swap instructions reject `TransferHookPool` accounts, and `swap2_with_transfer_hook` rejects standard `VirtualPool` accounts with `PoolTypeMismatch`.

## [Navigate to header: Migration Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#migration-instructions) Migration Instructions

| Instruction | Destination | SDK path | Purpose |
| --- | --- | --- | --- |
| `create_locker` | DAMM v1 or DAMM v2 support flow | `client.migration.createLocker` | Create the locker escrow when locked vesting is configured. |
| `withdraw_leftover` | DAMM v1 or DAMM v2 | `client.migration.withdrawLeftover` | Withdraw leftover base tokens after migration. `leftover_receiver` must sign when the leftover charges a transfer fee. |
| `migration_meteora_damm_create_metadata` | DAMM v1 | `client.migration.createDammV1MigrationMetadata` | Create metadata before DAMM v1 migration. |
| `migrate_meteora_damm` | DAMM v1 | `client.migration.migrateToDammV1` | Migrate a completed DBC pool to DAMM v1. |
| `migrate_meteora_damm_lock_lp_token` | DAMM v1 | `client.migration.lockDammV1LpToken` | Lock permanent LP allocation for partner or creator. |
| `migrate_meteora_damm_claim_lp_token` | DAMM v1 | `client.migration.claimDammV1LpToken` | Claim partner or creator LP allocation. |
| `migration_damm_v2_create_metadata` | DAMM v2 | Deprecated | Deprecated since program `0.1.7`; DAMM v2 migration no longer needs a separate metadata account. |
| `migration_damm_v2` | DAMM v2 | `client.migration.migrateToDammV2` | Migrate a completed DBC pool to DAMM v2. |
| `withdraw_migration_fee` | DAMM v1 or DAMM v2 | `client.partner.partnerWithdrawMigrationFee`, `client.creator.creatorWithdrawMigrationFee` | Withdraw partner or creator migration fee. Uses `flag` to select the fee side. |

DAMM v1 migration instructions remain for existing pools. New configs and new pools cannot select `MigrationOption::MeteoraDamm`. DAMM v2 migration uses a DAMM v2 config with `CreatePoolWithoutMintValidation` so a DBC-badged quote mint can still graduate.On a version `1` config with a base transfer fee, or a quote mint with a non-zero transfer fee or a live transfer fee config authority, `migration_damm_v2` deposits transfer-fee-excluded amounts and scales the smaller-fee side to hold the migration price. A legacy config (`version``0`) still fails `migration_damm_v2` when the quote mint’s current transfer fee is non-zero.

## [Navigate to header: Operator Instructions](https://docs.meteora.ag/developer-guides/dbc/program/instructions\#operator-instructions) Operator Instructions

| Instruction | Args | Purpose |
| --- | --- | --- |
| `create_token_badge` | None | Operator with `CreateTokenBadge` creates a `TokenBadge` PDA for a quote mint that is not permissionless-supported, including a mint with a non-zero transfer fee. Rejects a mint that is already permissionless. |
| `close_token_badge` | None | Operator with `CloseTokenBadge` closes a token badge and returns rent. Existing pools that already use the mint keep working. |
| `create_operator_account` | Permission bitmask | Admin creates an operator account with a `u128` permission bitmap. |
| `close_operator_account` | None | Admin closes an operator account. |
| `claim_protocol_fee2` | Selected mint and max amount | Protocol fee authority claims one pool token per call. Replaces the removed `claim_protocol_fee` instruction. |
| `claim_protocol_pool_creation_fee` | None | Operator with `ClaimProtocolFee` claims the protocol share of pool creation fees. |

`claim_protocol_fee` and `zap_protocol_fee` are removed. Use `claim_protocol_fee2` through the protocol fee wrapper program.

Was this page helpful?

YesNo

[DBC Program Accounts\
\
Previous](https://docs.meteora.ag/developer-guides/dbc/program/accounts) [DBC Program Events\
\
Next](https://docs.meteora.ag/developer-guides/dbc/program/events)

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Meteora](https://app.meteora.ag/) [Terms of Service](https://docs.meteora.ag/resources/legal/terms-of-service)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=meteora)

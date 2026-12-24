<!-- Source: https://docs.meteora.ag/core-products/damm-v2/token-2022-support
Retrieved: 2026-12-10T20:10:30.984Z
Classification: OFFICIAL_DOCUMENTATION; verify current SDK/program versions before implementation. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.meteora.ag/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#content-area)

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

DAMM v2

DAMM v2 Token 2022 Support

[Get Started](https://docs.meteora.ag/get-started)
Developer Guides

[Invent](https://docs.meteora.ag/invent/actions) [Agents](https://docs.meteora.ag/agents/overview) [Protocol](https://docs.meteora.ag/protocol/protocol-revenues) [Resources](https://docs.meteora.ag/resources/audits/overview)

- [Welcome to Meteora](https://docs.meteora.ag/get-started)
- [The Foundation of DeFi](https://docs.meteora.ag/get-started/why-are-liquidity-pools-important)
- [Pushing the Boundaries of DeFi](https://docs.meteora.ag/get-started/pushing-the-boundaries-of-defi)

### User Guides

- [Getting Started with Meteora](https://docs.meteora.ag/user-guides/getting-started-with-meteora)
- [Staying Safe on Meteora](https://docs.meteora.ag/user-guides/staying-safe-on-meteora)
- [Becoming a Liquidity Provider](https://docs.meteora.ag/user-guides/becoming-a-liquidity-provider)
- [Creating a Liquidity Pool](https://docs.meteora.ag/user-guides/creating-a-liquidity-pool)
- [Swapping Tokens on Meteora](https://docs.meteora.ag/user-guides/swapping-tokens-on-meteora)
- How to use DLMM?

- How to use DAMM v2?


### Core Products

- DLMM ProBeta

- DLMM

- DAMM v2



  - [Concentrated Liquidity](https://docs.meteora.ag/core-products/damm-v2/concentrated-liquidity)
  - [Compounding Liquidity](https://docs.meteora.ag/core-products/damm-v2/compounding-liquidity)
  - DAMM v2 Fees

  - [NFT Positions](https://docs.meteora.ag/core-products/damm-v2/nft-positions)
  - [Liquidity Mining](https://docs.meteora.ag/core-products/damm-v2/liquidity-mining)
  - [Token 2022 Support](https://docs.meteora.ag/core-products/damm-v2/token-2022-support)
  - [Formulas](https://docs.meteora.ag/core-products/damm-v2/formulas)
- DBC


### Helper Products

- Presale Vault

- Alpha Vault

- Dynamic Fee Sharing

- Zap


### Legacy Products

- DAMM v1

- Dynamic Vault

- Stake2Earn


## On this page

Back to top

- [How DAMM v2 Detects Token Programs](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#how-damm-v2-detects-token-programs)
- [Permissionlessly Supported Extensions](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#permissionlessly-supported-extensions)
- [Token Badge Review](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#token-badge-review)
- [Private Config Mint Validation Bypass](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#private-config-mint-validation-bypass)
- [Reward Tokens](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#reward-tokens)
- [Unsupported Cases](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#unsupported-cases)
- [Transfer Fee Accounting](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#transfer-fee-accounting)
- [Why This Matters](https://docs.meteora.ag/core-products/damm-v2/token-2022-support#why-this-matters)

DAMM v2

# DAMM v2 Token 2022 Support

Copy pageCopy page

Learn how DAMM v2 supports SPL Token and Token 2022 mints, transfer-fee tokens, metadata extensions, token badges, and reward tokens.

Copy pageCopy page

DAMM v2 supports both standard SPL Token mints and Token 2022 mints. This lets more Solana assets use DAMM v2 pools while preserving safety around extensions that can change token behavior.Token 2022 support is split into two paths:

## Permissionless Support

If your mint only uses supported safe extensions, you can create and use a DAMM v2 pool without a token badge.

## Token Badge Support

If your mint uses extensions outside the permissionless allowlist, your team must apply for a token badge. Meteora reviews the request and initializes the badge so the mint can pass DAMM v2 validation.

## [Navigate to header: How DAMM v2 Detects Token Programs](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#how-damm-v2-detects-token-programs) How DAMM v2 Detects Token Programs

When a pool is created, DAMM v2 checks whether each mint is owned by the standard SPL Token Program or the Token 2022 Program. The pool stores that information as token flags, so future swaps, liquidity changes, fee claims, and reward flows can use the correct token program.The two pool mints must be different. If a Token 2022 mint is not permissionlessly supported, the initializer must provide a valid token badge account for that mint, unless the pool is created from a private config that has the `CreatePoolWithoutMintValidation` permission.For users, the benefit is simple: DAMM v2 can handle pools where one or both tokens are Token 2022 mints, as long as their extensions are permissionlessly supported, the mint has a valid token badge, or the private config is allowed to skip mint validation.

## [Navigate to header: Permissionlessly Supported Extensions](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#permissionlessly-supported-extensions) Permissionlessly Supported Extensions

If your Token 2022 mint uses only the following supported extensions, it can be used permissionlessly in DAMM v2:

- `TransferFeeConfig`
- `MetadataPointer`
- `TokenMetadata`
- `TransferHook`, only when both the hook program ID and hook authority are unset

SPL Token mints are always accepted. A Token 2022 mint with no extensions is also accepted permissionlessly.

## Transfer Fee Config

DAMM v2 accounts for transfer fees when tokens move into or out of pools, including deposits, withdrawals, swaps, and reward funding.

## Metadata Pointer

DAMM v2 supports mints that point to metadata through the Token 2022 metadata pointer extension.

## Token Metadata

DAMM v2 supports mints that use Token 2022 token metadata for display and integration context.

## Revoked Transfer Hook

Transfer Hook is permissionless only when both the hook program ID and authority are unset.

## [Navigate to header: Token Badge Review](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#token-badge-review) Token Badge Review

Some Token 2022 extensions can materially change how a token behaves. These tokens require a **token badge** before they can be used in DAMM v2 pool creation or reward initialization.Examples include extensions such as:

- Interest bearing configuration
- Permanent delegate
- Non-transferable tokens
- Default account state
- Pausable configuration
- Confidential transfer mint configuration
- Scaled UI amount configuration
- Transfer Hook when the hook program ID or authority is still set
- Other mint extensions that are not on the permissionless allowlist

At the program level, a valid token badge allows a Token 2022 mint to pass DAMM v2 mint validation even if it uses extensions outside the permissionless allowlist. The badge is created by a Meteora operator after review. You cannot create a badge for a mint that is already permissionlessly supported.Token teams must apply for that badge. This application is a public requirement, and every team follows the same process. The request identifies the mint and extensions for review. It does not announce a launch.Complete the [Token 2022 Whitelist Request Form](https://forms.gle/59n3zDiGS2C6qMfd7) with the token mint address, the extensions you need, a short project description, and contact details. After you submit the form, open a ticket in the [Meteora Discord](https://discord.gg/meteora) so the team can review the request.

Do not include the token launch date or time in the form or in the Discord ticket. The form does not ask for launch timing. Launch timing is not used in the review, and it is not shared. Including it can give someone outside your team advance notice of a confidential launch.

## [Navigate to header: Private Config Mint Validation Bypass](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#private-config-mint-validation-bypass) Private Config Mint Validation Bypass

Private configs, meaning those with a `pool_creator_authority`, can store a `permission` bitmask. The only permission today is `CreatePoolWithoutMintValidation`.When that bit is set, `initialize_pool` and `initialize_pool_with_dynamic_config` skip the permissionless-mint and token-badge checks for that config. This is the DAMM v2 path used by DBC-migrated Stock Tokens and other quote mints that were allowlisted in DBC but are not permissionless-supported in DAMM v2.A DBC token badge is not a DAMM v2 token badge. DBC migration uses DAMM v2 configs that already have this permission, so the graduated pool can be created without a separate DAMM v2 badge.

| Path | Mint validation |
| --- | --- |
| Public static config | Permissionless allowlist or a DAMM v2 token badge. |
| Private config without permission | Permissionless allowlist or a DAMM v2 token badge. |
| Private config with `CreatePoolWithoutMintValidation` | Skips allowlist and badge checks. Token 2022 wrapped SOL is still rejected. |
| `initialize_customizable_pool` | Always uses the permissionless allowlist or a DAMM v2 token badge. Config permissions do not apply. |

The Token 2022 native mint is still rejected when `CreatePoolWithoutMintValidation` is set. Use the standard wrapped SOL mint.

I use standard metadata or transfer fees

Your mint may be eligible for permissionless DAMM v2 support, as long as it only uses permissionless extensions.

I use transfer hooks

Transfer Hook is permissionless only when both the hook program ID and authority are unset. If either remains set, request token badge review before creating the pool or initializing the mint as a reward token.

I use advanced or authority-based extensions

Request a token badge before creating the pool. This gives Meteora a review point for extensions that can affect transfers, account state, authorities, pausing, confidentiality, non-transferability, scaled UI amounts, or other behavior that can materially affect swaps, deposits, withdrawals, and integrations.

## [Navigate to header: Reward Tokens](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#reward-tokens) Reward Tokens

DAMM v2 liquidity mining rewards can also use Token 2022 mints, subject to the same extension support rules. If a reward mint is not permissionlessly supported, it needs a valid token badge before the reward slot can be initialized.

## [Navigate to header: Unsupported Cases](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#unsupported-cases) Unsupported Cases

The Token 2022 native mint `So11111111111111111111111111111111111111112` is not supported in DAMM v2. A token badge and `CreatePoolWithoutMintValidation` cannot override this restriction. Use the standard wrapped SOL mint for SOL liquidity.

DAMM v2 does not provide a general transfer-hook remaining-account surface for swaps, liquidity, fees, or rewards. Even with a token badge, mints that still execute an active transfer-hook program can fail when tokens move, because DAMM v2 transfers do not forward transfer-hook extra accounts.

## [Navigate to header: Transfer Fee Accounting](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#transfer-fee-accounting) Transfer Fee Accounting

For deposits and other flows that need a target post-fee vault amount, DAMM v2 calculates the transfer-fee-included amount the user must send. For withdrawals, swaps, reward funding, and similar flows that reason about received amounts, it calculates the post-fee amount after the current epoch transfer fee. The code also handles the Token 2022 edge case where the transfer fee is 100% by using the mint’s maximum transfer fee.

## [Navigate to header: Why This Matters](https://docs.meteora.ag/core-products/damm-v2/token-2022-support\#why-this-matters) Why This Matters

Token 2022 expands what tokens can do, but not every extension is safe for a liquidity pool by default. DAMM v2 balances flexibility with pool safety:

- Simple, common extensions work permissionlessly.
- Sensitive extensions go through token badge review.
- Transfer-fee tokens can be supported without forcing users to manually reason about every transfer adjustment.
- Reward tokens follow the same safety model as pool tokens.

Was this page helpful?

YesNo

[DAMM v2 Liquidity Mining\
\
Previous](https://docs.meteora.ag/core-products/damm-v2/liquidity-mining) [DAMM v2 Formulas\
\
Next](https://docs.meteora.ag/core-products/damm-v2/formulas)

[Meteora Documentation home page![light logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-light.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=9b7afa272c2adebd183c6e55b45c9326)![dark logo](https://mintcdn.com/meteora/FuYCvEvL3a7_z_Mt/assets/nav/meteora-docs-dark.png?fit=max&auto=format&n=FuYCvEvL3a7_z_Mt&q=85&s=cc1569cccf60c9058cc0be9f61743fc7)](https://docs.meteora.ag/)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Meteora](https://app.meteora.ag/) [Terms of Service](https://docs.meteora.ag/resources/legal/terms-of-service)

[discord](https://discord.gg/meteora) [x](https://x.com/MeteoraAG) [youtube](https://www.youtube.com/@meteora-ag) [medium](https://blog.meteora.ag/) [github](https://github.com/MeteoraAg) [linkedin](https://www.linkedin.com/company/meteora-ag)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=meteora)

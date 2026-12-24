<!-- Source: https://docs.kamino.com/build/developers/multiply/overview
Retrieved: 2026-12-10T20:06:53.398Z
Classification: OFFICIAL_DOCUMENTATION; confirm version-sensitive details against current source code. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.kamino.com/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.kamino.com/build/developers/multiply/overview#content-area)

Assistant

Responses are generated using AI and may contain mistakes.

[Kamino Docs home page![light logo](https://mintcdn.com/kamino-3d73a151/EHpt5rRzyV5R3dXt/images/logo/light.svg?fit=max&auto=format&n=EHpt5rRzyV5R3dXt&q=85&s=41146f93128a10f923dfe0829b84ceeb)![dark logo](https://mintcdn.com/kamino-3d73a151/EHpt5rRzyV5R3dXt/images/logo/dark.svg?fit=max&auto=format&n=EHpt5rRzyV5R3dXt&q=85&s=b6e99efe3764aaa0562a24e1003f99dd)](https://docs.kamino.com/)

Buildkit

Search...

Ctrl KAsk AssistantCtrl+I

- [Support](https://docs.kamino.com/#support)
- [Open App](https://kamino.com/)
- [Open App](https://kamino.com/)

Search...

Navigation

Multiply

Multiply

[Get Started](https://docs.kamino.com/build) [Developers](https://docs.kamino.com/build/developers/overview) [Earn](https://docs.kamino.com/build/earn) [Borrow](https://docs.kamino.com/build/borrow) [Multiply](https://docs.kamino.com/build/developers/multiply/overview) [Liquidity](https://docs.kamino.com/build/developers/liquidity/overview) [Rewards](https://docs.kamino.com/build/developers/rewards/overview) [Oracle](https://docs.kamino.com/build/developers/oracle/overview) [Portfolio](https://docs.kamino.com/build/developers/portfolio) [AI](https://docs.kamino.com/build/agentic-finance/building-with-llms) [API Reference](https://docs.kamino.com/build/api-reference/introduction) [Tutorials](https://docs.kamino.com/build/tutorials/earn) [Recipes](https://docs.kamino.com/build/resources/building-with-llms) [Kamino CLI](https://docs.kamino.com/build/cli)

### Developers

- [Overview](https://docs.kamino.com/build/developers/overview)
- [API vs SDK vs Rust Crate](https://docs.kamino.com/build/developers/api-vs-sdk)

### Earn

- [Overview](https://docs.kamino.com/build/developers/earn)
- Data

- Operations


### Borrow

- [Overview](https://docs.kamino.com/build/developers/borrow)
- Data⁠

- Operations⁠

- Rewards

- Position Management

- Liquidations


### Multiply

- [Overview](https://docs.kamino.com/build/developers/multiply/overview)
- Data⁠⁠

- Operations⁠⁠


### Liquidity

- [Overview](https://docs.kamino.com/build/developers/liquidity/overview)
- Data⁠⁠⁠

- Operations⁠⁠⁠


### Portfolio

- [Overview](https://docs.kamino.com/build/developers/portfolio)
- [Data](https://docs.kamino.com/build/developers/portfolio/response)

### Rewards

- [Overview](https://docs.kamino.com/build/developers/rewards/overview)
- Data⁠⁠⁠⁠

- Operations⁠⁠⁠⁠


### Oracle

- [Overview](https://docs.kamino.com/build/developers/oracle/overview)
- Data⁠⁠⁠⁠⁠

- Operations⁠⁠⁠⁠⁠


### Agentic Finance

- [Building with LLMs](https://docs.kamino.com/build/agentic-finance/building-with-llms)
- [OpenClaw with Kamino](https://docs.kamino.com/build/agentic-finance/openclaw-agent-integration)

### Resources

- [Program Addresses](https://docs.kamino.com/build/resources/program-addresses)

## On this page

Back to top

- [What is Multiply?](https://docs.kamino.com/build/developers/multiply/overview#what-is-multiply)
  - [Borrow and Multiply SDK Methods](https://docs.kamino.com/build/developers/multiply/overview#borrow-and-multiply-sdk-methods)
  - [Borrow and Multiply: Rust Crate Helpers](https://docs.kamino.com/build/developers/multiply/overview#borrow-and-multiply-rust-crate-helpers)
- [SDK vs API vs Rust Crate: What’s Available](https://docs.kamino.com/build/developers/multiply/overview#sdk-vs-api-vs-rust-crate-what%E2%80%99s-available)
- [Flash Loans](https://docs.kamino.com/build/developers/multiply/overview#flash-loans)
  - [Flash Loan Properties](https://docs.kamino.com/build/developers/multiply/overview#flash-loan-properties)
- [Looping: Manual vs Atomic](https://docs.kamino.com/build/developers/multiply/overview#looping-manual-vs-atomic)
  - [Comparison Table](https://docs.kamino.com/build/developers/multiply/overview#comparison-table)
- [The Multiply Transaction Flow](https://docs.kamino.com/build/developers/multiply/overview#the-multiply-transaction-flow)
- [eMode (Elevation Mode)](https://docs.kamino.com/build/developers/multiply/overview#emode-elevation-mode)
  - [How eMode Works](https://docs.kamino.com/build/developers/multiply/overview#how-emode-works)
  - [eMode Leverage Comparison](https://docs.kamino.com/build/developers/multiply/overview#emode-leverage-comparison)
  - [Why Correlation Matters](https://docs.kamino.com/build/developers/multiply/overview#why-correlation-matters)

Multiply

# Multiply

Copy pageCopy page

Understanding how Multiply creates leveraged positions through atomic looping with flash loans

Copy pageCopy page

## [Navigate to header: What is Multiply?](https://docs.kamino.com/build/developers/multiply/overview\#what-is-multiply) What is Multiply?

Multiply creates leveraged positions in a single atomic transaction by automating the looping process through flash loans. Instead of manually executing 8-10 separate deposit-borrow-swap cycles, Multiply collapses the entire leverage-building process into one transaction that either succeeds completely or reverts with no state changes.

### [Navigate to header: Borrow and Multiply SDK Methods](https://docs.kamino.com/build/developers/multiply/overview\#borrow-and-multiply-sdk-methods) Borrow and Multiply SDK Methods

| Method | Operation | When to Use |
| --- | --- | --- |
| `getDepositWithLeverageIxs` | Open position or add collateral | Creating or adding to a leveraged position |
| `buildRepayTxns` | Repay with wallet funds | Reducing debt using USDC, SOL, etc. from wallet |
| `buildWithdrawTxns` | Withdraw collateral | Withdrawing collateral after debt is repaid |
| `getWithdrawWithLeverageIxs` | Deleverage and withdraw | Sell collateral to repay debt and receive remaining value in wallet |
| `getRepayWithCollIxs` | Repay debt with collateral | Sell collateral to repay debt without withdrawing (value stays in position) |

**Multiply operations** use `MultiplyObligation`. **Standard borrow operations** use `VanillaObligation`. The obligation type determines which PDA is derived for your position.

### [Navigate to header: Borrow and Multiply: Rust Crate Helpers](https://docs.kamino.com/build/developers/multiply/overview\#borrow-and-multiply-rust-crate-helpers) Borrow and Multiply: Rust Crate Helpers

The Rust [`klend-interface`](https://crates.io/crates/klend-interface) crate exposes the lending primitives and flash loans, but does not include leveraged combo helpers.

| Helper | Operation | When to Use |
| --- | --- | --- |
| `helpers::flash::flash_loan` | Atomic flash borrow + repay pair | Building any flash-loan-based flow |
| `ObligationContext.repay` | Repay with wallet funds | Reducing debt using USDC, SOL, etc. from wallet |
| `ObligationContext.withdraw` | Withdraw collateral | Withdrawing collateral after debt is repaid |

Leveraged combo operations (`getDepositWithLeverageIxs`, `getWithdrawWithLeverageIxs`, `getRepayWithCollIxs`) are **not** available in the Rust crate — they bundle flash loans with KSwap routing, which only the TypeScript SDK builds.

* * *

## [Navigate to header: SDK vs API vs Rust Crate: What’s Available](https://docs.kamino.com/build/developers/multiply/overview\#sdk-vs-api-vs-rust-crate-what%E2%80%99s-available) SDK vs API vs Rust Crate: What’s Available

Understanding which operations are reachable from the SDK, the API, and the Rust crate is critical for building Multiply integrations.

| Operation | SDK | API | Rust Crate | Notes |
| --- | --- | --- | --- | --- |
| **Flash Loans** | Available | Not available | Available | Atomic transactions — SDK or Rust crate |
| **Multiply Deposit (with KSwap)** | Required | Not available | Not available | Leveraged positions with swap routing — SDK only |
| **Standard Borrow Operations** | Available | Available | Available | Deposit, borrow, repay, withdraw across SDK / API / Rust |
| **Position Data** | Available | Available | Available | Read obligation data via any path |
| **Market Reserve Data** | Available | Available | Limited | APYs, utilization, liquidity via SDK or API |

## [Navigate to header: Flash Loans](https://docs.kamino.com/build/developers/multiply/overview\#flash-loans) Flash Loans

A flash loan is an uncollateralized loan that must be borrowed and fully repaid within the same transaction block. This atomic property makes flash loans risk-free for the protocol.

### [Navigate to header: Flash Loan Properties](https://docs.kamino.com/build/developers/multiply/overview\#flash-loan-properties) Flash Loan Properties

| Property | Description |
| --- | --- |
| **Collateral Required** | None — uncollateralized |
| **Repayment Window** | Same transaction block |
| **Failure Behavior** | Entire transaction reverts (no state changes) |
| **Fee** | Live reserve `flashLoanFeeSf` (U68F60). 0.001% is a USDC / SOL-BTC market example, not a global constant. `u64::MAX` disables flash loans. |
| **Risk to Protocol** | Zero — atomicity guarantees repayment or reversion |

If a flash loan cannot be repaid — due to slippage, insufficient liquidity, or any other failure — the entire transaction reverts. No intermediate state is committed to the blockchain.

* * *

## [Navigate to header: Looping: Manual vs Atomic](https://docs.kamino.com/build/developers/multiply/overview\#looping-manual-vs-atomic) Looping: Manual vs Atomic

Looping is the process of repeatedly depositing collateral, borrowing against it, and reinvesting the borrowed funds to amplify exposure. The method determines risk, cost, and execution complexity.

### [Navigate to header: Comparison Table](https://docs.kamino.com/build/developers/multiply/overview\#comparison-table) Comparison Table

| Aspect | Manual Looping | Atomic Looping (Multiply) |
| --- | --- | --- |
| **Transaction Count** | 8-10 separate transactions | 1 atomic transaction |
| **Price Exposure** | Exposed to price changes between each step | No exposure — all steps execute atomically |
| **Slippage Risk** | Slippage on each swap individually | Single consolidated slippage check |
| **Gas Costs** | Higher — multiple transactions | Lower — single transaction |
| **Execution Risk** | High — any step can fail independently | Low — all-or-nothing execution |
| **Time to Complete** | Minutes (dependent on block confirmations) | Single block (~400ms on Solana) |
| **Complexity** | Requires manual coordination of steps | Fully automated |

Manual looping exposes you to market price movements between transactions. If the collateral asset price drops or borrow rates spike mid-loop, you may end up with a worse position than intended — or fail to complete the loop entirely.

* * *

## [Navigate to header: The Multiply Transaction Flow](https://docs.kamino.com/build/developers/multiply/overview\#the-multiply-transaction-flow) The Multiply Transaction Flow

Multiply executes leverage creation in a precise sequence of steps within a single atomic transaction.

1

Flash Borrow

Protocol borrows the required debt token amount (e.g., SOL) via flash loan. No collateral is required.

2

Swap to Collateral

Flash-borrowed funds are swapped into the target collateral asset (e.g., SOL → JitoSOL) using Kamino Swap (KSwap) with multi-DEX routing for optimal execution.

3

Deposit Collateral

The full collateral amount (user deposit + swapped amount) is deposited into Kamino Lend as collateral.

4

Borrow Against Collateral

With collateral deposited, the protocol borrows the debt token against the collateral position.

5

Repay Flash Loan

Borrowed funds are used to repay the flash loan plus the live reserve flash-loan fee (`flashLoanFeeSf`). The 0.001% figure is a market example, not a global constant.

6

Position Established

Net result: Leveraged position with amplified collateral exposure and outstanding debt balance recorded on Kamino Lend.

All steps execute in a single transaction. If any step fails (slippage exceeds tolerance, insufficient liquidity, etc.), the entire transaction reverts and no position is created.

* * *

## [Navigate to header: eMode (Elevation Mode)](https://docs.kamino.com/build/developers/multiply/overview\#emode-elevation-mode) eMode (Elevation Mode)

eMode enables significantly higher leverage for correlated asset pairs by raising the maximum permitted LTV ratio.

### [Navigate to header: How eMode Works](https://docs.kamino.com/build/developers/multiply/overview\#how-emode-works) How eMode Works

Standard lending markets limit LTV to protect against price divergence between collateral and debt. When both assets are highly correlated (e.g., JitoSOL and SOL), price divergence risk is minimal — both assets move together. eMode reflects this reduced risk by permitting higher LTV ratios.

### [Navigate to header: eMode Leverage Comparison](https://docs.kamino.com/build/developers/multiply/overview\#emode-leverage-comparison) eMode Leverage Comparison

| Mode | Asset Pair | Max LTV | Max Leverage | Use Case |
| --- | --- | --- | --- | --- |
| **Standard** | SOL / USDC | 75% | 4x | Uncorrelated assets |
| **eMode (Main)** | mSOL, bSOL, JupSOL / SOL | ~87% | ~7.7x | Correlated LST/SOL pairs |
| **eMode (Jito)** | JitoSOL / SOL | 90% | 10x | JitoSOL-specific correlation |
| **No eMode** | JLP / USDC | 67% | ~3.2x | Uncorrelated (JLP is basket of assets) |

Higher LTV from eMode means a smaller buffer between your operating LTV and liquidation threshold. Operating near maximum eMode leverage requires continuous monitoring of the yield spread (collateral yield minus borrow rate).

### [Navigate to header: Why Correlation Matters](https://docs.kamino.com/build/developers/multiply/overview\#why-correlation-matters) Why Correlation Matters

**Correlated pairs (LST/SOL)**: When SOL price moves, both JitoSOL and SOL debt move proportionally. Your LTV ratio stays relatively stable regardless of SOL’s USD price.**Uncorrelated pairs (JLP/USDC)**: JLP value fluctuates with crypto markets while USDC stays flat. Price drops in SOL/ETH/BTC directly increase your LTV, creating liquidation risk independent of borrow rates.

[Liquidation Bot](https://docs.kamino.com/build/developers/borrow/liquidations/liquidation-bot) [Health Metrics](https://docs.kamino.com/build/developers/multiply/data/health-metrics)

[x](https://x.com/kamino) [github](https://github.com/Kamino-Finance)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=kamino-3d73a151)

# Protocol Adapter Contract

## Design objective

Provide a stable interface for route discovery while preserving each protocol's native state model, quote math, fee behavior, and account requirements. Do not force DLMM bins, CLMM ticks, and constant-product reserves into one lossy representation.

## Logical operations

An adapter should expose equivalent capabilities where the protocol supports them:

1. Identify and decode pool accounts.
2. Declare account dependencies and subscription filters.
3. Validate account owner, discriminator, mint pair, token program, and version.
4. Build a protocol-specific state view from a consistent snapshot.
5. Quote exact-in and exact-out where supported.
6. Return exact required accounts and remaining-account ordering.
7. Build swap instructions using pinned SDK/program contracts.
8. Validate quote assumptions and report unsupported states.

## Normalized quote result

Every quote result should include:

- Input/output mint and raw integer amount.
- ExactIn/ExactOut mode and requested amount.
- Consumed input, output before transfer fee, and output after transfer fee.
- Pool fee, fee mint, fee-on-input/output semantics, and rate precision.
- Protocol/LP/host/referral/creator fee allocations separately from trader costs.
- Token-2022 transfer fee, withheld amount, and transfer-hook accounts.
- Price impact, ending price/state, and any partial-fill information.
- Required accounts, writable flags, account order, and lookup-table candidates.
- Snapshot slot, account versions/hashes, SDK version, program version, and quote timestamp.
- Explicit unknown fields; unknown must never be silently represented as zero.

## Suggested Rust boundary

This is a conceptual contract. Final types must fit the pinned Solana SDK family and each adapter's actual account contract.

```rust
pub trait ProtocolAdapter {
    type PoolState;
    type Quote;
    type Error;

    fn protocol_id(&self) -> ProtocolId;

    fn decode_pool(
        &self,
        accounts: &AccountSnapshot,
    ) -> Result<Self::PoolState, Self::Error>;

    fn account_dependencies(
        &self,
        pool: &Self::PoolState,
    ) -> Result<Vec<AccountDependency>, Self::Error>;

    fn quote_exact_in(
        &self,
        pool: &Self::PoolState,
        amount_in: TokenAmount,
        snapshot: &ConsistentSnapshot,
    ) -> Result<Self::Quote, Self::Error>;

    fn build_swap(
        &self,
        pool: &Self::PoolState,
        quote: &Self::Quote,
        min_out: TokenAmount,
    ) -> Result<InstructionPlan, Self::Error>;
}
```

Do not require exact-out for protocols or SDK paths that do not reliably support it. Keep it an optional capability.

## Protocol-specific constraints

### Meteora DLMM

- Model active bin, bin step, direction, per-bin X/Y liquidity, bin arrays, bitmap extension, volatility accumulator, and collect-fee mode.
- Quote must traverse all required bins and arrays. A single-bin approximation is not production quote math.
- Treat fee precision, fee mode, and fixed-point rounding as version-sensitive.
- Account metas and remaining accounts must match the pinned SDK/program contract.

### Raydium CPMM

- Use effective curve balances, not raw vault balances where fee buckets must be excluded.
- Apply trade fees and Token-2022 transfer fees at the correct transfer boundaries.
- Preserve exact integer rounding and fee allocation semantics.

### Raydium CLMM

- Model sqrt price, liquidity, tick spacing, initialized tick arrays, bitmap extension where applicable, direction, and per-step fee behavior.
- Traverse tick boundaries using the pinned math implementation; do not use one spot price for finite-size swaps.

### Kamino KLend

- Keep flash-loan reserve decoding and borrow/repay construction in a lender-specific module.
- Borrow and repay must obey the exact top-level instruction ordering and borrow-index contract.
- Derive current fee and liquidity from live reserve state and pinned program logic; never hard-code a universal fee.

## Adapter acceptance criteria

- Pinned SDK and program/IDL provenance.
- Owner/discriminator/account-layout validation.
- Exact-in reference vectors and exact-out vectors where supported.
- Differential parity with official SDK or executable program tests.
- Boundary tests: bins, tick arrays, bitmap extension, fee changes, Token-2022, empty/insufficient liquidity.
- Instruction account order and remaining-account tests.
- Snapshot freshness and mixed-version rejection.

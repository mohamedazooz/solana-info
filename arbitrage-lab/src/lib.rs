//! # arbitrage-lab — fail-closed Rust atomic arbitrage decision lab
//!
//! Built strictly from `Solana-DeFi-Knowledge/` captures (2026-12-10) and
//! online-verified 2026-12-23 SDK/runtime facts. See `SDK_PINS.md` and
//! `docs/ARBITRAGE-C4.md`.
//!
//! Hard boundary: no keys, no signing, no RPC submission. All modes are
//! `shadow` or `dry_run`; `evaluate_route(..., allow_live_signing=true)` returns
//! `LIVE_SIGNING_FORBIDDEN`.

pub mod borrow_optimizer;
pub mod closed_form;
pub mod decode;
pub mod demo;
pub mod dlmm;
pub mod engine;
pub mod ledger;
pub mod liquidation;
pub mod liquidity;
pub mod math;
pub mod optimize;
pub mod policy;
pub mod venues;

pub use borrow_optimizer::{
    optimize_borrow, BorrowBounds, BorrowOptimization, ExactRoute, ExecutionExpectation, JitoTerms,
    NetCostTerms, OptimizerConfig, SizingOutcome,
};
pub use decode::{
    base64_decode, decode_bin_array, decode_bitmap_extension, decode_lb_pair, parse_snapshot_text,
    DecodeError, DecodedBinArray, DecodedBitmapExtension, DecodedLbPair, SnapshotBundle,
};
pub use engine::{evaluate_default, evaluate_route, validate_snapshot, Decision, Snapshot};
pub use ledger::{
    build_fee_ledger, ExecutionCosts, FeeComponent, FeeLedger, FlashLoanTerms, NormalizedQuote,
    RouteLeg,
};
pub use optimize::{cycle_quote, maximize_integer, optimize_cycle, CycleResult};
pub use policy::{policy_v1, EvidenceLabel, ExecutionMode, Policy, RejectionCode, TxVersion};

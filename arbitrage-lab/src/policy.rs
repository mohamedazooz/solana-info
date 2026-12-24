//! Machine-readable arbitrage rules and fail-closed policy.
//!
//! Sources (all inside this repository unless an online URL is given):
//! - `Solana-DeFi-Knowledge/AGENTS.md` (engineering boundaries, required validation)
//! - `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`
//! - `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md`
//! - `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md`
//! - `Solana-DeFi-Knowledge/04-REFERENCES/SOURCE-VERSION-MANIFEST.md`
//! - `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md` (SIMD-0385)
//! - Online 2026-12-23: `solana.com/docs/core/transactions/versioned-transactions`,
//!   `docs.jito.wtf/bundles_`, `docs.jito.wtf/fullsend_`

use std::collections::BTreeSet;

/// Mainnet = Devnet program identities published in the captured docs.
pub const METEORA_DLMM_PROGRAM: &str = "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo";
pub const METEORA_DLMM_PRO_PROGRAM: &str = "dPro1D5wiqnGMH8vMDG23jh35btTHoWdyqXjqkqxe8n";
pub const METEORA_DAMM_V1_PROGRAM: &str = "Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB";
pub const METEORA_DAMM_V2_PROGRAM: &str = "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG";
pub const METEORA_DBC_PROGRAM: &str = "dbcij3LWUppWqq96dh6gJWwBifmcGfLSB5D4DuSMaqN";
pub const METEORA_DYNAMIC_VAULT_PROGRAM: &str = "24Uqj9JCLxUeoC3hGfh5W3s9FM9uCHDS2SG3LYwBpyTi";
pub const KAMINO_KLEND_PROGRAM: &str = "KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD";
pub const KAMINO_FLASH_BORROW_IX: &str = "flashBorrowReserveLiquidity";
pub const KAMINO_FLASH_REPAY_IX: &str = "flashRepayReserveLiquidity";

/// Latest npm packages observed online on 2026-12-23 (newer than 2026-12-10 captures).
pub const VERIFIED_ONLINE_SDK_VERSIONS: [(&str, &str); 4] = [
    ("@meteora-ag/dlmm", "1.9.17"),
    ("@meteora-ag/dlmm-pro-sdk", "0.2.0"),
    ("@meteora-ag/cp-amm-sdk", "1.6.0"),
    ("@kamino-finance/klend-sdk", "14.1.1"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceLabel {
    OfficialDocumented,
    SourceCodeVerified,
    DerivedFormula,
    EngineeringRecommendation,
    UnverifiedVersionSensitive,
}

impl EvidenceLabel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OfficialDocumented => "OFFICIAL_DOCUMENTED",
            Self::SourceCodeVerified => "SOURCE_CODE_VERIFIED",
            Self::DerivedFormula => "DERIVED_FORMULA",
            Self::EngineeringRecommendation => "ENGINEERING_RECOMMENDATION",
            Self::UnverifiedVersionSensitive => "UNVERIFIED_VERSION_SENSITIVE",
        }
    }
}

/// Only non-signing modes exist in this repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    Shadow,
    DryRun,
}

impl ExecutionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shadow => "shadow",
            Self::DryRun => "dry_run",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxVersion {
    Legacy,
    V0,
    V1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RejectionCode {
    LiveSigningForbidden,
    MissingSnapshot,
    StaleSnapshot,
    MixedSlot,
    UnknownProgram,
    UnknownFee,
    CuLimitExceeded,
    TxSizeExceeded,
    AccountLimitExceeded,
    MaxHopsExceeded,
    PrincipalLimitExceeded,
    FeeLimitExceeded,
    PriceImpactExceeded,
    AmountLeftNonzero,
    InsufficientLiquidity,
    FlashLoanRepayMissing,
    FlashLoanRepayInsufficient,
    InvalidInstructionOrder,
    NoPositiveNetProfit,
    NoRoute,
    UnsupportedToken2022Extension,
}

impl RejectionCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LiveSigningForbidden => "LIVE_SIGNING_FORBIDDEN",
            Self::MissingSnapshot => "MISSING_SNAPSHOT",
            Self::StaleSnapshot => "STALE_SNAPSHOT",
            Self::MixedSlot => "MIXED_SLOT",
            Self::UnknownProgram => "UNKNOWN_PROGRAM",
            Self::UnknownFee => "UNKNOWN_FEE",
            Self::CuLimitExceeded => "CU_LIMIT_EXCEEDED",
            Self::TxSizeExceeded => "TX_SIZE_EXCEEDED",
            Self::AccountLimitExceeded => "ACCOUNT_LIMIT_EXCEEDED",
            Self::MaxHopsExceeded => "MAX_HOPS_EXCEEDED",
            Self::PrincipalLimitExceeded => "PRINCIPAL_LIMIT_EXCEEDED",
            Self::FeeLimitExceeded => "FEE_LIMIT_EXCEEDED",
            Self::PriceImpactExceeded => "PRICE_IMPACT_EXCEEDED",
            Self::AmountLeftNonzero => "AMOUNT_LEFT_NONZERO",
            Self::InsufficientLiquidity => "INSUFFICIENT_LIQUIDITY",
            Self::FlashLoanRepayMissing => "FLASH_LOAN_REPAY_MISSING",
            Self::FlashLoanRepayInsufficient => "FLASH_LOAN_REPAY_INSUFFICIENT",
            Self::InvalidInstructionOrder => "INVALID_INSTRUCTION_ORDER",
            Self::NoPositiveNetProfit => "NO_POSITIVE_NET_PROFIT",
            Self::NoRoute => "NO_ROUTE",
            Self::UnsupportedToken2022Extension => "UNSUPPORTED_TOKEN_2022_EXTENSION",
        }
    }
}

/// Fail-closed admission rules for atomic flash-loan arbitrage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub name: &'static str,
    pub mode: ExecutionMode,
    pub tx_version: TxVersion,
    pub allowed_programs: BTreeSet<&'static str>,
    pub flash_loan_program: &'static str,
    pub flash_borrow_ix: &'static str,
    pub flash_repay_ix: &'static str,
    pub max_slot_spread: u64,
    pub max_compute_units: u32,
    pub max_tx_bytes_legacy_v0: usize,
    pub max_tx_bytes_v1: usize,
    pub base58_max_bytes: usize,
    pub max_inline_accounts_v1: usize,
    pub max_accounts_v0_with_alt: usize,
    pub max_route_hops: usize,
    pub min_net_profit_raw: u128,
    pub safety_margin_bps: u32,
    pub max_price_impact_bps: u32,
    pub max_priority_fee_lamports: u64,
    pub max_jito_tip_lamports: u64,
    pub max_flash_loan_principal_raw: u128,
    pub require_flash_repay_in_same_tx: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            name: "solana-info-arbitrage-policy-v1",
            mode: ExecutionMode::Shadow,
            tx_version: TxVersion::V1,
            allowed_programs: BTreeSet::from([
                METEORA_DLMM_PROGRAM,
                METEORA_DLMM_PRO_PROGRAM,
                METEORA_DAMM_V1_PROGRAM,
                METEORA_DAMM_V2_PROGRAM,
                METEORA_DBC_PROGRAM,
                METEORA_DYNAMIC_VAULT_PROGRAM,
                KAMINO_KLEND_PROGRAM,
            ]),
            flash_loan_program: KAMINO_KLEND_PROGRAM,
            flash_borrow_ix: KAMINO_FLASH_BORROW_IX,
            flash_repay_ix: KAMINO_FLASH_REPAY_IX,
            max_slot_spread: 0,
            max_compute_units: 1_400_000,
            max_tx_bytes_legacy_v0: 1232,
            max_tx_bytes_v1: 4096,
            base58_max_bytes: 1232,
            max_inline_accounts_v1: 64,
            max_accounts_v0_with_alt: 256,
            max_route_hops: 4,
            min_net_profit_raw: 1,
            safety_margin_bps: 100,
            max_price_impact_bps: 1000,
            max_priority_fee_lamports: 10_000_000,
            max_jito_tip_lamports: 10_000_000,
            max_flash_loan_principal_raw: 1_000_000_000_000,
            require_flash_repay_in_same_tx: true,
        }
    }
}

impl Policy {
    /// Validate invariant fields; rejects any attempt to relax safety gates.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.max_slot_spread != 0 {
            return Err("max_slot_spread must be 0 (single immutable slot snapshot)");
        }
        if self.safety_margin_bps > 10_000 {
            return Err("safety_margin_bps must be <= 10000");
        }
        if self.max_price_impact_bps > 10_000 {
            return Err("max_price_impact_bps must be <= 10000");
        }
        if self.tx_version == TxVersion::V1 && self.max_tx_bytes_v1 > 4096 {
            return Err("Transaction v1 payload cannot exceed 4096 bytes (SIMD-0385)");
        }
        if self.max_tx_bytes_legacy_v0 > 1232 || self.base58_max_bytes > 1232 {
            return Err("legacy/v0 and base58 sends are capped at 1232 bytes");
        }
        Ok(())
    }

    pub fn max_tx_bytes(&self) -> usize {
        match self.tx_version {
            TxVersion::V1 => self.max_tx_bytes_v1,
            TxVersion::Legacy | TxVersion::V0 => self.max_tx_bytes_legacy_v0,
        }
    }

    pub fn max_accounts(&self) -> usize {
        match self.tx_version {
            TxVersion::V1 => self.max_inline_accounts_v1,
            TxVersion::V0 => self.max_accounts_v0_with_alt,
            TxVersion::Legacy => self.max_inline_accounts_v1,
        }
    }

    /// Minimum profit after all costs plus explicit safety margin.
    pub fn required_net_profit_raw(&self) -> u128 {
        let margin = ceil_div_u128(
            self.min_net_profit_raw * u128::from(self.safety_margin_bps),
            10_000,
        );
        self.min_net_profit_raw + margin
    }
}

pub fn ceil_div_u128(numerator: u128, denominator: u128) -> u128 {
    assert!(denominator > 0, "denominator must be positive");
    numerator / denominator + u128::from(numerator % denominator != 0)
}

/// Canonical fail-closed policy instance (all program IDs populated).
pub fn policy_v1() -> Policy {
    Policy::default()
}

//! Normalized quote contract and explicit, non-double-counting fee ledger.
//!
//! Source: `03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md:63-76` and
//! `03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md:18-46,54-67`.
//!
//! Invariant: every fee component is either recorded explicitly or `None`
//! (unknown). Unknown is NEVER coerced to zero, and a fee already embedded in
//! a quote output is NEVER subtracted a second time.

use std::collections::BTreeSet;

use crate::math::{kamino_flash_loan_fee, MathError};
use crate::policy::{ceil_div_u128, EvidenceLabel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountMode {
    ExactIn,
    ExactOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedQuote {
    pub leg_id: String,
    pub program_id: String,
    pub instruction: String,
    pub input_mint: String,
    pub output_mint: String,
    pub amount_mode: AmountMode,
    pub requested_amount_raw: u128,
    pub consumed_input_raw: u128,
    pub amount_left_raw: u128,
    pub fee_token: String,
    pub fee_on_input: bool,
    pub fee_rate_precision: u128,
    pub required_accounts: Vec<String>,
    pub context_slot: Option<u64>,
    pub sdk_version: String,
    pub evidence_label: EvidenceLabel,
    pub source_ref: String,

    pub output_before_transfer_fee_raw: Option<u128>,
    pub output_after_transfer_fee_raw: Option<u128>,
    pub pool_fee_raw: Option<u128>,
    pub protocol_fee_share_bps: Option<u16>,
    pub host_or_referral_fee_raw: Option<u128>,
    pub token_transfer_fee_in_raw: Option<u128>,
    pub token_transfer_fee_out_raw: Option<u128>,
    pub price_impact_bps: Option<u32>,
    pub end_price_q64: Option<u128>,
    pub hook_accounts: Vec<String>,
    pub cu_estimate: Option<u32>,
    pub account_count: Option<usize>,

    /// Fee names already included in `output_*_raw` (audit only; never subtract twice).
    pub embedded_fee_components: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteLeg {
    pub quote: NormalizedQuote,
    pub instruction_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeeComponent {
    pub name: String,
    pub amount_raw: Option<u128>,
    pub token: String,
    pub embedded_in_quote: bool,
    pub evidence_label: EvidenceLabel,
    pub source: String,
}

impl FeeComponent {
    pub fn is_unknown(&self) -> bool {
        self.amount_raw.is_none()
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FeeLedger {
    pub components: Vec<FeeComponent>,
}

impl FeeLedger {
    pub fn add(&mut self, component: FeeComponent) {
        self.components.push(component);
    }

    pub fn unknown_components(&self) -> Vec<&str> {
        self.components
            .iter()
            .filter(|c| c.is_unknown())
            .map(|c| c.name.as_str())
            .collect()
    }

    /// Sum of non-embedded, known fee components in one denomination.
    /// Checked sum for execution/PnL admission. Overflow rejects the ledger
    /// instead of silently understating or overstating aggregate costs.
    pub fn checked_explicit_total_raw(&self, token: &str) -> Option<u128> {
        self.components
            .iter()
            .filter(|c| !c.embedded_in_quote && !c.is_unknown() && c.token == token)
            .try_fold(0u128, |acc, c| acc.checked_add(c.amount_raw?))
    }

    /// Compatibility helper for display-only callers. Do not use this
    /// saturating aggregate for profitability or execution admission.
    #[deprecated(note = "Use checked_explicit_total_raw for PnL/admission")]
    pub fn explicit_total_raw(&self, token: &str) -> u128 {
        self.checked_explicit_total_raw(token).unwrap_or(u128::MAX)
    }

    pub fn has_multiple_tokens(&self) -> bool {
        let mut tokens: BTreeSet<&str> = BTreeSet::new();
        for c in &self.components {
            if !c.embedded_in_quote {
                tokens.insert(c.token.as_str());
            }
        }
        tokens.len() > 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashLoanTerms {
    pub program_id: String,
    pub principal_raw: u128,
    pub borrow_ix_index: usize,
    pub repay_ix_index: usize,
    pub fee_raw: Option<u128>,
    pub repay_amount_raw: Option<u128>,
    pub flash_loan_fee_sf: Option<u64>,
    pub reserve: String,
}

impl FlashLoanTerms {
    pub fn resolved_fee_raw(&self) -> Option<u128> {
        if let Some(fee) = self.fee_raw {
            return Some(fee);
        }
        self.flash_loan_fee_sf
            .and_then(|sf| kamino_flash_loan_fee(self.principal_raw, sf).ok())
    }

    pub fn resolved_repay_raw(&self) -> Option<u128> {
        self.repay_amount_raw.or_else(|| {
            self.resolved_fee_raw()
                .and_then(|fee| self.principal_raw.checked_add(fee))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionCosts {
    pub base_network_fee_lamports: u64,
    pub priority_fee_lamports: u64,
    pub jito_tip_lamports: u64,
    pub resource_fee_lamports: u64,
    /// Quote raw units per lamport in Q64.64; `None` means unknown.
    pub sol_quote_price_q64: Option<u128>,
    pub quote_token: String,
}

impl ExecutionCosts {
    /// Returns None on overflow so callers can fail closed.
    pub fn checked_total_lamports(&self) -> Option<u64> {
        self.base_network_fee_lamports
            .checked_add(self.priority_fee_lamports)?
            .checked_add(self.jito_tip_lamports)?
            .checked_add(self.resource_fee_lamports)
    }

    /// Returns None for missing/zero price or any arithmetic overflow.
    pub fn in_quote_raw(&self) -> Option<u128> {
        let price = self.sol_quote_price_q64?;
        if price == 0 {
            return None;
        }
        Some((u128::from(self.checked_total_lamports()?).checked_mul(price)?) >> 64)
    }

    /// Legacy display accessor. Profit logic must use checked_total_lamports.
    #[deprecated(note = "Use checked_total_lamports for execution admission")]
    pub fn total_lamports(&self) -> u64 {
        self.checked_total_lamports().unwrap_or(u64::MAX)
    }
}

/// Convert lamports to quote raw units using a same-snapshot Q64.64 price.
pub fn lamports_to_quote(lamports: u64, costs: &ExecutionCosts) -> Result<Option<u128>, MathError> {
    let Some(price) = costs.sol_quote_price_q64 else {
        return Ok(None);
    };
    if price == 0 {
        return Err(MathError::DenominatorZero);
    }
    // Checked: an overflowing conversion is "unknown" (None), never a
    // panic and never a wrapped fabricated amount.
    Ok(u128::from(lamports).checked_mul(price).map(|v| v >> 64))
}

pub const SOURCE_ENGINE: &str =
    "Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md";
pub const SOURCE_POLICY: &str = "Solana-DeFi-Knowledge/AGENTS.md";

/// Build a fully explicit fee ledger; unknown fields stay `None`.
pub fn build_fee_ledger(
    legs: &[RouteLeg],
    quote_token: &str,
    flash: Option<&FlashLoanTerms>,
    costs: Option<&ExecutionCosts>,
) -> FeeLedger {
    let mut ledger = FeeLedger::default();
    for leg in legs {
        let q = &leg.quote;
        let fields: [(&str, Option<u128>); 4] = [
            ("pool_fee", q.pool_fee_raw),
            ("host_or_referral_fee", q.host_or_referral_fee_raw),
            ("token_transfer_fee_in", q.token_transfer_fee_in_raw),
            ("token_transfer_fee_out", q.token_transfer_fee_out_raw),
        ];
        for (name, amount) in fields {
            ledger.add(FeeComponent {
                name: format!("leg:{}:{}", q.leg_id, name),
                amount_raw: amount,
                token: quote_token.to_string(),
                embedded_in_quote: q.embedded_fee_components.contains(name),
                evidence_label: q.evidence_label,
                source: q.source_ref.clone(),
            });
        }
    }
    if let Some(flash) = flash {
        ledger.add(FeeComponent {
            name: "flash_loan_fee".to_string(),
            amount_raw: flash.resolved_fee_raw(),
            token: quote_token.to_string(),
            embedded_in_quote: false,
            evidence_label: EvidenceLabel::SourceCodeVerified,
            source: SOURCE_POLICY.to_string(),
        });
    }
    if let Some(costs) = costs {
        for (name, lamports) in [
            ("base_network_fee", costs.base_network_fee_lamports),
            ("priority_fee", costs.priority_fee_lamports),
            ("jito_tip", costs.jito_tip_lamports),
            ("resource_fee", costs.resource_fee_lamports),
        ] {
            let amount = lamports_to_quote(lamports, costs).unwrap_or(None);
            ledger.add(FeeComponent {
                name: name.to_string(),
                amount_raw: amount,
                token: quote_token.to_string(),
                embedded_in_quote: false,
                evidence_label: EvidenceLabel::EngineeringRecommendation,
                source: SOURCE_ENGINE.to_string(),
            });
        }
    }
    ledger
}

/// Inverse conversion (ceil) used when expressing token-denominated costs in lamports.
pub fn raw_to_lamports(raw: u128, price_q64: u128) -> Result<u128, MathError> {
    if price_q64 == 0 {
        return Err(MathError::DenominatorZero);
    }
    Ok(ceil_div_u128(
        raw.checked_shl(64).ok_or(MathError::Overflow)?,
        price_q64,
    ))
}


#[cfg(test)]
mod checked_ledger_regressions {
    use super::*;

    fn component(name: &str, amount: u128) -> FeeComponent {
        FeeComponent {
            name: name.to_owned(),
            amount_raw: Some(amount),
            token: "WSOL".to_owned(),
            embedded_in_quote: false,
            evidence_label: EvidenceLabel::EngineeringRecommendation,
            source: "unit-test".to_owned(),
        }
    }

    #[test]
    fn checked_fee_total_rejects_overflow_instead_of_saturating() {
        let mut ledger = FeeLedger::default();
        ledger.add(component("fee_a", u128::MAX));
        ledger.add(component("fee_b", 1));
        assert_eq!(ledger.checked_explicit_total_raw("WSOL"), None);
    }

    #[test]
    fn checked_lamport_total_rejects_overflow() {
        let costs = ExecutionCosts {
            base_network_fee_lamports: u64::MAX,
            priority_fee_lamports: 1,
            jito_tip_lamports: 0,
            resource_fee_lamports: 0,
            sol_quote_price_q64: Some(1u128 << 64),
            quote_token: "WSOL".to_owned(),
        };
        assert_eq!(costs.checked_total_lamports(), None);
        assert_eq!(costs.in_quote_raw(), None);
    }

    #[test]
    fn flash_repay_amount_overflow_is_unknown() {
        let terms = FlashLoanTerms {
            program_id: "kamino".to_owned(),
            principal_raw: u128::MAX,
            borrow_ix_index: 0,
            repay_ix_index: 1,
            fee_raw: Some(1),
            repay_amount_raw: None,
            flash_loan_fee_sf: None,
            reserve: "reserve".to_owned(),
        };
        assert_eq!(terms.resolved_repay_raw(), None);
    }
}

//! Fail-closed atomic arbitrage admission engine.
//!
//! Sources: `Solana-DeFi-Knowledge/AGENTS.md`,
//! `03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`,
//! `03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md`,
//! `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md` + online SIMD-0385 docs.
//!
//! This engine NEVER signs or submits transactions: it only classifies a route
//! as `ALLOW_SHADOW` / `ALLOW_DRY_RUN` or `REJECT` with explicit reason codes.

use std::collections::{BTreeMap, BTreeSet};

use crate::ledger::{build_fee_ledger, ExecutionCosts, FeeLedger, FlashLoanTerms, RouteLeg};
use crate::policy::{policy_v1, Policy, RejectionCode, TxVersion};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub slot: Option<u64>,
    pub accounts: BTreeMap<String, Vec<u8>>,
    pub cluster: String,
    pub current_slot: Option<u64>,
    pub max_age_slots: u64,
    pub captured_at: String,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            slot: None,
            accounts: BTreeMap::new(),
            cluster: "devnet".to_string(),
            current_slot: None,
            max_age_slots: 0,
            captured_at: String::new(),
        }
    }
}

impl Snapshot {
    pub fn is_stale(&self) -> bool {
        match (self.slot, self.current_slot) {
            (Some(slot), Some(current)) => current.saturating_sub(slot) > self.max_age_slots,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub status: String,
    pub reasons: Vec<RejectionCode>,
    pub ledger: FeeLedger,
    pub gross_profit_raw: Option<i128>,
    pub net_profit_raw: Option<i128>,
    pub required_net_profit_raw: u128,
    pub notes: Vec<String>,
    pub policy_name: &'static str,
}

impl Decision {
    pub fn admitted(&self) -> bool {
        self.status.starts_with("ALLOW")
    }
}

/// Check snapshot presence, freshness, slot equality and required accounts.
pub fn validate_snapshot(snapshot: &Snapshot, legs: &[RouteLeg]) -> BTreeSet<RejectionCode> {
    let mut reasons = BTreeSet::new();
    if snapshot.slot.is_none() {
        reasons.insert(RejectionCode::MissingSnapshot);
    } else if snapshot.is_stale() {
        reasons.insert(RejectionCode::StaleSnapshot);
    }
    for leg in legs {
        let q = &leg.quote;
        if snapshot.slot != q.context_slot {
            reasons.insert(RejectionCode::MixedSlot);
        }
        if q.required_accounts
            .iter()
            .any(|addr| !snapshot.accounts.contains_key(addr))
        {
            reasons.insert(RejectionCode::MissingSnapshot);
        }
        if q.hook_accounts
            .iter()
            .any(|addr| !q.required_accounts.contains(addr))
        {
            reasons.insert(RejectionCode::UnsupportedToken2022Extension);
        }
    }
    reasons
}

/// Evaluate one atomic route against the fail-closed policy.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_route(
    snapshot: &Snapshot,
    legs: &[RouteLeg],
    policy: &Policy,
    flash: Option<&FlashLoanTerms>,
    costs: Option<&ExecutionCosts>,
    instruction_names: &[&str],
    tx_bytes: Option<usize>,
    allow_live_signing: bool,
) -> Decision {
    let mut reasons = BTreeSet::new();
    let mut notes = Vec::new();
    let quote_token = costs
        .map(|c| c.quote_token.as_str())
        .unwrap_or("quote_raw")
        .to_string();

    if let Err(err) = policy.validate() {
        let _ = err; // invalid policy is itself fail-closed
        reasons.insert(RejectionCode::LiveSigningForbidden);
    }
    if allow_live_signing {
        reasons.insert(RejectionCode::LiveSigningForbidden);
    }
    if legs.is_empty() {
        reasons.insert(RejectionCode::NoRoute);
    }
    if legs.len() > policy.max_route_hops {
        reasons.insert(RejectionCode::MaxHopsExceeded);
    }
    reasons.extend(validate_snapshot(snapshot, legs));

    let mut total_cu: u64 = 0;
    let mut total_accounts: usize = 0;
    for leg in legs {
        let q = &leg.quote;
        if !policy.allowed_programs.contains(q.program_id.as_str()) {
            reasons.insert(RejectionCode::UnknownProgram);
        }
        if q.amount_left_raw != 0 {
            reasons.insert(RejectionCode::AmountLeftNonzero);
        }
        if q.output_after_transfer_fee_raw.unwrap_or(0) == 0 {
            reasons.insert(RejectionCode::InsufficientLiquidity);
        }
        if q.price_impact_bps.unwrap_or(u32::MAX) > policy.max_price_impact_bps {
            reasons.insert(RejectionCode::PriceImpactExceeded);
        }
        if q.fee_rate_precision == 0 {
            reasons.insert(RejectionCode::UnknownFee);
        }
        match q.cu_estimate {
            Some(cu) => total_cu = total_cu.saturating_add(u64::from(cu)),
            None => {
                reasons.insert(RejectionCode::UnknownFee);
            }
        }
        match q.account_count {
            Some(count) => total_accounts = total_accounts.saturating_add(count),
            None => {
                reasons.insert(RejectionCode::UnknownFee);
            }
        }
    }

    if total_cu > u64::from(policy.max_compute_units) {
        reasons.insert(RejectionCode::CuLimitExceeded);
    }
    if total_accounts > policy.max_accounts() {
        reasons.insert(RejectionCode::AccountLimitExceeded);
    }
    if let Some(size) = tx_bytes {
        if size > policy.max_tx_bytes() {
            reasons.insert(RejectionCode::TxSizeExceeded);
        } else if policy.tx_version == TxVersion::V1 && size > policy.base58_max_bytes {
            notes.push("v1 payload >1232 bytes: submit base64, never base58".to_string());
        }
    }

    if let Some(costs) = costs {
        if costs.priority_fee_lamports > policy.max_priority_fee_lamports
            || costs.jito_tip_lamports > policy.max_jito_tip_lamports
        {
            reasons.insert(RejectionCode::FeeLimitExceeded);
        }
    }

    let ledger = build_fee_ledger(legs, &quote_token, flash, costs);
    if !ledger.unknown_components().is_empty() {
        reasons.insert(RejectionCode::UnknownFee);
    }
    if ledger.has_multiple_tokens() {
        reasons.insert(RejectionCode::UnknownFee);
    }

    if let Some(flash) = flash {
        if flash.program_id != policy.flash_loan_program {
            reasons.insert(RejectionCode::UnknownProgram);
        }
        if flash.principal_raw == 0 || flash.principal_raw > policy.max_flash_loan_principal_raw {
            reasons.insert(RejectionCode::PrincipalLimitExceeded);
        }
        if flash.borrow_ix_index >= flash.repay_ix_index {
            reasons.insert(RejectionCode::InvalidInstructionOrder);
        }
        if !instruction_names.is_empty()
            && (instruction_names.len() <= flash.repay_ix_index
                || instruction_names[flash.borrow_ix_index] != policy.flash_borrow_ix
                || instruction_names[flash.repay_ix_index] != policy.flash_repay_ix)
        {
            reasons.insert(RejectionCode::InvalidInstructionOrder);
        }
    } else if policy.require_flash_repay_in_same_tx {
        reasons.insert(RejectionCode::FlashLoanRepayMissing);
    }

    let final_output = legs
        .last()
        .and_then(|leg| leg.quote.output_after_transfer_fee_raw);
    let repay = flash.and_then(FlashLoanTerms::resolved_repay_raw);
    if flash.is_some() && repay.is_none() {
        reasons.insert(RejectionCode::UnknownFee);
    }

    let initial = flash
        .map(|f| f.principal_raw)
        .or_else(|| legs.first().map(|leg| leg.quote.requested_amount_raw));

    let mut gross_profit_raw: Option<i128> = None;
    let mut net_profit_raw: Option<i128> = None;
    if let (Some(final_out), Some(initial)) = (final_output, initial) {
        if let (Some(flash), Some(repay)) = (flash, repay) {
            if repay <= flash.principal_raw {
                reasons.insert(RejectionCode::InvalidInstructionOrder);
            }
            if final_out < repay {
                reasons.insert(RejectionCode::FlashLoanRepayInsufficient);
            }
        }
        // Gross is measured against principal only (`initial`); the flash
        // fee is subtracted exactly once via the explicit ledger total
        // below (`embedded_in_quote: false`). Using `repay`
        // (principal + fee) here would double-count the flash fee.
        let to_i128 = |v: u128| i128::try_from(v).unwrap_or(i128::MAX);
        let gross = to_i128(final_out) - to_i128(initial);
        gross_profit_raw = Some(gross);
        if ledger.unknown_components().is_empty() {
            // Checked variant (PR #11 deprecation): a None here means an
            // explicit component could not be summed (u128 overflow) and the
            // net stays unknown instead of silently saturating.
            if let Some(explicit) = ledger.checked_explicit_total_raw(&quote_token) {
                net_profit_raw = Some(gross - to_i128(explicit));
            }
        }
    }

    let required = policy.required_net_profit_raw();
    match net_profit_raw {
        Some(net) if net >= i128::try_from(required).unwrap_or(i128::MAX) => {}
        _ => {
            reasons.insert(RejectionCode::NoPositiveNetProfit);
        }
    }

    let status = if reasons.is_empty() {
        format!("ALLOW_{}", policy.mode.as_str().to_uppercase())
    } else {
        "REJECT".to_string()
    };
    Decision {
        status,
        reasons: reasons.into_iter().collect(),
        ledger,
        gross_profit_raw,
        net_profit_raw,
        required_net_profit_raw: required,
        notes,
        policy_name: policy.name,
    }
}

/// Convenience helper using the canonical `POLICY_V1`.
pub fn evaluate_default(
    snapshot: &Snapshot,
    legs: &[RouteLeg],
    flash: Option<&FlashLoanTerms>,
    costs: Option<&ExecutionCosts>,
    instruction_names: &[&str],
    tx_bytes: Option<usize>,
) -> Decision {
    evaluate_route(
        snapshot,
        legs,
        &policy_v1(),
        flash,
        costs,
        instruction_names,
        tx_bytes,
        false,
    )
}

use std::collections::{BTreeMap, BTreeSet};

use arbitrage_lab::demo::all_cases;
use arbitrage_lab::engine::{evaluate_route, Snapshot};
use arbitrage_lab::ledger::{
    AmountMode, ExecutionCosts, FlashLoanTerms, NormalizedQuote, RouteLeg,
};
use arbitrage_lab::math::FEE_DENOMINATOR;
use arbitrage_lab::policy::{
    policy_v1, EvidenceLabel, Policy, RejectionCode, TxVersion, KAMINO_FLASH_BORROW_IX,
    KAMINO_FLASH_REPAY_IX, KAMINO_KLEND_PROGRAM, METEORA_DLMM_PROGRAM,
};

fn quote(leg_id: &str, output: Option<u128>, slot: Option<u64>) -> NormalizedQuote {
    NormalizedQuote {
        leg_id: leg_id.to_string(),
        program_id: METEORA_DLMM_PROGRAM.to_string(),
        instruction: "swap2".to_string(),
        input_mint: "X".to_string(),
        output_mint: "Y".to_string(),
        amount_mode: AmountMode::ExactIn,
        requested_amount_raw: 1_000,
        consumed_input_raw: 1_000,
        amount_left_raw: 0,
        fee_token: "Y".to_string(),
        fee_on_input: false,
        fee_rate_precision: FEE_DENOMINATOR,
        required_accounts: vec!["pool_a".to_string()],
        context_slot: slot,
        sdk_version: "test".to_string(),
        evidence_label: EvidenceLabel::DerivedFormula,
        source_ref: "test".to_string(),
        output_before_transfer_fee_raw: output,
        output_after_transfer_fee_raw: output,
        pool_fee_raw: Some(10),
        protocol_fee_share_bps: Some(1_000),
        host_or_referral_fee_raw: Some(0),
        token_transfer_fee_in_raw: Some(0),
        token_transfer_fee_out_raw: Some(0),
        price_impact_bps: Some(5),
        end_price_q64: None,
        hook_accounts: vec![],
        cu_estimate: Some(40_000),
        account_count: Some(20),
        embedded_fee_components: BTreeSet::new(),
    }
}

fn snapshot(slot: Option<u64>) -> Snapshot {
    let mut accounts = BTreeMap::new();
    accounts.insert("pool_a".to_string(), vec![0u8; 64]);
    Snapshot {
        slot,
        accounts,
        current_slot: None,
        captured_at: "test".to_string(),
        ..Snapshot::default()
    }
}

fn flash() -> FlashLoanTerms {
    FlashLoanTerms {
        program_id: KAMINO_KLEND_PROGRAM.to_string(),
        principal_raw: 1_000,
        borrow_ix_index: 0,
        repay_ix_index: 2,
        fee_raw: Some(10),
        repay_amount_raw: None,
        flash_loan_fee_sf: None,
        reserve: "reserve".to_string(),
    }
}

fn costs() -> ExecutionCosts {
    ExecutionCosts {
        base_network_fee_lamports: 5_000,
        priority_fee_lamports: 0,
        jito_tip_lamports: 0,
        resource_fee_lamports: 0,
        sol_quote_price_q64: Some(1),
        quote_token: "Y".to_string(),
    }
}

fn instruction_names() -> Vec<&'static str> {
    vec![KAMINO_FLASH_BORROW_IX, "swap2", KAMINO_FLASH_REPAY_IX]
}

fn eval_with(legs: Vec<RouteLeg>, snap: Snapshot, policy: &Policy) -> arbitrage_lab::Decision {
    evaluate_route(
        &snap,
        &legs,
        policy,
        Some(&flash()),
        Some(&costs()),
        &instruction_names(),
        Some(700),
        false,
    )
}

#[test]
fn demo_cases_include_admitted_and_fail_closed_reject() {
    let cases = all_cases();
    assert_eq!(cases.len(), 3);
    assert!(
        cases[0].1.admitted(),
        "case 1 status: {}",
        cases[0].1.status
    );
    assert_eq!(cases[1].1.status, "REJECT");
    assert!(cases[1].1.reasons.contains(&RejectionCode::MixedSlot));
    assert!(cases[1].1.reasons.contains(&RejectionCode::UnknownFee));
    assert_eq!(cases[2].1.status, "REJECT");
    assert!(cases[2]
        .1
        .reasons
        .contains(&RejectionCode::NoPositiveNetProfit));
}

#[test]
fn live_signing_is_always_forbidden() {
    let legs = vec![RouteLeg {
        quote: quote("A", Some(2_000), Some(42)),
        instruction_index: 1,
    }];
    let decision = evaluate_route(
        &snapshot(Some(42)),
        &legs,
        &policy_v1(),
        Some(&flash()),
        Some(&costs()),
        &instruction_names(),
        Some(700),
        true,
    );
    assert_eq!(decision.status, "REJECT");
    assert!(decision
        .reasons
        .contains(&RejectionCode::LiveSigningForbidden));
}

#[test]
fn unknown_fee_never_becomes_zero() {
    let mut q = quote("A", Some(2_000), Some(42));
    q.token_transfer_fee_out_raw = None;
    let decision = eval_with(
        vec![RouteLeg {
            quote: q,
            instruction_index: 1,
        }],
        snapshot(Some(42)),
        &policy_v1(),
    );
    assert!(decision.reasons.contains(&RejectionCode::UnknownFee));
    assert_eq!(decision.net_profit_raw, None);
}

#[test]
fn embedded_fee_is_not_subtracted_twice() {
    let mut q1 = quote("A", Some(2_000), Some(42));
    q1.embedded_fee_components = BTreeSet::from(["pool_fee".to_string()]);
    let q2 = quote("A", Some(2_000), Some(42));

    let d1 = eval_with(
        vec![RouteLeg {
            quote: q1,
            instruction_index: 1,
        }],
        snapshot(Some(42)),
        &policy_v1(),
    );
    let d2 = eval_with(
        vec![RouteLeg {
            quote: q2,
            instruction_index: 1,
        }],
        snapshot(Some(42)),
        &policy_v1(),
    );
    assert!(d1.admitted() && d2.admitted());
    // d1 does not subtract the 10 raw pool fee again -> net is 10 higher
    assert_eq!(d1.net_profit_raw.unwrap() - d2.net_profit_raw.unwrap(), 10);
}

#[test]
fn flash_fee_is_subtracted_exactly_once_in_engine_net() {
    // Fixture arithmetic: final=2000, principal=1000, flash fee=10,
    // pool fee=10, all other explicit components=0 (lamport costs convert
    // to 0 raw at price_q64=1). Correct net = 2000-1000-10-10 = 980.
    // Regression: gross was computed against repay (principal+fee) and the
    // flash fee was then subtracted again from the explicit total (970).
    let leg = RouteLeg {
        quote: quote("A", Some(2_000), Some(42)),
        instruction_index: 1,
    };
    let decision = eval_with(vec![leg], snapshot(Some(42)), &policy_v1());
    assert_eq!(decision.gross_profit_raw, Some(1_000));
    assert_eq!(decision.net_profit_raw, Some(980));
}

#[test]
fn snapshot_coherence_gates_reject_stale_missing_and_mixed_slots() {
    let leg = RouteLeg {
        quote: quote("A", Some(2_000), Some(42)),
        instruction_index: 1,
    };
    let mut stale = snapshot(Some(42));
    stale.current_slot = Some(45);
    assert!(eval_with(vec![leg.clone()], stale, &policy_v1())
        .reasons
        .contains(&RejectionCode::StaleSnapshot));

    let mut missing = snapshot(Some(42));
    missing.accounts.clear();
    assert!(eval_with(vec![leg.clone()], missing, &policy_v1())
        .reasons
        .contains(&RejectionCode::MissingSnapshot));

    let no_slot = snapshot(None);
    let d = eval_with(vec![leg], no_slot, &policy_v1());
    assert!(d.reasons.contains(&RejectionCode::MissingSnapshot));
    assert!(d.reasons.contains(&RejectionCode::MixedSlot));
}

#[test]
fn runtime_limits_reject_cu_accounts_and_tx_size() {
    let leg = RouteLeg {
        quote: quote("A", Some(2_000), Some(42)),
        instruction_index: 1,
    };
    let mut policy = policy_v1();
    policy.max_compute_units = 10_000;
    assert!(eval_with(vec![leg.clone()], snapshot(Some(42)), &policy)
        .reasons
        .contains(&RejectionCode::CuLimitExceeded));

    let mut policy2 = policy_v1();
    policy2.tx_version = TxVersion::V1;
    policy2.max_inline_accounts_v1 = 10;
    assert!(eval_with(vec![leg.clone()], snapshot(Some(42)), &policy2)
        .reasons
        .contains(&RejectionCode::AccountLimitExceeded));

    let big_tx = evaluate_route(
        &snapshot(Some(42)),
        std::slice::from_ref(&leg),
        &policy_v1(),
        Some(&flash()),
        Some(&costs()),
        &instruction_names(),
        Some(4097),
        false,
    );
    assert!(big_tx.reasons.contains(&RejectionCode::TxSizeExceeded));

    let mut v0 = policy_v1();
    v0.tx_version = TxVersion::V0;
    let v0_big = evaluate_route(
        &snapshot(Some(42)),
        &[leg],
        &v0,
        Some(&flash()),
        Some(&costs()),
        &instruction_names(),
        Some(1300),
        false,
    );
    assert!(v0_big.reasons.contains(&RejectionCode::TxSizeExceeded));
}

#[test]
fn flash_order_and_repay_gates_are_enforced() {
    let leg = RouteLeg {
        quote: quote("A", Some(1_000), Some(42)),
        instruction_index: 1,
    };
    let bad_order = evaluate_route(
        &snapshot(Some(42)),
        std::slice::from_ref(&leg),
        &policy_v1(),
        Some(&flash()),
        Some(&costs()),
        &["swap2", KAMINO_FLASH_BORROW_IX, KAMINO_FLASH_REPAY_IX],
        Some(700),
        false,
    );
    assert!(bad_order
        .reasons
        .contains(&RejectionCode::InvalidInstructionOrder));
    assert!(bad_order
        .reasons
        .contains(&RejectionCode::FlashLoanRepayInsufficient));

    let no_flash = evaluate_route(
        &snapshot(Some(42)),
        &[leg],
        &policy_v1(),
        None,
        Some(&costs()),
        &[],
        Some(700),
        false,
    );
    assert!(no_flash
        .reasons
        .contains(&RejectionCode::FlashLoanRepayMissing));
}

#[test]
fn amount_left_and_unknown_program_are_rejected() {
    let mut q = quote("A", Some(2_000), Some(42));
    q.amount_left_raw = 1;
    q.program_id = "NotAMeteoraProgram".to_string();
    let decision = eval_with(
        vec![RouteLeg {
            quote: q,
            instruction_index: 1,
        }],
        snapshot(Some(42)),
        &policy_v1(),
    );
    assert!(decision.reasons.contains(&RejectionCode::AmountLeftNonzero));
    assert!(decision.reasons.contains(&RejectionCode::UnknownProgram));
}

//! Offline fixtures derived from captured Devnet reports + synthetic teaching leg.
//!
//! NO profitability claim. NO signing. NO live RPC.

use std::collections::{BTreeMap, BTreeSet};

use crate::dlmm::{quote_exact_in, BinState, LbPairParams};
use crate::engine::{Decision, Snapshot};
use crate::ledger::{AmountMode, ExecutionCosts, FlashLoanTerms, NormalizedQuote, RouteLeg};
use crate::math::{FEE_DENOMINATOR, Q64};
use crate::policy::{
    policy_v1, EvidenceLabel, Policy, KAMINO_FLASH_BORROW_IX, KAMINO_FLASH_REPAY_IX,
    KAMINO_KLEND_PROGRAM, METEORA_DLMM_PROGRAM, METEORA_DLMM_PRO_PROGRAM,
};

pub const DEMO_SLOT: u64 = 531_681_263; // DEVNET-DLMM-PRO-QUOTE-REPORT.md:13
pub const DEMO_POOL: &str = "14dugAq7TcLCLpbbcPUQGHbfMtKFXAxL8aDRSnQqKs3J";
pub const DEMO_SOURCE: &str = "Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/DEVNET-DLMM-PRO-QUOTE-REPORT.md (leg A real quote) + synthetic leg B";

#[allow(clippy::too_many_arguments)]
fn quote(
    leg_id: &str,
    program_id: &str,
    instruction: &str,
    input_mint: &str,
    output_mint: &str,
    requested: u128,
    output: Option<u128>,
    slot: Option<u64>,
    pool_fee: Option<u128>,
    transfer_out: Option<u128>,
    cu_estimate: Option<u32>,
    account_count: Option<usize>,
    price_impact_bps: Option<u32>,
) -> NormalizedQuote {
    NormalizedQuote {
        leg_id: leg_id.to_string(),
        program_id: program_id.to_string(),
        instruction: instruction.to_string(),
        input_mint: input_mint.to_string(),
        output_mint: output_mint.to_string(),
        amount_mode: AmountMode::ExactIn,
        requested_amount_raw: requested,
        consumed_input_raw: requested,
        amount_left_raw: 0,
        fee_token: output_mint.to_string(),
        fee_on_input: false,
        fee_rate_precision: FEE_DENOMINATOR,
        required_accounts: vec![
            DEMO_POOL.to_string(),
            "pool_authority".to_string(),
            "oracle".to_string(),
            "reserve_x".to_string(),
            "reserve_y".to_string(),
        ],
        context_slot: slot,
        sdk_version: "@meteora-ag/dlmm-pro-sdk@0.1.4 (captured 2026-12-10; superseded by 0.2.0)"
            .to_string(),
        evidence_label: EvidenceLabel::UnverifiedVersionSensitive,
        source_ref: DEMO_SOURCE.to_string(),
        output_before_transfer_fee_raw: output,
        output_after_transfer_fee_raw: output.map(|v| v - transfer_out.unwrap_or(0)),
        pool_fee_raw: pool_fee,
        protocol_fee_share_bps: Some(1_000),
        host_or_referral_fee_raw: Some(0),
        token_transfer_fee_in_raw: Some(0),
        token_transfer_fee_out_raw: transfer_out,
        price_impact_bps,
        end_price_q64: None,
        hook_accounts: vec![],
        cu_estimate,
        account_count,
        embedded_fee_components: BTreeSet::new(),
    }
}

fn demo_accounts() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (DEMO_POOL.to_string(), vec![0u8; 64]),
        ("pool_authority".to_string(), vec![0u8; 64]),
        ("oracle".to_string(), vec![0u8; 64]),
        ("reserve_x".to_string(), vec![0u8; 64]),
        ("reserve_y".to_string(), vec![0u8; 64]),
    ])
}

fn demo_flash() -> FlashLoanTerms {
    FlashLoanTerms {
        program_id: KAMINO_KLEND_PROGRAM.to_string(),
        principal_raw: 1_000_000,
        borrow_ix_index: 1,
        repay_ix_index: 4,
        fee_raw: Some(100),
        repay_amount_raw: None,
        flash_loan_fee_sf: None,
        reserve: "demo-reserve".to_string(),
    }
}

fn demo_costs(price: Option<u128>) -> ExecutionCosts {
    ExecutionCosts {
        base_network_fee_lamports: 5_000,
        priority_fee_lamports: 20_000,
        jito_tip_lamports: 10_000,
        resource_fee_lamports: 0,
        sol_quote_price_q64: price,
        quote_token: "So11111111111111111111111111111111111111112".to_string(),
    }
}

fn demo_instructions() -> Vec<&'static str> {
    vec![
        "compute_budget",
        KAMINO_FLASH_BORROW_IX,
        "swap",
        "swap",
        KAMINO_FLASH_REPAY_IX,
    ]
}

/// Case 1: real Devnet DLMM Pro leg A numbers + synthetic leg B.
pub fn case_pro_shadow(policy: &Policy) -> (String, Decision) {
    let leg_a = quote(
        "A",
        METEORA_DLMM_PRO_PROGRAM,
        "swap",
        "So11111111111111111111111111111111111111112",
        "EVY9jms5xqkqGt5M3NL8x6wVsDx5X1A42bYTVpQ7Ywqa",
        1_000_000,
        Some(849_179_579),
        Some(DEMO_SLOT),
        Some(10_000), // MM 8,000 + protocol 2,000 from Devnet smoke report
        Some(0),
        Some(40_000),
        Some(17),
        Some(5),
    );
    let leg_b = quote(
        "B",
        METEORA_DLMM_PRO_PROGRAM,
        "swap",
        "EVY9jms5xqkqGt5M3NL8x6wVsDx5X1A42bYTVpQ7Ywqa",
        "So11111111111111111111111111111111111111112",
        849_179_579,
        Some(1_100_000), // synthetic teaching return
        Some(DEMO_SLOT),
        Some(10_000),
        Some(0),
        Some(40_000),
        Some(17),
        Some(5),
    );
    let snapshot = Snapshot {
        slot: Some(DEMO_SLOT),
        accounts: demo_accounts(),
        cluster: "devnet".to_string(),
        captured_at: "2026-12-10".to_string(),
        ..Snapshot::default()
    };
    let legs = vec![
        RouteLeg {
            quote: leg_a,
            instruction_index: 2,
        },
        RouteLeg {
            quote: leg_b,
            instruction_index: 3,
        },
    ];
    let decision = crate::engine::evaluate_route(
        &snapshot,
        &legs,
        policy,
        Some(&demo_flash()),
        Some(&demo_costs(Some(Q64 / 100))),
        &demo_instructions(),
        Some(900),
        false,
    );
    (
        "1) ALLOW_SHADOW - DLMM Pro Devnet quote numbers + synthetic return (NOT a profitability claim)"
            .to_string(),
        decision,
    )
}

/// Case 2: fail-closed — mixed slot + unknown Token-2022 transfer fee + unknown price.
pub fn case_reject_unknown(policy: &Policy) -> (String, Decision) {
    let leg_a = quote(
        "A",
        METEORA_DLMM_PRO_PROGRAM,
        "swap",
        "So11111111111111111111111111111111111111112",
        "EVY9jms5xqkqGt5M3NL8x6wVsDx5X1A42bYTVpQ7Ywqa",
        1_000_000,
        Some(849_179_579),
        Some(DEMO_SLOT),
        Some(10_000),
        Some(0),
        Some(40_000),
        Some(17),
        Some(5),
    );
    let leg_b = quote(
        "B",
        METEORA_DLMM_PRO_PROGRAM,
        "swap",
        "EVY9jms5xqkqGt5M3NL8x6wVsDx5X1A42bYTVpQ7Ywqa",
        "So11111111111111111111111111111111111111112",
        849_179_579,
        Some(1_050_000),
        Some(DEMO_SLOT + 3), // mixed slot
        Some(10_000),
        None, // unknown transfer fee
        Some(40_000),
        Some(17),
        Some(5),
    );
    let snapshot = Snapshot {
        slot: Some(DEMO_SLOT),
        accounts: demo_accounts(),
        cluster: "devnet".to_string(),
        current_slot: Some(DEMO_SLOT + 3),
        ..Snapshot::default()
    };
    let legs = vec![
        RouteLeg {
            quote: leg_a,
            instruction_index: 2,
        },
        RouteLeg {
            quote: leg_b,
            instruction_index: 3,
        },
    ];
    let decision = crate::engine::evaluate_route(
        &snapshot,
        &legs,
        policy,
        Some(&demo_flash()),
        Some(&demo_costs(None)), // unknown SOL/quote conversion
        &demo_instructions(),
        Some(900),
        false,
    );
    (
        "2) REJECT - mixed slot + unknown fee (fail-closed demonstration)".to_string(),
        decision,
    )
}

/// Case 3: multi-bin DLMM (`lb_clmm`) exact-in quote wired into the admission engine.
pub fn case_dlmm_multibin(policy: &Policy) -> (String, Decision) {
    let params = LbPairParams {
        active_id: 0,
        bin_step_bps: 25,
        base_factor: 1_000,
        base_fee_power_factor: 0,
        filter_period: 10,
        decay_period: 120,
        reduction_factor: 5_000,
        variable_fee_control: 0,
        max_volatility_accumulator: 100_000,
        volatility_accumulator: 0,
        volatility_reference: 0,
        index_reference: 0,
        last_update_timestamp: 0,
        protocol_share_bps: 1_000,
        has_referral: false,
        limit_order_mode: false,
        collect_fee_mode: 0,
    };
    let bins = BTreeMap::from([
        (
            0,
            BinState {
                bin_id: 0,
                amount_x: 0,
                amount_y: 1_000,
                liquidity_supply: 1_000,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            },
        ),
        (
            -1,
            BinState {
                bin_id: -1,
                amount_x: 0,
                amount_y: 2_000,
                liquidity_supply: 1_000,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            },
        ),
        (
            -2,
            BinState {
                bin_id: -2,
                amount_x: 0,
                amount_y: 10_000,
                liquidity_supply: 1_000,
                open_order_amount: 0,
                processed_order_remaining_amount: 0,
                limit_order_ask_side: false,
            },
        ),
    ]);
    let q = quote_exact_in(&params, &bins, 5_000, true, 0, 10, (0, None), (0, None))
        .expect("synthetic DLMM fixture must quote");
    assert_eq!(q.bins_crossed, 3);
    assert_eq!(q.amount_left_raw, 0);

    let leg = NormalizedQuote {
        leg_id: "DLMM_MULTIBIN".to_string(),
        program_id: METEORA_DLMM_PROGRAM.to_string(),
        instruction: "swap2".to_string(),
        input_mint: "X".to_string(),
        output_mint: "Y".to_string(),
        amount_mode: AmountMode::ExactIn,
        requested_amount_raw: 5_000,
        consumed_input_raw: q.consumed_input_raw,
        amount_left_raw: q.amount_left_raw,
        fee_token: "Y".to_string(),
        fee_on_input: true,
        fee_rate_precision: FEE_DENOMINATOR,
        required_accounts: vec![DEMO_POOL.to_string(), "oracle".to_string()],
        context_slot: Some(DEMO_SLOT),
        sdk_version: "arbitrage-lab dlmm::quote_exact_in (derived from dlmm-formulas.md)"
            .to_string(),
        evidence_label: EvidenceLabel::DerivedFormula,
        source_ref: "Solana-DeFi-Knowledge/02-METEORA/dlmm-formulas.md".to_string(),
        output_before_transfer_fee_raw: Some(q.output_before_transfer_fee_raw),
        output_after_transfer_fee_raw: Some(q.output_after_transfer_fee_raw),
        pool_fee_raw: Some(q.total_fee_raw),
        protocol_fee_share_bps: Some(1_000),
        host_or_referral_fee_raw: Some(q.fee_split.host_fee),
        token_transfer_fee_in_raw: Some(q.input_transfer_fee_raw),
        token_transfer_fee_out_raw: Some(q.output_transfer_fee_raw),
        price_impact_bps: Some(25),
        end_price_q64: None,
        hook_accounts: vec![],
        cu_estimate: Some(35_000),
        account_count: Some(16),
        embedded_fee_components: BTreeSet::new(),
    };
    let snapshot = Snapshot {
        slot: Some(DEMO_SLOT),
        accounts: demo_accounts(),
        cluster: "devnet".to_string(),
        ..Snapshot::default()
    };
    let costs = ExecutionCosts {
        base_network_fee_lamports: 5_000,
        priority_fee_lamports: 0,
        jito_tip_lamports: 0,
        resource_fee_lamports: 0,
        sol_quote_price_q64: Some(1),
        quote_token: "Y".to_string(),
    };
    let mut stand_alone = policy.clone();
    stand_alone.require_flash_repay_in_same_tx = false; // stand-alone DLMM quote demo
    let decision = crate::engine::evaluate_route(
        &snapshot,
        &[RouteLeg {
            quote: leg,
            instruction_index: 0,
        }],
        &stand_alone,
        None,
        Some(&costs),
        &[],
        Some(600),
        false,
    );
    (
        format!(
            "3) DLMM multi-bin quote ({:?} bins {:?}, total_pool_fee_raw={}) - single swap correctly REJECTed",
            q.bins_crossed, q.visited_bin_ids, q.total_fee_raw
        ),
        decision,
    )
}

pub fn all_cases_with_policy(policy: &Policy) -> Vec<(String, Decision)> {
    vec![
        case_pro_shadow(policy),
        case_reject_unknown(policy),
        case_dlmm_multibin(policy),
    ]
}

pub fn all_cases() -> Vec<(String, Decision)> {
    all_cases_with_policy(&policy_v1())
}

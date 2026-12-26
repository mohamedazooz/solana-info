use arbitrage_lab::borrow_optimizer::{
    optimize_borrow, BorrowBounds, ExactRoute, JitoTerms, NetCostTerms, OptimizerConfig,
    SizingOutcome,
};
use arbitrage_lab::venues::{
    AmmV4State, CpmmNetState, MultiHopRoute, RaydiumAmmV4Route, RaydiumCpmmRoute,
};

fn cpmm(reserve_in: u128, reserve_out: u128) -> CpmmNetState {
    CpmmNetState {
        raw_vault_in: reserve_in,
        raw_vault_out: reserve_out,
        pending_protocol_fee_in: 0,
        pending_fund_fee_in: 0,
        pending_creator_fee_in: 0,
        pending_protocol_fee_out: 0,
        pending_fund_fee_out: 0,
        pending_creator_fee_out: 0,
        trade_fee_rate: 2_500,
        protocol_fee_rate: 0,
        fund_fee_rate: 0,
        token_in_t22_fee_bps: 0,
        token_out_t22_fee_bps: 0,
        token_in_t22_max_fee_raw: None,
        token_out_t22_max_fee_raw: None,
        creator_fee_rate: 0,
        creator_on_input: true,
    }
}

fn costs() -> NetCostTerms {
    NetCostTerms {
        flash_fee_sf: Some(0),
        fixed_external_borrow_raw: Some(0),
        ata_borrow_raw: Some(0),
        jito: JitoTerms::disabled(),
        execution: None,
    }
}

#[test]
fn cpmm_closed_form_seed_is_exact_quote_refined_near_exhaustive_optimum() {
    let first = RaydiumCpmmRoute {
        state: cpmm(10_000_000, 5_000_000),
    };
    let second = RaydiumAmmV4Route {
        state: AmmV4State {
            reserve_coin_net: 5_000_000,
            reserve_pc_net: 10_200_000,
            swap_fee_numerator: 25,
            swap_fee_denominator: 10_000,
        },
        coin_to_pc: true,
    };
    let route = MultiHopRoute {
        legs: vec![&first, &second],
    };
    let candidate = route.analytical_candidates(0, 1, 100_000);
    assert_eq!(candidate.len(), 1);

    let outcome = optimize_borrow(
        &route,
        &BorrowBounds {
            lo_raw: 1,
            policy_cap_raw: 100_000,
            reserve_available_raw: Some(100_000),
            required_net_profit_raw: 1,
        },
        &costs(),
        &OptimizerConfig {
            max_evaluations: 256,
        },
    );

    let SizingOutcome::Optimal(result) = outcome else {
        panic!("expected a sized CPMM cycle");
    };
    assert!(result.profitable);
    assert!(result.evaluations_used <= 256);
    let exhaustive = (1..=100_000u128)
        .filter_map(|loan| {
            route
                .final_out(loan)
                .map(|out| (loan, out as i128 - loan as i128))
        })
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .expect("feasible input range");
    // Integer floor/ceil quote rounding creates a broad equal-profit
    // plateau, so the exact maximizing principal need not equal the
    // continuous stationary point. Compare objective value, not raw size.
    assert!(
        result.net_profit_raw >= exhaustive.1,
        "optimizer net={} exhaustive net={} loan={} exhaustive loan={} candidate={} evals={}",
        result.net_profit_raw,
        exhaustive.1,
        result.best_loan_raw,
        exhaustive.0,
        candidate[0],
        result.evaluations_used
    );
}

#[test]
fn capped_token_2022_fees_disable_closed_form_seed() {
    let mut first = cpmm(10_000_000, 5_000_000);
    first.token_in_t22_fee_bps = 25;
    first.token_in_t22_max_fee_raw = Some(10_000);
    let first = RaydiumCpmmRoute { state: first };
    let second = RaydiumCpmmRoute {
        state: cpmm(5_000_000, 10_200_000),
    };
    let route = MultiHopRoute {
        legs: vec![&first, &second],
    };
    assert!(route.analytical_candidates(0, 1, 100_000).is_empty());
}

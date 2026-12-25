use arbitrage_lab::math::{
    bin_price_q64, dlmm_fee_amount, dlmm_fee_split, dlmm_pro_sqrt_price_q64, dlmm_swap_in_bin,
    dlmm_total_fee_rate, dlmm_variable_fee_rate, kamino_flash_loan_fee, MathError,
    DLMM_MAX_FEE_RATE, FEE_DENOMINATOR, KAMINO_FLASH_FEE_SCALE, Q64,
};

#[test]
fn bin_price_follows_documented_geometric_formula() {
    assert_eq!(bin_price_q64(0, 25).unwrap(), Q64);
    assert_eq!(bin_price_q64(1, 25).unwrap(), (10_025 * Q64) / 10_000);
    assert_eq!(
        bin_price_q64(2, 25).unwrap(),
        (10_025u128.pow(2) * Q64) / 10_000u128.pow(2)
    );
    assert_eq!(bin_price_q64(-1, 25).unwrap(), (10_000 * Q64) / 10_025);
    assert_eq!(bin_price_q64(1, 0), Err(MathError::InvalidRange));
    assert_eq!(bin_price_q64(1, 401), Err(MathError::InvalidRange));
}

#[test]
fn dlmm_bin_swap_rounds_output_down_in_both_directions() {
    let price = (3 * Q64) / 2; // 1.5
    assert_eq!(dlmm_swap_in_bin(10, price, true).unwrap(), 15); // X -> Y
    assert_eq!(dlmm_swap_in_bin(10, price, false).unwrap(), 6); // Y -> X
    assert_eq!(dlmm_swap_in_bin(0, price, true).unwrap(), 0);
    assert_eq!(
        dlmm_swap_in_bin(10, 0, true),
        Err(MathError::DenominatorZero)
    );
}

#[test]
fn dlmm_variable_fee_is_quadratic_and_total_rate_caps_at_10_percent() {
    assert_eq!(dlmm_variable_fee_rate(100, 25, 0).unwrap(), 0);
    let v1 = dlmm_variable_fee_rate(100, 25, 1_000_000_000).unwrap();
    let v2 = dlmm_variable_fee_rate(200, 25, 1_000_000_000).unwrap();
    assert_eq!(v1, 62_500);
    assert_eq!(v2, 250_000);
    assert_eq!(v2, v1 * 4);
    assert_eq!(
        dlmm_total_fee_rate(1_000_000, 0, 25, 100, DLMM_MAX_FEE_RATE).unwrap(),
        1_000_000
    );
    assert_eq!(
        dlmm_total_fee_rate(500_000_000, 500_000, 400, 10_000_000, DLMM_MAX_FEE_RATE).unwrap(),
        DLMM_MAX_FEE_RATE
    );
}

#[test]
fn dlmm_fee_included_vs_added_on_top() {
    let rate = 10_000_000; // 1%
    assert_eq!(dlmm_fee_amount(1_000_000, rate, true).unwrap(), 10_000);
    assert_eq!(dlmm_fee_amount(1_000_000, rate, false).unwrap(), 10_102);
    assert_eq!(dlmm_fee_amount(1_000_000, 0, true).unwrap(), 0);
    assert_eq!(
        dlmm_fee_amount(100, FEE_DENOMINATOR, false),
        Err(MathError::InvalidRange)
    );
}

#[test]
fn dlmm_fee_split_conserves_trading_fee() {
    let split = dlmm_fee_split(10_000, 1_000, true, 10_000, 10_000, false).unwrap();
    assert_eq!(split.mm_lp_fee, 9_000);
    assert_eq!(split.protocol_treasury_fee, 800);
    assert_eq!(split.host_fee, 200);
    assert_eq!(split.limit_order_maker_fee, 0);
    assert_eq!(
        split.mm_lp_fee
            + split.protocol_treasury_fee
            + split.host_fee
            + split.limit_order_maker_fee,
        10_000
    );

    let no_ref = dlmm_fee_split(10_000, 1_000, false, 10_000, 10_000, false).unwrap();
    assert_eq!(no_ref.host_fee, 0);
    assert_eq!(no_ref.protocol_treasury_fee, 1_000);

    let launch = dlmm_fee_split(10_000, 2_000, false, 10_000, 10_000, false).unwrap();
    assert_eq!(launch.mm_lp_fee, 8_000);
    assert_eq!(launch.protocol_treasury_fee, 2_000);

    let mixed = dlmm_fee_split(10_000, 1_000, false, 6_000, 10_000, true).unwrap();
    assert_eq!(mixed.limit_order_maker_fee, 2_000);
    assert_eq!(mixed.mm_lp_fee, 5_400);
    assert_eq!(
        mixed.mm_lp_fee
            + mixed.protocol_treasury_fee
            + mixed.host_fee
            + mixed.limit_order_maker_fee,
        10_000
    );
}

#[test]
fn dlmm_pro_sqrt_price_is_monotonic_around_tick_zero() {
    assert_eq!(dlmm_pro_sqrt_price_q64(0).unwrap(), Q64);
    assert!(dlmm_pro_sqrt_price_q64(1).unwrap() > Q64);
    assert!(dlmm_pro_sqrt_price_q64(-1).unwrap() < Q64);
}

#[test]
fn kamino_flash_fee_matches_u68f60_half_away_from_zero() {
    let sf = ((KAMINO_FLASH_FEE_SCALE * 10) / 10_000) as u64; // 0.1% in U68F60
    assert_eq!(kamino_flash_loan_fee(1_000_000, sf).unwrap(), 1_000);
    assert_eq!(kamino_flash_loan_fee(1_000_000, 0).unwrap(), 0);
    assert_eq!(kamino_flash_loan_fee(10, sf).unwrap(), 1); // floored at 1 raw unit
    assert_eq!(kamino_flash_loan_fee(1, sf), Err(MathError::BorrowTooSmall));
    assert_eq!(
        kamino_flash_loan_fee(1_000_000, u64::MAX),
        Err(MathError::FlashLoanDisabled)
    );
    assert_eq!(
        kamino_flash_loan_fee(1_000_000, KAMINO_FLASH_FEE_SCALE as u64),
        Err(MathError::BorrowTooSmall)
    );
}

#[test]
fn lamports_to_quote_overflow_is_unknown_not_panic_or_wrap() {
    use arbitrage_lab::ledger::{lamports_to_quote, ExecutionCosts};
    let costs = ExecutionCosts {
        base_network_fee_lamports: 0,
        priority_fee_lamports: 0,
        jito_tip_lamports: 0,
        resource_fee_lamports: 0,
        // Absurd same-snapshot price: u64::MAX lamports * price overflows u128.
        sol_quote_price_q64: Some(u128::MAX),
        quote_token: "WSOL".to_string(),
    };
    assert_eq!(lamports_to_quote(u64::MAX, &costs).unwrap(), None);
    let sane = ExecutionCosts {
        sol_quote_price_q64: Some(Q64), // 1 quote raw per lamport
        ..costs
    };
    assert_eq!(lamports_to_quote(12_345, &sane).unwrap(), Some(12_345));
}

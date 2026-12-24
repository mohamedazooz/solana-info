use std::collections::BTreeMap;

use arbitrage_lab::dlmm::{
    bin_array_index, bin_offset_in_array, quote_exact_in, requires_bitmap_extension, BinState,
    DlmmError, LbPairParams, INLINE_BITMAP_MAX_INDEX, INLINE_BITMAP_MIN_INDEX,
};

fn base_params() -> LbPairParams {
    LbPairParams {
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
        fee_on_input: true,
    }
}

fn bins() -> BTreeMap<i32, BinState> {
    BTreeMap::from([
        (
            0,
            BinState {
                bin_id: 0,
                amount_x: 0,
                amount_y: 1_000,
                liquidity_supply: 1_000,
                open_order_amount: 0,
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
            },
        ),
    ])
}

#[test]
fn single_bin_quote_respects_fee_on_input_formula() {
    let p = base_params();
    let mut single = BTreeMap::new();
    single.insert(
        0,
        BinState {
            bin_id: 0,
            amount_x: 0,
            amount_y: 10_000,
            liquidity_supply: 10_000,
            open_order_amount: 0,
        },
    );
    // base_fee_rate = 1000 * 25 * 10 = 250_000 (0.025%)
    assert_eq!(p.base_fee_rate().unwrap(), 250_000);
    let q = quote_exact_in(&p, &single, 1_000, true, 0, 5, 0, 0).unwrap();
    assert_eq!(q.bins_crossed, 1);
    assert_eq!(q.amount_left_raw, 0);
    assert_eq!(q.total_fee_rate, 250_000);
    // ceil(1000 * 250000 / 1e9) = 1; net input 999; price = Q64 -> out 999
    assert_eq!(q.total_fee_raw, 1);
    assert_eq!(q.output_before_transfer_fee_raw, 999);
    assert_eq!(q.consumed_input_raw, 1_000);
}

#[test]
fn multi_bin_traversal_walks_down_and_conserves_fee_split() {
    let q = quote_exact_in(&base_params(), &bins(), 5_000, true, 0, 10, 0, 0).unwrap();
    assert_eq!(q.visited_bin_ids, vec![0, -1, -2]);
    assert_eq!(q.bins_crossed, 3);
    assert_eq!(q.amount_left_raw, 0);
    assert_eq!(q.consumed_input_raw, 5_000);
    let split_sum = q.fee_split.mm_lp_fee
        + q.fee_split.limit_order_maker_fee
        + q.fee_split.protocol_treasury_fee
        + q.fee_split.host_fee;
    assert_eq!(split_sum, q.total_fee_raw);
}

#[test]
fn insufficient_liquidity_leaves_amount_left_nonzero_for_engine_rejection() {
    // max_bins=3 bounds the walk to the three loaded bins; leftover is explicit.
    let q = quote_exact_in(&base_params(), &bins(), 100_000, true, 0, 3, 0, 0).unwrap();
    assert!(q.amount_left_raw > 0);
    assert_eq!(q.bins_crossed, 3);
}

#[test]
fn missing_bin_array_is_incomplete_state_not_zero_liquidity() {
    assert_eq!(
        quote_exact_in(&base_params(), &bins(), 100_000, true, 0, 10, 0, 0),
        Err(DlmmError::IncompleteState)
    );
}

#[test]
fn bin_array_index_and_bitmap_window_match_documented_layout() {
    assert_eq!(bin_array_index(0), 0);
    assert_eq!(bin_array_index(69), 0);
    assert_eq!(bin_array_index(70), 1);
    assert_eq!(bin_array_index(-1), -1);
    assert_eq!(bin_array_index(-70), -1);
    assert_eq!(bin_array_index(-71), -2);
    assert_eq!(bin_offset_in_array(-1), 69);
    assert_eq!(bin_offset_in_array(70), 0);
    assert!(!requires_bitmap_extension(INLINE_BITMAP_MIN_INDEX));
    assert!(!requires_bitmap_extension(INLINE_BITMAP_MAX_INDEX));
    assert!(requires_bitmap_extension(-513));
    assert!(requires_bitmap_extension(512));
}

#[test]
fn protocol_share_is_read_live_not_hardcoded() {
    let mut big = BTreeMap::new();
    big.insert(
        0,
        BinState {
            bin_id: 0,
            amount_x: 0,
            amount_y: 10_000_000,
            liquidity_supply: 10_000_000,
            open_order_amount: 0,
        },
    );
    let mut p = base_params();
    p.protocol_share_bps = 500; // IDL creation default
    let q500 = quote_exact_in(&p, &big, 1_000_000, true, 0, 1, 0, 0).unwrap();
    p.protocol_share_bps = 2_500; // max allowed (MAX_PROTOCOL_SHARE)
    let q2500 = quote_exact_in(&p, &big, 1_000_000, true, 0, 1, 0, 0).unwrap();
    assert!(q2500.fee_split.protocol_treasury_fee > q500.fee_split.protocol_treasury_fee);
    assert!(q2500.fee_split.mm_lp_fee < q500.fee_split.mm_lp_fee);
}

#[test]
fn token_2022_transfer_fees_are_separate_from_pool_fees() {
    let q = quote_exact_in(&base_params(), &bins(), 1_000, true, 0, 10, 100, 100).unwrap();
    // 100 bps = 1% transfer fee on input and output
    assert_eq!(q.input_transfer_fee_raw, 10);
    assert_eq!(q.consumed_input_raw, 990);
    assert_eq!(
        q.output_after_transfer_fee_raw + q.output_transfer_fee_raw,
        q.output_before_transfer_fee_raw
    );
    assert!(q.total_fee_raw > 0);
}

#[test]
fn volatility_decay_follows_three_documented_regimes() {
    let mut p = base_params();
    p.volatility_accumulator = 40_000;
    p.index_reference = -3;
    p.active_id = 0;
    // elapsed < filter_period -> keep reference (0) + distance(3 bins) * 10_000
    assert_eq!(p.updated_volatility(5), 30_000);
    // filter_period <= elapsed < decay_period -> accumulator * reduction / 10_000 + distance
    assert_eq!(p.updated_volatility(20), 50_000); // 20_000 + 30_000
                                                  // elapsed >= decay_period -> reference = 0 + distance * 10_000
    assert_eq!(p.updated_volatility(200), 30_000);
    p.max_volatility_accumulator = 1_000_000;
    assert_eq!(p.updated_volatility(200), 30_000);
}

#[test]
fn invalid_bin_step_is_rejected() {
    let mut p = base_params();
    p.bin_step_bps = 401;
    assert!(quote_exact_in(&p, &bins(), 100, true, 0, 10, 0, 0).is_err());
}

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
        collect_fee_mode: 0,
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
            processed_order_remaining_amount: 0,
            limit_order_ask_side: false,
        },
    );
    // base_fee_rate = 1000 * 25 * 10 = 250_000 (0.025%)
    assert_eq!(p.base_fee_rate().unwrap(), 250_000);
    let q = quote_exact_in(&p, &single, 1_000, true, 0, 5, (0, None), (0, None)).unwrap();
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
    let q = quote_exact_in(
        &base_params(),
        &bins(),
        5_000,
        true,
        0,
        10,
        (0, None),
        (0, None),
    )
    .unwrap();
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
    let q = quote_exact_in(
        &base_params(),
        &bins(),
        100_000,
        true,
        0,
        3,
        (0, None),
        (0, None),
    )
    .unwrap();
    assert!(q.amount_left_raw > 0);
    assert_eq!(q.bins_crossed, 3);
}

#[test]
fn missing_bin_array_is_incomplete_state_not_zero_liquidity() {
    assert_eq!(
        quote_exact_in(
            &base_params(),
            &bins(),
            100_000,
            true,
            0,
            10,
            (0, None),
            (0, None)
        ),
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
            processed_order_remaining_amount: 0,
            limit_order_ask_side: false,
        },
    );
    let mut p = base_params();
    p.protocol_share_bps = 500; // IDL creation default
    let q500 = quote_exact_in(&p, &big, 1_000_000, true, 0, 1, (0, None), (0, None)).unwrap();
    p.protocol_share_bps = 2_500; // max allowed (MAX_PROTOCOL_SHARE)
    let q2500 = quote_exact_in(&p, &big, 1_000_000, true, 0, 1, (0, None), (0, None)).unwrap();
    assert!(q2500.fee_split.protocol_treasury_fee > q500.fee_split.protocol_treasury_fee);
    assert!(q2500.fee_split.mm_lp_fee < q500.fee_split.mm_lp_fee);
}

#[test]
fn token_2022_transfer_fees_are_separate_from_pool_fees() {
    let q = quote_exact_in(
        &base_params(),
        &bins(),
        1_000,
        true,
        0,
        10,
        (100, None),
        (100, None),
    )
    .unwrap();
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
    assert_eq!(p.updated_volatility(5).unwrap(), 30_000);
    // filter_period <= elapsed < decay_period -> decayed accumulator
    // (20_000) and index_reference RESETS to active_id (distance 0) per
    // SDK `update_references` — old expectation 50_000 used stored ref.
    assert_eq!(p.updated_volatility(20).unwrap(), 20_000);
    // elapsed >= decay_period -> decayed reference 0 + distance 0 (reset)
    assert_eq!(p.updated_volatility(200).unwrap(), 0);
    p.max_volatility_accumulator = 1_000_000;
    assert_eq!(p.updated_volatility(200).unwrap(), 0);
}

/// Direction-of-walk volatility (program formula): accumulator is
/// recomputed per bin as decayed_reference + |index_reference − bin|×10_000.
/// Walking TOWARD the reference bin (swap X→Y from active 0 toward
/// index_reference −2, in the decay window) must DECREASE the
/// accumulator — the old "+10_000 per crossing" accumulation is wrong.
#[test]
fn volatility_recomputed_from_decayed_reference_toward_index_reference() {
    use arbitrage_lab::math::{dlmm_total_fee_rate, DLMM_MAX_FEE_RATE};
    let mut p = base_params();
    p.index_reference = -2;
    p.volatility_accumulator = 40_000;
    p.volatility_reference = 99_999; // must be IGNORED in decay window
    p.variable_fee_control = 1_000;
    // now=50: filter(10) <= 50 < decay(120) -> decayed ref = 40_000*5_000/10_000 = 20_000,
    // and update_references RESETS the reference bin to active_id (0):
    // distance grows again walking away from the reset point.
    assert_eq!(p.decayed_volatility_reference(50).unwrap(), 20_000);
    assert_eq!(p.volatility_at(50, 0).unwrap(), 20_000);
    assert_eq!(p.volatility_at(50, -1).unwrap(), 30_000);
    assert_eq!(p.volatility_at(50, -2).unwrap(), 40_000);
    // Fresh regime (elapsed < filter): stored index_reference stands and
    // walking toward it DECREASES the accumulator.
    let mut p_fresh = p.clone();
    p_fresh.volatility_reference = 20_000;
    assert_eq!(p_fresh.volatility_at(5, 0).unwrap(), 40_000);
    assert_eq!(p_fresh.volatility_at(5, -1).unwrap(), 30_000);
    assert_eq!(p_fresh.volatility_at(5, -2).unwrap(), 20_000);

    let base = p.base_fee_rate().expect("base fee");
    let rate_at = |accum: u128| {
        dlmm_total_fee_rate(
            base,
            accum,
            u128::from(p.bin_step_bps),
            p.variable_fee_control,
            DLMM_MAX_FEE_RATE,
        )
        .expect("rate")
    };
    // Small quote staying in bin 0 at now=50 (reference reset to active):
    // rate at accumulator 20_000.
    let q0 =
        quote_exact_in(&p, &bins(), 100, true, 50, 10, (0, None), (0, None)).expect("bin0 quote");
    assert_eq!(q0.total_fee_rate, rate_at(20_000));
    // Large quote walking 0 -> -1 -> -2 at now=50: last-bin accumulator
    // is 40_000 (distance from reset reference), NOT 20_000 (stored ref).
    let q2 = quote_exact_in(&p, &bins(), 5_000, true, 50, 10, (0, None), (0, None))
        .expect("walking quote");
    assert_eq!(q2.total_fee_rate, rate_at(40_000));
    // Fresh regime (now=5 < filter): walking toward stored reference -2
    // DECREASES the accumulator; last-bin rate at 20_000.
    let qf = quote_exact_in(&p_fresh, &bins(), 5_000, true, 5, 10, (0, None), (0, None))
        .expect("fresh walk");
    assert_eq!(qf.total_fee_rate, rate_at(20_000));
    assert!(q2.total_fee_rate > q0.total_fee_rate);
}

/// SDK layered fill (commons quote.rs): MM first, then processed limit
/// orders, then open orders — direction-gated by `limit_order_ask_side`.
/// Hand values: rate 2.5%, in 2000. Bin0: MM 1000 + processed 500 fully
/// consumed (exhausted -> fee gross-up 39, gross consumed 1539); bin-1
/// partial (fee 12). Split via SDK `split_fee` (mm_fee ceil by excluded
/// mm share; LO maker 50% floor only when an LO actually filled).
#[test]
fn dlmm_limit_order_layers_fill_mm_then_processed_then_open() {
    let mut p = base_params();
    p.base_factor = 100_000; // base rate = 100000*25*10 = 25_000_000 (2.5%)
    p.limit_order_mode = true;
    let mk_bins = |ask_side: bool| {
        BTreeMap::from([
            (
                0,
                BinState {
                    bin_id: 0,
                    amount_x: 0,
                    amount_y: 1_000,
                    liquidity_supply: 1_000,
                    open_order_amount: 0,
                    processed_order_remaining_amount: 500,
                    limit_order_ask_side: ask_side,
                },
            ),
            (
                -1,
                BinState {
                    bin_id: -1,
                    amount_x: 0,
                    amount_y: 100_000,
                    liquidity_supply: 100_000,
                    open_order_amount: 0,
                    processed_order_remaining_amount: 0,
                    limit_order_ask_side: false,
                },
            ),
        ])
    };
    // Bid-side orders (ask_side=false) fill on X->Y swaps.
    let q = quote_exact_in(
        &p,
        &mk_bins(false),
        2_000,
        true,
        0,
        10,
        (0, None),
        (0, None),
    )
    .expect("layered quote");
    assert_eq!(q.consumed_input_raw, 2_000);
    assert_eq!(q.amount_left_raw, 0);
    assert_eq!(q.output_after_transfer_fee_raw, 1_947);
    assert_eq!(q.total_fee_raw, 51);
    assert_eq!(q.fee_split.mm_lp_fee, 35);
    assert_eq!(q.fee_split.limit_order_maker_fee, 6);
    assert_eq!(q.fee_split.protocol_treasury_fee, 10);
    assert_eq!(q.fee_split.host_fee, 0);
    // Ask-side orders do NOT fill on X->Y: bin0 contributes MM 1000 only.
    let q2 = quote_exact_in(&p, &mk_bins(true), 2_000, true, 0, 10, (0, None), (0, None))
        .expect("ask-side quote");
    assert_eq!(q2.consumed_input_raw, 2_000);
    assert_eq!(q2.output_after_transfer_fee_raw, 1_946);
    assert_eq!(q2.fee_split.limit_order_maker_fee, 0);
}

#[test]
fn invalid_bin_step_is_rejected() {
    let mut p = base_params();
    p.bin_step_bps = 401;
    assert!(quote_exact_in(&p, &bins(), 100, true, 0, 10, (0, None), (0, None)).is_err());
}


#[test]
fn dlmm_quote_small_amount_sweep_is_monotone_and_fee_conserving() {
    let p = base_params();
    let mut deep = BTreeMap::new();
    // swap_for_y=true walks DOWN from active_id=0, so the deep fixture must
    // cover bins -8..=0. (Bins 0..8 with a downward walk previously relied
    // on the removed price-before-liquidity ordering to fail early.)
    for id in -8..=0 {
        deep.insert(id, BinState {
            bin_id: id,
            amount_x: 100_000,
            amount_y: 100_000,
            liquidity_supply: 100_000,
            open_order_amount: 0,
            processed_order_remaining_amount: 0,
            limit_order_ask_side: false,
        });
    }
    let mut previous_out = 0u128;
    for amount in 1..=10_000u128 {
        let q = quote_exact_in(&p, &deep, amount, true, 0, 8, (0, None), (0, None))
            .expect("deep fixture should fully consume small inputs");
        // Dust-size inputs can round to zero output in the first bin and be
        // walked past every bin without consuming; anything that DOES quote
        // must be fully consumed, monotone, and fee-conserving.
        if q.consumed_input_raw == 0 {
            assert_eq!(q.amount_left_raw, amount, "amount={amount}");
            assert_eq!(q.output_after_transfer_fee_raw, 0, "amount={amount}");
            continue;
        }
        assert_eq!(q.amount_left_raw, 0, "amount={amount}");
        assert_eq!(q.consumed_input_raw, amount, "amount={amount}");
        assert!(q.output_after_transfer_fee_raw >= previous_out, "output regressed at {amount}");
        previous_out = q.output_after_transfer_fee_raw;
        let split = q.fee_split.mm_lp_fee
            .checked_add(q.fee_split.limit_order_maker_fee).unwrap()
            .checked_add(q.fee_split.protocol_treasury_fee).unwrap()
            .checked_add(q.fee_split.host_fee).unwrap();
        assert_eq!(split, q.total_fee_raw, "fee split mismatch at {amount}");
        assert_eq!(
            q.output_before_transfer_fee_raw.checked_sub(q.output_transfer_fee_raw),
            Some(q.output_after_transfer_fee_raw),
            "transfer fee conservation at {amount}"
        );
    }
    // A size that actually fills must exist in the sweep range and be monotone.
    assert!(previous_out > 0, "sweep never produced a fill");
}

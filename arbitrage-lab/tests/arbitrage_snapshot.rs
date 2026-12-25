use arbitrage_lab::decode::{
    base64_decode, decode_bin_array, decode_lb_pair, parse_snapshot_text, DecodeError,
    SnapshotBundle, BIN_ARRAY_DISCRIMINATOR, BITMAP_EXTENSION_DISCRIMINATOR, LB_PAIR_DISCRIMINATOR,
};
use arbitrage_lab::dlmm::DlmmError;

const POOL: [u8; 32] = [7u8; 32];

fn put_u16(b: &mut [u8], body_off: usize, v: u16) {
    b[8 + body_off..8 + body_off + 2].copy_from_slice(&v.to_le_bytes());
}
fn put_u32(b: &mut [u8], body_off: usize, v: u32) {
    b[8 + body_off..8 + body_off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_i32(b: &mut [u8], body_off: usize, v: i32) {
    b[8 + body_off..8 + body_off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(b: &mut [u8], body_off: usize, v: u64) {
    b[8 + body_off..8 + body_off + 8].copy_from_slice(&v.to_le_bytes());
}
fn put_i64(b: &mut [u8], body_off: usize, v: i64) {
    b[8 + body_off..8 + body_off + 8].copy_from_slice(&v.to_le_bytes());
}

fn make_lb_pair() -> Vec<u8> {
    let mut b = vec![0u8; 904];
    b[..8].copy_from_slice(&LB_PAIR_DISCRIMINATOR);
    put_u16(&mut b, 0, 1_000); // base_factor
    put_u16(&mut b, 2, 10); // filter_period
    put_u16(&mut b, 4, 120); // decay_period
    put_u16(&mut b, 6, 5_000); // reduction_factor
    put_u32(&mut b, 8, 0); // variable_fee_control
    put_u32(&mut b, 12, 100_000); // max_volatility_accumulator
    put_u16(&mut b, 24, 750); // protocol_share (non-default, must read live)
    b[8 + 26] = 0; // base_fee_power_factor
    b[8 + 27] = 0; // function_type = Undetermined/standard (live mainnet pools; LM=1 also accepted)
    b[8 + 28] = 0; // collect_fee_mode = InputOnly
    b[8 + 67] = 3; // pair_type PermissionlessV2
    put_i32(&mut b, 68, 0); // active_id
    put_u16(&mut b, 72, 25); // bin_step
    b[8 + 74] = 0; // status Enabled
    for i in 0..32 {
        b[8 + 80 + i] = 0x11; // token_x_mint (account offset 88)
        b[8 + 112 + i] = 0x22; // token_y_mint (account offset 120)
        b[8 + 144 + i] = 0x33; // reserve_x
        b[8 + 176 + i] = 0x44; // reserve_y
    }
    b
}

fn make_bin_array(index: i64, pool: [u8; 32], amounts_y: &[(usize, u64)]) -> Vec<u8> {
    let mut b = vec![0u8; 10136];
    b[..8].copy_from_slice(&BIN_ARRAY_DISCRIMINATOR);
    put_i64(&mut b, 0, index);
    b[8 + 8] = 2; // version V2
    b[8 + 16..8 + 48].copy_from_slice(&pool);
    for &(offset, amount_y) in amounts_y {
        put_u64(&mut b, 48 + offset * 144 + 8, amount_y);
    }
    b
}

fn make_extension(pool: [u8; 32]) -> Vec<u8> {
    let mut b = vec![0u8; 1576];
    b[..8].copy_from_slice(&BITMAP_EXTENSION_DISCRIMINATOR);
    b[8..8 + 32].copy_from_slice(&pool);
    b
}

fn b64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut vals = [0u32; 3];
        for (i, &c) in chunk.iter().enumerate() {
            vals[i] = u32::from(c);
        }
        let triple = (vals[0] << 16) | (vals[1] << 8) | vals[2];
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn bundle() -> SnapshotBundle {
    let mut bin_arrays = std::collections::BTreeMap::new();
    bin_arrays.insert(
        0,
        decode_bin_array(&make_bin_array(0, POOL, &[(0, 1_000)])).unwrap(),
    );
    bin_arrays.insert(
        -1,
        decode_bin_array(&make_bin_array(-1, POOL, &[(69, 2_000)])).unwrap(),
    );
    SnapshotBundle {
        slot: 42,
        pool_address: POOL,
        lb_pair: decode_lb_pair(&make_lb_pair()).unwrap(),
        bin_arrays,
        bitmap_extension: None,
    }
}

#[test]
fn lb_pair_offsets_and_live_protocol_share() {
    let d = decode_lb_pair(&make_lb_pair()).unwrap();
    assert_eq!(d.token_x_mint, [0x11u8; 32]);
    assert_eq!(d.token_y_mint, [0x22u8; 32]);
    assert_eq!(d.params.protocol_share_bps, 750);
    assert_eq!(d.params.active_id, 0);
    assert_eq!(d.params.bin_step_bps, 25);
    assert_eq!(d.params.collect_fee_mode, 0);
    assert!(d.params.fee_on_input_for(true));
    assert!(d.params.fee_on_input_for(false));
    assert!(!d.params.limit_order_mode);
    assert_eq!(d.pair_type, 3);
}

#[test]
fn lb_pair_rejects_truncated_bad_disc_disabled_and_bad_modes() {
    assert_eq!(
        decode_lb_pair(&[0u8; 100]),
        Err(DecodeError::TooShort {
            needed: 904,
            actual: 100
        })
    );
    let mut bad = make_lb_pair();
    bad[0] ^= 0xFF;
    assert_eq!(
        decode_lb_pair(&bad),
        Err(DecodeError::BadDiscriminator { account: "LbPair" })
    );
    let mut disabled = make_lb_pair();
    disabled[8 + 74] = 1;
    assert_eq!(decode_lb_pair(&disabled), Err(DecodeError::PoolDisabled));
    let mut bad_mode = make_lb_pair();
    bad_mode[8 + 28] = 9;
    assert_eq!(
        decode_lb_pair(&bad_mode),
        Err(DecodeError::InvalidField {
            field: "collect_fee_mode"
        })
    );
}

#[test]
fn bin_array_decodes_processed_order_amount_and_ask_side() {
    let mut raw = make_bin_array(0, POOL, &[]);
    let bin_offset = 8 + 48;
    raw[bin_offset + 128..bin_offset + 136].copy_from_slice(&777u64.to_le_bytes());
    raw[bin_offset + 140] = 1;

    let decoded = decode_bin_array(&raw).unwrap();
    assert_eq!(decoded.bins[0].processed_order_remaining_amount, 777);
    assert!(decoded.bins[0].limit_order_ask_side);
}

#[test]
fn snapshot_expands_negative_bin_ids_correctly() {
    let (params, bins) = bundle().to_quote_inputs().unwrap();
    assert_eq!(params.protocol_share_bps, 750);
    assert_eq!(bins.len(), 140);
    assert_eq!(bins.get(&0).unwrap().amount_y, 1_000);
    assert_eq!(bins.get(&-1).unwrap().amount_y, 2_000);
    assert_eq!(bins.get(&-70).unwrap().amount_y, 0);
}

#[test]
fn wrong_pool_and_bitmap_extension_gates() {
    let mut wrong = bundle();
    wrong.bin_arrays.insert(
        5,
        decode_bin_array(&make_bin_array(5, [9u8; 32], &[(0, 1)])).unwrap(),
    );
    assert_eq!(wrong.to_quote_inputs(), Err(DecodeError::WrongPool));

    let mut far = bundle();
    far.bin_arrays.insert(
        600,
        decode_bin_array(&make_bin_array(600, POOL, &[(0, 1)])).unwrap(),
    );
    assert_eq!(
        far.to_quote_inputs(),
        Err(DecodeError::BitmapExtensionRequired)
    );
    far.bitmap_extension =
        Some(arbitrage_lab::decode::decode_bitmap_extension(&make_extension(POOL)).unwrap());
    assert!(far.to_quote_inputs().is_ok());
}

#[test]
fn snapshot_quote_matches_direct_multi_bin_quote() {
    // Active bin array (index 0) missing entirely -> IncompleteState, never zero liquidity.
    let mut missing_active = bundle();
    missing_active.bin_arrays.remove(&0);
    assert_eq!(
        missing_active.quote_exact_in(1_000, true, 0, 10),
        Err(DlmmError::IncompleteState)
    );

    // Arrays loaded but only 3000 Y available for 5000 in -> explicit amount_left.
    let partial = bundle().quote_exact_in(5_000, true, 0, 10).unwrap();
    assert!(partial.amount_left_raw > 0);
    assert_eq!(partial.visited_bin_ids, vec![0, -1]);

    let mut full = bundle();
    full.bin_arrays.insert(
        -1,
        decode_bin_array(&make_bin_array(-1, POOL, &[(69, 2_000), (68, 10_000)])).unwrap(),
    );
    let q2 = full.quote_exact_in(5_000, true, 0, 10).unwrap();
    assert_eq!(q2.amount_left_raw, 0);
    assert_eq!(q2.visited_bin_ids, vec![0, -1, -2]);
}

#[test]
fn parse_snapshot_text_and_base64() {
    assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
    assert_eq!(base64_decode("aGVsbG8"), Err(DecodeError::InvalidBase64));
    assert_eq!(base64_decode("####"), Err(DecodeError::InvalidBase64));
    let text = format!(
        "slot=42\npool={}\nlb_pair={}\nbin_array_0={}\nbin_array_-1={}\n",
        b64_encode(&POOL),
        b64_encode(&make_lb_pair()),
        b64_encode(&make_bin_array(0, POOL, &[(0, 1_000)])),
        b64_encode(&make_bin_array(-1, POOL, &[(69, 2_000)])),
    );
    let parsed = parse_snapshot_text(&text).unwrap();
    assert_eq!(parsed.slot, 42);
    assert_eq!(parsed.bin_arrays.len(), 2);
}

//! Offline CLI: `cargo run --quiet -- --demo [--json] [--max-cu N] [--tx-version v0|v1]`
//!
//! No network, no keypair, no signing, no RPC submission.

use std::process::ExitCode;

use arbitrage_lab::decode::parse_snapshot_text;
use arbitrage_lab::demo::all_cases_with_policy;
use arbitrage_lab::policy::{policy_v1, TxVersion};

fn print_help() {
    println!(
        "arbitrage-lab (Rust, offline fail-closed decision lab)\n\n\
         Usage: arbitrage-lab --demo [--json] [--max-cu <u32>] [--tx-version <v0|v1>]\n\
         arbitrage-lab decode-quote --snapshot-file <path> --amount-in <u128> [--swap-for-y|--swap-for-x] [--referral]\n\n\
         Options:\n\
           --demo              Run built-in offline fixtures (required)\n\
           --json              Emit machine-readable JSON\n\
           --max-cu <u32>      Override max compute units (<= 1,400,000)\n\
           --tx-version <ver>  v0 (1232B, ALT) or v1 (4096B, no ALT)\n\
           -h, --help          Show this help\n\n\
         This CLI NEVER signs or submits transactions."
    );
}

fn run_decode_quote(args: &[String]) -> ExitCode {
    let mut file: Option<&str> = None;
    let mut amount_in: Option<u128> = None;
    let mut swap_for_y = true;
    let mut referral = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--snapshot-file" => {
                i += 1;
                file = args.get(i).map(String::as_str);
            }
            "--amount-in" => {
                i += 1;
                amount_in = args.get(i).and_then(|s| s.parse().ok());
            }
            "--swap-for-y" => swap_for_y = true,
            "--swap-for-x" => swap_for_y = false,
            "--referral" => referral = true,
            other => {
                eprintln!("error: unknown decode-quote argument: {other}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }
    let (Some(path), Some(amount)) = (file, amount_in) else {
        eprintln!("error: decode-quote requires --snapshot-file <path> --amount-in <u128>");
        return ExitCode::FAILURE;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("error: cannot read snapshot file {path}");
        return ExitCode::FAILURE;
    };
    match parse_snapshot_text(&text) {
        Err(e) => {
            eprintln!("error: REJECT snapshot decode failed: {e}");
            ExitCode::FAILURE
        }
        Ok(mut bundle) => {
            bundle.lb_pair.params.has_referral = referral;
            match bundle.quote_exact_in(
                amount,
                swap_for_y,
                bundle.lb_pair.params.last_update_timestamp,
                1400,
            ) {
                Err(e) => {
                    eprintln!("error: REJECT quote failed: {e}");
                    ExitCode::FAILURE
                }
                Ok(q) => {
                    println!("slot={}", bundle.slot);
                    println!("consumed_input_raw={}", q.consumed_input_raw);
                    println!("amount_left_raw={}", q.amount_left_raw);
                    println!(
                        "output_before_transfer_fee_raw={}",
                        q.output_before_transfer_fee_raw
                    );
                    println!(
                        "output_after_transfer_fee_raw={}",
                        q.output_after_transfer_fee_raw
                    );
                    println!(
                        "total_fee_raw={} total_fee_rate={}",
                        q.total_fee_raw, q.total_fee_rate
                    );
                    println!(
                        "bins_crossed={} visited={:?}",
                        q.bins_crossed, q.visited_bin_ids
                    );
                    println!(
                        "status={}",
                        if q.amount_left_raw == 0 {
                            "QUOTE_OK"
                        } else {
                            "REJECT_INCOMPLETE"
                        }
                    );
                    ExitCode::SUCCESS
                }
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("decode-quote") {
        return run_decode_quote(&args[2..]);
    }
    let mut demo = false;
    let mut as_json = false;
    let mut max_cu: Option<u32> = None;
    let mut tx_version = TxVersion::V1;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "--demo" => demo = true,
            "--json" => as_json = true,
            "--max-cu" => {
                i += 1;
                match args.get(i).and_then(|s| s.parse::<u32>().ok()) {
                    Some(v) if v <= 1_400_000 => max_cu = Some(v),
                    _ => {
                        eprintln!("error: --max-cu expects an integer <= 1400000");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--tx-version" => {
                i += 1;
                match args.get(i).map(String::as_str) {
                    Some("v0") => tx_version = TxVersion::V0,
                    Some("v1") => tx_version = TxVersion::V1,
                    _ => {
                        eprintln!("error: --tx-version expects v0 or v1");
                        return ExitCode::FAILURE;
                    }
                }
            }
            other => {
                eprintln!("error: unknown argument: {other}");
                print_help();
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }
    if !demo {
        eprintln!("error: --demo is required (this offline lab has no live RPC or signing)");
        return ExitCode::FAILURE;
    }

    let mut policy = policy_v1();
    if let Some(cu) = max_cu {
        policy.max_compute_units = cu;
    }
    policy.tx_version = tx_version;
    let cases = all_cases_with_policy(&policy);
    if as_json {
        println!("[");
        for (idx, (label, decision)) in cases.iter().enumerate() {
            let reasons: Vec<&str> = decision.reasons.iter().map(|r| r.as_str()).collect();
            let components: Vec<String> = decision
                .ledger
                .components
                .iter()
                .map(|c| {
                    format!(
                        "{{\"name\":\"{}\",\"amount_raw\":{},\"token\":\"{}\",\"embedded_in_quote\":{}}}",
                        c.name,
                        c.amount_raw.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                        c.token,
                        c.embedded_in_quote
                    )
                })
                .collect();
            let comma = if idx + 1 < cases.len() { "," } else { "" };
            println!(
                "  {{\"case\":\"{label}\",\"status\":\"{}\",\"reasons\":{:?},\"gross_profit_raw\":{},\"net_profit_raw\":{},\"required_net_profit_raw\":{},\"max_cu_override\":{},\"tx_version\":\"{}\",\"ledger\":[{}]}}{}",
                decision.status,
                reasons,
                decision.gross_profit_raw.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                decision.net_profit_raw.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
                decision.required_net_profit_raw,
                max_cu.unwrap_or(0),
                match tx_version { TxVersion::V0 => "v0", TxVersion::V1 => "v1", TxVersion::Legacy => "legacy" },
                components.join(","),
                comma
            );
        }
        println!("]");
        return ExitCode::SUCCESS;
    }

    println!("Meteora/Kamino atomic arbitrage - RUST OFFLINE DECISION LAB (no signing)");
    println!("policy: solana-info-arbitrage-policy-v1 | tx_version: {tx_version:?}");
    if let Some(cu) = max_cu {
        println!("max_cu override: {cu}");
    }
    for (label, decision) in cases {
        println!("\n{label}");
        println!("  status          : {}", decision.status);
        let reasons = decision
            .reasons
            .iter()
            .map(|r| r.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "  reasons         : {}",
            if reasons.is_empty() { "none" } else { &reasons }
        );
        println!("  gross_profit_raw: {:?}", decision.gross_profit_raw);
        println!(
            "  net_profit_raw  : {:?} (required >= {})",
            decision.net_profit_raw, decision.required_net_profit_raw
        );
        println!("  fee ledger:");
        for comp in &decision.ledger.components {
            let amount = comp
                .amount_raw
                .map(|v| v.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            let embedded = if comp.embedded_in_quote {
                "EMBEDDED"
            } else {
                "EXPLICIT"
            };
            println!(
                "    - {}: {} ({}, {})",
                comp.name, amount, embedded, comp.token
            );
        }
        for note in &decision.notes {
            println!("  note            : {note}");
        }
    }
    println!("\nReminder: quotes and synthetic fixtures never prove executable profitability.");
    ExitCode::SUCCESS
}

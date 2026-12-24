use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

/// Decoupled ingestion trait so Yellowstone Geyser gRPC can replace WebSocket
/// without touching the graph, optimizer, or strategy engine.
#[allow(dead_code)]
pub trait MarketDataStream {
    fn source_label(&self) -> &str;
    fn subscribe_accounts(
        &mut self,
        pubkeys: &[String],
        commitment: &str,
        listen_duration: Duration,
    ) -> (BTreeMap<String, WsAccountUpdate>, WsStreamSummary);
}

#[derive(Debug, Clone, Serialize)]
pub struct WsProbeResult {
    pub label: String,
    pub ok: bool,
    pub connect_ms: Option<u64>,
    pub first_slot_ms: Option<u64>,
    pub slot: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WsStreamSummary {
    pub selected_ws_label: String,
    pub subscribed_accounts: usize,
    pub confirmed_subscriptions: usize,
    pub listen_ms: u64,
    pub slot_updates: usize,
    pub slot_gap_count: usize,
    pub account_updates: usize,
    pub duplicate_updates: usize,
    pub out_of_order_updates: usize,
    pub unique_accounts_updated: usize,
    pub min_slot_seen: Option<u64>,
    pub max_slot_seen: Option<u64>,
    pub avg_slot_gap_ms: Option<f64>,
    pub slot_gap_p50_ms: Option<f64>,
    pub slot_gap_p95_ms: Option<f64>,
    pub slot_gap_p99_ms: Option<f64>,
    pub error: Option<String>,
}

fn percentile_sorted(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted.get(idx.min(sorted.len() - 1)).copied()
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct WsAccountUpdate {
    pub pubkey: String,
    pub slot: u64,
    pub owner: String,
    pub data: Vec<u8>,
}

fn set_socket_timeout(
    ws: &mut WebSocket<MaybeTlsStream<std::net::TcpStream>>,
    timeout: Duration,
) {
    match ws.get_mut() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_read_timeout(Some(timeout));
            let _ = s.set_write_timeout(Some(Duration::from_secs(4)));
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.sock.set_read_timeout(Some(timeout));
            let _ = s.sock.set_write_timeout(Some(Duration::from_secs(4)));
        }
        _ => {}
    }
}

/// Pure selector: picks the **single fastest healthy** WS endpoint within 5 slots of max slot.
pub fn select_fastest_ws(
    results: &[WsProbeResult],
    endpoints: &[(String, String)],
) -> Option<(String, String)> {
    let max_slot = results.iter().filter_map(|r| r.slot).max().unwrap_or(0);
    results
        .iter()
        .filter(|r| r.ok && r.first_slot_ms.is_some() && r.slot.unwrap_or(0) + 5 >= max_slot)
        .min_by_key(|r| (r.first_slot_ms.unwrap_or(u64::MAX), r.connect_ms.unwrap_or(u64::MAX)))
        .and_then(|r| endpoints.iter().find(|(l, _)| l == &r.label).cloned())
}

fn probe_single_ws(label: &str, url: &str) -> WsProbeResult {
    let t_start = Instant::now();
    let (mut ws, _resp) = match connect(url) {
        Ok(pair) => pair,
        Err(e) => {
            return WsProbeResult {
                label: label.to_string(),
                ok: false,
                connect_ms: None,
                first_slot_ms: None,
                slot: None,
                error: Some(format!("connect: {e}")),
            };
        }
    };
    let connect_ms = t_start.elapsed().as_millis() as u64;
    set_socket_timeout(&mut ws, Duration::from_millis(2500));

    let sub = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "slotSubscribe"
    });
    if let Err(e) = ws.send(Message::Text(sub.to_string())) {
        return WsProbeResult {
            label: label.to_string(),
            ok: false,
            connect_ms: Some(connect_ms),
            first_slot_ms: None,
            slot: None,
            error: Some(format!("send: {e}")),
        };
    }

    let deadline = Instant::now() + Duration::from_millis(4500);
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(txt)) => {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    if let Some(slot) = v
                        .get("params")
                        .and_then(|p| p.get("result"))
                        .and_then(|r| r.get("slot"))
                        .and_then(|s| s.as_u64())
                    {
                        let first_slot_ms = t_start.elapsed().as_millis() as u64;
                        let _ = ws.close(None);
                        return WsProbeResult {
                            label: label.to_string(),
                            ok: true,
                            connect_ms: Some(connect_ms),
                            first_slot_ms: Some(first_slot_ms),
                            slot: Some(slot),
                            error: None,
                        };
                    }
                    if let Some(err) = v.get("error") {
                        let _ = ws.close(None);
                        return WsProbeResult {
                            label: label.to_string(),
                            ok: false,
                            connect_ms: Some(connect_ms),
                            first_slot_ms: None,
                            slot: None,
                            error: Some(format!("rpc error: {err}")),
                        };
                    }
                }
            }
            Ok(Message::Ping(p)) => {
                let _ = ws.send(Message::Pong(p));
            }
            Ok(Message::Close(_)) => {
                return WsProbeResult {
                    label: label.to_string(),
                    ok: false,
                    connect_ms: Some(connect_ms),
                    first_slot_ms: None,
                    slot: None,
                    error: Some("closed before slotNotification".to_string()),
                };
            }
            Ok(_) => {}
            Err(e) => {
                return WsProbeResult {
                    label: label.to_string(),
                    ok: false,
                    connect_ms: Some(connect_ms),
                    first_slot_ms: None,
                    slot: None,
                    error: Some(format!("read: {e}")),
                };
            }
        }
    }

    let _ = ws.close(None);
    WsProbeResult {
        label: label.to_string(),
        ok: false,
        connect_ms: Some(connect_ms),
        first_slot_ms: None,
        slot: None,
        error: Some("timeout waiting for slotNotification".to_string()),
    }
}

/// Concurrently probes all `.env` Solana WebSocket endpoints and returns
/// `(all_results, fastest_healthy_endpoint)`.
pub fn probe_all_ws_endpoints(
    endpoints: &[(String, String)],
) -> (Vec<WsProbeResult>, Option<(String, String)>) {
    if endpoints.is_empty() {
        return (vec![], None);
    }
    let results: Vec<WsProbeResult> = std::thread::scope(|s| {
        let handles: Vec<_> = endpoints
            .iter()
            .map(|(label, url)| s.spawn(move || probe_single_ws(label, url)))
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let best = select_fastest_ws(&results, endpoints);
    (results, best)
}

/// Parse a Solana `accountNotification` JSON payload into `(sub_id, slot, owner, data)`.
pub fn parse_account_notification(v: &Value) -> Option<(u64, u64, String, Vec<u8>)> {
    if v.get("method").and_then(|m| m.as_str()) != Some("accountNotification") {
        return None;
    }
    let params = v.get("params")?;
    let sub_id = params.get("subscription")?.as_u64()?;
    let result = params.get("result")?;
    let slot = result.get("context")?.get("slot")?.as_u64()?;
    let value = result.get("value")?;
    let owner = value.get("owner")?.as_str()?.to_string();
    let b64_str = value.get("data")?.get(0)?.as_str()?;
    let data = B64.decode(b64_str).ok()?;
    Some((sub_id, slot, owner, data))
}

/// Subscribe via the **single fastest WS endpoint** to `slotSubscribe` + `accountSubscribe`
/// for all given pubkeys (`confirmed`, `base64`), collecting live in-memory updates for `listen_duration`.
pub fn stream_account_updates(
    ws_label: &str,
    ws_url: &str,
    pubkeys: &[String],
    commitment: &str,
    listen_duration: Duration,
) -> (BTreeMap<String, WsAccountUpdate>, WsStreamSummary) {
    stream_core(ws_label, ws_url, pubkeys, commitment, listen_duration, None, None)
}

/// Batched streaming variant (DW-B): invokes `on_batch` with the latest update
/// per account every `batch_interval` (and once at the end with any remainder),
/// so callers can incrementally reprice/evict/schedule while the stream runs
/// instead of analysing only after it ends. Returns the stream summary;
/// latest-per-account state is delivered through the callback batches.
pub fn stream_account_updates_batched<F>(
    ws_label: &str,
    ws_url: &str,
    pubkeys: &[String],
    commitment: &str,
    listen_duration: Duration,
    batch_interval: Duration,
    on_batch: &mut F,
) -> WsStreamSummary
where
    F: FnMut(&[(String, WsAccountUpdate)]),
{
    let (_, summary) = stream_core(
        ws_label,
        ws_url,
        pubkeys,
        commitment,
        listen_duration,
        Some(batch_interval),
        Some(on_batch),
    );
    summary
}

fn stream_core(
    ws_label: &str,
    ws_url: &str,
    pubkeys: &[String],
    commitment: &str,
    listen_duration: Duration,
    batch_interval: Option<Duration>,
    mut on_batch: Option<&mut dyn FnMut(&[(String, WsAccountUpdate)])>,
) -> (BTreeMap<String, WsAccountUpdate>, WsStreamSummary) {
    let t_start = Instant::now();
    let mut updates: BTreeMap<String, WsAccountUpdate> = BTreeMap::new();
    let (mut ws, _) = match connect(ws_url) {
        Ok(pair) => pair,
        Err(e) => {
            return (
                updates,
                WsStreamSummary {
                    selected_ws_label: ws_label.to_string(),
                    subscribed_accounts: pubkeys.len(),
                    confirmed_subscriptions: 0,
                    listen_ms: t_start.elapsed().as_millis() as u64,
                    slot_updates: 0,
                    slot_gap_count: 0,
                    account_updates: 0,
                    duplicate_updates: 0,
                    out_of_order_updates: 0,
                    unique_accounts_updated: 0,
                    min_slot_seen: None,
                    max_slot_seen: None,
                    avg_slot_gap_ms: None,
                    slot_gap_p50_ms: None,
                    slot_gap_p95_ms: None,
                    slot_gap_p99_ms: None,
                    error: Some(format!("connect: {e}")),
                },
            );
        }
    };
    // Poll timeout bounds batch-flush latency in batched mode.
    let poll_timeout = match batch_interval {
        Some(bi) => bi.min(Duration::from_millis(800)).max(Duration::from_millis(50)),
        None => Duration::from_millis(800),
    };
    set_socket_timeout(&mut ws, poll_timeout);

    // Request id 1 -> slotSubscribe; ids 2.. -> accountSubscribe for pubkeys[id - 2]
    let slot_sub = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "slotSubscribe"
    });
    let _ = ws.send(Message::Text(slot_sub.to_string()));

    let mut req_id_to_pk: BTreeMap<u64, String> = BTreeMap::new();
    let mut sub_id_to_pk: BTreeMap<u64, String> = BTreeMap::new();
    for (idx, pk) in pubkeys.iter().enumerate() {
        let req_id = (idx as u64) + 2;
        req_id_to_pk.insert(req_id, pk.clone());
        let acc_sub = json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": "accountSubscribe",
            "params": [
                pk,
                { "encoding": "base64", "commitment": commitment }
            ]
        });
        if ws.send(Message::Text(acc_sub.to_string())).is_err() {
            break;
        }
    }

    let deadline = Instant::now() + listen_duration;
    let mut slot_updates = 0usize;
    let mut slot_gap_count = 0usize;
    let mut last_slot_num: Option<u64> = None;
    let mut account_updates = 0usize;
    let mut duplicate_updates = 0usize;
    let mut out_of_order_updates = 0usize;
    let mut min_slot: Option<u64> = None;
    let mut max_slot: Option<u64> = None;
    let mut last_slot_at: Option<Instant> = None;
    let mut slot_gaps_ms: Vec<f64> = Vec::new();
    let mut last_err: Option<String> = None;
    // Batched mode: latest update per account since the last flush.
    let mut pending: BTreeMap<String, WsAccountUpdate> = BTreeMap::new();
    let mut last_flush = Instant::now();

    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(txt)) => {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    // Subscription confirmation: {"id": N, "result": SUB_ID}
                    if let (Some(id), Some(sub_id)) = (
                        v.get("id").and_then(|x| x.as_u64()),
                        v.get("result").and_then(|x| x.as_u64()),
                    ) {
                        if let Some(pk) = req_id_to_pk.get(&id) {
                            sub_id_to_pk.insert(sub_id, pk.clone());
                        }
                        continue;
                    }
                    // Slot notification
                    if v.get("method").and_then(|m| m.as_str()) == Some("slotNotification") {
                        if let Some(slot) = v
                            .get("params")
                            .and_then(|p| p.get("result"))
                            .and_then(|r| r.get("slot"))
                            .and_then(|s| s.as_u64())
                        {
                            let now = Instant::now();
                            if let Some(prev) = last_slot_at {
                                slot_gaps_ms.push(now.duration_since(prev).as_secs_f64() * 1000.0);
                            }
                            last_slot_at = Some(now);
                            if let Some(prev_s) = last_slot_num {
                                if slot > prev_s + 1 {
                                    slot_gap_count += 1;
                                }
                            }
                            last_slot_num = Some(last_slot_num.map_or(slot, |p| p.max(slot)));
                            slot_updates += 1;
                            min_slot = Some(min_slot.map_or(slot, |m| m.min(slot)));
                            max_slot = Some(max_slot.map_or(slot, |m| m.max(slot)));
                        }
                        continue;
                    }
                    // Account notification
                    if let Some((sub_id, slot, owner, data)) = parse_account_notification(&v) {
                        if let Some(pk) = sub_id_to_pk.get(&sub_id) {
                            account_updates += 1;
                            min_slot = Some(min_slot.map_or(slot, |m| m.min(slot)));
                            max_slot = Some(max_slot.map_or(slot, |m| m.max(slot)));
                            let should_replace = match updates.get(pk) {
                                None => true,
                                Some(prev) if slot > prev.slot => true,
                                Some(prev) if slot == prev.slot && prev.data == data => {
                                    duplicate_updates += 1;
                                    false
                                }
                                Some(prev) if slot == prev.slot => true,
                                Some(_) => {
                                    out_of_order_updates += 1;
                                    false
                                }
                            };
                            if should_replace {
                                let upd = WsAccountUpdate {
                                    pubkey: pk.clone(),
                                    slot,
                                    owner,
                                    data,
                                };
                                pending.insert(pk.clone(), upd.clone());
                                updates.insert(pk.clone(), upd);
                            }
                        }
                    }
                }
            }
            Ok(Message::Ping(p)) => {
                let _ = ws.send(Message::Pong(p));
            }
            Ok(Message::Close(_)) => {
                break;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // Normal poll timeout so we can check `deadline`
            }
            Err(e) => {
                last_err = Some(format!("read: {e}"));
                break;
            }
        }
        // Flush batched updates to the caller at the configured cadence.
        if let (Some(cb), Some(bi)) = (on_batch.as_deref_mut(), batch_interval) {
            if !pending.is_empty() && last_flush.elapsed() >= bi {
                let batch: Vec<(String, WsAccountUpdate)> =
                    std::mem::take(&mut pending).into_iter().collect();
                cb(&batch);
                last_flush = Instant::now();
            }
        }
    }
    // Final flush of any remainder accrued in the last partial interval.
    if let Some(cb) = on_batch.as_deref_mut() {
        if !pending.is_empty() {
            let batch: Vec<(String, WsAccountUpdate)> =
                std::mem::take(&mut pending).into_iter().collect();
            cb(&batch);
        }
    }
    let _ = ws.close(None);

    slot_gaps_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let avg_slot_gap_ms = if slot_gaps_ms.is_empty() {
        None
    } else {
        Some(slot_gaps_ms.iter().sum::<f64>() / slot_gaps_ms.len() as f64)
    };
    let slot_gap_p50_ms = percentile_sorted(&slot_gaps_ms, 0.50);
    let slot_gap_p95_ms = percentile_sorted(&slot_gaps_ms, 0.95);
    let slot_gap_p99_ms = percentile_sorted(&slot_gaps_ms, 0.99);
    let unique_accounts_updated = updates.len();
    (
        updates,
        WsStreamSummary {
            selected_ws_label: ws_label.to_string(),
            subscribed_accounts: pubkeys.len(),
            confirmed_subscriptions: sub_id_to_pk.len(),
            listen_ms: t_start.elapsed().as_millis() as u64,
            slot_updates,
            slot_gap_count,
            account_updates,
            duplicate_updates,
            out_of_order_updates,
            unique_accounts_updated,
            min_slot_seen: min_slot,
            max_slot_seen: max_slot,
            avg_slot_gap_ms,
            slot_gap_p50_ms,
            slot_gap_p95_ms,
            slot_gap_p99_ms,
            error: last_err,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_fastest_ws_picks_lowest_latency_within_5_slots() {
        let eps = vec![
            ("SLOW".into(), "wss://slow".into()),
            ("FAST".into(), "wss://fast".into()),
            ("STALE".into(), "wss://stale".into()),
            ("DOWN".into(), "wss://down".into()),
        ];
        let probes = vec![
            WsProbeResult {
                label: "SLOW".into(),
                ok: true,
                connect_ms: Some(300),
                first_slot_ms: Some(900),
                slot: Some(100),
                error: None,
            },
            WsProbeResult {
                label: "FAST".into(),
                ok: true,
                connect_ms: Some(100),
                first_slot_ms: Some(250),
                slot: Some(98),
                error: None,
            },
            WsProbeResult {
                label: "STALE".into(),
                ok: true,
                connect_ms: Some(50),
                first_slot_ms: Some(120),
                slot: Some(80),
                error: None,
            },
            WsProbeResult {
                label: "DOWN".into(),
                ok: false,
                connect_ms: None,
                first_slot_ms: None,
                slot: None,
                error: Some("timeout".into()),
            },
        ];
        let chosen = select_fastest_ws(&probes, &eps).expect("should pick FAST");
        assert_eq!(chosen.0, "FAST");
    }

    #[test]
    fn parse_account_notification_decodes_base64_and_slot() {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": "accountNotification",
            "params": {
                "subscription": 42,
                "result": {
                    "context": { "slot": 485105300 },
                    "value": {
                        "owner": "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo",
                        "data": [B64.encode([1u8, 2, 3, 4]), "base64"]
                    }
                }
            }
        });
        let (sub_id, slot, owner, data) =
            parse_account_notification(&payload).expect("valid notification");
        assert_eq!(sub_id, 42);
        assert_eq!(slot, 485_105_300);
        assert_eq!(owner, "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo");
        assert_eq!(data, vec![1, 2, 3, 4]);
    }
}

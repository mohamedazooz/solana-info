use std::collections::{BTreeMap, BTreeSet};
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
    /// Dynamic subscription lifecycle counters (Part 2): subscribe requests
    /// sent after stream start, unsubscribe requests sent, subscriptions
    /// that failed/expired unconfirmed, and still-active subscriptions at end.
    pub dynamic_subscribe_requests: usize,
    pub dynamic_unsubscribe_requests: usize,
    pub failed_subscriptions: usize,
    pub active_subscriptions_end: usize,
    /// Observed account update throughput over the actual listen window.
    pub updates_per_second: f64,
    /// True when the peer closed or errored before the requested deadline.
    pub closed_early: bool,
    /// Number of successful reconnect + resubscribe cycles inside this window.
    pub reconnect_count: usize,
    /// Inter-arrival latency percentiles across consecutive account notifications.
    pub account_gap_p50_ms: Option<f64>,
    pub account_gap_p95_ms: Option<f64>,
    pub account_gap_p99_ms: Option<f64>,
}

fn percentile_sorted(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted.get(idx.min(sorted.len() - 1)).copied()
}

/// Per-flush subscription requests exchanged with the batch callback.
/// `failed` is an INPUT filled by the stream (dynamic subscriptions that
/// errored or expired unconfirmed since the last flush — the callback
/// must fail-closed invalidate dependent state for these accounts);
/// `subscribe`/`unsubscribe` are OUTPUTS the callback may append to.
#[derive(Debug, Default)]
pub struct SubscriptionRequests {
    pub subscribe: Vec<String>,
    pub unsubscribe: Vec<String>,
    pub failed: Vec<String>,
}

pub type BatchCallback<'a> =
    dyn FnMut(&[(String, WsAccountUpdate)], &mut SubscriptionRequests) + 'a;

/// Pure subscription-set difference: accounts to newly subscribe (sorted,
/// bounded to `max_new` per call for backpressure — caller re-diffs next
/// flush for the remainder) and accounts to unsubscribe (no longer desired).
pub fn subscription_diff(
    desired: &BTreeSet<String>,
    active: &BTreeSet<String>,
    max_new: usize,
) -> (Vec<String>, Vec<String>) {
    let subscribe: Vec<String> = desired.difference(active).take(max_new).cloned().collect();
    let unsubscribe: Vec<String> = active.difference(desired).cloned().collect();
    (subscribe, unsubscribe)
}

/// Lifecycle state for account subscriptions on one connection: pending
/// subscribe requests awaiting confirmation, confirmed active subscriptions,
/// and failure accounting. Pure state machine (no I/O) so the dynamic
/// subscribe/unsubscribe/expire logic is unit-testable without a transport.
#[derive(Debug)]
pub struct SubscriptionTracker {
    next_req_id: u64,
    pending: BTreeMap<u64, (String, Instant)>,
    active: BTreeMap<String, u64>,
    sub_to_pk: BTreeMap<u64, String>,
    failed_total: usize,
}

impl SubscriptionTracker {
    pub fn new(first_req_id: u64) -> Self {
        Self {
            next_req_id: first_req_id,
            pending: BTreeMap::new(),
            active: BTreeMap::new(),
            sub_to_pk: BTreeMap::new(),
            failed_total: 0,
        }
    }

    /// Plan a subscribe for `pk`; `None` when already active or pending.
    pub fn plan_subscribe(&mut self, pk: &str, now: Instant) -> Option<u64> {
        if self.is_tracked(pk) {
            return None;
        }
        let id = self.next_req_id;
        self.next_req_id += 1;
        self.pending.insert(id, (pk.to_string(), now));
        Some(id)
    }

    /// Allocate a fresh request id for fire-and-forget requests
    /// (accountUnsubscribe confirmations are not tracked as pending).
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_req_id;
        self.next_req_id += 1;
        id
    }

    pub fn confirm(&mut self, req_id: u64, sub_id: u64) -> Option<String> {
        let (pk, _) = self.pending.remove(&req_id)?;
        self.active.insert(pk.clone(), sub_id);
        self.sub_to_pk.insert(sub_id, pk.clone());
        Some(pk)
    }

    /// Mark a pending request failed (RPC error response); returns the pubkey.
    pub fn fail_pending(&mut self, req_id: u64) -> Option<String> {
        self.pending.remove(&req_id).map(|(pk, _)| {
            self.failed_total += 1;
            pk
        })
    }

    /// Expire pending requests older than `ttl`; returns failed pubkeys.
    pub fn expire(&mut self, now: Instant, ttl: Duration) -> Vec<String> {
        let expired: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, (_, since))| now.duration_since(*since) > ttl)
            .map(|(id, _)| *id)
            .collect();
        expired
            .into_iter()
            .filter_map(|id| self.fail_pending(id))
            .collect()
    }

    /// Drop any pending/active subscription for `pk`; returns the confirmed
    /// subscription id to unsubscribe server-side, if one was active.
    pub fn plan_unsubscribe(&mut self, pk: &str) -> Option<u64> {
        let pending_ids: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, (p, _))| p == pk)
            .map(|(id, _)| *id)
            .collect();
        for id in pending_ids {
            self.pending.remove(&id);
        }
        let sub_id = self.active.remove(pk)?;
        self.sub_to_pk.remove(&sub_id);
        Some(sub_id)
    }

    pub fn pk_for_sub(&self, sub_id: u64) -> Option<&str> {
        self.sub_to_pk.get(&sub_id).map(String::as_str)
    }

    pub fn is_tracked(&self, pk: &str) -> bool {
        self.active.contains_key(pk) || self.pending.values().any(|(p, _)| p == pk)
    }

    pub fn confirmed(&self) -> usize {
        self.active.len()
    }

    pub fn failed_total(&self) -> usize {
        self.failed_total
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct WsAccountUpdate {
    pub pubkey: String,
    pub slot: u64,
    pub owner: String,
    pub data: Vec<u8>,
}

fn set_socket_timeout(ws: &mut WebSocket<MaybeTlsStream<std::net::TcpStream>>, timeout: Duration) {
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

/// Split a subscription list into bounded shards so multi-connection clients
/// stay safely below per-socket provider limits without losing coverage.
#[allow(dead_code)]
pub fn shard_pubkeys(pubkeys: &[String], max_per_shard: usize) -> Vec<Vec<String>> {
    let chunk = max_per_shard.max(1);
    pubkeys.chunks(chunk).map(|c| c.to_vec()).collect()
}

/// Pure selector: picks the **single fastest healthy** WS endpoint within 12 slots
/// of max slot (wide enough for concurrent probe completion skew across 2-4s).
/// Priority tier: Helius LaserStream (`HELIUS`) -> other private authenticated WS -> `PUBLIC`.
pub fn select_fastest_ws(
    results: &[WsProbeResult],
    endpoints: &[(String, String)],
) -> Option<(String, String)> {
    let max_slot = results.iter().filter_map(|r| r.slot).max().unwrap_or(0);
    results
        .iter()
        .filter(|r| r.ok && r.first_slot_ms.is_some() && r.slot.unwrap_or(0) + 12 >= max_slot)
        .min_by_key(|r| {
            let upper = r.label.to_ascii_uppercase();
            let tier: u8 = if upper.contains("HELIUS") {
                0
            } else if upper.contains("PUBLIC") {
                2
            } else {
                1
            };
            (
                tier,
                r.first_slot_ms.unwrap_or(u64::MAX),
                r.connect_ms.unwrap_or(u64::MAX),
            )
        })
        .and_then(|r| endpoints.iter().find(|(l, _)| l == &r.label).cloned())
}

fn probe_single_ws(label: &str, url: &str) -> WsProbeResult {
    let t_start = Instant::now();
    let (mut ws, _resp) = match connect(url) {
        Ok(pair) => pair,
        Err(_e) => {
            return WsProbeResult {
                label: label.to_string(),
                ok: false,
                connect_ms: None,
                first_slot_ms: None,
                slot: None,
                error: Some("connect failed (endpoint details redacted)".to_string()),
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
    if let Err(_e) = ws.send(Message::Text(sub.to_string())) {
        return WsProbeResult {
            label: label.to_string(),
            ok: false,
            connect_ms: Some(connect_ms),
            first_slot_ms: None,
            slot: None,
            error: Some("send failed (endpoint details redacted)".to_string()),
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
            Err(_e) => {
                return WsProbeResult {
                    label: label.to_string(),
                    ok: false,
                    connect_ms: Some(connect_ms),
                    first_slot_ms: None,
                    slot: None,
                    error: Some("read failed (endpoint details redacted)".to_string()),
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
    stream_core(
        ws_label,
        ws_url,
        pubkeys,
        commitment,
        listen_duration,
        None,
        None,
    )
}

/// Dynamic-subscription variant: the callback additionally receives (and
/// may append to) per-flush [`SubscriptionRequests`]. Newly required
/// accounts (e.g. BinArrays of a pool reloaded mid-stream) are subscribed
/// in place; stale accounts are unsubscribed; failures/expired pending
/// confirmations are reported back via `failed` for fail-closed handling.
/// Requests are processed between polls (bounded per flush) and never
/// block notification delivery.
pub fn stream_account_updates_batched_dynamic<F>(
    ws_label: &str,
    ws_url: &str,
    pubkeys: &[String],
    commitment: &str,
    listen_duration: Duration,
    batch_interval: Duration,
    on_batch: &mut F,
) -> WsStreamSummary
where
    F: FnMut(&[(String, WsAccountUpdate)], &mut SubscriptionRequests),
{
    let cb: &mut BatchCallback<'_> = on_batch;
    let (_, summary) = stream_core(
        ws_label,
        ws_url,
        pubkeys,
        commitment,
        listen_duration,
        Some(batch_interval),
        Some(cb),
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
    mut on_batch: Option<&mut BatchCallback<'_>>,
) -> (BTreeMap<String, WsAccountUpdate>, WsStreamSummary) {
    let t_start = Instant::now();
    let mut updates: BTreeMap<String, WsAccountUpdate> = BTreeMap::new();
    let (mut ws, _) = match connect(ws_url) {
        Ok(pair) => pair,
        Err(_e) => {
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
                    error: Some("connect failed (endpoint details redacted)".to_string()),
                    dynamic_subscribe_requests: 0,
                    dynamic_unsubscribe_requests: 0,
                    failed_subscriptions: 0,
                    active_subscriptions_end: 0,
                    updates_per_second: 0.0,
                    closed_early: true,
                    reconnect_count: 0,
                    account_gap_p50_ms: None,
                    account_gap_p95_ms: None,
                    account_gap_p99_ms: None,
                },
            );
        }
    };
    // Poll timeout bounds batch-flush latency in batched mode.
    let poll_timeout = match batch_interval {
        Some(bi) => bi
            .min(Duration::from_millis(800))
            .max(Duration::from_millis(50)),
        None => Duration::from_millis(800),
    };
    set_socket_timeout(&mut ws, poll_timeout);

    // Request id 1 -> slotSubscribe; ids 2.. -> accountSubscribe, tracked by
    // the subscription tracker (dynamic requests continue the id sequence).
    const PENDING_SUB_TTL: Duration = Duration::from_secs(10);
    const MAX_DYNAMIC_PER_FLUSH: usize = 512;
    let slot_sub = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "slotSubscribe"
    });
    let _ = ws.send(Message::Text(slot_sub.to_string()));

    let mut tracker = SubscriptionTracker::new(2);
    let mut failed_queue: Vec<String> = Vec::new();
    let mut dynamic_subscribe_requests = 0usize;
    let mut dynamic_unsubscribe_requests = 0usize;
    const INITIAL_SUB_CHUNK: usize = 16;
    for (idx, pk) in pubkeys.iter().enumerate() {
        let now = Instant::now();
        let Some(req_id) = tracker.plan_subscribe(pk, now) else {
            continue;
        };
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
            if let Some(failed_pk) = tracker.fail_pending(req_id) {
                failed_queue.push(failed_pk);
            }
            break;
        }
        // Pace initial subscriptions in small bursts so rate-limited WS servers
        // do not terminate the socket after accepting ~90 frames at once.
        if (idx + 1) % INITIAL_SUB_CHUNK == 0 && idx + 1 < pubkeys.len() {
            std::thread::sleep(Duration::from_millis(15));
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
    let mut closed_early = false;
    let mut reconnect_count = 0usize;
    let mut last_account_at: Option<Instant> = None;
    let mut account_gaps_ms: Vec<f64> = Vec::new();
    const MAX_RECONNECTS: usize = 2;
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
                        tracker.confirm(id, sub_id);
                        continue;
                    }
                    // Subscription error: {"id": N, "error": {...}} — fail the
                    // pending request so the callback can invalidate fail-closed.
                    if let (Some(id), Some(err)) =
                        (v.get("id").and_then(|x| x.as_u64()), v.get("error"))
                    {
                        if !err.is_null() {
                            if let Some(pk) = tracker.fail_pending(id) {
                                failed_queue.push(pk);
                            }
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
                        if let Some(pk_owned) = tracker.pk_for_sub(sub_id).map(str::to_string) {
                            let pk = &pk_owned;
                            account_updates += 1;
                            let now_acc = Instant::now();
                            if let Some(prev_at) = last_account_at {
                                account_gaps_ms
                                    .push(now_acc.duration_since(prev_at).as_secs_f64() * 1000.0);
                            }
                            last_account_at = Some(now_acc);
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
            Ok(Message::Close(frame)) => {
                closed_early = Instant::now() < deadline;
                last_err = Some(match frame {
                    Some(cf) => format!("peer closed connection (code={:?})", cf.code),
                    None => "peer closed connection".to_string(),
                });
                if Instant::now() < deadline && reconnect_count < MAX_RECONNECTS {
                    let backoff_ms = 250u64.saturating_mul(1u64 << reconnect_count);
                    std::thread::sleep(Duration::from_millis(backoff_ms));
                    if let Ok((new_ws, _)) = connect(ws_url) {
                        ws = new_ws;
                        set_socket_timeout(&mut ws, poll_timeout);
                        reconnect_count += 1;
                        let _ = ws.send(Message::Text(slot_sub.to_string()));
                        tracker = SubscriptionTracker::new(2);
                        for (idx, pk) in pubkeys.iter().enumerate() {
                            if let Some(req_id) = tracker.plan_subscribe(pk, Instant::now()) {
                                let acc_sub = json!({
                                    "jsonrpc": "2.0",
                                    "id": req_id,
                                    "method": "accountSubscribe",
                                    "params": [pk, { "encoding": "base64", "commitment": commitment }]
                                });
                                if ws.send(Message::Text(acc_sub.to_string())).is_err() {
                                    break;
                                }
                                if (idx + 1) % INITIAL_SUB_CHUNK == 0 && idx + 1 < pubkeys.len() {
                                    std::thread::sleep(Duration::from_millis(15));
                                }
                            }
                        }
                        closed_early = false;
                        last_err = None;
                        continue;
                    }
                }
                break;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // Normal poll timeout so we can check `deadline`
            }
            Err(_e) => {
                closed_early = Instant::now() < deadline;
                last_err = Some("read failed (endpoint details redacted)".to_string());
                break;
            }
        }
        // Expire unconfirmed subscription requests (fail-closed reporting).
        failed_queue.extend(tracker.expire(Instant::now(), PENDING_SUB_TTL));
        // Flush batched updates to the caller at the configured cadence.
        if let (Some(cb), Some(bi)) = (on_batch.as_deref_mut(), batch_interval) {
            if (!pending.is_empty() || !failed_queue.is_empty()) && last_flush.elapsed() >= bi {
                let batch: Vec<(String, WsAccountUpdate)> =
                    std::mem::take(&mut pending).into_iter().collect();
                let mut reqs = SubscriptionRequests {
                    failed: std::mem::take(&mut failed_queue),
                    ..Default::default()
                };
                cb(&batch, &mut reqs);
                last_flush = Instant::now();
                // Process dynamic subscription requests (bounded per flush).
                let mut to_subscribe = reqs.subscribe;
                to_subscribe.truncate(MAX_DYNAMIC_PER_FLUSH);
                for pk in to_subscribe {
                    let now = Instant::now();
                    let Some(req_id) = tracker.plan_subscribe(&pk, now) else {
                        continue;
                    };
                    dynamic_subscribe_requests += 1;
                    let msg = json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "method": "accountSubscribe",
                        "params": [pk, { "encoding": "base64", "commitment": commitment }]
                    });
                    if ws.send(Message::Text(msg.to_string())).is_err() {
                        if let Some(f) = tracker.fail_pending(req_id) {
                            failed_queue.push(f);
                        }
                    }
                }
                for pk in &reqs.unsubscribe {
                    if let Some(sub_id) = tracker.plan_unsubscribe(pk) {
                        dynamic_unsubscribe_requests += 1;
                        let uid = tracker.alloc_id();
                        let msg = json!({
                            "jsonrpc": "2.0",
                            "id": uid,
                            "method": "accountUnsubscribe",
                            "params": [sub_id]
                        });
                        let _ = ws.send(Message::Text(msg.to_string()));
                    }
                }
            }
        }
    }
    // Final flush of any remainder accrued in the last partial interval.
    if let Some(cb) = on_batch.as_mut() {
        if !pending.is_empty() || !failed_queue.is_empty() {
            let batch: Vec<(String, WsAccountUpdate)> =
                std::mem::take(&mut pending).into_iter().collect();
            let mut reqs = SubscriptionRequests {
                failed: std::mem::take(&mut failed_queue),
                ..Default::default()
            };
            cb(&batch, &mut reqs);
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
    account_gaps_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let account_gap_p50_ms = percentile_sorted(&account_gaps_ms, 0.50);
    let account_gap_p95_ms = percentile_sorted(&account_gaps_ms, 0.95);
    let account_gap_p99_ms = percentile_sorted(&account_gaps_ms, 0.99);
    let listen_ms = t_start.elapsed().as_millis() as u64;
    let updates_per_second = if listen_ms > 0 {
        account_updates as f64 / (listen_ms as f64 / 1_000.0)
    } else {
        0.0
    };
    (
        updates,
        WsStreamSummary {
            selected_ws_label: ws_label.to_string(),
            subscribed_accounts: pubkeys.len(),
            confirmed_subscriptions: tracker.confirmed(),
            listen_ms,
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
            dynamic_subscribe_requests,
            dynamic_unsubscribe_requests,
            failed_subscriptions: tracker.failed_total(),
            active_subscriptions_end: tracker.confirmed(),
            updates_per_second,
            closed_early,
            reconnect_count,
            account_gap_p50_ms,
            account_gap_p95_ms,
            account_gap_p99_ms,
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
    fn select_fastest_ws_prefers_authenticated_over_public() {
        let eps = vec![
            ("SOLANA_MAINNET_PUBLIC_WS".into(), "wss://pub".into()),
            ("HELIUS_WS_URL".into(), "wss://priv".into()),
        ];
        let probes = vec![
            WsProbeResult {
                label: "SOLANA_MAINNET_PUBLIC_WS".into(),
                ok: true,
                connect_ms: Some(10),
                first_slot_ms: Some(50),
                slot: Some(100),
                error: None,
            },
            WsProbeResult {
                label: "HELIUS_WS_URL".into(),
                ok: true,
                connect_ms: Some(40),
                first_slot_ms: Some(180),
                slot: Some(100),
                error: None,
            },
        ];
        let chosen = select_fastest_ws(&probes, &eps).expect("should pick private WS");
        assert_eq!(chosen.0, "HELIUS_WS_URL");
    }

    #[test]
    fn select_fastest_ws_keeps_helius_laserstream_within_probe_skew() {
        let eps = vec![
            ("HELIUS_WS_URL".into(), "wss://helius".into()),
            ("SOLANA_WS_PRIMARY".into(), "wss://other".into()),
            ("SOLANA_MAINNET_PUBLIC_WS".into(), "wss://pub".into()),
        ];
        let probes = vec![
            WsProbeResult {
                label: "HELIUS_WS_URL".into(),
                ok: true,
                connect_ms: Some(1552),
                first_slot_ms: Some(2289),
                slot: Some(486_127_116),
                error: None,
            },
            WsProbeResult {
                label: "SOLANA_WS_PRIMARY".into(),
                ok: true,
                connect_ms: Some(2210),
                first_slot_ms: Some(2822),
                slot: Some(486_127_118),
                error: None,
            },
            WsProbeResult {
                label: "SOLANA_MAINNET_PUBLIC_WS".into(),
                ok: true,
                connect_ms: Some(3139),
                first_slot_ms: Some(4024),
                slot: Some(486_127_123),
                error: None,
            },
        ];
        let chosen = select_fastest_ws(&probes, &eps).expect("should keep Helius LaserStream");
        assert_eq!(chosen.0, "HELIUS_WS_URL");
        assert_eq!(
            shard_pubkeys(&["a".into(), "b".into(), "c".into()], 2).len(),
            2
        );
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

    #[test]
    fn subscription_tracker_lifecycle_confirm_expire_unsubscribe() {
        let t0 = Instant::now();
        let mut tr = SubscriptionTracker::new(2);
        let r1 = tr.plan_subscribe("pool_a", t0).expect("plan a");
        assert_eq!(r1, 2);
        // Duplicate plan while pending is a no-op.
        assert!(tr.plan_subscribe("pool_a", t0).is_none());
        let r2 = tr.plan_subscribe("bin_b", t0).expect("plan b");
        assert_eq!(tr.confirm(r1, 900), Some("pool_a".to_string()));
        assert_eq!(tr.pk_for_sub(900), Some("pool_a"));
        assert!(tr.plan_subscribe("pool_a", t0).is_none(), "already active");
        // bin_b never confirms: expires after TTL and counts as failed.
        let failed = tr.expire(t0 + Duration::from_secs(11), Duration::from_secs(10));
        assert_eq!(failed, vec!["bin_b".to_string()]);
        assert_eq!(tr.failed_total(), 1);
        assert_eq!(tr.confirmed(), 1);
        // After failure the account can be planned again (retry next flush).
        assert!(tr.plan_subscribe("bin_b", t0).is_some());
        // RPC-error failure path.
        let r3 = tr.pending.keys().next().copied().expect("pending retry");
        assert_eq!(tr.fail_pending(r3), Some("bin_b".to_string()));
        assert_eq!(tr.failed_total(), 2);
        // Unsubscribe active returns sub id and untracks; second call no-op.
        assert_eq!(tr.plan_unsubscribe("pool_a"), Some(900));
        assert_eq!(tr.pk_for_sub(900), None);
        assert_eq!(tr.plan_unsubscribe("pool_a"), None);
        assert_eq!(tr.confirmed(), 0);
        let _ = r2;
    }

    #[test]
    fn subscription_diff_bounds_new_and_drops_stale() {
        let desired: BTreeSet<String> =
            ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let active: BTreeSet<String> = ["b", "stale1", "stale2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (sub, unsub) = subscription_diff(&desired, &active, 2);
        assert_eq!(
            sub,
            vec!["a".to_string(), "c".to_string()],
            "bounded, sorted"
        );
        assert_eq!(unsub, vec!["stale1".to_string(), "stale2".to_string()]);
        // Remainder picked up next flush once active catches up.
        let active2: BTreeSet<String> = active
            .into_iter()
            .chain(sub.iter().cloned())
            .filter(|x| !unsub.contains(x))
            .collect();
        let (sub2, unsub2) = subscription_diff(&desired, &active2, 2);
        assert_eq!(sub2, vec!["d".to_string()]);
        assert!(unsub2.is_empty());
        // max_new = 0 subscribes nothing (hard backpressure stop).
        let (sub0, _) = subscription_diff(&desired, &BTreeSet::new(), 0);
        assert!(sub0.is_empty());
    }
}

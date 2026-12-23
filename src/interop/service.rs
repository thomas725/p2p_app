//! Background tox service (feature-gated): bootstraps, polls, persists messages.

use super::store;
use super::tox::{
    self, MsgV3AckTracker, TOX_HASH_LENGTH, TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK, ToxNode,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

struct ToxService {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    cmd_tx: mpsc::Sender<ToxCommand>,
    public_key_hex: String,
}

enum ToxCommand {
    Send {
        friend_public_key_hex: String,
        body: String,
        resp: mpsc::Sender<Result<(), String>>,
    },
    SendTracked {
        friend_public_key_hex: String,
        body: String,
        resp: mpsc::Sender<Result<String, String>>,
    },
    AddFriend {
        friend_public_key_hex: String,
        resp: mpsc::Sender<Result<u32, String>>,
    },
    Bootstrap {
        host: String,
        port: u16,
        public_key: [u8; 32],
        resp: mpsc::Sender<Result<(), String>>,
    },
    PublicKey {
        resp: mpsc::Sender<String>,
    },
    UdpPort {
        resp: mpsc::Sender<Result<u16, String>>,
    },
}

fn service_slot() -> &'static Mutex<Option<ToxService>> {
    static SLOT: OnceLock<Mutex<Option<ToxService>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Start the tox service if not already running.
///
/// # Errors
/// Returns an error if the tox instance cannot be created.
pub fn start_tox_service() -> Result<String, String> {
    let mut slot = service_slot()
        .lock()
        .map_err(|_| "tox service lock poisoned".to_owned())?;
    if let Some(existing) = slot.as_ref() {
        let key = existing.public_key_hex.clone();
        drop(slot);
        return Ok(key);
    }

    let saved = store::load_tox_savedata()?;
    let mut node = if let Some(bytes) = saved {
        ToxNode::from_savedata(&bytes)?
    } else {
        let n = ToxNode::new()?;
        store::save_tox_savedata(&n.savedata())?;
        n
    };
    let _ = node.bootstrap_public();
    let public_key_hex = node.public_key_hex();

    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = Arc::clone(&stop);
    let (cmd_tx, cmd_rx) = mpsc::channel::<ToxCommand>();
    let handle = std::thread::Builder::new()
        .name("tox-service".to_owned())
        .spawn(move || run_loop(node, &stop2, &cmd_rx))
        .map_err(|e| format!("failed to spawn tox service: {e}"))?;

    let public_key_hex_out = public_key_hex.clone();
    *slot = Some(ToxService {
        stop,
        handle: Some(handle),
        cmd_tx,
        public_key_hex,
    });
    drop(slot);
    Ok(public_key_hex_out)
}

fn run_loop(mut node: ToxNode, stop: &AtomicBool, cmd_rx: &mpsc::Receiver<ToxCommand>) {
    let mut last_save = Instant::now();
    let mut last_resend = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ToxCommand::Bootstrap {
                    host,
                    port,
                    public_key,
                    resp,
                } => {
                    let _ = resp.send(node.bootstrap(&host, port, &public_key));
                }
                ToxCommand::PublicKey { resp } => {
                    let _ = resp.send(node.public_key_hex());
                }
                ToxCommand::UdpPort { resp } => {
                    let _ = resp.send(node.udp_port());
                }
                ToxCommand::Send {
                    friend_public_key_hex,
                    body,
                    resp,
                } => {
                    let _ = resp.send(send_to_friend(&mut node, &friend_public_key_hex, &body));
                }
                ToxCommand::SendTracked {
                    friend_public_key_hex,
                    body,
                    resp,
                } => {
                    let _ = resp.send(send_tracked_to_friend(
                        &mut node,
                        &friend_public_key_hex,
                        &body,
                    ));
                }
                ToxCommand::AddFriend {
                    friend_public_key_hex,
                    resp,
                } => {
                    let _ = resp.send(add_friend_hex(&mut node, &friend_public_key_hex));
                }
            }
        }

        node.iterate();
        for msg in node.drain_messages() {
            handle_incoming(&mut node, &msg);
        }

        if last_resend.elapsed() > Duration::from_secs(2) {
            resend_pending(&mut node);
            last_resend = Instant::now();
        }
        if last_save.elapsed() > Duration::from_secs(30) {
            let _ = store::save_tox_savedata(&node.savedata());
            last_save = Instant::now();
        }

        let delay = u64::from(node.iteration_interval_ms().max(20));
        std::thread::sleep(Duration::from_millis(delay.min(250)));
    }
    let _ = store::save_tox_savedata(&node.savedata());
}

fn handle_incoming(node: &mut ToxNode, msg: &super::tox::ReceivedMessage) {
    // High-level ACK: mark pending as acked.
    if msg.message_type == TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK && msg.body.len() == TOX_HASH_LENGTH {
        let hex = hex_bytes(&msg.body);
        let _ = store::ack_tox_pending_msgv3(&hex);
        return;
    }

    let external_id = node
        .friend_public_key_hex(msg.friend_number)
        .unwrap_or_else(|_| format!("friend:{}", msg.friend_number));
    let short = external_id.get(..12).unwrap_or(&external_id).to_owned();
    let body_text = String::from_utf8_lossy(&msg.body).into_owned();

    // Auto-ack tracked messages.
    if let Some((id, real_body)) = ToxNode::parse_msgv3_payload(&body_text) {
        let _ = node.send_high_level_ack(msg.friend_number, &id);
        let mapped = super::InboundMessage {
            from: super::ExternalIdentity {
                transport: super::ExternalTransport::Tox,
                display: format!("tox:{short}"),
                external_id,
            },
            body: real_body,
        };
        let _ = store::record_inbound_external_message(&mapped);
        return;
    }

    let mapped = super::InboundMessage {
        from: super::ExternalIdentity {
            transport: super::ExternalTransport::Tox,
            display: format!("tox:{short}"),
            external_id,
        },
        body: body_text,
    };
    let _ = store::record_inbound_external_message(&mapped);
}

fn resend_pending(node: &mut ToxNode) {
    let Ok(rows) = store::list_tox_pending_msgv3() else {
        return;
    };
    for row in rows {
        if row.attempts >= 10 {
            continue;
        }
        let Ok(friend) = u32::try_from(row.friend_number) else {
            continue;
        };
        let payload = format!("MSGV3:{}:{}", row.msg_id_hex, row.body);
        if node.send_message(friend, &payload).is_ok() {
            let _ = store::touch_tox_pending_msgv3(&row.msg_id_hex);
        }
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn add_friend_hex(node: &mut ToxNode, friend_public_key_hex: &str) -> Result<u32, String> {
    let bytes = tox::hex_decode(friend_public_key_hex)?;
    let pk: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "friend public key must be 32 bytes".to_owned())?;
    node.friend_by_public_key(&pk)
        .or_else(|_| node.add_friend_norequest(&pk))
}

fn send_to_friend(
    node: &mut ToxNode,
    friend_public_key_hex: &str,
    body: &str,
) -> Result<(), String> {
    let friend = add_friend_hex(node, friend_public_key_hex)?;
    node.send_message(friend, body)?;
    Ok(())
}

fn send_tracked_to_friend(
    node: &mut ToxNode,
    friend_public_key_hex: &str,
    body: &str,
) -> Result<String, String> {
    let friend = add_friend_hex(node, friend_public_key_hex)?;
    let mut tracker = MsgV3AckTracker::new();
    let msg_id = node.send_msgv3_tracked(friend, body, &mut tracker)?;
    let msg_id_hex = hex_bytes(&msg_id);
    store::upsert_tox_pending_msgv3(&msg_id_hex, friend, body)?;
    Ok(msg_id_hex)
}

/// Stop the tox service.
///
/// # Errors
/// Returns an error if the service lock is poisoned.
pub fn stop_tox_service() -> Result<(), String> {
    let mut slot = service_slot()
        .lock()
        .map_err(|_| "tox service lock poisoned".to_owned())?;
    let svc = slot.take();
    drop(slot);
    if let Some(mut svc) = svc {
        svc.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = svc.handle.take() {
            let _ = handle.join();
        }
    }
    Ok(())
}

/// Send a message to a tox friend (by public key hex) via the running service.
///
/// # Errors
/// Returns an error if the service is not running or send fails.
pub fn tox_service_send(friend_public_key_hex: &str, body: &str) -> Result<(), String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::Send {
        friend_public_key_hex: friend_public_key_hex.to_owned(),
        body: body.to_owned(),
        resp: resp_tx,
    })
    .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())?
}

/// Send a tracked msg v3 message and return the msg id hex.
///
/// # Errors
/// Returns an error if the service is not running or send fails.
pub fn tox_service_send_tracked(friend_public_key_hex: &str, body: &str) -> Result<String, String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::SendTracked {
        friend_public_key_hex: friend_public_key_hex.to_owned(),
        body: body.to_owned(),
        resp: resp_tx,
    })
    .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())?
}

/// Bootstrap the running service against a specific node.
///
/// # Errors
/// Returns an error if the service is not running or bootstrap fails.
pub fn tox_service_bootstrap(host: &str, port: u16, public_key: [u8; 32]) -> Result<(), String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::Bootstrap {
        host: host.to_owned(),
        port,
        public_key,
        resp: resp_tx,
    })
    .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())?
}

/// Get the running service's public key.
///
/// # Errors
/// Returns an error if the service is not running.
pub fn tox_service_public_key() -> Result<String, String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::PublicKey { resp: resp_tx })
        .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())
}

/// Get the running service's UDP port.
///
/// # Errors
/// Returns an error if the service is not running.
pub fn tox_service_udp_port() -> Result<u16, String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::UdpPort { resp: resp_tx })
        .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())?
}

/// Add a friend to the running service by public key hex.
///
/// # Errors
/// Returns an error if the service is not running or add fails.
pub fn tox_service_add_friend(friend_public_key_hex: &str) -> Result<u32, String> {
    let tx = {
        let slot = service_slot()
            .lock()
            .map_err(|_| "tox service lock poisoned".to_owned())?;
        slot.as_ref()
            .ok_or_else(|| "tox service not running".to_owned())?
            .cmd_tx
            .clone()
    };
    let (resp_tx, resp_rx) = mpsc::channel();
    tx.send(ToxCommand::AddFriend {
        friend_public_key_hex: friend_public_key_hex.to_owned(),
        resp: resp_tx,
    })
    .map_err(|_| "tox service channel closed".to_owned())?;
    resp_rx
        .recv()
        .map_err(|_| "tox service response lost".to_owned())?
}

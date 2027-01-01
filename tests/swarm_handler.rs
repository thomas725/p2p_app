//! Tests for `swarm_handler.rs` module

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use p2p_app::behavior::BroadcastMessage;

#[test]
fn test_build_broadcast_message() {
    let msg = p2p_app::swarm_handler::build_broadcast_message(
        "hello world".to_string(),
        Some("alice".to_string()),
        Some("msg-123".to_string()),
    );
    assert_eq!(msg.content, "hello world");
    assert_eq!(msg.nickname, Some("alice".to_string()));
    assert_eq!(msg.msg_id, Some("msg-123".to_string()));
}

#[test]
fn test_build_broadcast_message_no_metadata() {
    let msg = p2p_app::swarm_handler::build_broadcast_message("content".to_string(), None, None);
    assert_eq!(msg.content, "content");
    assert!(msg.nickname.is_none());
    assert!(msg.msg_id.is_none());
}

#[test]
fn test_serialize_broadcast_message_some() {
    let msg = BroadcastMessage {
        content: "test".to_string(),
        sent_at: Some(1.0),
        nickname: Some("nick".to_string()),
        msg_id: Some("id".to_string()),
        attachment: None,
        reply_to: None,
    };
    let json = serde_json::to_string(&msg);
    assert!(json.is_ok());
    let json_str = json.unwrap();
    assert!(json_str.contains("\"content\":\"test\""));
}

#[test]
fn test_serialize_broadcast_message_none() {
    let msg = BroadcastMessage {
        content: "test".to_string(),
        sent_at: None,
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
    };
    let json = serde_json::to_string(&msg);
    assert!(json.is_ok());
}

// ── Additional swarm handler tests ────────────────────────────────────────────────

#[test]
fn test_build_broadcast_message_all_none() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let msg = build_broadcast_message("content only".to_string(), None, None);
    assert_eq!(msg.content, "content only");
    assert!(msg.nickname.is_none());
    assert!(msg.msg_id.is_none());
}

#[test]
fn test_build_broadcast_message_empty_content() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let msg = build_broadcast_message(String::new(), None, None);
    assert_eq!(msg.content, "");
}

#[test]
fn test_build_broadcast_message_only_nickname() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let msg = build_broadcast_message("msg".to_string(), Some("Alice".to_string()), None);
    assert_eq!(msg.content, "msg");
    assert_eq!(msg.nickname, Some("Alice".to_string()));
    assert!(msg.msg_id.is_none());
    assert!(msg.sent_at.is_some());
}

#[test]
fn test_build_broadcast_message_only_msg_id() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let msg = build_broadcast_message("msg".to_string(), None, Some("id-1".to_string()));
    assert!(msg.nickname.is_none());
    assert_eq!(msg.msg_id, Some("id-1".to_string()));
}

#[test]
fn test_build_broadcast_message_long_content() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let long = "a".repeat(1000);
    let msg = build_broadcast_message(long.clone(), None, None);
    assert_eq!(msg.content.len(), 1000);
    assert_eq!(msg.content, long);
}

#[test]
fn test_build_broadcast_message_special_chars() {
    use p2p_app::swarm_handler::build_broadcast_message;
    let msg = build_broadcast_message("Hello! @#$%^&*() 你好 🚀".to_string(), None, None);
    assert_eq!(msg.content, "Hello! @#$%^&*() 你好 🚀");
    assert!(msg.sent_at.is_some());
}

// ── Integration tests for spawn_swarm_handler / handle_command / handle_swarm_event ──

use libp2p::{
    futures::StreamExt,
    gossipsub::{self, IdentTopic},
    identity::Keypair,
    swarm::SwarmEvent as Libp2pSwarmEvent,
    tcp, yamux,
};
use p2p_app::{
    CHAT_TOPIC, NetworkSize, SwarmCommand, SwarmEvent, behavior::AppBehaviourEvent,
    build_behaviour, spawn_swarm_handler,
};
use std::time::Duration;
use tokio::time::timeout;

#[cfg(not(feature = "relay"))]
fn build_test_swarm_with_identity(
    keypair: Keypair,
) -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    let peer_id = keypair.public().to_peer_id();

    #[cfg(feature = "quic")]
    let swarm = libp2p::SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_tcp(
            tcp::Config::default().nodelay(true),
            libp2p::noise::Config::new,
            yamux::Config::default,
        )
        .unwrap()
        .with_quic()
        .with_behaviour(|key| {
            build_behaviour(key, NetworkSize::Small).map_err(
                |e| -> Box<dyn std::error::Error + Send + Sync> {
                    Box::new(std::io::Error::other(e))
                },
            )
        })
        .unwrap()
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_mins(1)))
        .build();

    #[cfg(not(feature = "quic"))]
    let swarm = libp2p::SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_tcp(
            tcp::Config::default().nodelay(true),
            libp2p::noise::Config::new,
            yamux::Config::default,
        )
        .unwrap()
        .with_behaviour(|key| {
            build_behaviour(key, NetworkSize::Small).map_err(
                |e| -> Box<dyn std::error::Error + Send + Sync> {
                    Box::new(std::io::Error::other(e))
                },
            )
        })
        .unwrap()
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_mins(1)))
        .build();

    (swarm, peer_id)
}

#[cfg(not(feature = "relay"))]
fn build_test_swarm() -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    build_test_swarm_with_identity(Keypair::generate_ed25519())
}

/// Build a swarm whose identity matches the one `e2e::open_incoming` reads from
/// the (thread-local) test database, so an inbound sealed DM can be decrypted.
#[cfg(not(feature = "relay"))]
fn build_test_swarm_with_db_identity() -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    let keypair = p2p_app::db::get_libp2p_identity().expect("test identity");
    build_test_swarm_with_identity(keypair)
}

/// Isolated per-test database for the spawn-handler e2e lane.
///
/// The spawn-handler tests run in parallel; without this they all resolve the
/// *default* DB (a shared `sqlite_1.db` in the repo root) and the SQLite write
/// contention starves the DM retry/outbox bookkeeping ("failed to read DM
/// attempt count"), which surfaces as delivery-wait timeouts. Each test gets
/// its own temp DB instead. The plain `#[tokio::test]` runtime is
/// current-thread, so the spawned handler task stays on this thread and sees
/// the thread-local URL; the guard resets the URL on exit because the test
/// harness reuses threads. Keep the guard first in the test body: the
/// `build_test_swarm_with_db_identity` tests read the identity from the DB.
struct IsolatedSwarmDb {
    _dir: tempfile::TempDir,
}

impl IsolatedSwarmDb {
    fn init() -> Self {
        let dir = tempfile::TempDir::new().expect("temp dir for swarm test db");
        let db_path = dir.path().join("swarm-test.db");
        p2p_app::db::set_db_url(db_path.to_str().expect("utf8 db path"));
        p2p_app::db::init_database().expect("init swarm test db");
        Self { _dir: dir }
    }
}

impl Drop for IsolatedSwarmDb {
    fn drop(&mut self) {
        p2p_app::db::release_db_lock();
        p2p_app::db::reset_db_url();
    }
}

/// Connect two swarms, subscribe to the chat topic, and wait for the gossipsub
/// subscription handshake to complete.
async fn connect_swarms(
    swarm_a: &mut libp2p::Swarm<p2p_app::AppBehaviour>,
    peer_a: &libp2p::PeerId,
    swarm_b: &mut libp2p::Swarm<p2p_app::AppBehaviour>,
    peer_b: &libp2p::PeerId,
) {
    let topic = IdentTopic::new(CHAT_TOPIC);
    swarm_a.behaviour_mut().gossipsub.subscribe(&topic).unwrap();
    swarm_b.behaviour_mut().gossipsub.subscribe(&topic).unwrap();

    swarm_a
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    swarm_b
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();

    let mut addr_a: Option<libp2p::Multiaddr> = None;
    let mut addr_b: Option<libp2p::Multiaddr> = None;
    let mut connected_a = false;
    let mut connected_b = false;

    timeout(Duration::from_secs(15), async {
        loop {
            tokio::select! {
                event = swarm_a.select_next_some() => {
                    match event {
                        Libp2pSwarmEvent::NewListenAddr { address, .. } if addr_a.is_none() => {
                            addr_a = Some(address);
                            if let Some(ref b_addr) = addr_b {
                                let _ = swarm_a.dial(b_addr.clone());
                            }
                        }
                        Libp2pSwarmEvent::ConnectionEstablished { peer_id, .. } if peer_id == *peer_b => {
                            connected_a = true;
                        }
                        _ => {}
                    }
                }
                event = swarm_b.select_next_some() => {
                    match event {
                        Libp2pSwarmEvent::NewListenAddr { address, .. } if addr_b.is_none() => {
                            addr_b = Some(address);
                            if let Some(ref a_addr) = addr_a {
                                let _ = swarm_b.dial(a_addr.clone());
                            }
                        }
                        Libp2pSwarmEvent::ConnectionEstablished { peer_id, .. } if peer_id == *peer_a => {
                            connected_b = true;
                        }
                        _ => {}
                    }
                }
            }
            if connected_a && connected_b {
                break;
            }
        }
    })
    .await
    .expect("Timeout connecting swarms");

    // Gossipsub subscription handshake
    swarm_a.behaviour_mut().gossipsub.add_explicit_peer(peer_b);
    swarm_b.behaviour_mut().gossipsub.add_explicit_peer(peer_a);

    let mut subscribed_a = false;
    let mut subscribed_b = false;

    timeout(Duration::from_secs(120), async {
        loop {
            tokio::select! {
                event = swarm_a.select_next_some() => {
                    if let Libp2pSwarmEvent::Behaviour(AppBehaviourEvent::Gossipsub(
                        gossipsub::Event::Subscribed { peer_id, .. },
                    )) = &event
                        && peer_id == peer_b
                    {
                        subscribed_a = true;
                    }
                }
                event = swarm_b.select_next_some() => {
                    if let Libp2pSwarmEvent::Behaviour(AppBehaviourEvent::Gossipsub(
                        gossipsub::Event::Subscribed { peer_id, .. },
                    )) = &event
                        && peer_id == peer_a
                    {
                        subscribed_b = true;
                    }
                }
            }
            if subscribed_a && subscribed_b {
                break;
            }
        }
    })
    .await
    .expect("Timeout waiting for gossipsub subscriptions");
}

#[tokio::test]
async fn test_spawn_handler_broadcast_message() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, _event_rx_a, cmd_tx_a) = spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::Publish {
            content: "integration test broadcast".to_string(),
            nickname: Some("tester".to_string()),
            msg_id: Some("test-msg-1".to_string()),
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    let received = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::BroadcastMessage(msg)) = event_rx_b.recv().await {
                break msg;
            }
        }
    })
    .await
    .expect("Timeout waiting for broadcast message");

    assert_eq!(received.content, "integration test broadcast");
    assert_eq!(received.nickname, Some("tester".to_string()));
    assert_eq!(received.msg_id, Some("test-msg-1".to_string()));
}

#[tokio::test]
async fn test_spawn_handler_direct_message() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    // The receiver's swarm identity must match the DB identity used to open
    // the US-042 envelope.
    let (mut swarm_b, peer_b) = build_test_swarm_with_db_identity();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, _event_rx_a, cmd_tx_a) = spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    let reply = p2p_app::ReplyRef::new("source-1".into(), "bob".into(), "the original");
    cmd_tx_a
        .send(SwarmCommand::SendDm {
            peer_id: peer_b.to_string(),
            content: "hello direct".to_string(),
            nickname: Some("dm_tester".to_string()),
            msg_id: Some("dm-msg-1".to_string()),
            ack_for: None,
            attachment: None,
            reply_to: Some(reply.clone()),
        })
        .await
        .unwrap();

    let received = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::DirectMessage(msg)) = event_rx_b.recv().await {
                break msg;
            }
        }
    })
    .await
    .expect("Timeout waiting for direct message");

    assert_eq!(received.content, "hello direct");
    assert_eq!(received.nickname, Some("dm_tester".to_string()));
    assert_eq!(received.msg_id, Some("dm-msg-1".to_string()));
    assert!(received.encrypted, "DM should have arrived sealed (US-042)");
    assert_eq!(
        received.reply_to,
        Some(reply),
        "reply snapshot must survive the envelope"
    );
}

/// Store-and-forward: a sealed DM sent while the recipient is offline is parked
/// in the outbox, delivered when the peers reconnect, and cleared on the ack.
#[tokio::test]
async fn test_spawn_handler_dm_store_and_forward_on_reconnect() {
    let _db = IsolatedSwarmDb::init();
    let (swarm_a, _peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm_with_db_identity();

    // B listens, but A is never connected before the send.
    swarm_b
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
        .unwrap();
    let b_addr = timeout(Duration::from_secs(120), async {
        loop {
            if let Libp2pSwarmEvent::NewListenAddr { address, .. } =
                swarm_b.select_next_some().await
                && address.to_string().contains("127.0.0.1")
            {
                break address;
            }
        }
    })
    .await
    .expect("B listen address");

    let (_handle_a, _event_rx_a, cmd_tx_a) = spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::SendDm {
            peer_id: peer_b.to_string(),
            content: "offline hello".to_string(),
            nickname: Some("saf".to_string()),
            msg_id: Some("saf-1".to_string()),
            ack_for: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // The sealed envelope is parked until the ack arrives (no ack possible
    // while A is disconnected), and it carries no readable body.
    let row = timeout(Duration::from_secs(120), async {
        loop {
            let rows = p2p_app::dm_outbox::pending_for(&peer_b.to_string()).unwrap();
            if let Some(row) = rows.into_iter().find(|r| r.msg_id == "saf-1") {
                break row;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("sealed DM was not queued in the outbox");
    let envelope: p2p_app::DirectMessage = serde_json::from_str(&row.envelope_json).unwrap();
    assert!(
        envelope.encrypted.is_some(),
        "stored envelope must be sealed"
    );
    assert!(
        envelope.content.is_empty(),
        "no plaintext body in the outbox"
    );

    // Reconnect: dialing B must flush the parked envelope.
    cmd_tx_a
        .send(SwarmCommand::Dial {
            address: b_addr.to_string(),
        })
        .await
        .unwrap();

    let received = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::DirectMessage(msg)) = event_rx_b.recv().await
                && msg.msg_id.as_deref() == Some("saf-1")
            {
                break msg;
            }
        }
    })
    .await
    .expect("store-and-forward DM was not delivered on reconnect");
    assert_eq!(received.content, "offline hello");

    // The recipient's ack clears the parked envelope.
    timeout(Duration::from_secs(5), async {
        loop {
            let still_queued = p2p_app::dm_outbox::pending_for(&peer_b.to_string())
                .unwrap()
                .iter()
                .any(|r| r.msg_id == "saf-1");
            if !still_queued {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("outbox row was not cleared after the ack");
}

/// A nickname-only DM (empty content + nickname, no `ack_for`) — the greeting
/// every frontend sends on peer connect — must surface as an (empty) Direct
/// message so the receiver records the announced nickname, rather than being
/// silently dropped.
#[tokio::test]
async fn test_spawn_handler_nickname_only_dm_surfaces() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, _event_rx_a, cmd_tx_a) = spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::SendDm {
            peer_id: peer_b.to_string(),
            content: String::new(),
            nickname: Some("nobby".to_string()),
            msg_id: None,
            ack_for: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    let received = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::DirectMessage(msg)) = event_rx_b.recv().await {
                break msg;
            }
        }
    })
    .await
    .expect("Timeout waiting for nickname-only DM");

    assert_eq!(received.content, "");
    assert_eq!(received.nickname, Some("nobby".to_string()));
    assert_eq!(received.peer_id, peer_a.to_string());
    assert_eq!(received.msg_id, None);
}

/// A direct message ack ("ok" response with `ack_for` set) should surface as
/// a `Receipt` event on the sender's side.
#[tokio::test]
async fn test_spawn_handler_direct_message_receipt() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    // B opens the sealed DM before replying with the delivery ack.
    let (mut swarm_b, peer_b) = build_test_swarm_with_db_identity();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, mut event_rx_a, cmd_tx_a) =
        spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::SendDm {
            peer_id: peer_b.to_string(),
            content: "ping".to_string(),
            nickname: None,
            msg_id: Some("dm-ack-1".to_string()),
            ack_for: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // B receives the DM (and automatically replies with an "ok" ack).
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::DirectMessage(_)) = event_rx_b.recv().await {
                break;
            }
        }
    })
    .await
    .expect("Timeout waiting for direct message on B");

    // A receives the ack as a Receipt for "dm-ack-1".
    let receipt = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::Receipt {
                peer_id, ack_for, ..
            }) = event_rx_a.recv().await
            {
                break (peer_id, ack_for);
            }
        }
    })
    .await
    .expect("Timeout waiting for DM receipt on A");

    assert_eq!(receipt.0, peer_b.to_string());
    assert_eq!(receipt.1, "dm-ack-1");
}

/// An opt-in read receipt ("seen") travels on the DM lane and surfaces on the
/// original sender's side as a kind-2 `Receipt` (never persisted as a chat row,
/// and the reader gets no phantom ack for the control DM itself).
#[tokio::test]
async fn test_spawn_handler_seen_receipt() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm_with_db_identity();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, mut event_rx_a, _cmd_tx_a) =
        spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    // B viewed A's message and sends the read receipt for it.
    cmd_tx_b
        .send(SwarmCommand::SendSeenReceipt {
            peer_id: peer_a.to_string(),
            msg_id: "dm-read-1".to_string(),
        })
        .await
        .unwrap();

    let receipt = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::Receipt { kind, ack_for, .. }) = event_rx_a.recv().await {
                break (kind, ack_for);
            }
        }
    })
    .await
    .expect("Timeout waiting for seen receipt on A");

    assert_eq!(receipt.0, p2p_app::messages::RECEIPT_KIND_SEEN);
    assert_eq!(receipt.1, "dm-read-1");

    // The control DM itself must not surface as a chat row or a phantom ack
    // on the reader's side.
    // Give the reader's side a moment to surface any phantom receipt; the
    // control DM carries no msg_id, so its auto-ack has no ack_for.
    let leaked = timeout(Duration::from_millis(300), async {
        loop {
            match event_rx_b.recv().await {
                Some(SwarmEvent::Receipt { .. }) => break true,
                Some(_) => {}
                None => break false,
            }
        }
    })
    .await
    .unwrap_or(false);
    assert!(
        !leaked,
        "the seen control DM must not produce a phantom receipt on the reader"
    );
}

/// Group delivery receipt (kind 3): B persists A's group message and acks it
/// on the group topic; A surfaces a kind-3 `Receipt`. The ack itself is
/// control traffic — never persisted as a chat row, never acked again.
#[tokio::test]
async fn test_spawn_handler_group_delivery_receipt() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, mut event_rx_a, cmd_tx_a) =
        spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    for tx in [&cmd_tx_a, &cmd_tx_b] {
        tx.send(SwarmCommand::SubscribeGroup {
            group_id: "g-receipt".to_string(),
        })
        .await
        .unwrap();
    }
    // Let gossipsub mesh the group topic before publishing.
    tokio::time::sleep(Duration::from_secs(2)).await;

    cmd_tx_a
        .send(SwarmCommand::PublishGroup {
            group_id: "g-receipt".to_string(),
            content: "group hello".to_string(),
            nickname: Some("tester".to_string()),
            msg_id: Some("g-ack-1".to_string()),
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::GroupMessage(_)) = event_rx_b.recv().await {
                break;
            }
        }
    })
    .await
    .expect("Timeout waiting for group message on B");

    let receipt = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::Receipt { kind, ack_for, .. }) = event_rx_a.recv().await {
                break (kind, ack_for);
            }
        }
    })
    .await
    .expect("Timeout waiting for group receipt on A");

    assert_eq!(receipt.0, p2p_app::messages::RECEIPT_KIND_DELIVERY_GROUP);
    assert_eq!(receipt.1, "g-ack-1");

    // The ack control message must not surface as a chat row on B.
    let chat_row = timeout(Duration::from_millis(300), async {
        loop {
            match event_rx_b.recv().await {
                Some(SwarmEvent::GroupMessage(_)) => break true,
                Some(_) => continue,
                None => break false,
            }
        }
    })
    .await
    .unwrap_or(false);
    assert!(
        !chat_row,
        "group receipt control traffic must not render as chat"
    );
}

/// A receipt-only DM (empty content, `ack_for` set) for a broadcast message
/// should surface as a `Receipt` event for the original broadcaster.
#[tokio::test]
async fn test_spawn_handler_broadcast_receipt() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();

    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, mut event_rx_a, cmd_tx_a) =
        spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, _cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::Publish {
            content: "broadcast with receipt".to_string(),
            nickname: Some("tester".to_string()),
            msg_id: Some("bcast-ack-1".to_string()),
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // B receives the broadcast (and automatically sends a receipt-only DM back).
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::BroadcastMessage(_)) = event_rx_b.recv().await {
                break;
            }
        }
    })
    .await
    .expect("Timeout waiting for broadcast message on B");

    // A receives the receipt for "bcast-ack-1" from B.
    let receipt = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::Receipt {
                peer_id, ack_for, ..
            }) = event_rx_a.recv().await
            {
                break (peer_id, ack_for);
            }
        }
    })
    .await
    .expect("Timeout waiting for broadcast receipt on A");

    assert_eq!(receipt.0, peer_b.to_string());
    assert_eq!(receipt.1, "bcast-ack-1");
}

/// Two media sessions exchange CBOR μ-law frames on the dedicated lane; the
/// receiver's jitter buffer releases the first frame once the second arrives,
/// and the frontend gets decoded PCM with the authenticated peer/call ids.
#[tokio::test]
async fn test_spawn_handler_call_media_roundtrip() {
    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();
    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let (_handle_a, _event_rx_a, cmd_tx_a) = spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::StartCallMedia {
            call_id: "call-media-1".to_string(),
            peer_id: peer_b.to_string(),
        })
        .await
        .unwrap();
    cmd_tx_b
        .send(SwarmCommand::StartCallMedia {
            call_id: "call-media-1".to_string(),
            peer_id: peer_a.to_string(),
        })
        .await
        .unwrap();

    // The receiver holds back one frame for reordering, so send two.
    for sample in [100_i16, 200] {
        cmd_tx_a
            .send(SwarmCommand::SendCallMedia {
                call_id: "call-media-1".to_string(),
                pcm: vec![sample; p2p_app::call_media::SAMPLES_PER_FRAME],
            })
            .await
            .unwrap();
    }

    let (call_id, sender, pcm) = timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::CallMediaFrame {
                call_id,
                peer_id,
                pcm,
            }) = event_rx_b.recv().await
            {
                break (call_id, peer_id, pcm);
            }
        }
    })
    .await
    .expect("Timeout waiting for media frame on B");

    assert_eq!(call_id, "call-media-1");
    assert_eq!(sender, peer_a.to_string());
    assert_eq!(pcm.len(), p2p_app::call_media::SAMPLES_PER_FRAME);
    assert!((i32::from(pcm[0]) - 100).abs() <= 1024);
}

async fn expect_share_offer(
    rx: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    share_id: &str,
) -> p2p_app::shares::ShareOffer {
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::ShareOffered { offer, .. }) = rx.recv().await
                && offer.share_id == share_id
            {
                break offer;
            }
        }
    })
    .await
    .expect("Timeout waiting for share offer")
}

async fn expect_share_rejection(
    rx: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    share_id: &str,
) -> String {
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::ShareRejected {
                share_id: id,
                reason,
                ..
            }) = rx.recv().await
                && id == share_id
            {
                break reason;
            }
        }
    })
    .await
    .expect("Timeout waiting for share rejection")
}

async fn expect_share_update(
    rx: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    share_id: &str,
) -> (String, u64, usize) {
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::ShareUpdated {
                peer_id,
                share_id: id,
                revision,
                written,
                ..
            }) = rx.recv().await
                && id == share_id
            {
                break (peer_id, revision, written);
            }
        }
    })
    .await
    .expect("Timeout waiting for share update")
}

/// A public, writable share goes over the wire end to end: offer, list,
/// manifest, then a stale submission that is rejected and retried at the
/// current revision. A current-thread runtime keeps each handler on the same
/// thread-local test database as the assertions.
/// Offer + discovery + manifest-request leg of the share e2e test, split out
/// so the test body stays under clippy's `too_many_lines` limit.
async fn verify_share_offer_roundtrip(
    event_rx_b: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    cmd_tx_b: &tokio::sync::mpsc::Sender<SwarmCommand>,
    peer_a: &libp2p::PeerId,
    share_id: &str,
    expected_name: &str,
) {
    let advertised = expect_share_offer(event_rx_b, share_id).await;
    assert_eq!(advertised.name, expected_name);
    assert!(advertised.public_write);

    cmd_tx_b
        .send(SwarmCommand::ListShares {
            peer_id: peer_a.to_string(),
        })
        .await
        .unwrap();
    assert_eq!(
        expect_share_offer(event_rx_b, share_id).await.share_id,
        share_id
    );
}

#[tokio::test(flavor = "current_thread")]
async fn test_spawn_handler_share_offer_manifest_and_revision_retry() {
    use p2p_app::shares::{self, ShareKind, ShareManifest};

    let _db = IsolatedSwarmDb::init();
    let (mut swarm_a, peer_a) = build_test_swarm();
    let (mut swarm_b, peer_b) = build_test_swarm();
    connect_swarms(&mut swarm_a, &peer_a, &mut swarm_b, &peer_b).await;

    let share = shares::create_share("Wire docs", "owner", ShareKind::Public, true, None)
        .expect("create share");
    let initial = ShareManifest {
        share_id: share.share_id.clone(),
        name: share.name.clone(),
        revision: 1,
        entries: vec![],
    };
    shares::save_manifest(&share.share_id, &initial).expect("save initial manifest");
    let offer = shares::offer_for_share(&share.share_id)
        .expect("offer")
        .expect("share present");

    let (_handle_a, mut event_rx_a, cmd_tx_a) =
        spawn_swarm_handler(swarm_a, CHAT_TOPIC.to_string());
    let (_handle_b, mut event_rx_b, cmd_tx_b) =
        spawn_swarm_handler(swarm_b, CHAT_TOPIC.to_string());

    cmd_tx_a
        .send(SwarmCommand::SendShareOffer {
            peer_ids: vec![peer_b.to_string()],
            offer: Box::new(offer),
        })
        .await
        .unwrap();
    verify_share_offer_roundtrip(
        &mut event_rx_b,
        &cmd_tx_b,
        &peer_a,
        &share.share_id,
        "Wire docs",
    )
    .await;

    cmd_tx_b
        .send(SwarmCommand::RequestShareManifest {
            peer_id: peer_a.to_string(),
            share_id: share.share_id.clone(),
        })
        .await
        .unwrap();
    let received = timeout(Duration::from_secs(120), async {
        loop {
            if let Ok(manifest) = shares::load_manifest(&share.share_id) {
                break manifest;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("Timeout waiting for manifest on B");
    assert_eq!(received, initial);

    let proposed = ShareManifest {
        revision: 0,
        ..initial.clone()
    };
    cmd_tx_b
        .send(SwarmCommand::PublishShareSnapshot {
            peer_id: peer_a.to_string(),
            base_revision: 0,
            manifest: Box::new(proposed.clone()),
        })
        .await
        .unwrap();
    let reason = expect_share_rejection(&mut event_rx_b, &share.share_id).await;
    assert!(reason.contains("stale share revision"), "{reason}");
    assert_eq!(
        shares::get_share(&share.share_id)
            .expect("get")
            .expect("present")
            .revision,
        1
    );

    cmd_tx_b
        .send(SwarmCommand::PublishShareSnapshot {
            peer_id: peer_a.to_string(),
            base_revision: 1,
            manifest: Box::new(proposed),
        })
        .await
        .unwrap();
    let (writer, revision, written) = expect_share_update(&mut event_rx_a, &share.share_id).await;
    assert_eq!(writer, peer_b.to_string());
    assert_eq!(revision, 2);
    assert_eq!(written, 0);
    assert_eq!(
        shares::get_share(&share.share_id)
            .expect("get")
            .expect("present")
            .revision,
        2
    );
}

/// Wait for the handler's connection event from a specific peer.
async fn wait_for_peer_connected(
    events: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    peer: &libp2p::PeerId,
) -> Result<(), String> {
    timeout(Duration::from_secs(20), async {
        loop {
            if let Some(SwarmEvent::PeerConnected(id)) = events.recv().await
                && id == peer.to_string()
            {
                break;
            }
        }
    })
    .await
    .map_err(|_| format!("never saw {peer} connect"))
}

/// Owner-side setup: stage one real blob, publish a one-file public manifest,
/// and return the offer for the share lane. No blob is copied to the receiver.
fn owner_share_offer(payload: &[u8]) -> Result<p2p_app::shares::ShareOffer, String> {
    use p2p_app::shares::{self, ShareEntry, ShareKind, ShareManifest};

    let attachment = p2p_app::files::store_outgoing_bytes("shared.txt", payload)
        .map_err(|e| format!("store blob: {e}"))?;
    let share = shares::create_share("Two-node docs", "owner", ShareKind::Public, false, None)
        .map_err(|e| format!("create share: {e}"))?;
    let manifest = ShareManifest {
        share_id: share.share_id.clone(),
        name: share.name.clone(),
        revision: 1,
        entries: vec![ShareEntry::new(
            "shared.txt".to_string(),
            attachment.file_id,
            attachment.size,
            attachment.mime,
        )],
    };
    shares::save_manifest(&share.share_id, &manifest).map_err(|e| format!("save manifest: {e}"))?;
    shares::offer_for_share(&share.share_id)
        .map_err(|e| format!("offer: {e}"))?
        .ok_or_else(|| "share missing after create".to_string())
}

fn spawn_share_owner_node(
    db_path: String,
    keypair: Keypair,
    peer_b: libp2p::PeerId,
    addr_b_rx: std::sync::mpsc::Receiver<libp2p::Multiaddr>,
    release_rx: tokio::sync::oneshot::Receiver<()>,
    done_tx: std::sync::mpsc::Sender<Result<(), String>>,
    payload: Vec<u8>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let outcome = (|| -> Result<(), String> {
            p2p_app::db::set_db_url(&db_path);
            p2p_app::db::init_database().map_err(|e| format!("init A db: {e}"))?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("A runtime: {e}"))?;
            let addr_b = addr_b_rx.recv().map_err(|_| "B never sent its address")?;

            runtime.block_on(async {
                // mDNS binds a netlink socket at construction time, so the swarm
                // itself must be built inside the Tokio runtime.
                let (mut swarm, _) = build_test_swarm_with_identity(keypair);
                swarm
                    .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("listen addr"))
                    .map_err(|e| format!("listen A: {e}"))?;
                let (_handle, mut events, commands) =
                    spawn_swarm_handler(swarm, CHAT_TOPIC.to_string());
                commands
                    .send(SwarmCommand::Dial {
                        address: addr_b.to_string(),
                    })
                    .await
                    .map_err(|e| format!("dial B: {e}"))?;
                wait_for_peer_connected(&mut events, &peer_b).await?;

                let offer = owner_share_offer(&payload)?;
                commands
                    .send(SwarmCommand::SendShareOffer {
                        peer_ids: vec![peer_b.to_string()],
                        offer: Box::new(offer),
                    })
                    .await
                    .map_err(|e| format!("send offer: {e}"))?;

                // Keep the handler serving meta/chunk requests until B is done.
                release_rx
                    .await
                    .map_err(|_| "A released before B finished".to_string())
            })
        })();
        let _ = done_tx.send(outcome);
    })
}

async fn wait_for_share_offer(
    events: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    peer: &libp2p::PeerId,
) -> Result<p2p_app::shares::ShareOffer, String> {
    timeout(Duration::from_secs(20), async {
        loop {
            if let Some(SwarmEvent::ShareOffered { peer_id, offer }) = events.recv().await
                && peer_id == peer.to_string()
            {
                break offer;
            }
        }
    })
    .await
    .map_err(|_| "never saw the share offer".to_string())
}

async fn wait_for_share_apply(
    events: &mut tokio::sync::mpsc::Receiver<SwarmEvent>,
    share_id: &str,
) -> Result<(u64, usize), String> {
    timeout(Duration::from_secs(120), async {
        loop {
            if let Some(SwarmEvent::ShareUpdated {
                share_id: id,
                revision,
                written,
                ..
            }) = events.recv().await
                && id == share_id
            {
                break (revision, written);
            }
        }
    })
    .await
    .map_err(|_| "never applied the pulled manifest".to_string())
}

fn spawn_share_receiver_node(
    db_path: String,
    keypair: Keypair,
    peer_a: libp2p::PeerId,
    addr_tx: std::sync::mpsc::Sender<libp2p::Multiaddr>,
    done_tx: std::sync::mpsc::Sender<Result<(), String>>,
    root: std::path::PathBuf,
    payload: Vec<u8>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let outcome = (|| -> Result<(), String> {
            p2p_app::db::set_db_url(&db_path);
            p2p_app::db::init_database().map_err(|e| format!("init B db: {e}"))?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("B runtime: {e}"))?;
            runtime.block_on(async {
                use libp2p::futures::StreamExt as _;
                let (mut swarm, _) = build_test_swarm_with_identity(keypair);
                swarm
                    .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("listen addr"))
                    .map_err(|e| format!("listen B: {e}"))?;
                let addr = timeout(Duration::from_secs(20), async {
                    loop {
                        if let Libp2pSwarmEvent::NewListenAddr { address, .. } =
                            swarm.select_next_some().await
                        {
                            break address;
                        }
                    }
                })
                .await
                .map_err(|_| "B never got a listen address".to_string())?;
                addr_tx.send(addr).map_err(|_| "A stopped listening")?;

                let (_handle, mut events, commands) =
                    spawn_swarm_handler(swarm, CHAT_TOPIC.to_string());
                wait_for_peer_connected(&mut events, &peer_a).await?;
                let offer = wait_for_share_offer(&mut events, &peer_a).await?;
                let share = p2p_app::shares::accept_offer(
                    &offer,
                    Some(root.to_str().ok_or("non-UTF-8 share root")?),
                )
                .map_err(|e| format!("accept offer: {e}"))?;
                commands
                    .send(SwarmCommand::RequestShareManifest {
                        peer_id: peer_a.to_string(),
                        share_id: share.share_id.clone(),
                    })
                    .await
                    .map_err(|e| format!("request manifest: {e}"))?;

                let (revision, written) =
                    wait_for_share_apply(&mut events, &share.share_id).await?;
                assert_eq!(revision, 1);
                assert_eq!(written, 1);
                let manifest = p2p_app::shares::load_manifest(&share.share_id)
                    .map_err(|e| format!("load B manifest: {e}"))?;
                let entry = manifest.entries.first().ok_or("manifest has no entry")?;
                assert_eq!(entry.path, "shared.txt");
                assert_eq!(
                    std::fs::read(root.join(&entry.path))
                        .map_err(|e| format!("read apply: {e}"))?,
                    payload
                );
                let blob = p2p_app::files::file_path(&entry.file_id)
                    .ok_or("pulled blob not in B's store")?;
                assert!(std::path::Path::new(&blob).exists());
                Ok(())
            })
        })();
        let _ = done_tx.send(outcome);
    })
}

/// A public share's manifest references a blob that only the owner holds. Two
/// nodes with separate per-thread databases and blob stores connect over gossip,
/// so the receiver must discover the missing file, pull it over the files lane,
/// and only then apply the manifest into its bound local folder.
///
/// The DB URL is thread-local in test builds, so each node gets a current-thread
/// runtime on its own OS thread: no `set_db_url` race and no pre-seeded blob on
/// the receiver.
#[test]
fn test_share_blob_pull_applies_with_separate_node_databases() {
    let dir_a = tempfile::tempdir().expect("temp dir A");
    let dir_b = tempfile::tempdir().expect("temp dir B");
    let db_a = dir_a
        .path()
        .join("a.db")
        .to_str()
        .expect("UTF-8 path")
        .to_string();
    let db_b = dir_b
        .path()
        .join("b.db")
        .to_str()
        .expect("UTF-8 path")
        .to_string();
    let root_b = dir_b.path().join("incoming");
    std::fs::create_dir_all(&root_b).expect("create B share root");

    let keypair_a = Keypair::generate_ed25519();
    let keypair_b = Keypair::generate_ed25519();
    let peer_a = keypair_a.public().to_peer_id();
    let peer_b = keypair_b.public().to_peer_id();
    let payload = b"two-node share payload".to_vec();

    let (addr_b_tx, addr_b_rx) = std::sync::mpsc::channel::<libp2p::Multiaddr>();
    let (done_a_tx, done_a_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let (done_b_tx, done_b_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel::<()>();

    let handle_a = spawn_share_owner_node(
        db_a,
        keypair_a,
        peer_b,
        addr_b_rx,
        release_rx,
        done_a_tx,
        payload.clone(),
    );
    let handle_b = spawn_share_receiver_node(
        db_b, keypair_b, peer_a, addr_b_tx, done_b_tx, root_b, payload,
    );

    let result_b = done_b_rx
        .recv_timeout(Duration::from_secs(90))
        .expect("B thread timed out");
    let _ = release_tx.send(());
    let result_a = done_a_rx
        .recv_timeout(Duration::from_secs(30))
        .expect("A thread timed out");
    handle_a.join().expect("A thread panicked");
    handle_b.join().expect("B thread panicked");
    assert_eq!(result_a, Ok(()));
    assert_eq!(result_b, Ok(()));
}

/// `SendDm` with a peer ID that doesn't parse as a valid `PeerId` is silently
/// ignored: no request is sent and the handler keeps running.
#[tokio::test]
async fn test_send_dm_invalid_peer_id_is_ignored() {
    let _db = IsolatedSwarmDb::init();
    let (swarm, _peer_id) = build_test_swarm();
    let (handle, _event_rx, cmd_tx) = spawn_swarm_handler(swarm, CHAT_TOPIC.to_string());

    cmd_tx
        .send(SwarmCommand::SendDm {
            peer_id: "not-a-valid-peer-id".to_string(),
            content: "hello".to_string(),
            nickname: None,
            msg_id: None,
            ack_for: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // Handler should remain alive and keep accepting further commands.
    cmd_tx
        .send(SwarmCommand::Publish {
            content: "still alive".to_string(),
            nickname: None,
            msg_id: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // Give the spawned handler task a chance to process both commands
    // before the test runtime shuts down.
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(handle);
}

/// Publishing to a topic with no subscribers/peers returns an error from
/// gossipsub, which the handler logs and otherwise ignores.
#[tokio::test]
async fn test_publish_with_no_peers_logs_error_and_continues() {
    let _db = IsolatedSwarmDb::init();
    let (swarm, _peer_id) = build_test_swarm();
    let (handle, _event_rx, cmd_tx) = spawn_swarm_handler(swarm, "unsubscribed-topic".to_string());

    cmd_tx
        .send(SwarmCommand::Publish {
            content: "still alive".to_string(),
            nickname: None,
            msg_id: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // Handler should remain alive after logging the publish error.
    cmd_tx
        .send(SwarmCommand::Publish {
            content: "still alive".to_string(),
            nickname: None,
            msg_id: None,
            attachment: None,
            reply_to: None,
        })
        .await
        .unwrap();

    // Give the spawned handler task a chance to process both commands
    // before the test runtime shuts down.
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(handle);
}

/// Dropping the command sender should not crash the handler task. The task
/// may either exit (if its `tokio::select!` loop observes the closed
/// channel before another swarm event arrives) or keep running indefinitely
/// driven by swarm/gossipsub housekeeping events; both are acceptable, so we
/// bound the wait with a timeout rather than asserting a specific outcome.
#[tokio::test]
async fn test_handler_survives_command_sender_drop() {
    let _db = IsolatedSwarmDb::init();
    let (swarm, _peer_id) = build_test_swarm();
    let (handle, _event_rx, cmd_tx) = spawn_swarm_handler(swarm, CHAT_TOPIC.to_string());

    drop(cmd_tx);

    // Task exited cleanly via the `else` branch of its select loop,
    // or is still running driven by swarm events; both are fine.
    if let Ok(join_result) = timeout(Duration::from_millis(500), handle).await {
        assert!(join_result.is_ok(), "handler task panicked");
    }
}

#[cfg(feature = "relay")]
fn build_test_swarm_with_identity(
    keypair: Keypair,
) -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    let peer_id = keypair.public().to_peer_id();

    let swarm = libp2p::SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_tcp(
            tcp::Config::default().nodelay(true),
            libp2p::noise::Config::new,
            yamux::Config::default,
        )
        .unwrap()
        .with_quic()
        .with_relay_client(libp2p::noise::Config::new, libp2p::yamux::Config::default)
        .unwrap()
        .with_behaviour(|key, relay_client| {
            build_behaviour(key, NetworkSize::Small, relay_client).map_err(
                |e| -> Box<dyn std::error::Error + Send + Sync> {
                    Box::new(std::io::Error::other(e))
                },
            )
        })
        .unwrap()
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_mins(1)))
        .build();

    (swarm, peer_id)
}

#[cfg(feature = "relay")]
fn build_test_swarm() -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    build_test_swarm_with_identity(Keypair::generate_ed25519())
}

/// Build a swarm whose identity matches the one `e2e::open_incoming` reads from
/// the (thread-local) test database, so an inbound sealed DM can be decrypted.
#[cfg(feature = "relay")]
fn build_test_swarm_with_db_identity() -> (libp2p::Swarm<p2p_app::AppBehaviour>, libp2p::PeerId) {
    let keypair = p2p_app::db::get_libp2p_identity().expect("test identity");
    build_test_swarm_with_identity(keypair)
}

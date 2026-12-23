#![cfg(feature = "tox")]

use p2p_app::interop::tox::ToxNode;
use std::time::{Duration, Instant};

#[test]
fn zoxcore_tox_instance_reports_local_address() {
    let node = ToxNode::new().expect("tox_new");
    let addr = node.address_hex();
    assert_eq!(addr.len(), 76); // 38 bytes * 2
    assert!(addr.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn zoxcore_tox_nodes_exchange_friend_message_locally() {
    let mut a = ToxNode::new().expect("tox A");
    let mut b = ToxNode::new().expect("tox B");

    let a_pk = a.public_key();
    let b_pk = b.public_key();
    let a_port = a.udp_port().expect("a udp port");
    let b_port = b.udp_port().expect("b udp port");

    // Make the nodes known to each other via local DHT bootstrap.
    a.bootstrap("127.0.0.1", b_port, &b_pk)
        .expect("a bootstrap b");
    b.bootstrap("127.0.0.1", a_port, &a_pk)
        .expect("b bootstrap a");

    // Mutual friend add (no request) so messaging is allowed.
    let a_friend_b = a.add_friend_norequest(&b_pk).expect("a add b");
    let b_friend_a = b.add_friend_norequest(&a_pk).expect("b add a");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut connected = false;
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        let a_conn = a.friend_connection_status(a_friend_b).unwrap_or(0);
        let b_conn = b.friend_connection_status(b_friend_a).unwrap_or(0);
        if a_conn != 0 && b_conn != 0 {
            connected = true;
            break;
        }
        let delay = std::cmp::min(a.iteration_interval_ms(), b.iteration_interval_ms());
        std::thread::sleep(Duration::from_millis(u64::from(delay.max(10))));
    }
    assert!(connected, "tox friends did not connect locally");

    a.send_message(a_friend_b, "hello from trifa interop")
        .expect("send");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut got: Vec<String> = Vec::new();
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        got.extend(b.drain_messages().into_iter().map(|m| m.body));
        if got.iter().any(|m| m == "hello from trifa interop") {
            break;
        }
        let delay = std::cmp::min(a.iteration_interval_ms(), b.iteration_interval_ms());
        std::thread::sleep(Duration::from_millis(u64::from(delay.max(10))));
    }
    assert!(
        got.iter().any(|m| m == "hello from trifa interop"),
        "B did not receive message, got: {got:?}"
    );
}

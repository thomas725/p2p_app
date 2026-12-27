#![cfg(feature = "tox")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_ptr_alignment,
    clippy::ptr_as_ptr,
    clippy::ref_as_ptr,
    clippy::borrow_as_ptr,
    clippy::as_underscore,
    clippy::multiple_unsafe_ops_per_block,
    clippy::undocumented_unsafe_blocks,
    clippy::too_many_lines
)]

use p2p_app::interop::ExternalTransport;
use p2p_app::interop::tox::{self, TOX_HASH_LENGTH, TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK, ToxNode};
use std::time::{Duration, Instant};

#[test]
fn zoxcore_tox_instance_reports_local_address() {
    let node = ToxNode::new().expect("tox_new");
    let addr = node.address_hex();
    assert_eq!(addr.len(), 76); // 38 bytes * 2
    assert!(addr.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn tox_identity_savedata_round_trips_and_public_bootstrap_nodes_load() {
    let node = ToxNode::new().expect("tox_new");
    let pk_before = node.public_key_hex();
    let addr_before = node.address_hex();
    let saved = node.savedata();
    assert!(!saved.is_empty(), "savedata must not be empty");

    let restored = ToxNode::from_savedata(&saved).expect("restore");
    assert_eq!(restored.public_key_hex(), pk_before);
    assert_eq!(restored.address_hex(), addr_before);

    let nodes = tox::default_bootstrap_nodes();
    assert!(!nodes.is_empty(), "bootstrap nodes must not be empty");
    // Exercises public-bootstrap code path (network may be unavailable).
    let mut boot = ToxNode::new().expect("boot node");
    let _count = boot.bootstrap_public();
}

#[test]
fn zoxcore_tox_nodes_exchange_friend_message_locally_and_map_to_interop() {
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

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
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

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    let mut got: Vec<String> = Vec::new();
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        got.extend(
            b.drain_messages()
                .into_iter()
                .map(|m| String::from_utf8_lossy(&m.body).into_owned()),
        );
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

    // Map received tox message into p2p_app interop record.
    let mapped = tox::map_incoming_friend_message(&a.public_key_hex(), "hello from trifa interop");
    assert_eq!(mapped.from.transport, ExternalTransport::Tox);
    assert_eq!(mapped.from.external_id, a.public_key_hex());
    assert!(mapped.from.display.starts_with("tox:"));
    assert_eq!(mapped.body, "hello from trifa interop");
}

#[test]
#[ignore = "requires public internet/Tox DHT"]
fn tox_public_dht_bootstrap_connects() {
    let mut node = ToxNode::new().expect("tox_new");
    let count = node.bootstrap_public();
    eprintln!("bootstrap requests accepted: {count}");
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(30))
        .expect("deadline overflow");
    let mut status = 0;
    while Instant::now() < deadline {
        node.iterate();
        status = node.self_connection_status();
        if status != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(u64::from(
            node.iteration_interval_ms().max(50),
        )));
    }
    eprintln!("self_connection_status={status}");
    assert!(count > 0, "no bootstrap nodes accepted");
    assert!(status != 0, "did not connect to public Tox DHT");
}

#[test]
fn zoxcore_tox_messagev3_id_and_high_level_ack_round_trip() {
    let msg_id = ToxNode::messagev3_new_id().expect("v3 id");
    assert_eq!(msg_id.len(), TOX_HASH_LENGTH);

    let mut a = ToxNode::new().expect("tox A");
    let mut b = ToxNode::new().expect("tox B");
    let a_pk = a.public_key();
    let b_pk = b.public_key();
    let a_port = a.udp_port().expect("a udp port");
    let b_port = b.udp_port().expect("b udp port");
    a.bootstrap("127.0.0.1", b_port, &b_pk)
        .expect("a bootstrap b");
    b.bootstrap("127.0.0.1", a_port, &a_pk)
        .expect("b bootstrap a");
    let a_friend_b = a.add_friend_norequest(&b_pk).expect("a add b");
    let _b_friend_a = b.add_friend_norequest(&a_pk).expect("b add a");

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    let mut connected = false;
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        if a.friend_connection_status(a_friend_b).unwrap_or(0) != 0 {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(connected, "not connected");

    a.send_typed_message(a_friend_b, TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK, &msg_id)
        .expect("send ack");

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    let mut received = None;
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        for m in b.drain_messages() {
            if m.message_type == TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK {
                received = Some(m);
                break;
            }
        }
        if received.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let received = received.expect("ack received");
    assert_eq!(received.message_type, TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK);
    assert_eq!(received.body, msg_id);
}

#[test]
fn zoxcore_msgv3_tracked_message_gets_high_level_ack() {
    use p2p_app::interop::tox::MsgV3AckTracker;

    let mut a = ToxNode::new().expect("tox A");
    let mut b = ToxNode::new().expect("tox B");
    let a_pk = a.public_key();
    let b_pk = b.public_key();
    a.bootstrap("127.0.0.1", b.udp_port().expect("b port"), &b_pk)
        .expect("a bootstrap b");
    b.bootstrap("127.0.0.1", a.udp_port().expect("a port"), &a_pk)
        .expect("b bootstrap a");
    let a_friend_b = a.add_friend_norequest(&b_pk).expect("a add b");
    let b_friend_a = b.add_friend_norequest(&a_pk).expect("b add a");

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();
        if a.friend_connection_status(a_friend_b).unwrap_or(0) != 0
            && b.friend_connection_status(b_friend_a).unwrap_or(0) != 0
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let mut tracker = MsgV3AckTracker::new();
    let msg_id = a
        .send_msgv3_tracked(a_friend_b, "hello trifa", &mut tracker)
        .expect("send tracked");
    assert_eq!(tracker.pending_count(), 1);
    assert!(!tracker.is_acked(&msg_id));

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    let mut ack_sent = false;
    let mut acked = false;
    while Instant::now() < deadline {
        a.iterate();
        b.iterate();

        for m in b.drain_messages() {
            let text = String::from_utf8_lossy(&m.body).into_owned();
            if let Some((id, body)) = ToxNode::parse_msgv3_payload(&text) {
                assert_eq!(body, "hello trifa");
                b.send_high_level_ack(b_friend_a, &id).expect("send ack");
                ack_sent = true;
            }
        }
        for m in a.drain_messages() {
            if m.message_type == TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK && m.body.len() == TOX_HASH_LENGTH
            {
                let mut id = [0_u8; TOX_HASH_LENGTH];
                id.copy_from_slice(&m.body);
                tracker.mark_acked(&id);
            }
        }
        if ack_sent && tracker.is_acked(&msg_id) {
            acked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    assert!(ack_sent, "receiver did not parse/send ack");
    assert!(acked, "sender did not observe high-level ack");
    assert_eq!(tracker.pending_count(), 0);
}

#[test]
fn zoxcore_tox_file_transfer_round_trip() {
    use core::ffi::c_void;
    use p2p_app::interop::tox::tox_sys;
    use std::sync::{Mutex, OnceLock};

    struct FtState {
        incoming: Vec<u8>,
        outgoing: Vec<u8>,
        incoming_done: bool,
    }
    static A: OnceLock<Mutex<FtState>> = OnceLock::new();
    static B: OnceLock<Mutex<FtState>> = OnceLock::new();
    fn st(s: &'static OnceLock<Mutex<FtState>>, outgoing: Vec<u8>) -> &'static Mutex<FtState> {
        s.get_or_init(|| {
            Mutex::new(FtState {
                incoming: Vec::new(),
                outgoing,
                incoming_done: false,
            })
        })
    }

    unsafe extern "C" fn recv_cb(
        tox: *mut tox_sys::Tox,
        friend_number: u32,
        file_number: u32,
        _kind: u32,
        _file_size: u64,
        _filename: *const u8,
        _filename_length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        let _ = s;
        let mut err = 0;
        unsafe {
            tox_sys::tox_file_control(
                tox,
                friend_number,
                file_number,
                tox_sys::TOX_FILE_CONTROL_RESUME,
                &mut err,
            );
        }
    }
    unsafe extern "C" fn recv_chunk_cb(
        _tox: *mut tox_sys::Tox,
        _friend_number: u32,
        _file_number: u32,
        _position: u64,
        data: *const u8,
        length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        let mut g = s.lock().unwrap();
        if length == 0 {
            g.incoming_done = true;
            return;
        }
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        g.incoming.extend_from_slice(bytes);
    }
    unsafe extern "C" fn chunk_req_cb(
        tox: *mut tox_sys::Tox,
        friend_number: u32,
        file_number: u32,
        position: u64,
        length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        let g = s.lock().unwrap();
        let pos = usize::try_from(position).unwrap_or(0);
        let end = (pos + length).min(g.outgoing.len());
        let data = if pos < end {
            g.outgoing[pos..end].as_ptr()
        } else {
            std::ptr::null()
        };
        let len = end.saturating_sub(pos);
        let mut err = 0;
        unsafe {
            tox_sys::tox_file_send_chunk(
                tox,
                friend_number,
                file_number,
                position,
                data,
                len,
                &mut err,
            );
        }
    }

    let mut a = ToxNode::new().expect("a");
    let mut b = ToxNode::new().expect("b");
    let a_pk = a.public_key();
    let b_pk = b.public_key();
    a.bootstrap("127.0.0.1", b.udp_port().expect("bp"), &b_pk)
        .expect("ab");
    b.bootstrap("127.0.0.1", a.udp_port().expect("ap"), &a_pk)
        .expect("ba");
    a.add_friend_norequest(&b_pk).expect("add b");
    b.add_friend_norequest(&a_pk).expect("add a");

    let payload = b"hello file transfer from tox".to_vec();
    let sa = st(&A, payload.clone());
    let sb = st(&B, Vec::new());
    unsafe {
        tox_sys::tox_callback_file_chunk_request(a.as_raw(), chunk_req_cb);
        tox_sys::tox_callback_file_recv(b.as_raw(), recv_cb);
        tox_sys::tox_callback_file_recv_chunk(b.as_raw(), recv_chunk_cb);
    }

    // wait connected
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    while Instant::now() < deadline {
        unsafe {
            a.iterate_with(std::ptr::from_ref(&sa).cast_mut().cast());
        }
        unsafe {
            b.iterate_with(std::ptr::from_ref(&sb).cast_mut().cast());
        }
        if a.friend_connection_status(0).unwrap_or(0) != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let name = b"hello.txt";
    let mut err = 0;
    let file_num = unsafe {
        tox_sys::tox_file_send(
            a.as_raw(),
            0,
            tox_sys::TOX_FILE_KIND_DATA,
            u64::try_from(payload.len()).unwrap_or(u64::MAX),
            std::ptr::null(),
            name.as_ptr(),
            name.len(),
            &mut err,
        )
    };
    assert_eq!(err, 0);

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    while Instant::now() < deadline {
        unsafe {
            a.iterate_with(std::ptr::from_ref(&sa).cast_mut().cast());
        }
        unsafe {
            b.iterate_with(std::ptr::from_ref(&sb).cast_mut().cast());
        }
        if sb.lock().unwrap().incoming_done {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let got = sb.lock().unwrap();
    assert!(
        got.incoming_done,
        "file transfer not done (file_num={file_num})"
    );
    assert_eq!(got.incoming, payload);
}

#[test]
fn zoxcore_tox_ftv2_file_transfer_round_trip() {
    use core::ffi::c_void;
    use p2p_app::interop::tox::tox_sys;
    use std::sync::{Mutex, OnceLock};

    const FILE_ID_LEN: usize = 32;

    struct FtState {
        incoming: Vec<u8>,
        outgoing: Vec<u8>,
        incoming_done: bool,
        kind: u32,
        file_id: [u8; FILE_ID_LEN],
    }
    static A2: OnceLock<Mutex<FtState>> = OnceLock::new();
    static B2: OnceLock<Mutex<FtState>> = OnceLock::new();
    fn st(
        s: &'static OnceLock<Mutex<FtState>>,
        outgoing: Vec<u8>,
        file_id: [u8; FILE_ID_LEN],
    ) -> &'static Mutex<FtState> {
        s.get_or_init(|| {
            Mutex::new(FtState {
                incoming: Vec::new(),
                outgoing,
                incoming_done: false,
                kind: 0,
                file_id,
            })
        })
    }

    unsafe extern "C" fn recv_cb(
        tox: *mut tox_sys::Tox,
        friend_number: u32,
        file_number: u32,
        kind: u32,
        _file_size: u64,
        _filename: *const u8,
        _filename_length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        s.lock().unwrap().kind = kind;
        let mut err = 0;
        unsafe {
            tox_sys::tox_file_control(
                tox,
                friend_number,
                file_number,
                tox_sys::TOX_FILE_CONTROL_RESUME,
                &mut err,
            );
        }
    }
    unsafe extern "C" fn recv_chunk_cb(
        _tox: *mut tox_sys::Tox,
        _friend_number: u32,
        _file_number: u32,
        _position: u64,
        data: *const u8,
        length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        let mut g = s.lock().unwrap();
        if length == 0 {
            g.incoming_done = true;
            return;
        }
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        // FTV2 callback gives [file_id(32)][data] (offset stripped by toxcore).
        if bytes.len() > FILE_ID_LEN {
            g.incoming.extend_from_slice(&bytes[FILE_ID_LEN..]);
        } else {
            g.incoming.extend_from_slice(bytes);
        }
    }
    unsafe extern "C" fn chunk_req_cb(
        tox: *mut tox_sys::Tox,
        friend_number: u32,
        file_number: u32,
        position: u64,
        length: usize,
        user_data: *mut c_void,
    ) {
        let s = unsafe { &*user_data.cast::<std::sync::Mutex<FtState>>() };
        let buf = {
            let g = s.lock().unwrap();
            let pos = usize::try_from(position).unwrap_or(usize::MAX);
            let mut buf = Vec::new();
            if length == 0 {
                // final chunk request
            } else if pos < g.outgoing.len() {
                let end = (pos + length).min(g.outgoing.len());
                buf.extend_from_slice(&g.file_id);
                buf.extend_from_slice(&g.outgoing[pos..end]);
            }
            buf
        };
        let data = if buf.is_empty() {
            std::ptr::null()
        } else {
            buf.as_ptr()
        };
        let len = buf.len();
        let mut err = 0;
        unsafe {
            tox_sys::tox_file_send_chunk(
                tox,
                friend_number,
                file_number,
                position,
                data,
                len,
                &mut err,
            );
        }
    }

    let mut a = ToxNode::new().expect("a");
    let mut b = ToxNode::new().expect("b");
    let a_pk = a.public_key();
    let b_pk = b.public_key();
    a.bootstrap("127.0.0.1", b.udp_port().expect("bp"), &b_pk)
        .expect("ab");
    b.bootstrap("127.0.0.1", a.udp_port().expect("ap"), &a_pk)
        .expect("ba");
    a.add_friend_norequest(&b_pk).expect("add b");
    b.add_friend_norequest(&a_pk).expect("add a");

    let payload = b"ftv2 payload".to_vec();
    let mut file_id = [0_u8; FILE_ID_LEN];
    for (i, b) in file_id.iter_mut().enumerate() {
        *b = u8::try_from(i).unwrap_or(0);
    }
    let sa = st(&A2, payload.clone(), file_id);
    let sb = st(&B2, Vec::new(), file_id);
    unsafe {
        tox_sys::tox_callback_file_chunk_request(a.as_raw(), chunk_req_cb);
        tox_sys::tox_callback_file_recv(b.as_raw(), recv_cb);
        tox_sys::tox_callback_file_recv_chunk(b.as_raw(), recv_chunk_cb);
    }

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("deadline overflow");
    while Instant::now() < deadline {
        unsafe {
            a.iterate_with(std::ptr::from_ref(&sa).cast_mut().cast());
        }
        unsafe {
            b.iterate_with(std::ptr::from_ref(&sb).cast_mut().cast());
        }
        if a.friend_connection_status(0).unwrap_or(0) != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let name = b"ftv2.bin";
    let mut err = 0;
    let file_num = unsafe {
        tox_sys::tox_file_send(
            a.as_raw(),
            0,
            tox_sys::TOX_FILE_KIND_FTV2,
            u64::try_from(payload.len()).unwrap_or(u64::MAX),
            file_id.as_ptr(),
            name.as_ptr(),
            name.len(),
            &mut err,
        )
    };
    assert_eq!(err, 0, "file_send err={err}");

    let deadline = Instant::now()
        .checked_add(Duration::from_secs(15))
        .expect("deadline overflow");
    while Instant::now() < deadline {
        unsafe {
            a.iterate_with(std::ptr::from_ref(&sa).cast_mut().cast());
        }
        unsafe {
            b.iterate_with(std::ptr::from_ref(&sb).cast_mut().cast());
        }
        if sb.lock().unwrap().incoming_done {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let got = sb.lock().unwrap();
    assert!(
        got.incoming_done,
        "ftv2 not done (file_num={file_num}, got={} bytes)",
        got.incoming.len()
    );
    assert_eq!(got.incoming, payload);
    assert_eq!(got.kind, tox_sys::TOX_FILE_KIND_FTV2);
}

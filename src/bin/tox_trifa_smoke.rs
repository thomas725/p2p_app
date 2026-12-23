use p2p_app::interop::tox::{ToxNode, TOX_HASH_LENGTH, TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK};
use std::time::{Duration, Instant};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut peer_tox_id: Option<String> = None;
    let mut message = "hello from p2p_app tox smoke".to_owned();
    let mut save_path = std::path::PathBuf::from("tox_smoke_savedata.bin");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--peer" => peer_tox_id = args.next(),
            "--message" => message = args.next().unwrap_or(message),
            "--save" => save_path = std::path::PathBuf::from(args.next().ok_or("--save needs path")?),
            "--help" => {
                println!("Usage: tox_trifa_smoke [--peer <tox_id_hex>] [--message <text>] [--save <path>]");
                return Ok(());
            }
            _ => return Err(format!("unknown arg: {arg}")),
        }
    }

    let mut node = if save_path.exists() {
        let bytes = std::fs::read(&save_path).map_err(|e| e.to_string())?;
        ToxNode::from_savedata(&bytes)?
    } else {
        let n = ToxNode::new()?;
        std::fs::write(&save_path, n.savedata()).map_err(|e| e.to_string())?;
        n
    };

    println!("tox_id={}", node.address_hex());
    println!("tox_public_key={}", node.public_key_hex());
    let accepted = node.bootstrap_public();
    println!("bootstrap_accepted={accepted}");

    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        node.iterate();
        let status = node.self_connection_status();
        if status != 0 {
            println!("dht_connection_status={status}");
            break;
        }
        std::thread::sleep(Duration::from_millis(u64::from(node.iteration_interval_ms().max(50))));
    }

    let mut friend_number: Option<u32> = None;
    if let Some(peer) = peer_tox_id.as_deref() {
        let bytes = p2p_app::interop::tox::hex_decode(peer)?;
        if bytes.len() < 32 {
            return Err("peer tox id too short".to_owned());
        }
        let mut pk = [0_u8; 32];
        pk.copy_from_slice(&bytes[..32]);
        let f = node.add_friend_norequest(&pk)?;
        friend_number = Some(f);
        println!("added_friend={f}");

        // wait for friend connection then send tracked msgv3
        let mut sent = false;
        let deadline = Instant::now() + Duration::from_secs(120);
        while Instant::now() < deadline {
            node.iterate();
            if let Ok(status) = node.friend_connection_status(f) {
                if status != 0 && !sent {
                    let mut tracker = p2p_app::interop::tox::MsgV3AckTracker::new();
                    let msg_id = node.send_msgv3_tracked(f, &message, &mut tracker)?;
                    println!("sent_msgv3_id={}", p2p_app::interop::tox::hex_encode(&msg_id));
                    sent = true;
                }
            }
            for m in node.drain_messages() {
                let text = String::from_utf8_lossy(&m.body).into_owned();
                if m.message_type == TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK && m.body.len() == TOX_HASH_LENGTH {
                    println!("received_ack={}", p2p_app::interop::tox::hex_encode(&m.body));
                } else if let Some((id, body)) = ToxNode::parse_msgv3_payload(&text) {
                    println!("received_tracked_msg body={body} id={}", p2p_app::interop::tox::hex_encode(&id));
                    node.send_high_level_ack(f, &id)?;
                    println!("sent_ack_for={}", p2p_app::interop::tox::hex_encode(&id));
                } else {
                    println!("received_msg type={} body={text}", m.message_type);
                }
            }
            std::fs::write(&save_path, node.savedata()).map_err(|e| e.to_string())?;
            std::thread::sleep(Duration::from_millis(u64::from(node.iteration_interval_ms().max(50))));
        }
    } else {
        println!("no --peer provided; listening for incoming messages (Ctrl-C to stop)");
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            node.iterate();
            for m in node.drain_messages() {
                let text = String::from_utf8_lossy(&m.body).into_owned();
                println!("received_msg friend={} type={} body={text}", m.friend_number, m.message_type);
            }
            std::fs::write(&save_path, node.savedata()).map_err(|e| e.to_string())?;
            std::thread::sleep(Duration::from_millis(u64::from(node.iteration_interval_ms().max(50))));
        }
    }

    let _ = friend_number;
    Ok(())
}

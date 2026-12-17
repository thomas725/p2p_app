//! Peer blocklist / mute web method dispatch.

use super::{json, ok, parse};
use crate::api;
use serde_json::Value;

use super::super::params::PeerIdParams;

pub(super) fn blocklist(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "isPeerBlocked" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::is_peer_blocked(&p.peer_id))
        }
        "blockPeer" => {
            let p: PeerIdParams = parse(params)?;
            json(api::block_peer(&p.peer_id))
        }
        "unblockPeer" => {
            let p: PeerIdParams = parse(params)?;
            json(api::unblock_peer(&p.peer_id))
        }
        "listBlockedPeers" => json(api::list_blocked_peers()),
        other => Err(format!("method not routed to blocklist: {other}")),
    }
}

//! Node lifecycle/state web method dispatch.

use super::{json, ok, parse};
use crate::{api, mobile_api};
use serde_json::Value;

use super::super::params::{
    AcceptDirectInviteParams, DialParams, GenerateDirectInviteParams, PeerIdParams, StartNodeParams,
};

pub(super) fn node_state(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "getMobilePeerStatus" => json(api::get_mobile_peer_status()),
        "startNode" => {
            // The shared Dart `NodeApi.startNode({required String dbPath})` —
            // and FRB's named argument — send an object, not a bare string.
            let p: StartNodeParams = parse(params)?;
            json(api::start_node(p.db_path))
        }
        "startNodeAuto" => json(api::start_node_auto()),
        "stopNode" => json(api::stop_node()),
        "getLogs" => ok(api::get_logs()),
        "clearLogs" => {
            api::clear_logs();
            ok(())
        }
        "getKnownPeers" => json(api::get_known_peers()),
        "getPeersWithStats" => json(mobile_api::get_peers_with_stats()),
        "getNetworkDetails" => ok(api::get_network_details()),
        "chatTopic" => ok(api::chat_topic()),
        "peerDisplayNameOrShort" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::peer_display_name_or_short(&p.peer_id))
        }
        "getDhtRoutingCacheCount" => ok(api::get_dht_routing_cache_count()),
        "getLastConnection" => ok(api::get_last_connection()),
        "getPeerQuality" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::get_peer_quality(&p.peer_id))
        }
        "dialPeer" => {
            let p: DialParams = parse(params)?;
            ok(api::dial_peer(p.address))
        }
        "lookupPeer" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::lookup_peer(p.peer_id))
        }
        "directInviteCandidates" => ok(api::direct_invite_candidates()),
        "generateDirectInvite" => {
            let p: GenerateDirectInviteParams = parse(params)?;
            json(api::generate_direct_invite(&p.addresses, p.validity_secs))
        }
        "acceptDirectInvite" => {
            let p: AcceptDirectInviteParams = parse(params)?;
            json(api::accept_direct_invite(&p.invite))
        }
        other => Err(format!("method not routed to node_state: {other}")),
    }
}

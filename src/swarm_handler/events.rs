//! Swarm/behaviour event dispatch, split out of [`super`].
//!
//! Routes libp2p swarm events and behaviour events (gossipsub, discovery,
//! request-response lanes) to their lane handlers. Lane policy stays in the
//! lane submodules; this file owns only the routing.

use super::connection::{AnnouncedConnections, handle_connection_event, record_ping};
#[cfg(feature = "kad")]
use super::discovery::{handle_kad_query, maybe_announce, refresh_dht_routing};
use super::dm::{handle_request_response, retry_outbox_for_peer_backoff};
use super::groups::{handle_backfill_request, handle_group_message};
use super::ingress::handle_broadcast_message;
#[cfg(feature = "kad")]
use super::ingress::handle_identify_received;
use super::relay_state::RelayState;
#[cfg(feature = "relay")]
use super::relay_state::handle_relay_client_event;
use super::shares::handle_share_lane;
use super::signaling::{
    handle_call_media, handle_call_signal, handle_reaction_signal, handle_typing_signal,
};
use super::trust::{handle_device_binding, handle_friend_request};
use super::{gossipsub_author, peer_is_blocked};
use crate::BroadcastMessage;
use crate::behavior::AppBehaviour;
use crate::behavior::AppBehaviourEvent as AppEv;
use crate::call_media::MediaSession;
use crate::file_transfer::handle_file_transfer;
use crate::p2plog_debug;
use crate::types::SwarmEvent;
use libp2p::gossipsub;
use libp2p::swarm::{Swarm, SwarmEvent as Libp2pSwarmEvent};
use tokio::sync::mpsc;

pub(super) async fn handle_swarm_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    relays: &mut RelayState,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(_) => {
            handle_behaviour_event(swarm_event, event_tx, swarm, announced, media).await;
        }
        _ => {
            handle_connection_event(swarm_event, event_tx, swarm, relays, announced).await;
        }
    }
}

async fn handle_behaviour_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(AppEv::Gossipsub(gossipsub::Event::Message {
            propagation_source,
            message,
            ..
        })) => {
            handle_gossipsub_message(message, propagation_source, event_tx, swarm).await;
        }
        other => handle_behaviour_rr_event(other, event_tx, swarm, announced, media).await,
    }
}

async fn handle_behaviour_rr_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(AppEv::RequestResponse(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("DM", &peer) {
                return;
            }
            handle_request_response(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::RequestResponse(
            libp2p::request_response::Event::OutboundFailure { peer, error, .. },
        )) => {
            p2plog_debug(format!(
                "DM outbound failure to {peer}: {error}; scheduling outbox backoff retry"
            ));
            retry_outbox_for_peer_backoff(&peer.to_string(), swarm);
        }
        Libp2pSwarmEvent::Behaviour(AppEv::DeviceBinding(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("device-binding traffic", &peer) {
                return;
            }
            handle_device_binding(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::DeviceBinding(
            libp2p::request_response::Event::OutboundFailure { peer, error, .. },
        )) => {
            p2plog_debug(format!(
                "Device-binding outbound failure to {peer}: {error}"
            ));
        }
        Libp2pSwarmEvent::Behaviour(AppEv::FriendRequest(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("friend request", &peer) {
                return;
            }
            handle_friend_request(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::CallSignaling(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("call signal", &peer) {
                return;
            }
            handle_call_signal(message, peer, event_tx, swarm, media).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::CallMedia(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("call media", &peer) {
                return;
            }
            handle_call_media(message, peer, event_tx, swarm, media).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Typing(libp2p::request_response::Event::Message {
            peer,
            message,
            ..
        })) => {
            if drop_blocked_lane("typing signal", &peer) {
                return;
            }
            handle_typing_signal(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Reactions(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("reaction signal", &peer) {
                return;
            }
            handle_reaction_signal(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::FileTransfer(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("file transfer", &peer) {
                return;
            }
            handle_file_transfer(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Shares(libp2p::request_response::Event::Message {
            peer,
            message,
            ..
        })) => {
            if drop_blocked_lane("file share", &peer) {
                return;
            }
            handle_share_lane(message, peer, event_tx, swarm).await;
        }
        other => handle_discovery_event(other, event_tx, swarm, announced).await,
    }
}

/// Blocklist gate shared by every request-response lane (US-054). Keeping the
/// log text assembled from one label makes it obvious no lane is unguarded.
pub(super) fn drop_blocked_lane(label: &str, peer: &libp2p::PeerId) -> bool {
    if peer_is_blocked(peer) {
        p2plog_debug(format!("Dropped {label} from blocked peer {peer}"));
        true
    } else {
        false
    }
}

/// Route a verified gossipsub message: blocklist gate first (relay *and*
/// signed publisher), then group/backfill topics, then the broadcast path.
async fn handle_gossipsub_message(
    message: gossipsub::Message,
    propagation_source: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    // Gossipsub verifies the signature of every message (Signed
    // authenticity), so `source` is the true publisher and
    // `propagation_source` is only the peer that relayed it to us.
    let author = gossipsub_author(message.source, propagation_source);
    let propagation_str = propagation_source.to_string();

    // Blocklist (US-054): a muted peer's traffic never reaches the
    // parsers, so nothing it sends can be persisted. Check both the
    // relay (a muted forwarder) and the signed author (a muted
    // publisher whose message arrived via an unmuted relay).
    if peer_is_blocked(&propagation_source) || peer_is_blocked(&author) {
        p2plog_debug(format!(
            "Dropped gossipsub traffic from blocked peer (relay {propagation_str}, author {author})"
        ));
        return;
    }

    // Route per-group control/chat topics (group:<group_id> and the
    // derived group:<group_id>:backfill) before the broadcast path.
    // Backfill goes first: `group:X:backfill` also starts with the
    // group prefix, so the more specific check must win.
    if crate::groups::is_backfill_topic(&message.topic.to_string()) {
        handle_backfill_request(&message, author, swarm);
        return;
    }
    if crate::groups::is_group_topic(&message.topic.to_string()) {
        handle_group_message(message, author, propagation_source, event_tx, swarm).await;
        return;
    }

    if let Ok(bcast) = serde_json::from_slice::<BroadcastMessage>(&message.data) {
        handle_broadcast_message(bcast, author, propagation_source, event_tx, swarm).await;
    } else {
        p2plog_debug(format!(
            "Failed to parse broadcast message from peer {author}"
        ));
    }
}

/// Handle discovery, connection-quality and diagnostic behaviour events:
/// `mDNS`, `ping`, `Identify`, `Kademlia`, `relay`, `AutoNAT` and `DCUtR`.
async fn handle_discovery_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
) {
    match swarm_event {
        #[cfg(feature = "mdns")]
        Libp2pSwarmEvent::Behaviour(AppEv::Mdns(libp2p::mdns::Event::Discovered(list))) => {
            handle_mdns_discovered(list, event_tx, swarm).await;
        }
        #[cfg(feature = "mdns")]
        Libp2pSwarmEvent::Behaviour(AppEv::Mdns(libp2p::mdns::Event::Expired(list))) => {
            handle_mdns_expired(list, event_tx).await;
        }
        // Ping results drive connection liveness and the per-peer connection
        // quality shown on the Peer Info page (RTT + loss). The close a ping
        // failure can cause is handled by the ConnectionClosed arm below.
        Libp2pSwarmEvent::Behaviour(AppEv::Ping(libp2p::ping::Event { peer, result, .. })) => {
            record_ping(peer, &result);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Identify(libp2p::identify::Event::Received {
            peer_id,
            info,
            ..
        })) if !peer_is_blocked(&peer_id) => {
            // A blocked peer is not added to the DHT/roster either.
            handle_identify_received(peer_id, &info, swarm, event_tx, announced).await;
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Identify(_)) => {}
        other => handle_discovery_event_tail(other, event_tx, swarm).await,
    }
}

async fn handle_discovery_event_tail(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    #[cfg(not(feature = "kad"))]
    let _ = &swarm;
    match swarm_event {
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::RoutingUpdated { .. })) => {
            refresh_dht_routing(swarm);
            maybe_announce(swarm);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::ModeChanged { new_mode })) => {
            crate::net_diag::record_dht_mode(&format!("{new_mode:?}"));
            refresh_dht_routing(swarm);
            maybe_announce(swarm);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::OutboundQueryProgressed {
            id,
            result,
            step,
            ..
        })) => {
            handle_kad_query(id, result, step.last, event_tx, swarm).await;
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(_)) => {}
        #[cfg(feature = "relay")]
        Libp2pSwarmEvent::Behaviour(AppEv::RelayServer(_)) => {}
        #[cfg(feature = "relay")]
        Libp2pSwarmEvent::Behaviour(AppEv::RelayClient(event)) => {
            handle_relay_client_event(&event);
        }
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(libp2p::autonat::Event::StatusChanged {
            new,
            ..
        })) => {
            handle_autonat_status_changed(new, event_tx, swarm).await;
        }
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(libp2p::autonat::Event::OutboundProbe(
            event,
        ))) => match event {
            libp2p::autonat::OutboundProbeEvent::Response { peer, address, .. } => {
                crate::p2plog_info(format!("AutoNAT probe succeeded via {peer} at {address}"));
                crate::net_diag::record_nat_probe(true);
            }
            libp2p::autonat::OutboundProbeEvent::Error { peer, error, .. } => {
                crate::p2plog_debug(format!("AutoNAT probe failed via {peer:?}: {error:?}"));
                crate::net_diag::record_nat_probe(false);
            }
            libp2p::autonat::OutboundProbeEvent::Request { peer, .. } => {
                crate::p2plog_debug(format!("AutoNAT probe requested from {peer}"));
            }
        },
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(_)) => {}
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Dcutr(libp2p::dcutr::Event {
            remote_peer_id,
            result,
        })) => {
            let success = result.is_ok();
            crate::net_diag::record_hole_punch(success);
            let _ = event_tx
                .send(SwarmEvent::HolePunchResult {
                    peer_id: remote_peer_id.to_string(),
                    success,
                })
                .await;
        }
        #[cfg(feature = "upnp")]
        Libp2pSwarmEvent::Behaviour(AppEv::Upnp(event)) => {
            handle_upnp_event(&event, swarm).await;
        }
        _ => {}
    }
}

#[cfg(feature = "upnp")]
async fn handle_upnp_event(event: &libp2p::upnp::Event, swarm: &mut Swarm<AppBehaviour>) {
    match event {
        libp2p::upnp::Event::NewExternalAddr {
            local_addr,
            external_addr,
        } => {
            crate::p2plog_info(format!("UPnP mapped {local_addr} -> {external_addr}"));
            crate::net_diag::record_upnp_mapped(
                &local_addr.to_string(),
                &external_addr.to_string(),
            );
            swarm.add_external_address(external_addr.clone());
            // `add_external_address` only confirms the address; AutoNAT
            // probes only dial `other_candidates` + listen addresses, so the
            // mapped public address must also be registered as a probe
            // candidate or it is never tested from the outside.
            #[cfg(feature = "nat")]
            swarm
                .behaviour_mut()
                .autonat
                .probe_address(external_addr.clone());
        }
        libp2p::upnp::Event::ExpiredExternalAddr {
            local_addr,
            external_addr,
        } => {
            crate::p2plog_info(format!(
                "UPnP mapping expired {local_addr} -> {external_addr}"
            ));
            let still_used = crate::net_diag::record_upnp_mapping_expired(
                &local_addr.to_string(),
                &external_addr.to_string(),
            );
            if !still_used {
                swarm.remove_external_address(external_addr);
            }
        }
        libp2p::upnp::Event::GatewayNotFound => {
            crate::p2plog_debug("UPnP gateway not found; trying NAT-PMP fallback".to_string());
            crate::net_diag::record_upnp_status("Gateway not found");
            // NAT-PMP fallback (RFC 6886): map the actual listen ports on
            // IGD-less routers, then advertise/probe them like IGD mappings
            // and keep them renewed in the background.
            let addrs: Vec<libp2p::Multiaddr> = swarm.listeners().cloned().collect();
            let (mapped, _) = crate::port_mapping_fallback::attempt_any(&addrs).await;
            for (_, external) in &mapped {
                if let Ok(addr) = external.parse::<libp2p::Multiaddr>() {
                    swarm.add_external_address(addr.clone());
                    #[cfg(feature = "nat")]
                    swarm.behaviour_mut().autonat.probe_address(addr);
                }
            }
            if !mapped.is_empty() {
                crate::port_mapping_fallback::spawn_renewal(addrs);
            }
        }
        libp2p::upnp::Event::NonRoutableGateway => {
            crate::p2plog_debug("UPnP gateway not routable".to_string());
            crate::net_diag::record_upnp_status("Gateway not routable");
        }
    }
}

/// Connections we have actually announced to the frontends as `PeerConnected`.
///
/// A blocked peer is disconnected in `handle_connection_established` *before*
#[cfg(feature = "mdns")]
async fn handle_mdns_discovered(
    list: Vec<(libp2p::PeerId, libp2p::Multiaddr)>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    for (peer_id, multiaddr) in list {
        // Blocklist (US-054): never dial or announce a muted peer, even when
        // it keeps advertising itself on the LAN.
        if peer_is_blocked(&peer_id) {
            continue;
        }
        let _ = event_tx
            .send(SwarmEvent::PeerDiscovered {
                peer_id: peer_id.to_string(),
                addresses: vec![multiaddr.clone()],
            })
            .await;
        swarm.dial(multiaddr.clone()).ok();
        swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer_id);
    }
}

#[cfg(feature = "mdns")]
async fn handle_mdns_expired(
    list: Vec<(libp2p::PeerId, libp2p::Multiaddr)>,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    for (peer_id, _multiaddr) in list {
        let _ = event_tx
            .send(SwarmEvent::PeerExpired {
                peer_id: peer_id.to_string(),
            })
            .await;
    }
}

#[cfg(feature = "nat")]
async fn handle_autonat_status_changed(
    new: libp2p::autonat::NatStatus,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let (label, public_addr) = match &new {
        libp2p::autonat::NatStatus::Public(addr) => ("Public", Some(addr.to_string())),
        libp2p::autonat::NatStatus::Private => ("Private", None),
        libp2p::autonat::NatStatus::Unknown => ("Unknown", None),
    };
    if let libp2p::autonat::NatStatus::Public(addr) = new {
        swarm.add_external_address(addr);
    }
    crate::net_diag::record_nat_status(label, public_addr.as_deref());
    let _ = event_tx
        .send(SwarmEvent::NatStatusChanged(label.to_string()))
        .await;
    #[cfg(feature = "kad")]
    maybe_announce(swarm);
}

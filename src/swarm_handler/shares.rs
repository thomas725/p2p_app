//! Share-lane dispatch, split out of [`super::spawn_swarm_handler`].
//!
//! The share lane is a `request_response` protocol: inbound requests are
//! ACL-checked against the connection peer, inbound responses feed the
//! canonical share store and start file-lane pulls. `crate::shares` still owns
//! every policy decision — this file is the wire glue and is kept separate so
//! the long request/response handlers do not crowd the swarm event loop.

use crate::AppBehaviour;
use crate::file_transfer::maybe_start_fetch;
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{p2plog_debug, p2plog_error};
use libp2p::PeerId;
use libp2p::request_response::Message as RrMessage;
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

/// Dispatch the share-lane subset of [`SwarmCommand`]. Split out of the main
/// command handler so both stay inside the project's per-function lint budget.
pub(super) fn handle_share_command(cmd: SwarmCommand, swarm: &mut Swarm<AppBehaviour>) {
    match cmd {
        SwarmCommand::ListShares { peer_id } => send_share_request(
            &peer_id,
            crate::behavior::ShareRequest {
                kind: "list".to_string(),
                ..Default::default()
            },
            swarm,
        ),
        SwarmCommand::RequestShareManifest { peer_id, share_id } => send_share_request(
            &peer_id,
            crate::behavior::ShareRequest {
                kind: "manifest".to_string(),
                share_id,
                ..Default::default()
            },
            swarm,
        ),
        SwarmCommand::SendShareOffer { peer_ids, offer } => {
            let request = crate::behavior::ShareRequest {
                kind: "offer".to_string(),
                offer: Some(*offer),
                ..Default::default()
            };
            for peer_id in peer_ids {
                send_share_request(&peer_id, request.clone(), swarm);
            }
        }
        SwarmCommand::PublishShareSnapshot {
            peer_id,
            base_revision,
            manifest,
        } => send_share_request(
            &peer_id,
            crate::behavior::ShareRequest {
                kind: "publish".to_string(),
                share_id: manifest.share_id.clone(),
                base_revision,
                manifest: Some(*manifest),
                offer: None,
            },
            swarm,
        ),
        other => p2plog_error(format!("unexpected non-share command: {other:?}")),
    }
}

/// Dispatch one share-lane message. Requests are ACL-checked; responses feed
/// offers/manifests back into the canonical share store and the file lane.
pub(super) async fn handle_share_lane(
    message: RrMessage<crate::behavior::ShareRequest, crate::behavior::ShareResponse>,
    peer: PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        RrMessage::Request {
            request, channel, ..
        } => {
            let response = handle_share_request(&request, &peer_id_str, event_tx).await;
            let _ = swarm
                .behaviour_mut()
                .shares
                .send_response(channel, response);
        }
        RrMessage::Response { response, .. } => {
            handle_share_response(&response, &peer_id_str, event_tx, swarm).await;
        }
    }
}

/// Build a rejected share response carrying a human-readable reason.
fn share_error(
    base: crate::behavior::ShareResponse,
    reason: &str,
) -> crate::behavior::ShareResponse {
    crate::behavior::ShareResponse {
        ok: false,
        reason: Some(reason.to_string()),
        ..base
    }
}

/// Answer an inbound share request. Every ACL decision uses the connection's
/// peer id, so a claimed user id in the payload has no effect.
async fn handle_share_request(
    request: &crate::behavior::ShareRequest,
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
) -> crate::behavior::ShareResponse {
    use crate::behavior::ShareResponse;
    let base = ShareResponse {
        kind: request.kind.clone(),
        share_id: request.share_id.clone(),
        ..Default::default()
    };
    match request.kind.as_str() {
        "offer" => {
            let Some(offer) = request.offer.clone() else {
                return share_error(base, "missing share offer");
            };
            if offer.share_id.is_empty() || crate::shares::validate_share_name(&offer.name).is_err()
            {
                return share_error(base, "invalid share offer");
            }
            let _ = event_tx
                .send(SwarmEvent::ShareOffered {
                    peer_id: peer_id.to_string(),
                    offer,
                })
                .await;
            ShareResponse { ok: true, ..base }
        }
        "list" => {
            let offers = match crate::shares::list_shares() {
                Ok(shares) => shares
                    .into_iter()
                    .filter(|share| crate::shares::can_read(&share.share_id, peer_id))
                    .filter_map(|share| {
                        crate::shares::offer_for_share(&share.share_id)
                            .ok()
                            .flatten()
                    })
                    .collect(),
                Err(error) => {
                    p2plog_error(format!("failed to list shares: {error}"));
                    return share_error(base, "failed to list shares");
                }
            };
            ShareResponse {
                ok: true,
                offers,
                ..base
            }
        }
        "manifest" => {
            if !crate::shares::can_read(&request.share_id, peer_id) {
                return share_error(base, "access denied");
            }
            match crate::shares::load_manifest(&request.share_id) {
                Ok(manifest) => ShareResponse {
                    ok: true,
                    revision: manifest.revision,
                    manifest: Some(manifest),
                    ..base
                },
                Err(error) => share_error(base, &format!("no manifest: {error}")),
            }
        }
        "publish" => {
            let Some(manifest) = request.manifest.clone() else {
                return share_error(base, "missing manifest");
            };
            match crate::shares::accept_submitted_manifest(
                &request.share_id,
                peer_id,
                request.base_revision,
                &manifest,
            ) {
                Ok(stats) => {
                    let _ = event_tx
                        .send(SwarmEvent::ShareUpdated {
                            peer_id: peer_id.to_string(),
                            share_id: request.share_id.clone(),
                            revision: request.base_revision.saturating_add(1),
                            written: stats.written,
                            removed: stats.removed,
                        })
                        .await;
                    ShareResponse {
                        ok: true,
                        revision: request.base_revision.saturating_add(1),
                        ..base
                    }
                }
                Err(error) => share_error(base, &error.to_string()),
            }
        }
        _ => share_error(
            base,
            &format!("unknown share request kind: {}", request.kind),
        ),
    }
}

/// Consume a share-lane response: emit offers, persist a manifest and pull its
/// blobs, or ask again for the fresh manifest after our write was accepted.
async fn handle_share_response(
    response: &crate::behavior::ShareResponse,
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    use crate::behavior::ShareRequest;
    if !response.ok {
        let _ = event_tx
            .send(SwarmEvent::ShareRejected {
                peer_id: peer_id.to_string(),
                share_id: response.share_id.clone(),
                reason: response
                    .reason
                    .clone()
                    .unwrap_or_else(|| "share request rejected".to_string()),
            })
            .await;
        return;
    }
    match response.kind.as_str() {
        "list" => {
            for offer in &response.offers {
                if offer.share_id.is_empty()
                    || crate::shares::validate_share_name(&offer.name).is_err()
                {
                    continue;
                }
                let _ = event_tx
                    .send(SwarmEvent::ShareOffered {
                        peer_id: peer_id.to_string(),
                        offer: offer.clone(),
                    })
                    .await;
            }
        }
        "manifest" => {
            handle_share_manifest_response(response, peer_id, event_tx, swarm).await;
        }
        "publish" => {
            // Our submission landed: pull the owner's fresh manifest so all
            // devices converge on the new revision.
            send_share_request(
                peer_id,
                ShareRequest {
                    kind: "manifest".to_string(),
                    share_id: response.share_id.clone(),
                    ..Default::default()
                },
                swarm,
            );
        }
        _ => {}
    }
}

/// Persist a received manifest (materialising the share row if its offer was
/// never seen), apply it when all its blobs are already local, and start pulls
/// for the rest.
async fn handle_share_manifest_response(
    response: &crate::behavior::ShareResponse,
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Some(manifest) = response.manifest.as_ref() else {
        return;
    };
    if manifest.share_id != response.share_id || crate::shares::validate_manifest(manifest).is_err()
    {
        return;
    }
    // The peer serving the manifest is the only identity we can verify here.
    // Resolve it once: an offer's claimed owner stays a local marker until this
    // exact user is confirmed from the device-binding table.
    let verified_owner = crate::identity::find_user_id_for_peer(peer_id)
        .ok()
        .flatten();
    let existing = if let Some(share) = crate::shares::get_share(&manifest.share_id).ok().flatten()
    {
        share
    } else {
        // A manifest can arrive before the UI materialised its offer. Record a
        // minimal local row so the snapshot has a home.
        let owner = verified_owner
            .clone()
            .unwrap_or_else(|| crate::shares::unknown_owner_id(&manifest.share_id));
        let offer = crate::shares::ShareOffer {
            share_id: manifest.share_id.clone(),
            name: manifest.name.clone(),
            kind: crate::shares::ShareKind::Private,
            revision: manifest.revision,
            public_write: false,
            owner_user_id: Some(owner),
        };
        let Some(share) = crate::shares::accept_offer(&offer, None).ok() else {
            return;
        };
        share
    };
    let previous = existing.manifest;
    if crate::shares::save_manifest(&manifest.share_id, manifest).is_err() {
        return;
    }
    if let Err(error) =
        crate::shares::record_verified_owner(&manifest.share_id, verified_owner.as_deref())
    {
        p2plog_debug(format!("Failed to verify share owner: {error}"));
    }
    let queued = crate::shares::queue_apply(peer_id.to_string(), previous, manifest.clone());
    for applied in queued.applied {
        let _ = event_tx
            .send(SwarmEvent::ShareUpdated {
                peer_id: applied.peer_id,
                share_id: applied.share_id,
                revision: applied.revision,
                written: applied.stats.written,
                removed: applied.stats.removed,
            })
            .await;
    }
    let Ok(peer) = peer_id.parse::<PeerId>() else {
        return;
    };
    for file_id in queued.missing {
        let (name, size, mime) = manifest
            .entries
            .iter()
            .find(|entry| entry.file_id == file_id)
            .map_or_else(
                || (file_id.clone(), 0_u64, None),
                |entry| (entry.path.clone(), entry.size, entry.mime.clone()),
            );
        maybe_start_fetch(
            &peer,
            &crate::files::MessageAttachment {
                file_id,
                name,
                size,
                mime,
            },
            swarm,
        );
    }
}

/// Send a share-lane request, skipping blocked peers like every other lane.
fn send_share_request(
    peer_id: &str,
    request: crate::behavior::ShareRequest,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(peer) = peer_id.parse::<PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&peer.to_string()) {
        p2plog_debug(format!(
            "Refusing to send share request to blocked peer {peer_id}"
        ));
        return;
    }
    let _ = swarm.behaviour_mut().shares.send_request(&peer, request);
}

//! Identity/nickname/friend-request web method dispatch.

use super::{json, ok, parse};
use crate::api;
use serde_json::Value;

use super::super::params::{
    ContactNicknameParams, DeviceBindingParams, FriendRequestDecisionParams, NameParams,
    PeerCountParams, PeerIdParams, PeerNickParams, UserIdParams,
};

pub(super) fn identity(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "setSelfNickname" => {
            let p: NameParams = parse(params)?;
            json(api::set_self_nickname(&p.name))
        }
        "setPeerLocalNickname" => {
            let p: PeerNickParams = parse(params)?;
            json(api::set_peer_local_nickname(&p.peer_id, &p.nickname))
        }
        "setContactNickname" => {
            let p: ContactNicknameParams = parse(params)?;
            json(api::set_contact_nickname(p.contact_user_id, p.nickname))
        }
        "validateNickname" => {
            let p: NameParams = parse(params)?;
            ok(api::validate_nickname(&p.name))
        }
        "networkSizeLabel" => {
            let p: PeerCountParams = parse(params)?;
            ok(api::network_size_label(p.peer_count))
        }
        "getMyUserId" => json(api::get_my_user_id()),
        "sendDeviceBindingIntro" => {
            let p: PeerIdParams = parse(params)?;
            json(api::send_device_binding_intro(p.peer_id))
        }
        "acceptDeviceBinding" => {
            let p: DeviceBindingParams = parse(params)?;
            json(api::accept_device_binding(p.peer_id, p.device_pubkey))
        }
        "getUserDevices" => {
            let p: UserIdParams = parse(params)?;
            json(api::get_user_devices(p.user_id))
        }
        "sendFriendRequest" => {
            let p: PeerIdParams = parse(params)?;
            json(api::send_friend_request(p.peer_id))
        }
        "respondFriendRequest" => {
            let p: FriendRequestDecisionParams = parse(params)?;
            json(api::respond_friend_request(
                p.request_id,
                p.responder,
                p.accepted,
            ))
        }
        other => Err(format!("method not routed to identity: {other}")),
    }
}

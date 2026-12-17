//! Call signaling and call-media web method dispatch.

use super::{json, parse};
use crate::api;
use serde_json::Value;

use super::super::params::{
    CallMediaMuteParams, CallSignalParams, PeerIdParams, SendCallMediaParams, StartCallMediaParams,
};

pub(super) fn calls(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "startCall" => {
            let p: PeerIdParams = parse(params)?;
            json(api::start_call(p.peer_id))
        }
        "sendCallSignal" => {
            let p: CallSignalParams = parse(params)?;
            json(api::send_call_signal(p.peer_id, p.call_id, p.kind))
        }
        "startCallMedia" => {
            let p: StartCallMediaParams = parse(params)?;
            json(api::start_call_media(p.call_id, p.peer_id))
        }
        "stopCallMedia" => json(api::stop_call_media()),
        "sendCallMedia" => {
            let p: SendCallMediaParams = parse(params)?;
            json(api::send_call_media(p.call_id, p.pcm))
        }
        "setCallMediaMute" => {
            let p: CallMediaMuteParams = parse(params)?;
            json(api::set_call_media_mute(p.muted))
        }
        other => Err(format!("method not routed to calls: {other}")),
    }
}

//! External-transport interop web method dispatch.

use super::{json, ok, parse};
use crate::api;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordInboundExternalMessageParams {
    transport: String,
    external_id: String,
    display: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExternalContactParams {
    transport: String,
    external_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveToxSavedataParams {
    savedata: Vec<u8>,
}

pub(super) fn interop(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "recordInboundExternalMessage" => {
            let p: RecordInboundExternalMessageParams = parse(params)?;
            ok(api::interop::record_inbound_external_message(
                &p.transport,
                &p.external_id,
                &p.display,
                &p.body,
            ))
        }
        "listExternalMessages" => {
            let p: ExternalContactParams = parse(params)?;
            json(api::interop::list_external_messages(
                &p.transport,
                &p.external_id,
            ))
        }
        "saveToxSavedata" => {
            let p: SaveToxSavedataParams = parse(params)?;
            ok(api::interop::save_tox_savedata(&p.savedata))
        }
        "loadToxSavedata" => ok(api::interop::load_tox_savedata()),
        "listToxPendingMsgv3" => json(api::interop::list_tox_pending_msgv3()),
        "getToxPublicKey" => ok(api::interop::get_tox_public_key()),
        other => Err(format!("method not routed to interop: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::super::dispatch;
    use serde_json::json;

    #[test]
    fn dispatches_interop_param_validation() {
        for (method, params) in [
            ("recordInboundExternalMessage", json!({"transport": "tox"})),
            ("listExternalMessages", json!({"transport": "tox"})),
            ("saveToxSavedata", json!({})),
        ] {
            let err = dispatch(method, params).expect_err("missing params must fail");
            assert!(err.starts_with("invalid params:"), "{method}: {err}");
        }
    }
}

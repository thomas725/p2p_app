use super::{count_notice, error_notice, ok, parse};
use crate::api;
use serde_json::Value;

pub(super) fn peer_action_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "dialingPeerNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
            }
            let p: P = parse(params)?;
            ok(api::dialing_peer_notice(&p.address))
        }
        "dialPeerFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::dial_peer_failed_notice(&p.address, &p.error))
        }
        "peerLookupStartedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::peer_lookup_started_notice(&p.peer_id))
        }
        "peerLookupFailedNotice" => error_notice(params, api::peer_lookup_failed_notice),
        "enterPeerIdToLookupNotice" => ok(api::enter_peer_id_to_lookup_notice()),
        "friendRequestsSectionLabel" => count_notice(params, api::friend_requests_section_label),
        "friendsSectionLabel" => count_notice(params, api::friends_section_label),
        "discoveredPeersSectionLabel" => count_notice(params, api::discovered_peers_section_label),
        "locationSettingsLoadFailedNotice" => {
            error_notice(params, api::location_settings_load_failed_notice)
        }
        "locationShareFailedNotice" => error_notice(params, api::location_share_failed_notice),
        "locationShareStopFailedNotice" => {
            error_notice(params, api::location_share_stop_failed_notice)
        }
        "friendRequestSentNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::friend_request_sent_notice(&p.peer_id))
        }
        "friendRequestSendFailedNotice" => {
            error_notice(params, api::friend_request_send_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

pub(super) fn settings_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "networkPeerSavedNotice" => ok(api::network_peer_saved_notice()),
        "firstRunSetupNotice" => ok(api::first_run_setup_notice()),
        "settingsNotificationNotSavedNotice" => {
            error_notice(params, api::settings_notification_not_saved_notice)
        }
        "settingsDhtModeNotSavedNotice" => {
            error_notice(params, api::settings_dht_mode_not_saved_notice)
        }
        "settingsDhtAddressesNotSavedNotice" => {
            error_notice(params, api::settings_dht_addresses_not_saved_notice)
        }
        "settingsThemeNotSavedNotice" => error_notice(params, api::settings_theme_not_saved_notice),
        "networkPeerNotSavedNotice" => error_notice(params, api::network_peer_not_saved_notice),
        "networkPeerNotRemovedNotice" => error_notice(params, api::network_peer_not_removed_notice),
        _ => Err(format!("unknown method: {method}")),
    }
}

pub(super) fn location_track_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "locationTrackLoadFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::location_track_load_failed_notice(&p.peer_id, &p.error))
        }
        "locationTrackExportFailedNotice" => {
            error_notice(params, api::location_track_export_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

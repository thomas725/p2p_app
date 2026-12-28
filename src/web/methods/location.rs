//! Location-sharing JSON dispatch.
//!
//! The location domain owns policy; this adapter parses the existing web DTOs
//! and delegates to the same API functions exposed through FRB.

use super::super::params::{
    BuildLocationMessageParams, IsLocationMessageParams, LoadLocationTrackParams,
    LocationGpxParams, LocationQueryDueParams, LocationSendDueParams, LocationSessionParams,
    LocationTrackPointRowsParams, LocationTrackUrlParams, ParseLocationIntervalParams,
    SendLocationParams, WebAccelerationParams, WebLocationUnavailableParams, parse,
};
use super::{json, ok};
use crate::api;
use serde_json::Value;

/// Route one location method using the web transport's existing JSON shape.
///
/// # Errors
/// Returns invalid-parameter errors, API validation/database errors, or an
/// explicit routing error if the method does not belong to this dispatcher.
pub(super) fn dispatch(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "buildLocationMessage" => {
            let p: BuildLocationMessageParams = parse(params)?;
            json(api::build_location_message(p.into()))
        }
        "parseLocationInterval" => {
            let p: ParseLocationIntervalParams = parse(params)?;
            ok(crate::mobile_api::parse_location_interval(&p.text))
        }
        "locationMessageUrl" => {
            let p: IsLocationMessageParams = parse(params)?;
            ok(api::location_message_url(&p.content))
        }
        "locationSessionActive" => {
            let p: LocationSessionParams = parse(params)?;
            json(api::location_session_active(
                p.started_at,
                &p.mode,
                p.duration_secs,
                p.now,
            ))
        }
        "locationSendDue" => {
            let p: LocationSendDueParams = parse(params)?;
            ok(api::location_send_due(
                p.last_sent_at,
                p.now,
                p.interval_secs,
            ))
        }
        "locationQueryDue" => {
            let p: LocationQueryDueParams = parse(params)?;
            ok(api::location_query_due(
                p.last_query_at,
                p.now,
                p.interval_secs,
            ))
        }
        "loadLocationTrack" => {
            let p: LoadLocationTrackParams = parse(params)?;
            json(api::load_location_track(p.peer_id, p.from_text, p.to_text))
        }
        "locationGpx" => {
            let p: LocationGpxParams = parse(params)?;
            ok(api::location_gpx(p.points, p.device_label))
        }
        "locationTrackUrl" => {
            let p: LocationTrackUrlParams = parse(params)?;
            ok(api::location_track_url(p.points))
        }
        "locationTrackPointRows" => {
            let p: LocationTrackPointRowsParams = parse(params)?;
            ok(api::location_track_point_rows(p.points))
        }
        "sendLocationToDevices" => {
            let p: SendLocationParams = parse(params)?;
            json(api::send_location_to_devices(
                p.selected_peer_ids,
                p.all_devices,
                &p.body,
            ))
        }
        "setLocationDefaults" => {
            let p: crate::settings::LocationDefaults = parse(params)?;
            json(api::set_location_defaults(p))
        }
        "webAccelerationIndicatesMotion" => {
            let p: WebAccelerationParams = parse(params)?;
            let threshold = p
                .threshold
                .unwrap_or(crate::location::WEB_MOTION_ACCELERATION_THRESHOLD);
            ok(crate::location::web_acceleration_indicates_motion(
                p.x, p.y, p.z, threshold,
            ))
        }
        "webLocationUnavailableReason" => {
            let p: WebLocationUnavailableParams = parse(params)?;
            ok(crate::location::web_location_unavailable_reason(
                p.secure_context,
                p.permission_granted,
            ))
        }
        "webMotionAccelerationThreshold" => ok(crate::location::WEB_MOTION_ACCELERATION_THRESHOLD),
        "locationPermissionDeniedReason" => {
            ok(crate::location::location_permission_denied_reason())
        }
        "locationUnavailableReason" => ok(crate::location::location_unavailable_reason()),
        other => Err(format!("method not routed to location: {other}")),
    }
}

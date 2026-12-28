use p2p_app::api::location;

#[test]
fn device_location_reasons_match_canonical_strings() {
    assert_eq!(
        location::location_permission_denied_reason(),
        "Location permission was denied on this device."
    );
    assert_eq!(
        location::location_unavailable_reason(),
        "Location is unavailable on this device."
    );
}

#[test]
fn web_location_unavailable_reason_covers_browser_cases() {
    assert_eq!(
        location::web_location_unavailable_reason(false, true).as_deref(),
        Some("Location sharing needs a secure context (HTTPS or localhost).")
    );
    assert_eq!(
        location::web_location_unavailable_reason(true, false).as_deref(),
        Some("Location permission was denied in the browser.")
    );
    assert_eq!(location::web_location_unavailable_reason(true, true), None);
}

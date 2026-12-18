use p2p_app::mobile_api::format_time_hhmm;
#[test]
fn format_time_hhmm_formats_and_falls_back() {
    assert_eq!(format_time_hhmm("2026-01-02 03:04:05"), "03:04");
    let _ = format_time_hhmm("bad");
}

//! Integration coverage for shared preview-line formatting.

use p2p_app::mobile_api::preview_line;

#[test]
fn preview_line_collapses_whitespace() {
    assert_eq!(preview_line("hello\n  world"), "hello world");
}

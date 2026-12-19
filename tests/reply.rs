//! Integration coverage for reply snapshot sanitization and preview formatting.

use p2p_app::mobile_api::preview_line;
use p2p_app::reply::ReplyRef;

#[test]
fn reply_ref_canonicalized_collapses_preview_to_one_line() {
    let r = ReplyRef {
        msg_id: "m1".to_string(),
        sender: "Alice".to_string(),
        preview: "hello\nworld".to_string(),
    }
    .canonicalized();
    assert_eq!(r.preview, "hello world");
    assert_eq!(r.sender, "Alice");
}

#[test]
fn preview_line_collapses_whitespace() {
    assert_eq!(preview_line("hello\n  world"), "hello world");
}

//! Integration coverage for reply snapshot sanitization.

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

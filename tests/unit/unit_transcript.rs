//! Unit tests for the canonical TUI transcript formatter.

use std::collections::HashMap;

use crate::reply::ReplyRef;
use crate::transcript::{own_tag, render, sender_tag};
use crate::types::StringMap;

fn nick_map(entries: &[(&str, &str)]) -> StringMap<String> {
    entries
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect::<HashMap<_, _>>()
}

#[test]
fn own_tag_brackets_the_label() {
    assert_eq!(own_tag("Me"), "[Me]");
    assert_eq!(own_tag(""), "[]");
}

#[test]
fn sender_tag_prefers_the_row_nickname_over_the_peer_id() {
    let local = nick_map(&[("peer-1", "Local Alice")]);
    let received = nick_map(&[("peer-1", "Received Alice")]);
    assert_eq!(
        sender_tag(Some("Signed Bob"), Some("peer-1"), &local, &received, "Me"),
        "[Signed Bob]"
    );
}

#[test]
fn sender_tag_keeps_an_explicit_empty_nickname() {
    // Presence semantics: an empty but present nickname is still the nickname,
    // so the tag is `[]` rather than falling back to the peer display name.
    assert_eq!(
        sender_tag(
            Some(""),
            Some("peer-1"),
            &nick_map(&[]),
            &nick_map(&[]),
            "Me"
        ),
        "[]"
    );
}

#[test]
fn sender_tag_uses_local_then_received_then_short_tail() {
    let received = nick_map(&[("peer-recv", "Received Bob")]);
    assert_eq!(
        sender_tag(
            None,
            Some("peer-local"),
            &nick_map(&[("peer-local", "Local Alice")]),
            &received,
            "Me"
        ),
        "[Local Alice]"
    );
    assert_eq!(
        sender_tag(None, Some("peer-recv"), &nick_map(&[]), &received, "Me"),
        "[Received Bob]"
    );
    // No nickname anywhere -> short peer-id tail (last 8 chars).
    assert_eq!(
        sender_tag(
            None,
            Some("1234567890abcdef"),
            &nick_map(&[]),
            &nick_map(&[]),
            "Me"
        ),
        "[90abcdef]"
    );
}

#[test]
fn sender_tag_uses_the_own_label_for_a_local_row() {
    assert_eq!(
        sender_tag(None, None, &nick_map(&[]), &nick_map(&[]), "My Nick"),
        "[My Nick]"
    );
}

#[test]
fn render_joins_timestamp_sender_and_body_without_a_latency_gap() {
    assert_eq!(
        render("12:00", None, "[Alice]", "hello", None),
        "12:00 [Alice] hello"
    );
}

#[test]
fn render_inserts_the_latency_marker_before_the_sender() {
    assert_eq!(
        render("12:00", Some("12ms"), "[Alice]", "hello", None),
        "12:00 12ms [Alice] hello"
    );
}

#[test]
fn render_places_the_quoted_header_above_the_line() {
    let reply = ReplyRef::new("m-old".into(), "Alice (abc)".into(), "earlier text");
    assert_eq!(
        render("12:00", None, "[Bob]", "reply", Some(&reply)),
        "↳ Alice (abc): earlier text\n12:00 [Bob] reply"
    );
}

#[test]
fn render_is_deterministic_and_canonicalises_the_reply() {
    let reply = ReplyRef::new("m-old".into(), "Ali  ce".into(), "line\none\ttwo");
    let first = render("12:00", Some("3ms"), "[Bob]", "reply", Some(&reply));
    let second = render("12:00", Some("3ms"), "[Bob]", "reply", Some(&reply));
    assert_eq!(first, second);
    // The quoted header collapses whitespace so a snapshot cannot inject a
    // newline into the transcript.
    assert_eq!(first, "↳ Ali ce: line one two\n12:00 3ms [Bob] reply");
}

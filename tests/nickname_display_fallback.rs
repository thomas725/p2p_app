use diesel::prelude::*;
use p2p_app_test_support as test_utils;

#[test]
fn display_name_if_known_or_short_falls_back_without_creating_row() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWUnknownPeerForDisplayNameFallback";
        let expected = p2p_app::fmt::short_peer_id(peer_id);
        let display = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(display, expected);
        let display_again = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(
            display_again, expected,
            "fallback should be stable/idempotent"
        );

        let conn = &mut p2p_app::db::sqlite_connect().expect("db");
        let count: i64 = p2p_app::generated::schema::peers::table
            .filter(p2p_app::generated::schema::peers::peer_id.eq(peer_id))
            .count()
            .get_result(conn)
            .expect("count");
        assert_eq!(count, 0, "unknown peer must not be persisted");
    });
}

#[test]
fn display_name_if_known_or_short_uses_known_nickname() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWKnownPeerForDisplayName";
        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        p2p_app::nickname::set_peer_local_nickname(peer_id, "alice").expect("set nickname");

        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        let expected = format!("alice ({suffix})");
        let display = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(display, expected);
        let display_again = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(
            display_again, expected,
            "resolved display should be stable/idempotent"
        );
    });
}

#[test]
fn display_name_if_known_or_short_prefers_local_then_received() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWKnownPeerForDisplayNamePrecedence";
        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        p2p_app::nickname::set_peer_received_nickname(peer_id, "remote").expect("set received");

        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        let received_expected = format!("remote ({suffix})");
        let display = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(display, received_expected);

        p2p_app::nickname::set_peer_local_nickname(peer_id, "local").expect("set local");
        let local_expected = format!("local ({suffix})");
        let display_local = p2p_app::nickname::get_peer_display_name_if_known_or_short(peer_id);
        assert_eq!(display_local, local_expected);
    });
}

#[test]
fn api_peer_display_name_or_short_falls_back_without_creating_row() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWUnknownPeerForApiDisplayFallback";
        let display = p2p_app::api::peer_display_name_or_short(peer_id);
        assert_eq!(display, p2p_app::fmt::short_peer_id(peer_id));

        let conn = &mut p2p_app::db::sqlite_connect().expect("db");
        let count: i64 = p2p_app::generated::schema::peers::table
            .filter(p2p_app::generated::schema::peers::peer_id.eq(peer_id))
            .count()
            .get_result(conn)
            .expect("count");
        assert_eq!(count, 0, "unknown peer must not be persisted");
    });
}

#[test]
fn get_peer_display_name_does_not_cache_unknown_short_id() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWUnknownThenKnownForResultDisplay";
        let before = p2p_app::nickname::get_peer_display_name_or_short(peer_id);
        assert_eq!(before, p2p_app::fmt::short_peer_id(peer_id));

        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        p2p_app::nickname::set_peer_local_nickname(peer_id, "Carol").expect("set nickname");

        let after = p2p_app::nickname::get_peer_display_name_or_short(peer_id);
        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        assert_eq!(after, format!("Carol ({suffix})"));
    });
}

#[test]
fn display_name_refreshes_after_unknown_peer_becomes_known() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWUnknownThenKnownPeerForDisplay";
        let before = p2p_app::api::peer_display_name_or_short(peer_id);
        assert_eq!(before, p2p_app::fmt::short_peer_id(peer_id));

        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        p2p_app::nickname::set_peer_local_nickname(peer_id, "Bob").expect("set nickname");

        let after = p2p_app::api::peer_display_name_or_short(peer_id);
        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        assert_eq!(after, format!("Bob ({suffix})"));
    });
}

#[test]
fn api_peer_display_name_or_short_prefers_local_nickname() {
    test_utils::with_test_db(|| {
        let peer_id = "12D3KooWKnownPeerForApiDisplayName";
        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        p2p_app::nickname::set_peer_local_nickname(peer_id, "Alice").expect("set nickname");

        let display = p2p_app::api::peer_display_name_or_short(peer_id);
        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        assert_eq!(display, format!("Alice ({suffix})"));
    });
}

#[test]
fn api_peer_display_name_or_short_generates_petname_for_known_peer_row() {
    test_utils::with_test_db(|| {
        use diesel::prelude::*;
        let peer_id = "12D3KooWKnownPeerMissingGeneratedNickname";
        p2p_app::peers::save_peer(peer_id, &[]).expect("save peer");
        let conn = &mut p2p_app::db::sqlite_connect().expect("db");
        diesel::update(
            p2p_app::generated::schema::peers::table
                .filter(p2p_app::generated::schema::peers::peer_id.eq(peer_id)),
        )
        .set((
            p2p_app::generated::schema::peers::generated_nickname.eq::<Option<String>>(None),
            p2p_app::generated::schema::peers::peer_local_nickname.eq::<Option<String>>(None),
            p2p_app::generated::schema::peers::received_nickname.eq::<Option<String>>(None),
        ))
        .execute(conn)
        .expect("clear nicknames");
        let display = p2p_app::api::peer_display_name_or_short(peer_id);
        let suffix = p2p_app::fmt::peer_id_suffix(peer_id);
        assert_ne!(display, p2p_app::fmt::short_peer_id(peer_id));
        assert!(display.ends_with(&format!(" ({suffix})")));

        let conn = &mut p2p_app::db::sqlite_connect().expect("db");
        let generated: Option<Option<String>> = p2p_app::generated::schema::peers::table
            .filter(p2p_app::generated::schema::peers::peer_id.eq(peer_id))
            .select(p2p_app::generated::schema::peers::generated_nickname)
            .first(conn)
            .optional()
            .expect("query");
        assert!(
            generated.flatten().is_some(),
            "known peer should get generated nickname"
        );
    });
}

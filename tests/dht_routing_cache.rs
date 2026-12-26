use diesel::prelude::*;
use diesel_migrations::MigrationHarness;
use libp2p::{Multiaddr, PeerId};
use p2p_app::dht_routing_cache::{
    DEFAULT_MAX_AGE_DAYS, clear, load_startup_hints, mark_success, prune, upsert_peer, upsert_peers,
};

fn test_conn() -> diesel::SqliteConnection {
    let mut conn = diesel::SqliteConnection::establish(":memory:").expect("in-memory sqlite");
    conn.run_pending_migrations(p2p_app::MIGRATIONS)
        .expect("migrations");
    conn
}

#[test]
fn upsert_load_and_prune_routing_hints() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/127.0.0.1/tcp/4001".parse().unwrap();

    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].peer_id, peer.to_string());
    assert!(hints[0].addresses.iter().any(|a| a.contains("127.0.0.1")));

    mark_success(&mut conn, &peer).unwrap();
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert!(hints[0].last_success.is_some());

    let removed = prune(&mut conn, 0, DEFAULT_MAX_AGE_DAYS).unwrap();
    assert!(removed >= 1);
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 0);
}

#[test]
fn clear_removes_rows() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/1.2.3.4/tcp/1".parse().unwrap();
    upsert_peer(&mut conn, &peer, &[addr], "public_dht", false).unwrap();
    assert_eq!(clear(&mut conn).unwrap(), 1);
}

#[test]
fn load_startup_hints_skips_unparseable_and_missing_peer() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    // Manually insert a bad row.
    diesel::insert_into(p2p_app::generated::schema::dht_routing_cache::table)
        .values((
            p2p_app::generated::schema::dht_routing_cache::peer_id.eq("not-a-peer"),
            p2p_app::generated::schema::dht_routing_cache::addresses_json
                .eq("[\"/ip4/127.0.0.1/tcp/1\"]"),
            p2p_app::generated::schema::dht_routing_cache::last_seen
                .eq(chrono::Utc::now().naive_utc()),
            p2p_app::generated::schema::dht_routing_cache::last_success
                .eq(None::<chrono::NaiveDateTime>),
            p2p_app::generated::schema::dht_routing_cache::source.eq("public_dht"),
        ))
        .execute(&mut conn)
        .unwrap();
    diesel::insert_into(p2p_app::generated::schema::dht_routing_cache::table)
        .values((
            p2p_app::generated::schema::dht_routing_cache::peer_id.eq(peer.to_string()),
            p2p_app::generated::schema::dht_routing_cache::addresses_json
                .eq("[\"not-a-multiaddr\"]"),
            p2p_app::generated::schema::dht_routing_cache::last_seen
                .eq(chrono::Utc::now().naive_utc()),
            p2p_app::generated::schema::dht_routing_cache::last_success
                .eq(None::<chrono::NaiveDateTime>),
            p2p_app::generated::schema::dht_routing_cache::source.eq("public_dht"),
        ))
        .execute(&mut conn)
        .unwrap();

    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 0);
}

#[test]
fn upsert_without_success_preserves_previous_success() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.1/tcp/4001".parse().unwrap();

    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        true,
    )
    .unwrap();
    let before = load_startup_hints(&mut conn, 10).unwrap();
    assert!(before[0].last_success.is_some());

    // Rediscovery without a dial success must not erase last_success.
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    let after = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(after.len(), 1);
    assert!(after[0].last_success.is_some());
}

#[test]
fn load_startup_hints_respects_limit_and_expiry() {
    let mut conn = test_conn();
    let old_peer = PeerId::random();
    let fresh_peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.2/tcp/4001".parse().unwrap();

    upsert_peer(
        &mut conn,
        &fresh_peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();

    // Insert an expired row directly.
    diesel::insert_into(p2p_app::generated::schema::dht_routing_cache::table)
        .values((
            p2p_app::generated::schema::dht_routing_cache::peer_id.eq(old_peer.to_string()),
            p2p_app::generated::schema::dht_routing_cache::addresses_json
                .eq("[\"/ip4/10.0.0.3/tcp/4001\"]"),
            p2p_app::generated::schema::dht_routing_cache::last_seen
                .eq(chrono::Utc::now().naive_utc()
                    - chrono::Duration::days(DEFAULT_MAX_AGE_DAYS + 1)),
            p2p_app::generated::schema::dht_routing_cache::last_success
                .eq(None::<chrono::NaiveDateTime>),
            p2p_app::generated::schema::dht_routing_cache::source.eq("public_dht"),
        ))
        .execute(&mut conn)
        .unwrap();

    let hints = load_startup_hints(&mut conn, 1).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].peer_id, fresh_peer.to_string());

    // Expired row is filtered out.
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert!(hints.iter().all(|h| h.peer_id != old_peer.to_string()));
}

#[test]
fn upsert_empty_addresses_is_ignored() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    upsert_peer(&mut conn, &peer, &[], "public_dht", false).unwrap();
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 0);

    let addr: Multiaddr = "/ip4/10.0.0.9/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    upsert_peer(&mut conn, &peer, &[], "public_dht", false).unwrap();
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].addresses.len(), 1);
}

#[test]
fn upsert_dedups_and_sorts_addresses() {
    let mut conn = test_conn();
    let peer = PeerId::random();
    let a1: Multiaddr = "/ip4/10.0.0.1/tcp/4001".parse().unwrap();
    let a2: Multiaddr = "/ip4/10.0.0.2/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        &[a2.clone(), a1.clone(), a1.clone()],
        "public_dht",
        false,
    )
    .unwrap();
    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].addresses, vec![a1.to_string(), a2.to_string()]);
}

#[test]
fn count_tracks_rows() {
    let mut conn = test_conn();
    assert_eq!(p2p_app::dht_routing_cache::count(&mut conn).unwrap(), 0);
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.8/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    assert_eq!(p2p_app::dht_routing_cache::count(&mut conn).unwrap(), 1);
}

#[test]
fn api_count_reflects_cached_rows() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("dht-cache-count.db");
    p2p_app::db::set_db_url(db.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    assert_eq!(p2p_app::mobile_api::get_dht_routing_cache_count(), 0);
    let mut conn = p2p_app::db::sqlite_connect().expect("conn");
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.9/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    drop(conn);
    assert_eq!(p2p_app::mobile_api::get_dht_routing_cache_count(), 1);

    p2p_app::db::reset_db_url();
}

#[test]
fn net_diag_reset_preserves_cached_hint_count() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("dht-cache-reset.db");
    p2p_app::db::set_db_url(db.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut conn = p2p_app::db::sqlite_connect().expect("conn");
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.10/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    drop(conn);

    p2p_app::net_diag::reset();
    assert_eq!(p2p_app::net_diag::snapshot().dht_routing_cache_hints, 1);
    assert_eq!(p2p_app::mobile_api::get_dht_routing_cache_count(), 1);

    p2p_app::db::reset_db_url();
}

#[test]
fn network_details_default_dht_status_is_consistent() {
    let details = p2p_app::net_diag::NetworkDetails::default();
    assert_eq!(details.reachability, "Unknown");
    assert_eq!(details.nat_status, "Unknown");
    assert_eq!(details.relay_status, "No relay reservation");
    assert_eq!(details.dht_mode, "Unknown");
    assert_eq!(details.dht_announce_status, "Not announced yet");
    assert_eq!(
        details.dht_status,
        "not connected (Unknown, 0 routing peers, 0 cached hints; bootstrap 0 ok / 0 failed)"
    );
    assert_eq!(details.dht_status_summary(), details.dht_status);
}

#[test]
fn network_details_dht_status_summary_formats_live_values() {
    let details = p2p_app::net_diag::NetworkDetails {
        dht_mode: "Server".to_string(),
        dht_connected: true,
        dht_routing_peers: 7,
        dht_bootstrap_successes: 2,
        dht_bootstrap_failures: 1,
        dht_routing_cache_hints: 3,
        ..p2p_app::net_diag::NetworkDetails::default()
    };
    assert_eq!(
        details.dht_status_summary(),
        "connected (Server, 7 routing peers, 3 cached hints; bootstrap 2 ok / 1 failed)"
    );
}

#[test]
fn network_details_refresh_summaries_recomputes_derived_fields() {
    let mut details = p2p_app::net_diag::NetworkDetails {
        dht_mode: "Server".to_string(),
        dht_connected: true,
        dht_routing_peers: 2,
        dht_routing_cache_hints: 1,
        dht_bootstrap_successes: 3,
        nat_status: "Public".to_string(),
        nat_public_addr: Some("/ip4/203.0.113.7/tcp/4001".to_string()),
        nat_probe_successes: 2,
        nat_probe_failures: 1,
        hole_punch_attempts: 3,
        hole_punch_successes: 1,
        relay_status: "Reserved via 12D3KooWRelay".to_string(),
        relay_reservations: vec!["12D3KooWRelay".to_string()],
        dht_announced: true,
        dht_announce_status: "ok".to_string(),
        ..p2p_app::net_diag::NetworkDetails::default()
    };
    // Simulate stale derived fields.
    details.dht_status.clear();
    details.autonat_status.clear();
    details.hole_punch_status.clear();
    details.relay_summary.clear();
    details.dht_announcement_summary.clear();

    details.refresh_summaries();

    assert_eq!(details.dht_status, details.dht_status_summary());
    assert_eq!(details.autonat_status, details.autonat_status_summary());
    assert_eq!(
        details.hole_punch_status,
        details.hole_punch_status_summary()
    );
    assert_eq!(details.relay_summary, details.relay_status_summary());
    assert_eq!(
        details.dht_announcement_summary,
        details.dht_announcement_summary_text()
    );
    assert!(details.autonat_status.contains("Public"));
    // Public reachability hides DCUtR status in both frontends.
    assert_eq!(details.hole_punch_status, "");
    assert!(details.relay_summary.contains("Reserved via 12D3KooWRelay"));
    assert!(details.dht_announcement_summary.contains("Announced"));
}

#[test]
fn snapshot_hides_dht_announcement_unless_private_mode() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("dht-announcement-visibility.db");
    p2p_app::db::set_db_url(db.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");
    p2p_app::net_diag::reset();
    p2p_app::net_diag::record_dht_announce_result(true, "Published to DHT");

    p2p_app::settings::set_dht_mode(p2p_app::settings::DhtMode::Public).expect("set public");
    assert_eq!(p2p_app::net_diag::snapshot().dht_announcement_summary, "");

    p2p_app::settings::set_dht_mode(p2p_app::settings::DhtMode::Private).expect("set private");
    assert_eq!(
        p2p_app::net_diag::snapshot().dht_announcement_summary,
        "Announced (Published to DHT)"
    );

    p2p_app::net_diag::reset();
    p2p_app::db::reset_db_url();
}

#[test]
fn clear_resets_cached_hint_count_in_net_diag() {
    let _guard = p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("dht-cache-clear.db");
    p2p_app::db::set_db_url(db.to_str().expect("db path"));
    p2p_app::db::init_database().expect("init db");

    let mut conn = p2p_app::db::sqlite_connect().expect("conn");
    let peer = PeerId::random();
    let addr: Multiaddr = "/ip4/10.0.0.11/tcp/4001".parse().unwrap();
    upsert_peer(
        &mut conn,
        &peer,
        std::slice::from_ref(&addr),
        "public_dht",
        false,
    )
    .unwrap();
    assert_eq!(p2p_app::net_diag::snapshot().dht_routing_cache_hints, 1);

    let removed = p2p_app::dht_routing_cache::clear(&mut conn).unwrap();
    assert_eq!(removed, 1);
    assert_eq!(p2p_app::net_diag::snapshot().dht_routing_cache_hints, 0);
    assert_eq!(p2p_app::mobile_api::get_dht_routing_cache_count(), 0);

    p2p_app::db::reset_db_url();
}

#[test]
fn network_details_json_includes_dht_status() {
    let mut details = p2p_app::net_diag::NetworkDetails {
        dht_mode: "Server".to_string(),
        dht_connected: true,
        dht_routing_peers: 1,
        dht_bootstrap_successes: 2,
        dht_bootstrap_failures: 3,
        dht_routing_cache_hints: 4,
        ..p2p_app::net_diag::NetworkDetails::default()
    };
    details.dht_status = details.dht_status_summary();
    details.autonat_status = details.autonat_status_summary();
    details.hole_punch_status = details.hole_punch_status_summary();
    details.relay_summary = details.relay_status_summary();
    details.dht_announcement_summary = details.dht_announcement_summary_text();
    let json = serde_json::to_value(&details).expect("json");
    assert_eq!(
        json["dhtStatus"],
        "connected (Server, 1 routing peers, 4 cached hints; bootstrap 2 ok / 3 failed)"
    );
    assert_eq!(json["autonatStatus"], "Unknown — probes 0 ok / 0 failed");
    assert_eq!(json["holePunchStatus"], "0/0 succeeded");
    assert_eq!(json["relaySummary"], "No relay reservation");
    assert_eq!(json["dhtAnnouncementSummary"], "Not announced yet");
}

#[test]
fn network_details_autonat_hole_punch_and_relay_summaries() {
    let mut details = p2p_app::net_diag::NetworkDetails {
        nat_status: "Public".to_string(),
        nat_public_addr: Some("/ip4/198.51.100.9/tcp/4001".to_string()),
        nat_probe_successes: 2,
        nat_probe_failures: 1,
        hole_punch_attempts: 3,
        hole_punch_successes: 1,
        relay_reservations: vec!["12D3KooWRelay".to_string()],
        relay_status: "Reserved via 12D3KooWRelay".to_string(),
        ..p2p_app::net_diag::NetworkDetails::default()
    };
    assert_eq!(
        details.autonat_status_summary(),
        "Public (/ip4/198.51.100.9/tcp/4001) — probes 2 ok / 1 failed"
    );
    assert_eq!(details.hole_punch_status_summary(), "");
    details.nat_status = "Private".to_string();
    assert_eq!(details.hole_punch_status_summary(), "1/3 succeeded");
    assert_eq!(
        details.relay_status_summary(),
        "Reserved via 12D3KooWRelay (12D3KooWRelay)"
    );
    details.relay_reservations.clear();
    assert_eq!(details.relay_status_summary(), "Reserved via 12D3KooWRelay");
    details.dht_announced = true;
    details.dht_announce_status = "Published to DHT".to_string();
    assert_eq!(
        details.dht_announcement_summary_text(),
        "Announced (Published to DHT)"
    );
    details.dht_announced = false;
    details.dht_announce_status = "Not announced yet".to_string();
    assert_eq!(details.dht_announcement_summary_text(), "Not announced yet");
}

#[test]
fn upsert_peers_batches_routing_entries_and_skips_empty() {
    let mut conn = test_conn();
    let peer_a = PeerId::random();
    let peer_b = PeerId::random();
    let addr_a: Multiaddr = "/ip4/127.0.0.1/tcp/4001".parse().unwrap();
    let addr_b: Multiaddr = "/ip4/127.0.0.2/tcp/4001".parse().unwrap();

    upsert_peers(
        &mut conn,
        &[
            (peer_a, vec![addr_a]),
            (peer_b, vec![addr_b]),
            (PeerId::random(), Vec::new()),
        ],
        "public_dht",
    )
    .unwrap();

    let hints = load_startup_hints(&mut conn, 10).unwrap();
    assert_eq!(hints.len(), 2);
    let ids: Vec<&str> = hints.iter().map(|h| h.peer_id.as_str()).collect();
    assert!(ids.contains(&peer_a.to_string().as_str()));
    assert!(ids.contains(&peer_b.to_string().as_str()));
    // Batch sightings are rediscoveries, not successful dials.
    assert!(hints.iter().all(|h| h.last_success.is_none()));
}

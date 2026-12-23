use super::*;
use serial_test::serial;
use std::sync::{Mutex, OnceLock};
use tempfile::TempDir;

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn with_test_db(f: impl FnOnce()) {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    crate::db::set_db_url(db_path.to_str().expect("db path"));
    crate::db::init_database().expect("init db");
    f();
    crate::db::release_db_lock();
    crate::db::reset_db_url();
}

#[test]
#[serial]
fn lan_only_defaults_to_false_and_roundtrips() {
    with_test_db(|| {
        assert!(!lan_only(), "a fresh install keeps internet discovery");
        set_lan_only(true).expect("enable");
        assert!(lan_only(), "enabled value is read back");
        set_lan_only(false).expect("disable");
        assert!(!lan_only(), "disabled value is read back");
    });
}

#[test]
#[serial]
fn set_lan_only_is_an_upsert_not_a_second_row() {
    with_test_db(|| {
        set_lan_only(true).expect("first write");
        set_lan_only(true).expect("repeated write");
        let conn = &mut crate::sqlite_connect().expect("connect");
        let count: i64 = app_settings::table
            .filter(app_settings::key.eq(KEY_LAN_ONLY))
            .count()
            .get_result(conn)
            .expect("count");
        assert_eq!(count, 1, "the key has one row regardless of writes");
    });
}

#[test]
#[serial]
fn public_dht_choice_starts_unset_and_roundtrips() {
    with_test_db(|| {
        assert_eq!(
            public_dht_choice(),
            PublicDhtChoice::Unset,
            "a fresh install has not answered the first-run prompt"
        );
        assert!(!public_dht_enabled());

        set_public_dht_enabled(true).expect("enable");
        assert_eq!(public_dht_choice(), PublicDhtChoice::Enabled);
        assert!(public_dht_enabled());

        set_public_dht_enabled(false).expect("disable");
        assert_eq!(public_dht_choice(), PublicDhtChoice::Disabled);
        assert!(!public_dht_enabled());
    });
}

#[test]
#[serial]
fn public_dht_choice_is_an_upsert_and_unknown_values_are_unset() {
    with_test_db(|| {
        set_public_dht_enabled(true).expect("first write");
        set_public_dht_enabled(true).expect("repeated write");
        let conn = &mut crate::sqlite_connect().expect("connect");
        let count: i64 = app_settings::table
            .filter(app_settings::key.eq(KEY_PUBLIC_DHT))
            .count()
            .get_result(conn)
            .expect("count");
        assert_eq!(count, 1, "the key has one row regardless of writes");

        set(KEY_PUBLIC_DHT, "maybe").expect("seed unknown value");
        assert_eq!(public_dht_choice(), PublicDhtChoice::Unset);
    });
}

#[test]
#[serial]
fn public_dht_env_override_is_tristate_and_case_insensitive() {
    unsafe { std::env::remove_var("P2P_PUBLIC_DHT") };
    assert_eq!(public_dht_env_override(), None);

    for truthy in ["1", "true", "YES", "on"] {
        unsafe { std::env::set_var("P2P_PUBLIC_DHT", truthy) };
        assert_eq!(public_dht_env_override(), Some(true));
    }
    for falsey in ["0", "false", "NO", "off"] {
        unsafe { std::env::set_var("P2P_PUBLIC_DHT", falsey) };
        assert_eq!(public_dht_env_override(), Some(false));
    }

    unsafe {
        std::env::set_var("P2P_PUBLIC_DHT", "maybe");
        assert_eq!(public_dht_env_override(), None);
        std::env::remove_var("P2P_PUBLIC_DHT");
    }
}

#[test]
#[serial]
fn public_dht_addresses_default_to_any_and_roundtrip_canonically() {
    with_test_db(|| {
        assert!(
            public_dht_addresses().is_empty(),
            "an empty list means any available address"
        );

        let saved = set_public_dht_addresses(vec![
            " 203.0.113.7 ".to_owned(),
            "2001:0db8::1".to_owned(),
            "203.0.113.7".to_owned(),
        ]);
        saved.expect("valid IPs");
        assert_eq!(
            public_dht_addresses(),
            vec!["2001:db8::1".to_owned(), "203.0.113.7".to_owned()],
            "entries are canonicalised, deduplicated and sorted"
        );

        set_public_dht_addresses(Vec::new()).expect("clear the allow-list");
        assert_eq!(public_dht_addresses(), Vec::<String>::new());
    });
}

#[test]
#[serial]
fn invalid_public_dht_addresses_are_rejected_without_writing() {
    with_test_db(|| {
        assert!(set_public_dht_addresses(vec!["not-an-ip".to_owned()]).is_err());
        assert!(
            get(KEY_PUBLIC_DHT_ADDRESSES).is_none(),
            "validation happens before the settings write"
        );

        set(KEY_PUBLIC_DHT_ADDRESSES, "not-json").expect("seed corrupt row");
        assert!(
            public_dht_addresses().is_empty(),
            "a corrupt row falls back to any available"
        );
    });
}

#[test]
#[serial]
fn broadcast_last_viewed_id_is_none_until_written_and_roundtrips() {
    with_test_db(|| {
        assert_eq!(
            broadcast_last_viewed_id(),
            None,
            "a fresh install has never viewed the broadcast chat"
        );
        set_broadcast_last_viewed_id(0).expect("write the zero marker");
        assert_eq!(broadcast_last_viewed_id(), Some(0));
        set_broadcast_last_viewed_id(42).expect("advance");
        assert_eq!(broadcast_last_viewed_id(), Some(42));
    });
}

#[test]
#[serial]
fn theme_defaults_to_dark_teal_and_roundtrips() {
    with_test_db(|| {
        assert!(theme_dark(), "a fresh install keeps the dark palette");
        assert_eq!(theme_accent(), crate::theme::Accent::TEAL);
        crate::theme::set(false, "violet").expect("set light violet");
        assert!(!theme_dark());
        assert_eq!(theme_accent().as_str(), "violet");
        crate::theme::set(true, "amber").expect("set dark amber");
        assert!(theme_dark());
        assert_eq!(theme_accent().as_str(), "amber");
    });
}

#[test]
#[serial]
fn theme_rejects_unknown_accent_without_writing() {
    with_test_db(|| {
        crate::theme::set(false, "teal").expect("seed");
        assert!(crate::theme::set(true, "not-a-color").is_err());
        assert!(
            !theme_dark(),
            "a bad accent leaves the dark setting untouched"
        );
        assert_eq!(theme_accent().as_str(), "teal");
    });
}

#[test]
fn accent_cycles_wraps_around() {
    let mut accent = crate::theme::Accent::TEAL;
    for expected in ["blue", "violet", "rose", "amber", "green", "teal"] {
        accent = accent.next();
        assert_eq!(accent.as_str(), expected);
    }
}

#[test]
#[serial]
fn location_defaults_are_motion_gated_and_roundtrip() {
    with_test_db(|| {
        let defaults = location_defaults();
        assert_eq!(defaults.mode, "once");
        assert_eq!(defaults.duration_secs, None);
        assert_eq!(
            defaults.sensor_interval_secs,
            location::DEFAULT_SENSOR_INTERVAL_SECS
        );
        assert_eq!(
            defaults.send_interval_secs,
            location::DEFAULT_SEND_INTERVAL_SECS
        );
        assert!(defaults.motion_gate, "the low-power gate starts enabled");

        let changed = LocationDefaults {
            mode: "limited".to_string(),
            duration_secs: Some(900),
            sensor_interval_secs: 15,
            send_interval_secs: 120,
            motion_gate: false,
        };
        set_location_defaults(changed.clone()).expect("save defaults");
        assert_eq!(location_defaults(), changed);
    });
}

#[test]
#[serial]
fn invalid_location_defaults_are_rejected_and_never_written() {
    with_test_db(|| {
        let invalid = [
            LocationDefaults {
                mode: "sometimes".to_string(),
                ..LocationDefaults::default()
            },
            LocationDefaults {
                sensor_interval_secs: 0,
                ..LocationDefaults::default()
            },
            LocationDefaults {
                mode: "limited".to_string(),
                duration_secs: Some(10),
                ..LocationDefaults::default()
            },
        ];
        for bad in invalid {
            assert!(set_location_defaults(bad).is_err());
        }

        let raw = get(KEY_LOCATION_DEFAULTS);
        assert!(
            raw.is_none(),
            "validation must happen before the settings write"
        );
    });
}

#[test]
#[serial]
fn corrupt_location_defaults_fall_back_to_the_policy_defaults() {
    with_test_db(|| {
        set(KEY_LOCATION_DEFAULTS, "not-json").expect("seed corrupt row");
        assert_eq!(location_defaults(), LocationDefaults::default());
    });
}

#[test]
fn dht_mode_next_cycles_and_parse_roundtrips() {
    assert_eq!(DhtMode::Off.next(), DhtMode::Public);
    assert_eq!(DhtMode::Public.next(), DhtMode::Private);
    assert_eq!(DhtMode::Private.next(), DhtMode::Off);
    for mode in [DhtMode::Off, DhtMode::Public, DhtMode::Private] {
        assert_eq!(DhtMode::parse(mode.as_str()), Some(mode));
    }
    assert_eq!(DhtMode::parse("  PUBLIC "), Some(DhtMode::Public));
    assert_eq!(DhtMode::parse("unknown"), None);
    assert_eq!(DhtMode::Off.label(), "Off");
    assert_eq!(DhtMode::Public.label(), "Public");
    assert_eq!(DhtMode::Private.label(), "Private");
}

#[test]
#[serial]
fn api_set_dht_mode_persists_valid_mode() {
    with_test_db(|| {
        crate::api::set_dht_mode("off").expect("set off");
        assert_eq!(dht_mode(), DhtMode::Off);
        crate::api::set_dht_mode("private").expect("set private");
        assert_eq!(dht_mode(), DhtMode::Private);
    });
}

#[test]
#[serial]
fn api_set_dht_mode_cycles_like_tui() {
    with_test_db(|| {
        crate::api::set_dht_mode("off").expect("set off");
        let next = dht_mode().next();
        crate::api::set_dht_mode(next.as_str()).expect("cycle");
        assert_eq!(dht_mode(), DhtMode::Public);
    });
}

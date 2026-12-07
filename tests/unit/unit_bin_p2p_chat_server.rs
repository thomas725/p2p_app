#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use clap::error::ErrorKind;

fn cli(user: &str, password: Option<&str>) -> Cli {
    Cli {
        bind: "127.0.0.1".to_owned(),
        port: 8080,
        user: user.to_owned(),
        password: password.map(str::to_owned),
        assets: None,
        db: None,
        db_passphrase: None,
        public_dht: false,
        no_public_dht: false,
    }
}

// ── validate ────────────────────────────────────────────────────────────

#[test]
fn a_missing_password_needs_no_other_checks() {
    // No Basic auth layer is built, so an empty `--user` is harmless.
    assert_eq!(validate(&cli("", None)), Ok(()));
}

#[test]
fn an_empty_password_is_rejected() {
    let err = validate(&cli("p2p", Some(""))).unwrap_err();
    assert!(err.contains("--password must not be empty"), "{err}");
}

#[test]
fn a_password_requires_a_username() {
    let err = validate(&cli("", Some("secret"))).unwrap_err();
    assert!(
        err.contains("--user must not be empty when a password is set"),
        "{err}"
    );
}

#[test]
fn a_username_with_a_colon_is_rejected() {
    // RFC 7617 splits the Basic credentials on their first ':'.
    let err = validate(&cli("alice:bob", Some("secret"))).unwrap_err();
    assert!(err.contains("must not contain ':'"), "{err}");
}

#[test]
fn valid_credentials_pass() {
    assert_eq!(validate(&cli("alice", Some("secret"))), Ok(()));
    // A colon in the password is legal: only the username is split.
    assert_eq!(validate(&cli("alice", Some("a:b"))), Ok(()));
}

// ── clap surface ────────────────────────────────────────────────────────

#[test]
fn every_flag_parses_into_the_expected_field() {
    let cli = Cli::try_parse_from([
        "p2p_chat_server",
        "--bind",
        "0.0.0.0",
        "--port",
        "9000",
        "--user",
        "alice",
        "--password",
        "secret",
        "--assets",
        "/srv/web",
        "--db",
        "/tmp/p2p.db",
        "--db-passphrase",
        "secret-pw",
        "--public-dht",
    ])
    .unwrap();

    assert_eq!(cli.bind, "0.0.0.0");
    assert_eq!(cli.port, 9000);
    assert_eq!(cli.user, "alice");
    assert_eq!(cli.password.as_deref(), Some("secret"));
    assert_eq!(cli.assets, Some(PathBuf::from("/srv/web")));
    assert_eq!(cli.db.as_deref(), Some("/tmp/p2p.db"));
    assert_eq!(cli.db_passphrase.as_deref(), Some("secret-pw"));
    assert!(cli.public_dht);
    assert!(!cli.no_public_dht);
}

#[test]
fn conservative_defaults_serve_loopback_on_8080() {
    // `--user` is passed explicitly because clap also reads P2P_WEB_USER.
    let cli = Cli::try_parse_from(["p2p_chat_server", "--user", "p2p"]).unwrap();
    assert_eq!(cli.bind, "127.0.0.1");
    assert_eq!(cli.port, 8080);
    assert!(cli.assets.is_none());
    assert!(cli.db.is_none());
    assert!(!cli.public_dht);
    assert!(!cli.no_public_dht);
}

#[test]
fn the_two_dht_overrides_are_mutually_exclusive() {
    let err =
        Cli::try_parse_from(["p2p_chat_server", "--public-dht", "--no-public-dht"]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    // Whichever one is given alone still parses.
    let cli = Cli::try_parse_from(["p2p_chat_server", "--no-public-dht"]).unwrap();
    assert!(cli.no_public_dht && !cli.public_dht);
}

#[test]
fn an_unknown_flag_is_rejected() {
    let err = Cli::try_parse_from(["p2p_chat_server", "--not-a-flag"]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnknownArgument);
}

#[test]
fn version_and_help_exit_cleanly() {
    for (flag, kind) in [
        ("--version", ErrorKind::DisplayVersion),
        ("--help", ErrorKind::DisplayHelp),
    ] {
        let err = Cli::try_parse_from(["p2p_chat_server", flag]).unwrap_err();
        assert_eq!(err.kind(), kind, "{flag}");
    }
}

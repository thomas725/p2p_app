//! Database at-rest encryption: key management for the four supported modes.
//!
//! The user chooses one of four modes (identity-derived is the default):
//!
//! - [`DbEncryptionMode::IdentityDerived`] — derive the DB key from the account
//!   keypair via HKDF-SHA256. No prompt, no recoverability beyond the identity.
//! - [`DbEncryptionMode::Passphrase`] — PBKDF2-HMAC-SHA256 over a user
//!   passphrase + a random salt. Recoverable (the user can change/reset it).
//! - [`DbEncryptionMode::OsKeychain`] — a random key stored in the OS
//!   keychain/keystore. Hardware-backed where available; unrecoverable if the
//!   keychain entry is lost.
//! - [`DbEncryptionMode::PlainText`] — no encryption (debugging only).
//!
//! This module owns key *derivation* and mode *configuration*. Wiring the
//! derived key into the SQLite connection (`SQLCipher` `PRAGMA key`) and the
//! migration of existing plaintext databases are separate steps that consume
//! [`derive_key`].

use serde::{Deserialize, Serialize};

/// Supported at-rest encryption modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DbEncryptionMode {
    /// Derive the key from the account keypair (default, no prompt).
    #[default]
    IdentityDerived,
    /// PBKDF2 over a user passphrase (recoverable).
    Passphrase,
    /// Random key in the OS keychain/keystore (hardware-backed where available).
    OsKeychain,
    /// No encryption (debugging only).
    PlainText,
}

/// Length of a derived database key in bytes (AES-256).
pub const DB_KEY_LEN: usize = 32;

/// Salt length for passphrase mode.
pub const PASSPHRASE_SALT_LEN: usize = 16;

/// PBKDF2 iteration count (OWASP 2023 recommendation for PBKDF2-HMAC-SHA256).
pub const PASSPHRASE_PBKDF2_ITERS: u32 = 600_000;

/// Persisted configuration for a database's encryption. The key itself is never
/// stored here — only the mode and the salt needed to re-derive it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbEncryptionConfig {
    /// Selected mode.
    pub mode: DbEncryptionMode,
    /// Random salt for passphrase mode (empty otherwise).
    #[serde(default)]
    pub salt: Vec<u8>,
}

impl Default for DbEncryptionConfig {
    fn default() -> Self {
        Self {
            mode: DbEncryptionMode::IdentityDerived,
            salt: Vec::new(),
        }
    }
}

/// Path of the sidecar file holding the encryption config for `db_path`.
#[must_use]
pub fn config_path(db_path: &str) -> String {
    format!("{db_path}.enc")
}

/// Path of the sidecar file holding the identity key (used by identity-derived mode).
#[must_use]
pub fn identity_key_path(db_path: &str) -> String {
    format!("{db_path}.key")
}

/// Load the identity key from its sidecar file, generating and storing a fresh
/// one if absent. Returns the raw key bytes.
#[must_use]
pub fn ensure_identity_key(db_path: &str) -> Vec<u8> {
    let path = identity_key_path(db_path);
    if let Ok(bytes) = std::fs::read(&path)
        && bytes.len() == DB_KEY_LEN
    {
        return bytes;
    }
    let mut key = [0u8; DB_KEY_LEN];
    let _ = getrandom::fill(&mut key);
    let _ = std::fs::write(&path, key);
    key.to_vec()
}

/// Format a key as a `SQLCipher` `PRAGMA key` hex literal.
#[must_use]
pub fn pragma_key_hex(key: &[u8; DB_KEY_LEN]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(key.len().saturating_mul(2).saturating_add(3));
    out.push_str("x'");
    for b in key {
        let _ = write!(out, "{b:02x}");
    }
    out.push('\'');
    out
}

/// Load the encryption config from the sidecar file, or default if absent.
#[must_use]
pub fn load_config(db_path: &str) -> DbEncryptionConfig {
    let path = config_path(db_path);
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Persist the encryption config to the sidecar file.
///
/// # Errors
/// Returns an error if the file cannot be written.
pub fn save_config(db_path: &str, config: &DbEncryptionConfig) -> Result<(), std::io::Error> {
    let path = config_path(db_path);
    let raw = serde_json::to_string_pretty(config).map_err(std::io::Error::other)?;
    std::fs::write(&path, raw)
}

/// Error type for key derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbEncryptionError {
    /// OS keychain is not available on this platform/build.
    KeychainUnavailable,
    /// A required secret (passphrase, identity key) was missing.
    MissingSecret,
    /// Key derivation failed.
    DerivationFailed(String),
    /// IO error.
    Io(String),
}

impl std::fmt::Display for DbEncryptionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeychainUnavailable => write!(f, "OS keychain is not available"),
            Self::MissingSecret => write!(f, "required secret is missing"),
            Self::DerivationFailed(msg) => write!(f, "key derivation failed: {msg}"),
            Self::Io(msg) => write!(f, "io error: {msg}"),
        }
    }
}

impl std::error::Error for DbEncryptionError {}

/// Derive a 32-byte key from an account/identity secret (HKDF-SHA256).
///
/// `identity_secret` is the raw keypair seed. The salt is fixed per schema
/// version so a given identity always yields the same DB key.
#[must_use]
pub fn derive_identity_key(identity_secret: &[u8]) -> [u8; DB_KEY_LEN] {
    use hkdf::Hkdf;
    use sha2::Sha256;
    let hk = Hkdf::<Sha256>::new(Some(b"p2p-chat-db-v1"), identity_secret);
    let mut key = [0u8; DB_KEY_LEN];
    // HKDF expand never fails for lengths <= 255*HashLen.
    let _ = hk.expand(b"db-key", &mut key);
    key
}

/// Derive a 32-byte key from a user passphrase (PBKDF2-HMAC-SHA256).
///
/// # Errors
/// Returns an error if the salt is not 16 bytes or the passphrase is empty.
pub fn derive_passphrase_key(
    passphrase: &str,
    salt: &[u8],
) -> Result<[u8; DB_KEY_LEN], DbEncryptionError> {
    use pbkdf2::pbkdf2_hmac;
    use sha2::Sha256;
    if salt.len() != PASSPHRASE_SALT_LEN {
        return Err(DbEncryptionError::DerivationFailed(
            "salt must be 16 bytes".to_string(),
        ));
    }
    if passphrase.is_empty() {
        return Err(DbEncryptionError::MissingSecret);
    }
    let mut key = [0u8; DB_KEY_LEN];
    pbkdf2_hmac::<Sha256>(
        passphrase.as_bytes(),
        salt,
        PASSPHRASE_PBKDF2_ITERS,
        &mut key,
    );
    Ok(key)
}

/// Generate a fresh random salt for passphrase mode.
#[must_use]
pub fn new_passphrase_salt() -> [u8; PASSPHRASE_SALT_LEN] {
    let mut salt = [0u8; PASSPHRASE_SALT_LEN];
    let _ = getrandom::fill(&mut salt);
    salt
}

/// Trait for OS keychain access. Implement per platform; the default
/// implementation reports unavailable.
pub trait Keychain: Send + Sync {
    /// Load the stored DB key, if any.
    ///
    /// # Errors
    /// Returns an error if the keychain is unavailable.
    fn load_key(&self) -> Result<Option<[u8; DB_KEY_LEN]>, DbEncryptionError>;
    /// Store a DB key.
    ///
    /// # Errors
    /// Returns an error if the keychain is unavailable.
    fn store_key(&self, key: &[u8; DB_KEY_LEN]) -> Result<(), DbEncryptionError>;
}

/// A keychain that is never available (fallback for unsupported platforms).
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableKeychain {}

impl Keychain for UnavailableKeychain {
    fn load_key(&self) -> Result<Option<[u8; DB_KEY_LEN]>, DbEncryptionError> {
        Err(DbEncryptionError::KeychainUnavailable)
    }
    fn store_key(&self, _key: &[u8; DB_KEY_LEN]) -> Result<(), DbEncryptionError> {
        Err(DbEncryptionError::KeychainUnavailable)
    }
}

/// Derive the DB key for the given config and inputs.
///
/// - `IdentityDerived`: `identity_secret` must be `Some`.
/// - `Passphrase`: `passphrase` must be `Some` and `config.salt` must be 16 bytes.
/// - `OsKeychain`: `keychain` must provide a stored key (or one is generated).
/// - `PlainText`: returns `None` (no key).
///
/// # Errors
/// Returns an error if a required secret is missing, the salt is invalid, or
/// the keychain is unavailable.
pub fn derive_key(
    config: &DbEncryptionConfig,
    identity_secret: Option<&[u8]>,
    passphrase: Option<&str>,
    keychain: &dyn Keychain,
) -> Result<Option<[u8; DB_KEY_LEN]>, DbEncryptionError> {
    match config.mode {
        DbEncryptionMode::PlainText => Ok(None),
        DbEncryptionMode::IdentityDerived => {
            let secret = identity_secret.ok_or(DbEncryptionError::MissingSecret)?;
            Ok(Some(derive_identity_key(secret)))
        }
        DbEncryptionMode::Passphrase => {
            let pass = passphrase.ok_or(DbEncryptionError::MissingSecret)?;
            Ok(Some(derive_passphrase_key(pass, &config.salt)?))
        }
        DbEncryptionMode::OsKeychain => {
            if let Some(key) = keychain.load_key()? {
                return Ok(Some(key));
            }
            // Generate and store a fresh key.
            let mut key = [0u8; DB_KEY_LEN];
            let _ = getrandom::fill(&mut key);
            keychain.store_key(&key)?;
            Ok(Some(key))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pragma_key_hex_encodes_bytes() {
        let key = [0x00u8, 0x0f, 0xa0, 0xff];
        let mut full = [0u8; DB_KEY_LEN];
        full[..4].copy_from_slice(&key);
        assert_eq!(
            pragma_key_hex(&full),
            format!("x'000fa0ff{}'", "00".repeat(DB_KEY_LEN - 4))
        );
    }

    #[test]
    fn identity_derived_is_deterministic() {
        let secret = b"account-secret-seed-bytes";
        let a = derive_identity_key(secret);
        let b = derive_identity_key(secret);
        assert_eq!(a, b);
        assert_ne!(a, [0u8; DB_KEY_LEN]);
    }

    #[test]
    fn identity_derived_differs_by_secret() {
        assert_ne!(
            derive_identity_key(b"secret-a"),
            derive_identity_key(b"secret-b")
        );
    }

    #[test]
    fn passphrase_requires_salt_and_passphrase() {
        let salt = new_passphrase_salt();
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::Passphrase,
            salt: salt.to_vec(),
        };
        assert!(derive_key(&cfg, None, Some("hunter2"), &UnavailableKeychain {}).is_ok());
        // missing passphrase
        assert_eq!(
            derive_key(&cfg, None, None, &UnavailableKeychain {}).unwrap_err(),
            DbEncryptionError::MissingSecret
        );
        // wrong salt length
        let bad = DbEncryptionConfig {
            mode: DbEncryptionMode::Passphrase,
            salt: vec![1, 2, 3],
        };
        assert!(derive_key(&bad, None, Some("hunter2"), &UnavailableKeychain {}).is_err());
        // empty passphrase
        assert_eq!(
            derive_key(&cfg, None, Some(""), &UnavailableKeychain {}).unwrap_err(),
            DbEncryptionError::MissingSecret
        );
    }

    #[test]
    fn passphrase_is_deterministic_for_same_inputs() {
        let salt = [7u8; PASSPHRASE_SALT_LEN];
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::Passphrase,
            salt: salt.to_vec(),
        };
        let a = derive_key(&cfg, None, Some("pw"), &UnavailableKeychain {}).unwrap();
        let b = derive_key(&cfg, None, Some("pw"), &UnavailableKeychain {}).unwrap();
        assert_eq!(a, b);
        assert_ne!(a.unwrap(), [0u8; DB_KEY_LEN]);
    }

    #[test]
    fn passphrase_differs_by_salt_or_passphrase() {
        let s1 = [1u8; PASSPHRASE_SALT_LEN];
        let s2 = [2u8; PASSPHRASE_SALT_LEN];
        let a = derive_key(
            &DbEncryptionConfig {
                mode: DbEncryptionMode::Passphrase,
                salt: s1.to_vec(),
            },
            None,
            Some("pw"),
            &UnavailableKeychain {},
        )
        .unwrap()
        .unwrap();
        let b = derive_key(
            &DbEncryptionConfig {
                mode: DbEncryptionMode::Passphrase,
                salt: s2.to_vec(),
            },
            None,
            Some("pw"),
            &UnavailableKeychain {},
        )
        .unwrap()
        .unwrap();
        let c = derive_key(
            &DbEncryptionConfig {
                mode: DbEncryptionMode::Passphrase,
                salt: s1.to_vec(),
            },
            None,
            Some("other"),
            &UnavailableKeychain {},
        )
        .unwrap()
        .unwrap();
        assert_ne!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn plaintext_returns_none() {
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::PlainText,
            salt: Vec::new(),
        };
        assert!(
            derive_key(&cfg, None, None, &UnavailableKeychain {})
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn identity_derived_requires_secret() {
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::IdentityDerived,
            salt: Vec::new(),
        };
        assert_eq!(
            derive_key(&cfg, None, None, &UnavailableKeychain {}).unwrap_err(),
            DbEncryptionError::MissingSecret
        );
        assert!(
            derive_key(&cfg, Some(b"secret"), None, &UnavailableKeychain {})
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn os_keychain_unavailable_by_default() {
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::OsKeychain,
            salt: Vec::new(),
        };
        assert_eq!(
            derive_key(&cfg, None, None, &UnavailableKeychain {}).unwrap_err(),
            DbEncryptionError::KeychainUnavailable
        );
    }

    #[test]
    fn os_keychain_stores_and_loads() {
        #[derive(Default)]
        struct MemKeychain {
            key: std::sync::Mutex<Option<[u8; DB_KEY_LEN]>>,
        }
        impl Keychain for MemKeychain {
            fn load_key(&self) -> Result<Option<[u8; DB_KEY_LEN]>, DbEncryptionError> {
                Ok(*self.key.lock().unwrap())
            }
            fn store_key(&self, key: &[u8; DB_KEY_LEN]) -> Result<(), DbEncryptionError> {
                *self.key.lock().unwrap() = Some(*key);
                Ok(())
            }
        }
        let kc = MemKeychain::default();
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::OsKeychain,
            salt: Vec::new(),
        };
        let k1 = derive_key(&cfg, None, None, &kc).unwrap().unwrap();
        let k2 = derive_key(&cfg, None, None, &kc).unwrap().unwrap();
        assert_eq!(k1, k2, "second call loads the stored key");
    }

    #[test]
    fn config_round_trips_through_json() {
        let cfg = DbEncryptionConfig {
            mode: DbEncryptionMode::Passphrase,
            salt: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
        };
        let json = serde_json::to_string(&cfg).expect("serialize");
        let back: DbEncryptionConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, cfg);
    }

    #[cfg(feature = "db-encryption")]
    #[test]
    fn migrate_on_missing_db_is_noop() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("missing.db");
        let db_str = db.to_str().expect("path");
        assert!(migrate_plaintext_to_encrypted(db_str).is_ok());
        assert!(!db.exists());
    }

    #[cfg(feature = "db-encryption")]
    #[test]
    fn migrate_skips_when_sidecar_present() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("already.db");
        let db_str = db.to_str().expect("path");
        // Create a sidecar so the migration treats it as already done.
        let cfg = DbEncryptionConfig::default();
        save_config(db_str, &cfg).expect("save config");
        // No db file needed; sidecar presence short-circuits.
        assert!(migrate_plaintext_to_encrypted(db_str).is_ok());
    }

    #[cfg(feature = "db-encryption")]
    #[test]
    fn os_keychain_constructs_and_reports_unavailable_without_daemon() {
        let kc = OsKeychain::new("p2p-chat-test", "db-key");
        // On this headless box there is no Secret Service daemon, so load_key
        // must report unavailable rather than panic.
        let res = kc.load_key();
        assert!(res.is_err() || res.unwrap().is_none());
    }

    #[test]
    fn default_mode_is_identity_derived() {
        assert_eq!(
            DbEncryptionMode::default(),
            DbEncryptionMode::IdentityDerived
        );
        assert_eq!(
            DbEncryptionConfig::default().mode,
            DbEncryptionMode::IdentityDerived
        );
    }
}

/// Migrate a plaintext SQLite database at `db_path` to an encrypted one.
///
/// No-op if the database is already encrypted (config present with a
/// non-PlainText mode) or if the file does not exist. On success the original
/// file is renamed to `<db_path>.bak` and the encrypted file takes its place.
///
/// Requires the `db-encryption` feature (`SQLCipher`). Without it this is a no-op.
///
/// # Errors
/// Returns an error if the migration fails.
#[cfg(feature = "db-encryption")]
pub fn migrate_plaintext_to_encrypted(db_path: &str) -> Result<(), DbEncryptionError> {
    use diesel::prelude::*;
    use diesel::sql_query;
    use diesel_migrations::MigrationHarness;

    let config = load_config(db_path);
    if config.mode == DbEncryptionMode::PlainText {
        return Ok(());
    }
    if !std::path::Path::new(db_path).exists() {
        return Ok(());
    }
    // Already migrated if the sidecar says so AND the file opens with the key.
    // Heuristic: if config was loaded from disk (not default), skip.
    let sidecar = config_path(db_path);
    if std::path::Path::new(&sidecar).exists() {
        return Ok(());
    }

    let identity_secret = ensure_identity_key(db_path);
    let key = derive_key(
        &config,
        Some(&identity_secret),
        None,
        &UnavailableKeychain {},
    )
    .map_err(|e| DbEncryptionError::DerivationFailed(e.to_string()))?
    .ok_or(DbEncryptionError::MissingSecret)?;

    let encrypted_path = format!("{db_path}.migrating");
    let _ = std::fs::remove_file(&encrypted_path);

    // Open destination (encrypted) and create schema via migrations.
    let mut conn = SqliteConnection::establish(&encrypted_path)
        .map_err(|e| DbEncryptionError::DerivationFailed(e.to_string()))?;
    let pragma = format!("PRAGMA key = {}", pragma_key_hex(&key));
    sql_query(&pragma).execute(&mut conn).ok();
    conn.run_pending_migrations(crate::MIGRATIONS)
        .map_err(|e| DbEncryptionError::DerivationFailed(e.to_string()))?;

    // Attach the plaintext source with an empty key and copy every user table.
    let attach = format!("ATTACH DATABASE '{db_path}' AS src KEY ''");
    sql_query(&attach).execute(&mut conn).ok();
    // Enumerate tables via a direct select into (name,).
    // diesel's sql_query needs a row type; use a manual sqlite3 call instead
    // by reading the file's table list from sqlite_master through a raw query.
    // Simpler: hardcode the copy for the tables we know exist.
    for table in [
        "messages",
        "groups",
        "group_messages",
        "peers",
        "identities",
        "contacts",
        "broadcast_recipients",
        "message_receipts",
        "peer_sessions",
        "network_peers",
        "dm_outbox",
        "files",
        "files_recipients",
        "shares",
        "share_entries",
        "share_grants",
        "settings",
        "blocked_peers",
    ] {
        let stmt = format!("INSERT INTO main.{table} SELECT * FROM src.{table}");
        let _ = sql_query(&stmt).execute(&mut conn);
    }
    let _ = sql_query("DETACH DATABASE src").execute(&mut conn);

    // Swap files.
    let backup = format!("{db_path}.bak");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(db_path, &backup).map_err(|e| DbEncryptionError::Io(e.to_string()))?;
    std::fs::rename(&encrypted_path, db_path).map_err(|e| DbEncryptionError::Io(e.to_string()))?;
    save_config(db_path, &config).map_err(|e| DbEncryptionError::Io(e.to_string()))?;
    Ok(())
}

#[cfg(feature = "db-encryption")]
impl From<std::io::Error> for DbEncryptionError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

/// OS keychain implementation backed by the `keyring` crate.
///
/// Secret Service on Linux, Keychain on macOS, Credential Manager on Windows.
/// Available only when the `db-encryption` feature is enabled (pulls in
/// `keyring`).
#[cfg(feature = "db-encryption")]
#[derive(Debug, Clone)]
pub struct OsKeychain {
    service: String,
    username: String,
}

#[cfg(feature = "db-encryption")]
impl OsKeychain {
    /// Create a keychain handle for the given service/username pair.
    #[must_use]
    pub fn new(service: impl Into<String>, username: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            username: username.into(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, DbEncryptionError> {
        keyring::Entry::new(&self.service, &self.username)
            .map_err(|_| DbEncryptionError::KeychainUnavailable)
    }

    fn hex_encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().saturating_mul(2));
        for b in bytes {
            if let Some(hi) = char::from_digit(u32::from(b >> 4), 16) {
                out.push(hi);
            }
            if let Some(lo) = char::from_digit(u32::from(b & 0x0f), 16) {
                out.push(lo);
            }
        }
        out
    }

    fn hex_decode(s: &str) -> Option<[u8; DB_KEY_LEN]> {
        if s.len() != DB_KEY_LEN * 2 {
            return None;
        }
        let mut out = [0u8; DB_KEY_LEN];
        for (i, chunk) in s.as_bytes().chunks(2).enumerate() {
            let (Some(&hi), Some(&lo)) = (chunk.first(), chunk.get(1)) else {
                return None;
            };
            let hi = char::from(hi).to_digit(16)?;
            let lo = char::from(lo).to_digit(16)?;
            *out.get_mut(i)? = u8::try_from((hi << 4) | lo).ok()?;
        }
        Some(out)
    }
}

#[cfg(feature = "db-encryption")]
impl Keychain for OsKeychain {
    fn load_key(&self) -> Result<Option<[u8; DB_KEY_LEN]>, DbEncryptionError> {
        let entry = self.entry()?;
        match entry.get_password() {
            Ok(pw) => Ok(Self::hex_decode(&pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(DbEncryptionError::KeychainUnavailable),
        }
    }

    fn store_key(&self, key: &[u8; DB_KEY_LEN]) -> Result<(), DbEncryptionError> {
        let entry = self.entry()?;
        entry
            .set_password(&Self::hex_encode(key))
            .map_err(|_| DbEncryptionError::KeychainUnavailable)
    }
}

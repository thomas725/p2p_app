//! Flutter Rust Bridge API surface.
//!
//! This module defines the functions and types exposed to Dart via FRB.

pub mod location;
pub use location::*;

pub mod notices;
pub use notices::*;

pub mod node;
pub use node::*;

pub mod messaging;
pub use messaging::*;

pub mod shares;
pub use shares::*;

pub mod identity;
pub mod interop;
pub use identity::*;

/// Read the persisted database encryption mode (defaults to identity-derived).
///
/// Web-only: the in-process FRB transport has no DB-encryption setting
/// (`FrbNodeApi` reports it unsupported), so codegen must not scan the
/// keychain types behind it.
///
/// # Errors
/// Returns an error if the config cannot be loaded.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_db_encryption_mode() -> Result<String, String> {
    let db_path = crate::db::get_database_url();
    let config = crate::db_encryption::load_config(&db_path);
    Ok(format!("{:?}", config.mode))
}

/// Persist a new database encryption mode. Takes effect on the next restart
/// (the running connection keeps its current key).
///
/// `passphrase` is required for `Passphrase` mode and ignored otherwise.
/// `os_keychain` availability is platform-dependent; falls back to
/// identity-derived when unavailable.
///
/// Web-only, like [`get_db_encryption_mode`]: no FRB binding is generated.
///
/// # Errors
/// Returns an error if the config cannot be saved or the mode is unknown.
#[flutter_rust_bridge::frb(ignore)]
pub fn set_db_encryption_mode(mode: &str, passphrase: Option<&str>) -> Result<(), String> {
    use crate::db_encryption::{DbEncryptionConfig, DbEncryptionMode, new_passphrase_salt};
    let db_path = crate::db::get_database_url();
    let mode = match mode {
        "identityDerived" | "IdentityDerived" => DbEncryptionMode::IdentityDerived,
        "passphrase" | "Passphrase" => DbEncryptionMode::Passphrase,
        "osKeychain" | "OsKeychain" => DbEncryptionMode::OsKeychain,
        "plainText" | "PlainText" => DbEncryptionMode::PlainText,
        other => return Err(format!("unknown encryption mode: {other}")),
    };
    let salt = if mode == DbEncryptionMode::Passphrase {
        match passphrase {
            Some(p) if !p.is_empty() => new_passphrase_salt().to_vec(),
            _ => return Err("passphrase is required for passphrase mode".to_string()),
        }
    } else {
        Vec::new()
    };
    let config = DbEncryptionConfig { mode, salt };
    crate::db_encryption::save_config(&db_path, &config).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/unit_api.rs"]
mod tests;

//! Nickname management for peers and local identity

use crate::logging::{p2plog_debug, p2plog_info};
use crate::sqlite_connect;
use diesel::{
    ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl as _, SelectableHelper as _,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use crate::generated::schema::peer_name_history;

/// Generate a random two-word nickname (e.g. `"brave-otter"`).
///
/// The result always satisfies [`validate_nickname`], so it is safe to store as
/// a self nickname and to send on the wire in friend requests.
#[must_use]
pub fn generate_self_nickname() -> String {
    for _ in 0..32 {
        let Some(name) = petname::petname(2, "-") else {
            break;
        };
        if validate_nickname(&name) {
            return name;
        }
    }
    "anonymous-peer".to_string()
}

/// Cache of fully formatted display names (`"name (abc)"`) keyed by peer id.
///
/// Resolving a display name opens a fresh `SQLite` connection and runs up to
/// three queries, so the Contacts tab would otherwise pay one round-trip per peer
/// on every full-list sort. The cache is populated lazily on first resolution;
/// any code path that changes a peer's nicknames (the `impl_set_peer_field!`
/// setters) or upserts or creates a peer row
/// ([`crate::peers::save_peer`]) invalidates the affected entry so the display
/// never goes stale.
static DISPLAY_NAME_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn display_cache() -> MutexGuard<'static, HashMap<String, String>> {
    match DISPLAY_NAME_CACHE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Forget a single peer's cached display name after its nicknames changed.
pub(crate) fn invalidate_display_name(peer_id: &str) {
    display_cache().remove(peer_id);
}

/// Forget every cached display name (e.g. when the database URL changes).
pub(crate) fn clear_display_names() {
    display_cache().clear();
}

/// Read this node's own nickname from the database, if one is set.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_self_nickname() -> color_eyre::Result<Option<String>> {
    let conn = &mut sqlite_connect()?;
    let identity = crate::generated::schema::identities::table
        .select(crate::generated::models_queryable::Identity::as_select())
        .first(conn)
        .optional()?;
    Ok(identity.and_then(|i| i.self_nickname))
}

/// Persist this node's own nickname to the database.
///
/// Updates both the per-install identity nickname (`identities.self_nickname`,
/// used for the "me" label in DMs) and — when this install belongs to a user —
/// the announced user-level nickname (`users.self_nickname`, the name contacts
/// resolve for this user's rows), keeping the two-sided-nickname rule coherent.
///
/// # Errors
/// Returns an error if the nickname is invalid or the database update fails.
pub fn set_self_nickname(nickname: &str) -> color_eyre::Result<()> {
    color_eyre::eyre::ensure!(
        validate_nickname(nickname),
        "invalid self nickname: {nickname}"
    );
    let conn = &mut sqlite_connect()?;
    diesel::update(crate::generated::schema::identities::table)
        .set(crate::generated::schema::identities::self_nickname.eq(nickname))
        .execute(conn)?;
    crate::identity::set_my_user_nickname(nickname)?;
    Ok(())
}

/// Return this node's nickname, generating and storing a random one if none exists yet.
///
/// # Errors
/// Returns an error if the database operation fails.
pub fn ensure_self_nickname() -> color_eyre::Result<String> {
    if let Some(nick) = get_self_nickname()? {
        if validate_nickname(&nick) {
            p2plog_debug(format!("[Nickname] loaded self nickname from db: {nick}"));
            return Ok(nick);
        }
        p2plog_info(format!(
            "[Nickname] stored self nickname {nick:?} is invalid; regenerating"
        ));
    }
    let nickname = generate_self_nickname();
    p2plog_debug(format!(
        "[Nickname] generated and stored self nickname: {nickname}"
    ));
    set_self_nickname(&nickname)?;
    Ok(nickname)
}

fn get_peer_field(
    peer_id: &str,
    field: impl FnOnce(crate::generated::models_queryable::Peer) -> Option<String>,
) -> color_eyre::Result<Option<String>> {
    let conn = &mut sqlite_connect()?;
    let peer = crate::generated::schema::peers::table
        .filter(crate::generated::schema::peers::peer_id.eq(peer_id))
        .select(crate::generated::models_queryable::Peer::as_select())
        .first(conn)
        .optional()?;
    Ok(peer.and_then(field))
}

/// Defines a setter that updates one nickname column for a peer, creating
/// the peer row first if it doesn't exist yet. Nicknames are validated with
/// [`validate_nickname`] so invalid state is unrepresentable at the storage
/// layer.
macro_rules! impl_set_peer_field {
    ($func_name:ident, $column:ident, $doc:literal) => {
        #[doc = $doc]
        pub fn $func_name(peer_id: &str, nickname: &str) -> color_eyre::Result<()> {
            color_eyre::eyre::ensure!(validate_nickname(nickname), "invalid nickname: {nickname}");
            let _ = crate::save_peer(peer_id, &[]);
            let conn = &mut sqlite_connect()?;
            diesel::update(
                crate::generated::schema::peers::table
                    .filter(crate::generated::schema::peers::peer_id.eq(peer_id)),
            )
            .set(crate::generated::schema::peers::$column.eq(nickname))
            .execute(conn)?;
            crate::nickname::invalidate_display_name(peer_id);
            Ok(())
        }
    };
}

impl_set_peer_field!(
    set_peer_local_nickname,
    peer_local_nickname,
    "Set the local (user-chosen) nickname for a peer.\n\n# Errors\nReturns an error if the nickname is invalid or the database update fails."
);
impl_set_peer_field!(
    set_peer_received_nickname,
    received_nickname,
    "Set the nickname this peer announced about themselves.\n\n# Errors\nReturns an error if the nickname is invalid or the database update fails."
);
impl_set_peer_field!(
    set_peer_self_nickname_for_peer,
    self_nickname_for_peer,
    "Set the nickname we last sent to this peer for ourselves.\n\n# Errors\nReturns an error if the nickname is invalid or the database update fails."
);

/// Get the local (user-chosen) nickname for a peer, if set.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_peer_local_nickname(peer_id: &str) -> color_eyre::Result<Option<String>> {
    get_peer_field(peer_id, |p| p.peer_local_nickname)
}

/// Get the nickname we last sent to this peer for ourselves, if any.
///
/// Test-only: production reads the column directly when building the nickname
/// maps, so exposing this getter on the crate API would only widen the surface.
///
/// # Errors
/// Returns an error if the database query fails.
#[cfg(test)]
fn get_peer_self_nickname_for_peer(peer_id: &str) -> color_eyre::Result<Option<String>> {
    get_peer_field(peer_id, |p| p.self_nickname_for_peer)
}

/// Get the nickname this peer announced about themselves, if any.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_peer_received_nickname(peer_id: &str) -> color_eyre::Result<Option<String>> {
    get_peer_field(peer_id, |p| p.received_nickname)
}

/// An archived previous nickname for a peer, kept so we retain a timeline of
/// the names we knew them by before the current one. Read only by the in-crate
/// history test; the write path is production and stays public.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PeerNameHistoryEntry {
    /// The nickname value that was superseded.
    name: String,
    /// Origin of the superseded name (currently `received`).
    name_kind: String,
    /// When this entry was archived.
    set_at: chrono::NaiveDateTime,
}

/// Persist a superseded nickname into the `peer_name_history` table.
fn archive_peer_name(peer_id: &str, name: &str, kind: &str) -> color_eyre::Result<()> {
    let conn = &mut sqlite_connect()?;
    let now = chrono::Utc::now().naive_utc();
    diesel::insert_into(peer_name_history::table)
        .values((
            peer_name_history::peer_id.eq(peer_id),
            peer_name_history::name.eq(name),
            peer_name_history::name_kind.eq(kind),
            peer_name_history::set_at.eq(now),
        ))
        .execute(conn)?;
    Ok(())
}

/// Record a nickname received from a remote peer.
///
/// If it differs from the name we had stored, the old one is archived into
/// `peer_name_history` with a timestamp so we keep a record of the names we
/// knew this peer by before. Invalid nicknames are ignored.
///
/// # Errors
/// Returns an error if the database operation fails.
pub fn record_peer_received_name_change(peer_id: &str, new_name: &str) -> color_eyre::Result<()> {
    if !validate_nickname(new_name) {
        return Ok(());
    }
    let current = get_peer_received_nickname(peer_id)?;
    match current {
        Some(old) if old == new_name => Ok(()),
        Some(old) => {
            archive_peer_name(peer_id, &old, "received")?;
            set_peer_received_nickname(peer_id, new_name)
        }
        None => set_peer_received_nickname(peer_id, new_name),
    }
}

/// Read the archived nickname history for a peer (most recent first).
///
/// Test-only: archiving is production behaviour, but nothing outside the
/// in-crate history test needs to read the rows back.
///
/// # Errors
/// Returns an error if the database query fails.
#[cfg(test)]
fn get_peer_name_history(peer_id: &str) -> color_eyre::Result<Vec<PeerNameHistoryEntry>> {
    let conn = &mut sqlite_connect()?;
    let rows = peer_name_history::table
        .filter(peer_name_history::peer_id.eq(peer_id))
        .order(peer_name_history::set_at.desc())
        .select((
            peer_name_history::name,
            peer_name_history::name_kind,
            peer_name_history::set_at,
        ))
        .load::<(String, String, chrono::NaiveDateTime)>(conn)?;
    Ok(rows
        .into_iter()
        .map(|(name, name_kind, set_at)| PeerNameHistoryEntry {
            name,
            name_kind,
            set_at,
        })
        .collect())
}

/// Validate a nickname: alphanumeric and dash only, at most 20 characters.
#[must_use]
pub fn validate_nickname(nick: &str) -> bool {
    !nick.is_empty()
        && nick.chars().count() <= 20
        && nick.chars().all(|c| c.is_alphanumeric() || c == '-')
}

/// Ensure a known peer row has a stable generated petname, assigning and
/// storing one on first use. Unknown peers are not inserted (random public-DHT
/// nodes must not become contacts just because a label was rendered).
fn ensure_generated_nickname(peer_id: &str) -> color_eyre::Result<String> {
    if let Some(existing) = get_peer_field(peer_id, |p| p.generated_nickname)? {
        return Ok(existing);
    }
    let conn = &mut sqlite_connect()?;
    let exists = crate::generated::schema::peers::table
        .filter(crate::generated::schema::peers::peer_id.eq(peer_id))
        .count()
        .get_result::<i64>(conn)?
        > 0;
    if !exists {
        return Ok(crate::fmt::short_peer_id(peer_id));
    }
    let name = generate_self_nickname();
    diesel::update(crate::generated::schema::peers::table)
        .filter(crate::generated::schema::peers::peer_id.eq(peer_id))
        .set(crate::generated::schema::peers::generated_nickname.eq(&name))
        .execute(conn)?;
    p2plog_debug(format!(
        "[Nickname] assigned petname '{name}' for silent peer {peer_id}"
    ));
    Ok(name)
}

/// Where a displayed peer name came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOriginKind {
    /// Nickname set locally by this install.
    LocalNickname,
    /// Nickname announced by the peer.
    ReceivedNickname,
    /// Petname generated locally because no nickname was known.
    GeneratedPetname,
}

/// Canonical label/details for a peer-name origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameOrigin {
    /// Machine-readable origin kind.
    pub kind: NameOriginKind,
    /// Short UI label.
    pub label: &'static str,
    /// Explanatory detail shown by frontends.
    pub detail: &'static str,
}

/// Classify the origin of a peer's displayed name.
///
/// Local nickname wins over a received nickname; a missing name falls back to a
/// generated petname. This is the single source for TUI/Flutter origin text.
#[must_use]
pub const fn name_origin(has_local: bool, has_received: bool) -> NameOrigin {
    if has_local {
        NameOrigin {
            kind: NameOriginKind::LocalNickname,
            label: "Local nickname",
            detail: "You set this nickname for the peer.",
        }
    } else if has_received {
        NameOrigin {
            kind: NameOriginKind::ReceivedNickname,
            label: "Received nickname",
            detail: "Announced by the peer. (Receipt time is not tracked.)",
        }
    } else {
        NameOrigin {
            kind: NameOriginKind::GeneratedPetname,
            label: "Generated petname",
            detail: "No nickname was known, so a petname was assigned locally.",
        }
    }
}

/// Get a human-friendly display name for a peer: their nickname (local
/// preferred over received, then an auto-generated name) followed by a short
/// ID suffix, or just the short ID if nothing is known.
///
/// # Errors
/// Returns an error if any database query fails.
pub fn get_peer_display_name(peer_id: &str) -> color_eyre::Result<String> {
    // Hold the cache lock across resolution. A nickname change invalidates this
    // same cache after writing the DB; if we released the lock between the
    // lookup and the insert, a concurrent setter's invalidation could land in
    // that gap and our stale insert would resurrect the old display name.
    let mut cache = display_cache();
    if let Some(cached) = cache.get(peer_id) {
        return Ok(cached.clone());
    }
    let suffix = crate::fmt::peer_id_suffix(peer_id);
    let display = if let Some(local_nick) = get_peer_local_nickname(peer_id)? {
        format!("{local_nick} ({suffix})")
    } else if let Some(received_nick) = get_peer_received_nickname(peer_id)? {
        format!("{received_nick} ({suffix})")
    } else if let Some(generated) = get_peer_field(peer_id, |p| p.generated_nickname)? {
        format!("{generated} ({suffix})")
    } else {
        // Distinguish "known row, missing petname" from "unknown peer".
        let conn = &mut sqlite_connect()?;
        let exists = crate::generated::schema::peers::table
            .filter(crate::generated::schema::peers::peer_id.eq(peer_id))
            .count()
            .get_result::<i64>(conn)?
            > 0;
        if exists {
            let generated = ensure_generated_nickname(peer_id)?;
            format!("{generated} ({suffix})")
        } else {
            // Random public-DHT node: do not create a contact row and do not
            // cache the short-id fallback, so a later known row can resolve.
            drop(cache);
            return Ok(crate::fmt::short_peer_id(peer_id));
        }
    };
    cache.insert(peer_id.to_string(), display.clone());
    drop(cache);
    Ok(display)
}

/// Resolve a peer's display name, falling back to the short ID (last 8 chars)
/// when the database-backed resolution fails.
#[must_use]
pub fn get_peer_display_name_or_short(peer_id: &str) -> String {
    get_peer_display_name_if_known_or_short(peer_id)
}

/// Resolve a peer's display name only when the peer is already known locally.
///
/// Unlike [`get_peer_display_name`], this never creates a peer row for an
/// unknown peer. For a known peer missing a generated nickname it assigns one,
/// matching the canonical display-name rule while keeping random DHT peers
/// unpersisted.
#[must_use]
pub fn get_peer_display_name_if_known_or_short(peer_id: &str) -> String {
    let mut cache = display_cache();
    if let Some(cached) = cache.get(peer_id) {
        return cached.clone();
    }
    let suffix = crate::fmt::peer_id_suffix(peer_id);
    let display = match get_peer_local_nickname(peer_id) {
        Ok(Some(local_nick)) => Some(format!("{local_nick} ({suffix})")),
        Ok(None) => match get_peer_received_nickname(peer_id) {
            Ok(Some(received_nick)) => Some(format!("{received_nick} ({suffix})")),
            Ok(None) => match get_peer_field(peer_id, |p| p.generated_nickname) {
                Ok(Some(generated)) => Some(format!("{generated} ({suffix})")),
                Ok(None) => known_peer_missing_nickname(peer_id, &suffix),
                Err(_) => None,
            },
            Err(_) => None,
        },
        Err(_) => None,
    };
    if let Some(name) = display {
        cache.insert(peer_id.to_string(), name.clone());
        drop(cache);
        return name;
    }
    drop(cache);
    crate::fmt::short_peer_id(peer_id)
}

fn known_peer_missing_nickname(peer_id: &str, suffix: &str) -> Option<String> {
    let conn = &mut sqlite_connect().ok()?;
    let exists = crate::generated::schema::peers::table
        .filter(crate::generated::schema::peers::peer_id.eq(peer_id))
        .count()
        .get_result::<i64>(conn)
        .ok()?
        > 0;
    if !exists {
        return None;
    }
    let generated = ensure_generated_nickname(peer_id).ok()?;
    Some(format!("{generated} ({suffix})"))
}

#[cfg(test)]
#[path = "../tests/unit/unit_nickname.rs"]
mod tests;

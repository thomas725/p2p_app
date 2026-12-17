//! Group topic, backfill topic and naming helpers.

/// Prefix of every per-group gossipsub topic (`group:<group_id>`).
pub const GROUP_TOPIC_PREFIX: &str = "group:";

/// Build the per-group gossipsub topic string for a `group_id`.
#[must_use]
pub fn group_topic(group_id: &str) -> String {
    format!("{GROUP_TOPIC_PREFIX}{group_id}")
}

/// True if `topic` is a per-group topic.
#[must_use]
pub fn is_group_topic(topic: &str) -> bool {
    topic.starts_with(GROUP_TOPIC_PREFIX)
}

/// Extract the group id from a per-group topic string.
#[must_use]
pub fn group_id_from_topic(topic: &str) -> Option<&str> {
    topic.strip_prefix(GROUP_TOPIC_PREFIX)
}

/// Suffix of every per-group backfill topic (`group:<group_id>:backfill`).
///
/// Backfill requests travel on this topic so members can ask for the gap they
/// missed while offline without polluting the main chat topic with control
/// traffic. Answers re-publish real [`GroupMessage`]s on the main group topic.
pub const GROUP_BACKFILL_TOPIC_SUFFIX: &str = ":backfill";

/// Build the per-group backfill gossipsub topic for a `group_id`.
#[must_use]
pub fn group_backfill_topic(group_id: &str) -> String {
    format!("{GROUP_TOPIC_PREFIX}{group_id}{GROUP_BACKFILL_TOPIC_SUFFIX}")
}

/// True if `topic` is a per-group backfill topic.
///
/// Defined in terms of [`group_id_from_backfill_topic`] so the routing
/// predicate and the id extractor can never drift apart: a topic ending in
/// `:backfill` but without the `group:` prefix is *not* a backfill topic.
#[must_use]
pub fn is_backfill_topic(topic: &str) -> bool {
    group_id_from_backfill_topic(topic).is_some()
}

/// Extract the group id from a backfill topic string.
#[must_use]
pub fn group_id_from_backfill_topic(topic: &str) -> Option<&str> {
    topic
        .strip_prefix(GROUP_TOPIC_PREFIX)
        .and_then(|rest| rest.strip_suffix(GROUP_BACKFILL_TOPIC_SUFFIX))
}

// ── Group identity ─────────────────────────────────────────────────────────

/// Canonical name of a public group: whitespace-trimmed, internal whitespace
/// collapsed, lowercased. Same canonical name == same group everywhere.
///
/// This is a pure formatter; use [`GroupName::new`] when the result must be
/// usable as a group identity.
#[must_use]
pub fn canonical_group_name(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A caller-supplied group name had no canonical content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyGroupName;

impl std::fmt::Display for EmptyGroupName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("group name must not be empty")
    }
}

impl std::error::Error for EmptyGroupName {}

/// A validated, canonical public-group name.
///
/// This is the only input accepted by [`stable_group_id`], so a group whose
/// identity is the hash of an empty string cannot be constructed through the
/// canonical path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupName(pub(super) String);

impl GroupName {
    /// Canonicalize and validate a caller-supplied name.
    ///
    /// # Errors
    /// Returns [`EmptyGroupName`] when `name` contains no non-whitespace text.
    pub fn new(name: &str) -> Result<Self, EmptyGroupName> {
        let canonical = canonical_group_name(name);
        if canonical.is_empty() {
            return Err(EmptyGroupName);
        }
        Ok(Self(canonical))
    }

    /// The canonical spelling used for group ids and topics.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Deterministic 64-bit FNV-1-style hash of a string as a `%016x` hex id.
///
/// Stable across platforms and processes (unlike `std`'s random hashers) and
/// hex-only, so derived ids are safe in a gossipsub topic name. Uses only
/// `wrapping_*` method calls (no operator arithmetic, which the crate's clippy
/// config denies).
#[must_use]
pub(super) fn fnv1a_hex(input: &str) -> String {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash: u64 = FNV_OFFSET_BASIS;
    for byte in input.bytes() {
        hash = hash.wrapping_mul(FNV_PRIME);
        hash = hash.wrapping_add(u64::from(byte));
    }
    format!("{hash:016x}")
}

/// Deterministic 64-bit FNV-1-style hash of a validated canonical name.
///
/// Stable across platforms and processes (unlike `std`'s random hashers) and
/// hex-only, so the derived `group_id` is safe in a gossipsub topic name. Taking
/// [`GroupName`] means an empty name can never produce a group identity.
#[must_use]
pub fn stable_group_id(name: &GroupName) -> String {
    fnv1a_hex(name.as_str())
}

// ── Group CRUD ─────────────────────────────────────────────────────────────

// @generated automatically by Diesel CLI.

#![allow(missing_docs)]

diesel::table! {
    blocked_peers (peer_id) {
        peer_id -> Text,
        blocked_at -> Timestamp,
    }
}

diesel::table! {
    identities (id) {
        id -> Integer,
        created_at -> Timestamp,
        key -> Binary,
        last_tcp_port -> Nullable<Integer>,
        last_quic_port -> Nullable<Integer>,
        self_nickname -> Nullable<Text>,
        account_key -> Nullable<Binary>,
    }
}

diesel::table! {
    message_receipts (id) {
        id -> Integer,
        msg_id -> Text,
        peer_id -> Text,
        kind -> Integer,
        confirmed_at -> Double,
        created_at -> Timestamp,
    }
}

// Hand-maintained: per-message reactions (US-008). Keyed by the wire `msg_id`
// so broadcasts, DMs and group messages share one table; `(msg_id, peer_id,
// emoji)` is unique so toggles and replays are idempotent.
diesel::table! {
    message_reactions (id) {
        id -> Integer,
        msg_id -> Text,
        peer_id -> Text,
        emoji -> Text,
        created_at -> Timestamp,
    }
}

diesel::table! {
    messages (id) {
        id -> Integer,
        created_at -> Timestamp,
        content -> Text,
        peer_id -> Nullable<Text>,
        topic -> Text,
        sent -> Integer,
        is_direct -> Integer,
        target_peer -> Nullable<Text>,
        msg_id -> Nullable<Text>,
        reply_to_json -> Nullable<Text>,
        sent_at -> Nullable<Double>,
        sender_nickname -> Nullable<Text>,
        attachment_json -> Nullable<Text>,
        encrypted -> Integer,
        deleted_at -> Nullable<Double>,
        edited_at -> Nullable<Double>,
    }
}

diesel::table! {
    peer_sessions (id) {
        id -> Integer,
        concurrent_peers -> Integer,
        recorded_at -> Timestamp,
    }
}

diesel::table! {
    peers (id) {
        id -> Integer,
        created_at -> Timestamp,
        peer_id -> Text,
        addresses -> Text,
        first_seen -> Timestamp,
        last_seen -> Timestamp,
        peer_local_nickname -> Nullable<Text>,
        self_nickname_for_peer -> Nullable<Text>,
        received_nickname -> Nullable<Text>,
        generated_nickname -> Nullable<Text>,
    }
}

// Hand-maintained (not produced by Diesel CLI): keeps a timestamped record of
// every name a peer has used. Lives here so that `flutter_rust_bridge` can
// ignore this whole module (its `table!` macros expand to unit structs that
// the FRB parser rejects).
diesel::table! {
    peer_name_history (id) {
        id -> Integer,
        peer_id -> Text,
        name -> Text,
        name_kind -> Text,
        set_at -> Timestamp,
    }
}

// Hand-maintained: records, per broadcast *we* sent, which peers we transmitted
// it to and (once they acknowledge) when they confirmed receipt. Drives the
// "Broadcast" (broadcasts sent-to-peer) counter in both frontends' peer tables,
// replacing the dormant `peers.broadcasts_sent` aggregate. Lives here (not the
// migrations-only model) so diesel can query it and FRB ignores this module.
diesel::table! {
    broadcast_recipients (id) {
        id -> Integer,
        msg_id -> Text,
        peer_id -> Text,
        sent_at -> Double,
        confirmed_at -> Nullable<Double>,
    }
}

// Hand-maintained: group-chat tables (`groups`, `group_members`,
// `group_messages`) for public/private group chats transported over per-group
// gossipsub topics. `group_id` is a stable hash of the canonical group name
// (public groups identify by name); `is_private` reserves the private-group
// switch. Lives here so diesel can query it and FRB ignores this module.
diesel::table! {
    groups (id) {
        id -> Integer,
        group_id -> Text,
        display_name -> Text,
        is_private -> Integer,
        created_at -> Timestamp,
    }
}

diesel::table! {
    group_members (id) {
        id -> Integer,
        group_id -> Text,
        peer_id -> Text,
        created_at -> Timestamp,
    }
}

diesel::table! {
    group_messages (id) {
        id -> Integer,
        created_at -> Timestamp,
        group_id -> Text,
        content -> Text,
        peer_id -> Nullable<Text>,
        sent -> Integer,
        msg_id -> Nullable<Text>,
        reply_to_json -> Nullable<Text>,
        sent_at -> Nullable<Double>,
        sender_nickname -> Nullable<Text>,
        attachment_json -> Nullable<Text>,
        deleted_at -> Nullable<Double>,
        edited_at -> Nullable<Double>,
    }
}

// Hand-maintained (not produced by Diesel CLI): identity lane lanes ("Identity
// and contacts" backlog §11; design doc 2026-09-21). `identities` stays the
// per-install libp2p keypair; these three tables lift the app layer *above* it:
//
//   users             stable account (root of trust). `account_pubkey` is the
//                     BLOB account key that signs every device-binding claim.
//                     `self_username`/`self_nickname` are the display lane.
//   device_bindings   signed device→user claims. A row only exists after the
//                     claim's signature verifies against *that user's* account
//                     pubkey (hostile-device invariant — a device can never
//                     mint a binding into a foreign user's device-set).
//   contacts          user→user adjacency (contact list; device-agnostic,
//                     unlike `peers` which is install/device-scoped).
// lives here so diesel can query it and FRB ignores this module.
diesel::table! {
    users (user_id) {
        user_id -> Text,
        account_pubkey -> Binary,
        created_at -> Timestamp,
        self_username -> Nullable<Text>,
        self_nickname -> Nullable<Text>,
    }
}

diesel::table! {
    device_bindings (claim_id) {
        claim_id -> Text,
        user_id -> Text,
        peer_id -> Text,
        device_pubkey -> Binary,
        claim -> Binary,
        bound_at -> Timestamp,
        revoked_at -> Nullable<Timestamp>,
    }
}

diesel::table! {
    contacts (owner_user_id, contact_user_id) {
        owner_user_id -> Text,
        contact_user_id -> Text,
        nickname_override -> Nullable<Text>,
        added_at -> Timestamp,
        last_seen -> Nullable<Timestamp>,
    }
}

// Hand-maintained: content-addressed attachment store (files lane §12). The
// bytes live on disk under `files_dir()` keyed by `file_id` = SHA-256 hex of
// the content; this table records delivery-facing metadata plus the absolute
// stored path so `serve_file_*` and the frontends' open/save affordances have
// one lookup. Lives here so diesel can query it and FRB ignores this module.
diesel::table! {
    files (file_id) {
        file_id -> Text,
        name -> Text,
        size -> BigInt,
        mime -> Nullable<Text>,
        direction -> Integer,
        path -> Text,
        created_at -> Timestamp,
    }
}

// Hand-maintained: persisted network configuration (US-050 follow-up 1), the
// settings surface for the `P2P_BOOTSTRAP` / `P2P_RELAY` env vars. Each row is
// one multiaddr of one kind (`bootstrap` = dialed at node start so the node can
// join the DHT, `relay` = circuit-relay reservation target, needs
// `/p2p/<relay-id>`). The unique index on (kind, multiaddr) makes a repeated
// add a no-op. Lives here so diesel can query it and FRB ignores this module.
diesel::table! {
    network_peers (id) {
        id -> Integer,
        kind -> Text,
        multiaddr -> Text,
        created_at -> Timestamp,
    }
}

// Hand-maintained: persisted app settings (US-051). A generic key/value table
// so future Settings toggles reuse the same storage; `src/settings.rs` owns the
// typed accessors and is the only place that parses values.
diesel::table! {
    app_settings (key) {
        key -> Text,
        value -> Text,
    }
}

// Hand-maintained: store-and-forward DM outbox. Each row holds one sealed
// `DirectMessage` (JSON) waiting for an offline recipient. The plaintext fields
// of a sealed message are empty, so this table never stores a readable body.
// `expires_at` bounds retention; the unique (recipient, msg_id) index makes a
// resend/replay a no-op.
diesel::table! {
    dm_outbox (id) {
        id -> Integer,
        recipient_peer_id -> Text,
        msg_id -> Text,
        envelope_json -> Text,
        created_at -> Timestamp,
        expires_at -> Timestamp,
        attempts -> Integer,
    }
}

// Hand-maintained: file shares / folder sync (share lane). `shares` holds one
// row per owned or accepted share, `share_grants` the per-user ACL, and
// `share_entries` the current snapshot (also the GC reference set for blobs).
diesel::table! {
    shares (share_id) {
        share_id -> Text,
        owner_user_id -> Text,
        name -> Text,
        kind -> Integer,
        public_write -> Integer,
        local_root -> Nullable<Text>,
        revision -> BigInt,
        manifest_json -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    dht_routing_cache (peer_id) {
        peer_id -> Text,
        addresses_json -> Text,
        last_seen -> Timestamp,
        last_success -> Nullable<Timestamp>,
        source -> Text,
    }
}

diesel::table! {
    external_contacts (id) {
        id -> Integer,
        transport -> Text,
        external_id -> Text,
        display -> Text,
        created_at -> Text,
    }
}

diesel::table! {
    external_messages (id) {
        id -> Integer,
        transport -> Text,
        external_id -> Text,
        direction -> Text,
        body -> Text,
        sent_at -> Nullable<Text>,
        created_at -> Text,
    }
}

diesel::table! {
    tox_savedata (id) {
        id -> Integer,
        savedata -> Binary,
        updated_at -> Text,
    }
}

diesel::table! {
    tox_pending_msgv3 (msg_id_hex) {
        msg_id_hex -> Text,
        friend_number -> Integer,
        body -> Text,
        created_at -> Text,
        last_sent_at -> Nullable<Text>,
        attempts -> Integer,
    }
}

diesel::table! {
    share_grants (id) {
        id -> Integer,
        share_id -> Text,
        user_id -> Text,
        mode -> Integer,
        created_at -> Timestamp,
    }
}

diesel::table! {
    share_entries (id) {
        id -> Integer,
        share_id -> Text,
        path -> Text,
        file_id -> Text,
        size -> BigInt,
        mime -> Nullable<Text>,
    }
}

diesel::allow_tables_to_appear_in_same_query!(
    app_settings,
    blocked_peers,
    broadcast_recipients,
    contacts,
    dm_outbox,
    device_bindings,
    external_contacts,
    external_messages,
    files,
    group_members,
    group_messages,
    groups,
    identities,
    message_reactions,
    message_receipts,
    messages,
    network_peers,
    peer_name_history,
    peer_sessions,
    peers,
    share_entries,
    share_grants,
    shares,
    dht_routing_cache,
    tox_pending_msgv3,
    tox_savedata,
    users,
);

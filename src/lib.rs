//! # `p2p_app`
//!
//! Decentralized peer-to-peer chat on libp2p with a TUI frontend (and a Flutter
//! mobile app via the `mobile` feature).
//!
//! ## Architecture
//!
//! ```text
//! ┌──────────────────────────────────────────────────────┐
//! │  frontends (bin/:)  p2p_chat (CLI)  p2p_chat_tui     │
//! └────────────────────────┬─────────────────────────────┘
//!                          │ uses
//! ┌────────────────────────▼─────────────────────────────┐
//! │  p2p_app library                                     │
//! │  ┌──────────┬──────────┬──────────┬───────────────┐  │
//! │  │ behavior │  swarm   │ messages │  db / peers   │  │
//! │  │ network  │  handler │ nickname │  types / fmt  │  │
//! │  └──────────┴──────────┴──────────┴───────────────┘  │
//! │  ┌──────────────────────────────────────────┐        │
//! │  │  tui_render / tui_render_state / tui_tabs │        │
//! │  │  tui_helpers                             │        │
//! │  └──────────────────────────────────────────┘        │
//! └──────────────────────────────────────────────────────┘
//! ```
//!
//! ## Feature flags
//!
//! | Feature | Description |
//! |---------|-------------|
//! | `tui` | ratatui TUI (default) |
//! | `mdns` | mDNS peer discovery (default) |
//! | `tracing` | structured logging (default) |
//! | `quic` | QUIC transport (default) |
//! | `mobile` | Flutter/Rust bridge (not in default) |
//! //!
//! ## Core modules
//!
//! - [`behavior`] - libp2p `NetworkBehaviour`, message protocols
//! - [`swarm_handler`] - event loop, translates libp2p events to `SwarmEvent`
//! - [`types`] - application-level event/command enums
//! - [`network`] - adaptive network size classification
//! - [`messages`] - message persistence and retrieval
//! - [`db`] - `SQLite` connection, identity, migrations
//! - [`peers`] - peer and session tracking
//! - [`blocklist`] - peer blocklist / mute (swarm-boundary filtering)
//! - [`nickname`] - nickname management
//! - [`fmt`] - formatting utilities
//! - [`sort`] - the canonical five-column comparator for both frontends
//! - [`reply`] - immutable reply/quote snapshots (US-006)
//! - [`shares`] - versioned file/folder shares, grants and ACLs
//! - [`logging`] - tracing-based logging with TUI callback

#[cfg(feature = "mobile")]
pub mod api;
// `NetworkBehaviour` generates an undocumented `AppBehaviourEvent` enum whose
// variants mirror AppBehaviour's fields; rustdoc's missing-docs warning
// originates in the derive, not in a hand-written item.
#[allow(missing_docs)]
pub mod behavior;
pub mod blocklist;
pub mod call_media;
pub mod calls;
#[cfg(feature = "tui")]
pub mod clipboard;
pub mod connected;
pub mod contacts;
pub mod db;
pub mod db_encryption;
pub mod dht_routing_cache;
pub mod direct_invite;
pub mod dm_outbox;
pub mod e2e;
pub mod export;
pub mod file_transfer;
pub mod files;
pub mod fmt;
pub mod friend_request;
pub mod groups;
pub mod identity;
pub mod interop;
pub mod location;
pub mod logging;
pub mod messages;
#[cfg(feature = "mobile")]
pub mod mobile_api;
#[cfg(feature = "mobile")]
pub mod mobile_node;
pub mod net_diag;
pub mod network;
pub mod network_config;
pub mod nickname;
pub mod notifications;
pub mod peer_lookup;
pub mod peers;
#[cfg(feature = "upnp")]
pub mod port_mapping_fallback;
pub mod reactions;
#[cfg(feature = "relay")]
pub mod relay;
pub mod reply;
pub mod settings;
pub mod shares;
mod shares_json;
pub mod sort;
pub mod swarm_handler;
pub mod theme;
pub mod transcript;
pub mod tui_tabs;
pub mod types;
#[cfg(feature = "web")]
pub mod web;

/// Diesel schema/models for local SQLite storage.
///
/// Its `table!` macros expand to unit structs that `flutter_rust_bridge`
/// cannot parse, so FRB skips this module during codegen.
/// flutter_rust_bridge:ignore
pub mod generated;

// Excluded under `cfg(test)`: `cargo test --lib` links both the cdylib and
// rlib copies of this crate, and the boilerplate's #[no_mangle] dispatchers
// duplicate across the two. Test binaries never call the Dart FFI entry
// points, so dropping the module there is lossless.
#[cfg(all(feature = "mobile", not(test)))]
mod frb_generated;
#[cfg(feature = "tui")]
pub mod tui_helpers;
#[cfg(feature = "tui")]
pub mod tui_render;
#[cfg(feature = "tui")]
pub mod tui_render_state; /* AUTO INJECTED BY flutter_rust_bridge. This line may not be accurate, and you can change it according to your needs. */

pub use behavior::{
    AppBehaviour, BroadcastMessage, CALL_MEDIA_PROTOCOL_NAME, CALL_PROTOCOL_NAME, CHAT_TOPIC,
    CallSignal, CallSignalAck, CallSignalKind, ChatCodec, DM_PROTOCOL_NAME, DirectMessage,
    FILE_TRANSFER_PROTOCOL_NAME, FileTransfer, FileTransferCodec, FileTransferResponse,
    GroupBackfillRequest, GroupMessage, build_behaviour, build_swarm,
};
pub use calls::{CallSession, CallState};
#[cfg(test)]
pub use db::reset_db_url;
pub use db::{
    get_database_url, get_libp2p_identity, get_local_peer_id, init_database, release_db_lock,
    sqlite_connect,
};
pub use e2e::{
    ENVELOPE_VERSION, EncryptedDm, HKDF_INFO, SealedDmBody, TUI_ENCRYPTED_MARKER, can_encrypt_to,
    open_incoming,
};
pub use files::{GC_GRACE, GcStats, MessageAttachment, file_path, gc, store_outgoing_file};
pub use fmt::{
    current_timestamp, format_latency, format_now, format_peer_datetime, format_system_time,
    gen_msg_id, now_timestamp, parse_last_seen_ms, peer_display_name, short_peer_id,
};
pub use logging::{
    clear_tui_logs, disable_console_logging, get_tui_logs, init_logging, p2plog_debug,
    p2plog_error, p2plog_info, push_log, register_log_callback, request_tui_redraw,
    set_tui_redraw_hook, strip_ansi_codes,
};
pub use messages::{
    MessageMeta, get_all_peer_stats, load_direct_messages, load_messages, load_receipts,
    mark_message_sent, save_message, save_message_with_meta, save_receipt,
};
#[cfg(feature = "mobile")]
pub use mobile_api::{
    MobileInitStatus, MobilePeerStatus, format_time_hhmm, get_mobile_peer_status,
    init_mobile_database,
};
pub use network::{NetworkSize, get_network_size};
pub use nickname::{
    ensure_self_nickname, get_peer_display_name, get_peer_display_name_or_short,
    get_peer_local_nickname, get_peer_received_nickname, get_self_nickname,
    record_peer_received_name_change, set_peer_local_nickname, set_peer_received_nickname,
    set_peer_self_nickname_for_peer, set_self_nickname,
};
pub use peers::{
    get_average_peer_count, load_known_peers, load_listen_ports, load_peers, save_listen_ports,
    save_peer,
};
pub use reply::ReplyRef;
pub use swarm_handler::{build_broadcast_message, gossipsub_author, spawn_swarm_handler};
#[cfg(feature = "tui")]
pub use tui_helpers::{
    PAGE_SIZE, WHEEL_SCROLL_LINES, disable_auto_scroll_to_max, handle_scroll_key_for_section,
    key_code_to_scroll_action, relabel_dm_transcript, scroll_down_lines, scroll_up_lines,
    sort_peers_by_last_seen, upsert_peer_last_seen,
};
#[cfg(feature = "tui")]
pub use tui_render::{render_chat_content, render_frame, render_tabs};
#[cfg(feature = "tui")]
pub use tui_render_state::{
    TuiRenderState, broadcast_receipt_prefix, calc_visible_list_items, calc_visible_strings,
    count_lines, dm_receipt_prefix, dm_seen_suffix, get_tab_content, list_item_lines,
    max_list_scroll_offset, reveal_list_item_offset, row_to_visible_index,
};
#[cfg(feature = "tui")]
pub use tui_tabs::{DmTab, DynamicTabs, TabContent};
pub use types::{
    AutoScrollFlags, DeviceId, DisplayMessage, GroupMessageEvent, InputMode, MessageEvent,
    PeerRecord,
    StringMap, StringSet, SwarmCommand, SwarmEvent, usize_limit_to_i64,
};

use diesel_migrations::{EmbeddedMigrations, embed_migrations};

/// Embedded `SQLite` migrations.
pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

#[cfg(test)]
#[path = "../tests/unit/unit_lib.rs"]
mod tests;

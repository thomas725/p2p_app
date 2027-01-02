//! Settings-tab actions split out of `input_processor`: the single-key
//! toggles, network-peer add/remove flow, public-DHT address list and theme /
//! notification switches. Persistence still goes through the canonical
//! `p2p_app` setters; this is a file boundary only.
use super::state::AppState;

use super::nickname_actions::handle_nickname_key;
use p2p_app::p2plog_debug;

/// Settings-tab single-key shortcuts: `n` edits this install's nickname,
/// `d` begins a peer dial, `b`/`r` open the network-peer add prompt for a
/// bootstrap/relay multiaddr, `x` removes the highlighted entry, `l` toggles
/// LAN-only mode, `p` toggles public discovery, `a` publishes any address, and
/// `e` edits the explicit IP allow-list. Other chars fall through to the input
/// box.
pub(super) fn handle_settings_shortcut(c: char, s: &mut super::state::AppState) {
    match c {
        'n' => handle_nickname_key(s, &p2p_app::tui_tabs::TabContent::Settings),
        'm' | 'l' | 'p' => cycle_dht_mode(s),
        'a' => use_any_public_dht_addresses(s),
        'e' => s.begin_editing_public_dht_addresses(),
        't' => toggle_theme_dark(s),
        'c' => cycle_theme_accent(s),
        's' => toggle_notification_sound(s),
        'o' => toggle_notification_desktop(s),
        // Read receipts (Settings `v`): the opt-in privacy toggle. Rust owns
        // the policy — `mark_dm_seen` refuses to queue while this is off.
        'v' => toggle_read_receipts(s),
        'E' => {
            s.toggle_db_encryption_mode();
            p2plog_debug("Toggled DB encryption mode".to_string());
        }
        'd' if !s.is_dialing_peer() => {
            s.begin_dial_peer();
            p2plog_debug("Started peer dial".to_string());
        }
        'b' => {
            s.begin_add_network_peer(p2p_app::network_config::NetworkPeerKind::Bootstrap);
            p2plog_debug("Started bootstrap multiaddr entry".to_string());
        }
        'r' => {
            s.begin_add_network_peer(p2p_app::network_config::NetworkPeerKind::Relay);
            p2plog_debug("Started relay multiaddr entry".to_string());
        }
        'x' => remove_selected_network_peer(s),
        _ => {}
    }
}

/// Submit the Settings add-network-peer prompt: validate + persist via the
/// canonical [`p2p_app::network_config::add_network_peer`] path, then reload
/// the list. Validation failures surface in a popup (same as nickname errors).
pub(super) fn handle_add_network_peer_submission(s: &mut super::state::AppState) {
    let kind = s.network_peer_kind;
    let address = s.chat_input.lines().join("\n").trim().to_string();
    let Some(kind) = kind else {
        return;
    };
    if address.is_empty() {
        s.cancel_add_network_peer();
        return;
    }
    match p2p_app::network_config::add_network_peer(kind.as_str(), &address) {
        Ok(peer) => {
            // Only a successful submit closes the prompt. A rejected address
            // keeps the text so the next correction key can edit it, matching
            // the nickname and group-name prompts.
            s.cancel_add_network_peer();
            p2plog_debug(format!(
                "Saved {} network peer: {}",
                peer.kind, peer.multiaddr
            ));
            s.reload_network_peers();
            s.network_peer_selection = s
                .network_peers
                .iter()
                .position(|row| row.id == peer.id)
                .unwrap_or(s.network_peer_selection);
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::network_peer_not_saved_notice(&error));
        }
    }
}

/// Cycle DHT/discovery mode (`off` -> `public` -> `private`) and apply it live.
fn cycle_dht_mode(s: &mut super::state::AppState) {
    let next = p2p_app::settings::dht_mode().next();
    match p2p_app::api::set_dht_mode(next.as_str()) {
        Ok(()) => p2plog_debug(format!("DHT mode set to {}", next.as_str())),
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_dht_mode_not_saved_notice(&error));
        }
    }
}

/// Restore "any available" address publication (Settings `a`).
fn use_any_public_dht_addresses(s: &mut super::state::AppState) {
    match p2p_app::settings::set_public_dht_addresses(Vec::new()) {
        Ok(()) => p2plog_debug("Public DHT addresses set to any available".to_string()),
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_dht_addresses_not_saved_notice(
                &error,
            ));
        }
    }
}

/// Commit the Settings IP allow-list prompt. Rust validates and canonicalises
/// the entries; an empty line restores "any available".
pub(super) fn submit_public_dht_addresses(s: &mut super::state::AppState) {
    let text = s.chat_input.lines().join("\n");
    let addresses: Vec<String> = text
        .split([',', ' ', '\n', '\t'])
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect();
    match p2p_app::settings::set_public_dht_addresses(addresses.clone()) {
        Ok(()) => {
            s.cancel_public_dht_addresses();
            p2plog_debug(format!("Public DHT addresses saved: {addresses:?}"));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_dht_addresses_not_saved_notice(
                &error,
            ));
        }
    }
}

/// Toggle the notification sound channel (Settings `s`). Persist via the
/// canonical notification accessor so TUI and Flutter share one setting.
fn toggle_notification_sound(s: &mut super::state::AppState) {
    let next = !p2p_app::settings::notification_sound();
    match p2p_app::notifications::set_settings(next, p2p_app::settings::notification_desktop()) {
        Ok(()) => p2plog_debug(format!("Notification sound set to {next}")),
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_notification_not_saved_notice(&error));
        }
    }
}

/// Toggle the read-receipts privacy switch (Settings `v`). Same persistence
/// path as the Flutter Settings toggle; applies immediately.
fn toggle_read_receipts(s: &mut super::state::AppState) {
    let next = !p2p_app::settings::read_receipts_enabled();
    match p2p_app::api::set_read_receipts(next) {
        Ok(()) => p2plog_debug(format!("Read receipts set to {next}")),
        Err(error) => {
            s.popup = Some(format!("Read-receipts setting not saved: {error}"));
        }
    }
}

/// Toggle the desktop-notification channel (Settings `o`). Same persistence
/// path as [`toggle_notification_sound`].
fn toggle_notification_desktop(s: &mut super::state::AppState) {
    let next = !p2p_app::settings::notification_desktop();
    match p2p_app::notifications::set_settings(p2p_app::settings::notification_sound(), next) {
        Ok(()) => p2plog_debug(format!("Desktop notifications set to {next}")),
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_notification_not_saved_notice(&error));
        }
    }
}

/// Toggle dark/light (Settings `t`). Persist via the canonical theme accessor
/// and update the in-memory palette immediately so the next frame reflects it.
fn toggle_theme_dark(s: &mut super::state::AppState) {
    let next = !s.palette.dark;
    match p2p_app::theme::set(next, s.palette.accent.as_str()) {
        Ok(()) => {
            s.palette.dark = next;
            p2plog_debug(format!("Theme set to dark={next}"));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_theme_not_saved_notice(&error));
        }
    }
}

/// Cycle the accent colour (Settings `c`), same persistence + immediate update
/// as [`toggle_theme_dark`].
fn cycle_theme_accent(s: &mut super::state::AppState) {
    let next = s.palette.accent.next();
    match p2p_app::theme::set(s.palette.dark, next.as_str()) {
        Ok(()) => {
            s.palette.accent = next;
            p2plog_debug(format!("Accent set to {}", next.as_str()));
        }
        Err(error) => {
            s.popup = Some(p2p_app::fmt::settings_theme_not_saved_notice(&error));
        }
    }
}

/// Remove the highlighted persisted network peer (Settings `x`).
pub(super) fn remove_selected_network_peer(s: &mut super::state::AppState) {
    let Some(peer) = s.network_peers.get(s.network_peer_selection).cloned() else {
        return;
    };
    match p2p_app::network_config::remove_network_peer(peer.id) {
        Ok(true) => {
            p2plog_debug(format!(
                "Removed {} network peer: {}",
                peer.kind, peer.multiaddr
            ));
            s.reload_network_peers();
        }
        Ok(false) => {}
        Err(error) => {
            s.popup = Some(p2p_app::fmt::network_peer_not_removed_notice(
                &error.to_string(),
            ));
        }
    }
}

pub(in crate::tui) fn handle_settings_row_click(
    state: &mut AppState,
    mouse_row: u16,
    mouse_column: u16,
) -> bool {
    let render_state = super::render_loop::app_state_to_render_state(state);
    let Some(peer_id) = p2p_app::tui_render::settings_click_device_target(
        &render_state,
        u16::try_from(state.terminal_width).unwrap_or(u16::MAX),
        mouse_row,
        mouse_column,
    ) else {
        return false;
    };

    let idx = state.dynamic_tabs.add_peer_info_tab(peer_id.clone());
    state.switch_to_tab(idx);
    p2p_app::p2plog_debug(format!("Opened Peer Info from Info tab: {peer_id}"));
    true
}

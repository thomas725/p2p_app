use super::state::CHANNEL_CAPACITY;
use super::state::FRAME_TIME_MS;
use crossterm::event::{Event, KeyEvent, MouseEvent, poll, read};
use p2p_app::generated::models_queryable::{MessageReceipt, Peer};
use p2p_app::p2plog_debug;
use p2p_app::peers::KnownPeer;
use p2p_app::set_tui_redraw_hook;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::sync::mpsc;

/// Pure: extract nickname maps from DB peers
// Type aliases for organized receipt data
type BroadcastReceipts = HashMap<String, HashMap<String, f64>>;
type DmReceipts = HashMap<String, (String, f64)>;

/// Terminal input event consumed by the command processor.
#[derive(Debug)]
pub enum InputEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
}

pub(super) const fn crossterm_event_to_input_event(event: &Event) -> Option<InputEvent> {
    match event {
        Event::Key(key) => Some(InputEvent::Key(*key)),
        Event::Mouse(mouse) => Some(InputEvent::Mouse(*mouse)),
        _ => None,
    }
}

/// Polls terminal events and forwards them to the command processor.
pub(super) fn spawn_input_handler(
    input_tx: mpsc::Sender<InputEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            if poll(Duration::ZERO).ok() == Some(true)
                && let Ok(event) = read()
                && let Some(input) = crossterm_event_to_input_event(&event)
            {
                let _ = input_tx.send(input).await;
            } else {
                tokio::time::sleep(Duration::from_millis(FRAME_TIME_MS)).await;
            }
        }
    })
}

fn extract_nickname_maps(
    peers: &[Peer],
) -> (
    HashMap<String, String>,
    HashMap<String, String>,
    HashMap<String, String>,
) {
    let mut local = HashMap::new();
    let mut received = HashMap::new();
    let mut self_for_peer = HashMap::new();
    for p in peers {
        if let Some(n) = p.peer_local_nickname.clone() {
            local.insert(p.peer_id.clone(), n);
        }
        if let Some(n) = p.received_nickname.clone() {
            received.insert(p.peer_id.clone(), n);
        }
        if let Some(n) = p.self_nickname_for_peer.clone() {
            self_for_peer.insert(p.peer_id.clone(), n);
        }
    }
    (local, received, self_for_peer)
}

/// Pure: deduplicate peers and format timestamps
fn deduplicate_peers(peers: &[KnownPeer]) -> VecDeque<p2p_app::PeerRecord> {
    let mut result = VecDeque::new();
    let mut seen_ids = HashSet::new();
    for peer in peers {
        if !seen_ids.insert(peer.peer_id.clone()) {
            continue;
        }
        let last_seen = p2p_app::format_peer_datetime(peer.last_seen);
        let first_seen = p2p_app::format_peer_datetime(peer.first_seen);
        result.push_back(p2p_app::PeerRecord {
            peer_id: peer.peer_id.clone(),
            first_seen,
            last_seen,
        });
    }
    result
}

/// Pure: organize flat receipt list into broadcast, DM and seen (kind-2) sets
fn organize_receipts(
    receipts: &[MessageReceipt],
) -> (
    BroadcastReceipts,
    DmReceipts,
    std::collections::HashSet<String>,
) {
    let mut broadcast: HashMap<String, HashMap<String, f64>> = HashMap::new();
    let mut dm: HashMap<String, (String, f64)> = HashMap::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for r in receipts {
        let msg_id = r.msg_id.clone();
        let peer_id = r.peer_id.clone();
        let confirmed_at = r.confirmed_at;
        if r.kind == 0 {
            broadcast
                .entry(msg_id)
                .or_default()
                .insert(peer_id, confirmed_at);
        } else {
            if r.kind == p2p_app::messages::RECEIPT_KIND_SEEN
                || r.kind == p2p_app::messages::RECEIPT_KIND_SEEN_GROUP
            {
                seen.insert(msg_id.clone());
            }
            dm.insert(msg_id, (peer_id, confirmed_at));
        }
    }
    (broadcast, dm, seen)
}

/// Runs the TUI task architecture.
///
/// Orchestrates the TUI tasks:
/// - **Input handler**: polls terminal input and sends `InputEvent`s
/// - **Command processor**: handles input/swarm events and mutates `AppState`
/// - **Render loop**: renders `AppState` when a `RenderEvent` is requested
///
/// The swarm handler runs inside `mobile_node`; this function forwards its
/// events into the command processor. Tasks communicate via bounded MPSC
/// channels and share `Arc<Mutex<AppState>>`.
/// Signal to trigger a render (instead of busy-polling)
#[derive(Debug, Clone, Copy)]
pub struct RenderEvent;
/// Bring up the raw-mode terminal and push the minimal keyboard-enhancement
/// flag.
///
/// Only `DISAMBIGUATE_ESCAPE_CODES` is needed to tell Ctrl+I apart from bare
/// Tab (Ctrl+letter is then reported as its true key code plus CONTROL) — the
/// `REPORT_ALL_KEYS` flag is deliberately NOT pushed: it makes the terminal
/// report every key (letters, shift presses) as CSI-u events, which is
/// unnecessary and leaves the shell deluged in CSI-u garbage if the keyboard
/// encoding is ever left active on exit. The push is sent AFTER raw mode is
/// enabled (some terminals only apply kitty encoding to keys read once raw mode
/// is active). The returned flag is the synchronous kitty-capability probe,
/// read BEFORE the input-handler task starts reading the tty so there is no
/// race (`WezTerm` reports supported; Konsole collapses Ctrl+I to 0x09). It
/// selects which peer-info shortcut is active on a Direct tab: Ctrl+I (kitty)
/// vs Ctrl+P (non-kitty).
fn setup_terminal() -> color_eyre::Result<(Terminal<CrosstermBackend<std::io::Stdout>>, bool)> {
    use ratatui::crossterm::{
        event::PushKeyboardEnhancementFlags,
        execute,
        terminal::{EnterAlternateScreen, enable_raw_mode},
    };

    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    enable_raw_mode()?;
    execute!(
        stdout,
        PushKeyboardEnhancementFlags(
            crossterm::event::KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        ),
        crossterm::event::EnableMouseCapture,
    )?;

    let keyboard_enhanced = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    p2plog_debug(format!(
        "Keyboard enhancement (kitty) protocol: {} — Ctrl+I {} be distinct from Tab",
        if keyboard_enhanced {
            "supported"
        } else {
            "NOT supported"
        },
        if keyboard_enhanced {
            "will"
        } else {
            "will NOT"
        }
    ));

    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok((terminal, keyboard_enhanced))
}

/// Load the full initial application state from the database (nickname maps,
/// message history, known peers, receipts, groups) and set the fixed runtime
/// fields. Returns the state, the DB URL/label shown in the status bar, and the
/// group list (reused for re-subscription on startup).
fn initialize_state(
    topic_str: &str,
    own_nickname: String,
    keyboard_enhanced: bool,
) -> (
    super::state::AppState,
    String,
    Vec<p2p_app::groups::GroupSummary>,
) {
    let db_info = p2p_app::get_database_url();
    p2plog_debug(format!("Database: {db_info}"));
    p2plog_debug(format!("Loading data for topic: {topic_str}"));

    let (local_nicknames, received_nicknames, self_nicknames_for_peers) = p2p_app::load_peers()
        .map_or_else(
            |_| (HashMap::new(), HashMap::new(), HashMap::new()),
            |db_peers| extract_nickname_maps(&db_peers),
        );

    let (initial_messages, initial_message_ids, initial_message_db_ids) =
        super::state::load_and_format_messages(
            topic_str,
            p2p_app::types::MAX_MESSAGE_HISTORY,
            &local_nicknames,
            &received_nicknames,
            &own_nickname,
        );
    p2plog_debug(format!(
        "Loaded {} messages from database",
        initial_messages.len()
    ));

    // Load initial peers from database (including peer IDs that only exist in
    // messages), sorted by last_seen (latest first) — the format is
    // "YYYY-MM-DD HH:MM:SS" so lexicographic ordering works.
    let mut initial_peers = p2p_app::load_known_peers().map_or_else(
        |_| {
            p2plog_debug("No peers found in database".to_string());
            VecDeque::new()
        },
        |db_peers| {
            let peers = deduplicate_peers(&db_peers);
            p2plog_debug(format!(
                "Loaded {} unique peers from {} total database entries",
                peers.len(),
                db_peers.len()
            ));
            peers
        },
    );
    let mut peers_vec: Vec<_> = initial_peers.into_iter().collect();
    peers_vec.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    initial_peers = peers_vec.into();

    let (loaded_broadcast_receipts, loaded_dm_receipts, loaded_dm_seen) = p2p_app::load_receipts()
        .map_or_else(
            |_| {
                (
                    HashMap::new(),
                    HashMap::new(),
                    std::collections::HashSet::new(),
                )
            },
            |receipts| {
                let (br, dr, seen) = organize_receipts(&receipts);
                p2plog_debug(format!(
                    "Loaded {} broadcast receipts and {} DM receipts ({} seen) from database",
                    br.len(),
                    dr.len(),
                    seen.len()
                ));
                (br, dr, seen)
            },
        );

    let local_peer_id =
        p2p_app::get_local_peer_id().map_or_else(|_| "unknown".to_string(), |id| id.to_string());

    // Load group list (known groups + member counts) from the database.
    let initial_groups = p2p_app::groups::list_groups_with_member_counts().unwrap_or_default();
    let mut state = super::state::AppState::new(
        topic_str.to_string(),
        own_nickname,
        local_peer_id,
        local_nicknames,
        received_nicknames,
        self_nicknames_for_peers,
        super::state::InitialStateData {
            messages: initial_messages,
            message_ids: initial_message_ids,
            message_db_ids: initial_message_db_ids,
            peers: initial_peers,
            broadcast_receipts: loaded_broadcast_receipts,
            dm_receipts: loaded_dm_receipts,
            dm_seen: loaded_dm_seen,
            groups: initial_groups.clone(),
        },
    );
    // First-run setup prompt: DHT choice unset means the user hasn't picked a
    // discovery/encryption posture yet. Point them to Settings (mirrors Flutter).
    if matches!(
        p2p_app::settings::public_dht_choice(),
        p2p_app::settings::PublicDhtChoice::Unset
    ) {
        state.popup = Some(
            "First-run setup: open Settings and choose DHT mode (Off/Public/Private) and encryption mode. Defaults remain local/off until chosen.".to_string(),
        );
    }
    // Hydrate stored reaction chips once for the loaded broadcast history
    // (US-008); live events and other chats extend the same map.
    p2p_app::reactions::hydrate_into(&mut state.reactions, state.message_ids.iter().cloned());
    // Seed the unread badge from the shared DB watermark so a restart agrees
    // with Flutter/web. The pane opens on the first unread row when there are
    // any; a fresh install (no marker) reports zero.
    state.seed_broadcast_unread(p2p_app::messages::broadcast_unread_count());
    state.env.kitty_keyboard_active = keyboard_enhanced;
    state.db_url.clone_from(&db_info);
    state.platform = format!("Terminal ({})", std::env::consts::OS);
    state.reload_network_peers();
    (state, db_info, initial_groups)
}

/// Provision a user identity for this install (idempotent): creates the users
/// row keyed by a generated account keypair and self-binds the local device, so
/// the TUI is an account holder that can accept device-binding intros ('a' on
/// the prompt). Mirrors the mobile auto-provision at start. The announced
/// user-level nickname is seeded with the install's self nickname (ensured
/// earlier) so fresh accounts resolve to a name on the receiver side. Best
/// effort — a failure only degrades the account features, not the chat.
async fn provision_account(state: &super::state::SharedState) {
    let self_nickname = p2p_app::get_self_nickname().ok().flatten();
    if let Err(e) = p2p_app::identity::provision_my_user(None, self_nickname.as_deref()) {
        p2plog_debug(format!("Failed to provision user identity: {e}"));
    }
    state.lock().await.refresh_my_user();
}

/// Restore the terminal after shutdown: pop the keyboard-enhancement flag and
/// defensively clear every keyboard mode while raw mode is still on (so the
/// escape sequences transmit cleanly), then leave the alternate screen and
/// restore termios.
///
/// We pushed only `DISAMBIGUATE_ESCAPE_CODES` at startup; on exit we pop it and
/// also emit `CSI > 4;0m` (xterm modifyOtherKeys off) in case any terminal left
/// it on. Otherwise the shell keeps receiving CSI-u/modified-key sequences
/// (arrow keys print as `A`..`D`, or junk like `;1u;5u…`) and is unusable.
fn restore_terminal(mut stdout: std::io::Stdout) {
    use ratatui::crossterm::{
        execute,
        terminal::{LeaveAlternateScreen, disable_raw_mode},
    };

    let _ = execute!(stdout, crossterm::event::PopKeyboardEnhancementFlags);
    let _ = write!(stdout, "\x1b[>4;0m");
    let _ = stdout.flush();
    let _ = execute!(stdout, LeaveAlternateScreen);
    let _ = execute!(stdout, crossterm::event::DisableMouseCapture);
    let _ = disable_raw_mode();
}

/// Main TUI loop: set up the terminal, initialize state, spawn the task
/// pipelines, and wait for any task to exit (indicating error or exit). The
/// function sets up terminal mode (alternate screen, raw mode, mouse capture)
/// and waits for the pipeline to finish, printing cached logs after restoring
/// the terminal.
///
/// Signal to trigger a render (instead of busy-polling) is carried by the
/// [`RenderEvent`] unit struct.
pub async fn run_new_tui() -> color_eyre::Result<()> {
    let (mut terminal, keyboard_enhanced) = setup_terminal()?;
    terminal.clear()?;

    let topic_str = p2p_app::CHAT_TOPIC.to_string();

    // Initialize state
    let own_nickname = p2p_app::ensure_self_nickname().unwrap_or_else(|_| "Anonymous".to_string());
    let (state, _db_info, _initial_groups) =
        initialize_state(&topic_str, own_nickname, keyboard_enhanced);
    let state = Arc::new(Mutex::new(state));

    // Setup channels
    let (input_tx, input_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let (render_tx, render_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let render_tx_for_logs = render_tx.clone();
    set_tui_redraw_hook(move || {
        let _ = render_tx_for_logs.try_send(RenderEvent);
    });
    let _ = render_tx.send(RenderEvent).await;

    // Use the mobile_node backend (single shared node) instead of owning a
    // swarm directly. This is step 2 of the Option A refactor: the TUI now
    // consumes events from the shared node's broadcast fan-out.
    let swarm_event_rx =
        p2p_app::mobile_node::subscribe_events().map_err(|e| color_eyre::eyre::eyre!(e))?;
    let swarm_cmd_tx =
        p2p_app::mobile_node::command_sender().map_err(|e| color_eyre::eyre::eyre!(e))?;

    // Wrap the broadcast receiver in an mpsc channel adapter so the existing
    // CommandProcessor (which expects mpsc::Receiver<SwarmEvent>) keeps
    // working. A small task forwards events.
    let (fwd_tx, fwd_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let mut bc_rx = swarm_event_rx;
    tokio::spawn(async move {
        loop {
            match bc_rx.recv().await {
                Ok(ev) => {
                    if fwd_tx.send(ev).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
            }
        }
    });

    provision_account(&state).await;

    // Groups are re-subscribed by mobile_node::start_node_impl already.

    // Sweep dead attachment blobs (files lane §12).
    if let Err(e) = p2p_app::file_transfer::gc_stale_attachments() {
        p2plog_debug(format!("attachment GC failed: {e}"));
    }

    // Input handler sends InputEvent to this channel
    let input_handler = spawn_input_handler(input_tx);

    // CommandProcessor receives both InputEvent and SwarmEvent, sends RenderEvent and SwarmCommand
    let (command_processor, _) = super::command_processor::spawn_command_processor(
        state.clone(),
        input_rx,
        fwd_rx,
        render_tx,
        swarm_cmd_tx,
    );

    // RenderLoop reads state and renders
    let render_loop = super::render_loop::spawn_render_loop(state.clone(), terminal, render_rx);

    p2plog_debug("Started TUI on mobile_node backend".to_string());

    // Wait for any task to complete (indicates error or exit). The swarm
    // handler lives inside mobile_node now, so we only watch the TUI tasks.
    let exit_reason = tokio::select! {
        result = input_handler => {
            if result.is_err() { "Input handler task error" } else { "Input handler completed" }
        }
        result = command_processor => {
            if result.is_err() { "CommandProcessor task error" } else { "CommandProcessor completed" }
        }
        result = render_loop => {
            if result.is_err() { "RenderLoop task error" } else { "RenderLoop completed" }
        }
    };
    p2plog_debug(format!("TUI exited: {exit_reason}"));

    // Restore terminal
    let () = restore_terminal(std::io::stdout());
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/unit_bin_tui_main_loop.rs"]
mod tests;

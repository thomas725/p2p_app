//! TUI binary — ratatui-based terminal interface and headless fallback entry point.

use std::io::IsTerminal;
use std::sync::Arc;

use p2p_app::logging::{init_logging, p2plog_info};

#[cfg(feature = "tui")]
mod tui {
    //! Four-task TUI architecture for `p2p_app`
    //!
    //! ## Overview
    //!
    //! This module implements a concurrent, event-driven terminal UI using async Rust.
    //! Four independent tasks communicate via MPSC channels, each responsible for a specific concern:
    //!
    //! 1. **`SwarmHandler`** - Listens to libp2p network events and translates them to app-level `SwarmEvent`
    //! 2. **`InputHandler`** - Polls terminal for keyboard/mouse input and sends `InputEvent`
    //! 3. **`CommandProcessor`** - Receives `InputEvent` and `SwarmEvent`, mutates `AppState`, sends `SwarmCommand`
    //! 4. **`RenderLoop`** - Reads `AppState` and renders the TUI on demand
    //!
    //! ## Architecture
    //!
    //! ```text
    //! ┌─────────────────────────────────────────────────────┐
    //! │                  libp2p Swarm                       │
    //! └────────────────────────┬────────────────────────────┘
    //!                          │
    //!                          ↓
    //!                  SwarmHandler Task
    //!                    (libp2p events)
    //!                          │
    //!                          ↓ SwarmEvent (mpsc)
    //!          ┌───────────────────────────────┐
    //!          │    CommandProcessor Task      │
    //!          │  ┌─────────────────────────┐  │
    //!          │  │  Shared AppState        │  │
    //!          │  │ (Arc<Mutex<AppState>>)  │  │
    //!          │  └─────────────────────────┘  │
    //!          └───────────────────────────────┘
    //!                 ↑              ↑
    //!    InputEvent   │              │ SwarmEvent
    //!      (mpsc)     │              │ (mpsc)
    //!                 │              │
    //!          InputHandler Task  SwarmHandler Task
    //!                 ↑
    //!          Terminal Input
    //!
    //! RenderLoop continuously reads AppState and redraws terminal.
    //! ```
    //!
    //! ## State Management
    //!
    //! All TUI state is centralized in `AppState` behind an `Arc<Mutex<>>` for safe concurrent access.
    //! Only `CommandProcessor` mutates state; other tasks read-only or signal mutations through channels.
    //!
    //! Channel Capacity: 100 events max in flight per channel (prevents unbounded buffering).
    //!
    //! ## Key Design Decisions
    //!
    //! - **`Arc<Mutex>` over `RwLock`**: Simplicity. Most operations read and modify multiple fields atomically.
    //! - **Polling input instead of event subscriptions**: Works on all platforms with crossterm.
    //! - **Event-driven redraws**: UI updates only when input or network state changes.
    //! - **Immutable channel types**: Each task has dedicated input/output channels, no shared mutable channels.

    pub use p2p_app::tui_tabs::DynamicTabs;
    use ratatui_textarea::TextArea;

    pub mod call_actions;
    pub mod call_audio;
    pub mod click_handlers;
    mod command_events;
    mod command_processor;
    pub mod contact_actions;
    pub mod dm_message_load;
    pub mod early_out;
    pub mod event_appliers;
    pub mod group_actions;
    pub mod group_message_load;
    pub mod input_processor;
    pub mod key_probe;
    pub mod location_export;
    pub mod main_loop;
    pub mod message_actions;
    pub mod message_click;
    pub mod message_handlers;
    pub mod message_restore;
    pub mod navigation_actions;
    pub mod nickname_actions;
    pub mod peer_lookup_actions;
    pub mod peer_row_click;
    pub mod peer_trust_actions;
    pub mod prompt_actions;
    pub mod render_loop;
    pub mod scroll_handlers;
    pub mod scroll_selection;
    pub mod search_actions;
    pub mod settings_actions;
    pub mod share_actions;
    pub mod state;
    pub mod state_prompts;
    pub mod tab_click;
    #[cfg(test)]
    #[path = "../../../tests/unit/unit_bin_tui_test_helpers.rs"]
    pub mod test_helpers;
    pub mod transcript_export;
}

/// Options for the optional in-process web frontend ("both frontends, one
/// node" mode — the replacement for the removed combined selector binary).
#[derive(Debug, PartialEq, Eq)]
struct WebOptions {
    /// Serve the web frontend alongside the TUI.
    enabled: bool,
    /// TCP port on `127.0.0.1`.
    port: u16,
    /// `flutter build web` output directory, when serving the SPA.
    assets: Option<std::path::PathBuf>,
}

impl Default for WebOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 8080,
            assets: None,
        }
    }
}

impl WebOptions {
    /// Environment defaults: `P2P_WEB` (truthy), `P2P_WEB_PORT`, `P2P_WEB_ASSETS`.
    fn from_env() -> Self {
        Self {
            enabled: std::env::var("P2P_WEB")
                .is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "yes" | "on")),
            port: std::env::var("P2P_WEB_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            assets: std::env::var_os("P2P_WEB_ASSETS").map(std::path::PathBuf::from),
        }
    }

    /// Apply command-line overrides. `--web-assets` implies `--web`.
    fn apply_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut args = args.into_iter().map(Into::into);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--web" => self.enabled = true,
                "--web-port" => {
                    if let Some(value) = args.next()
                        && let Ok(port) = value.parse()
                    {
                        self.port = port;
                    }
                }
                "--web-assets" => {
                    if let Some(value) = args.next() {
                        self.assets = Some(std::path::PathBuf::from(value));
                        self.enabled = true;
                    }
                }
                _ => {}
            }
        }
        self
    }
}

/// Whether the pre-start consent prompt is still owed. An operator override or
/// a non-interactive stdin answers it without blocking a scripted launch.
fn should_prompt_public_dht(
    choice: p2p_app::settings::PublicDhtChoice,
    env_override: Option<bool>,
    interactive: bool,
) -> bool {
    interactive && choice == p2p_app::settings::PublicDhtChoice::Unset && env_override.is_none()
}

/// Show the first-run public-DHT prompt before the swarm is built.
///
/// The answer is persisted through the canonical setting, so both frontends and
/// the next node start see the same choice.
fn maybe_prompt_public_dht() -> color_eyre::Result<()> {
    if !should_prompt_public_dht(
        p2p_app::settings::public_dht_choice(),
        p2p_app::settings::public_dht_env_override(),
        std::io::stdin().is_terminal(),
    ) {
        return Ok(());
    }
    eprint!(
        "\nPublic peer discovery lets friends find you by Peer ID through public\n\
         IPFS bootstrap nodes. It connects to those nodes and shares your reachable\n\
         addresses. You can keep the app local to your LAN instead.\n\n\
         Enable public discovery / Keep local only [enable/local]: "
    );
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer)? == 0 {
        eprintln!("\nNo answer; keeping the app local for now.");
        return Ok(());
    }
    let enabled = match answer.trim().to_ascii_lowercase().as_str() {
        "y" | "yes" | "e" | "enable" | "enabled" => true,
        "n" | "no" | "l" | "local" => false,
        other => {
            return Err(color_eyre::eyre::eyre!(
                "unrecognised public discovery answer: {other}"
            ));
        }
    };
    p2p_app::settings::set_public_dht_enabled(enabled)
        .map_err(|error| color_eyre::eyre::eyre!("public discovery choice not saved: {error}"))?;
    Ok(())
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    run_tui().await
}

/// Run the TUI frontend.
///
/// # Errors
/// Returns an error if terminal/database/swarm setup fails.
pub async fn run_tui() -> color_eyre::Result<()> {
    // The TUI owns the whole terminal. stderr shares that terminal with the
    // rendered stdout buffer, so mirror nothing there — logs still reach the
    // buffer, file, and Log tab through the registered callback below.
    p2p_app::logging::disable_console_logging();
    color_eyre::install()?;
    init_logging();
    p2p_app::logging::register_log_callback(Arc::new(|_| p2p_app::logging::request_tui_redraw()));

    // Diagnostic mode: dump raw terminal key bytes so Tab vs Ctrl+I encoding
    // can be inspected per terminal. Runs before any database/network setup.
    if std::env::args().nth(1).as_deref() == Some("key-probe") {
        return tui::key_probe::run();
    }

    // Public DHT (IPFS) opt-in flags. --public-dht enables joining the
    // public IPFS Kademlia DHT for peer discovery; --no-public-dht overrides a
    // persisted enabled choice. Defaults to off (LAN-only) unless the persisted
    // choice, P2P_PUBLIC_DHT, or P2P_BOOTSTRAP opts in.
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--public-dht" => unsafe { std::env::set_var("P2P_PUBLIC_DHT", "1") },
            "--no-public-dht" => unsafe { std::env::set_var("P2P_PUBLIC_DHT", "0") },
            _ => {}
        }
    }

    // Passphrase for at-rest DB encryption (identity-derived mode needs none).
    if let Ok(passphrase) = std::env::var("P2P_DB_PASSPHRASE") {
        p2p_app::db::set_db_passphrase(&passphrase);
    }

    // Initialize database once at startup (logs database path and peer ID)
    let _db = p2p_app::init_database()?;

    // Ask once, before the swarm is built, whether public discovery may be
    // used. A CLI/environment override has already decided this, and a
    // non-interactive stdin leaves the safe local-only default in place.
    maybe_prompt_public_dht()?;

    // Start the shared mobile_node backend (single node) so the TUI and any
    // web frontend share one swarm. (Option A step 2.)
    //
    // The node lifecycle creates and drives its own tokio runtime, which is
    // not allowed from inside this `#[tokio::main]` runtime. Offload the sync
    // startup to a blocking worker (which has no entered-runtime guard on its
    // thread) and await the result, like the web server does on its plain
    // startup thread.
    let peer_id = tokio::task::spawn_blocking(p2p_app::mobile_node::start_node_auto)
        .await
        .map_err(|e| color_eyre::eyre::eyre!(e))?
        .map_err(|e| color_eyre::eyre::eyre!(e))?;
    p2plog_info(format!("Node started: peer_id={peer_id}"));

    // Optional: also serve the web frontend on the same node. This is the
    // "both frontends, one node" mode: the TUI and the browser drive one swarm.
    let web = WebOptions::from_env().apply_args(std::env::args().skip(1));
    #[cfg(feature = "web")]
    if web.enabled {
        let addr: std::net::SocketAddr = format!("127.0.0.1:{}", web.port)
            .parse::<std::net::SocketAddr>()
            .map_err(|e| color_eyre::eyre::eyre!(e))?;
        let serving_assets = web.assets.is_some();
        let assets = web.assets;
        tokio::spawn(async move {
            if let Err(e) = p2p_app::web::serve(p2p_app::web::WebConfig {
                bind: addr,
                credentials: None,
                assets,
            })
            .await
            {
                p2p_app::logging::p2plog_info(format!("web server error: {e}"));
            }
        });
        p2plog_info(format!(
            "Web frontend listening on http://127.0.0.1:{}{}",
            web.port,
            if serving_assets {
                " (serving Flutter web assets)"
            } else {
                " (API only; pass --web-assets <dir> to serve the Flutter bundle)"
            }
        ));
    }
    #[cfg(not(feature = "web"))]
    let _ = web;

    // Use new 4-task architecture instead of monolithic tokio::select!
    tui::main_loop::run_new_tui().await
}

#[cfg(test)]
mod web_options_tests {
    use super::WebOptions;
    use std::path::PathBuf;

    fn parse(args: &[&str]) -> WebOptions {
        WebOptions::default().apply_args(args.iter().copied())
    }

    #[test]
    fn defaults_are_off_loopback_8080_without_assets() {
        let options = parse(&[]);
        assert!(!options.enabled);
        assert_eq!(options.port, 8080);
        assert_eq!(options.assets, None);
    }

    #[test]
    fn web_flag_enables_the_frontend() {
        assert!(parse(&["--web"]).enabled);
    }

    #[test]
    fn web_port_overrides_the_default_and_rejects_garbage() {
        assert_eq!(parse(&["--web-port", "9000"]).port, 9000);
        // A non-numeric value leaves the previous port in place.
        assert_eq!(parse(&["--web-port", "nope"]).port, 8080);
        // The last flag wins.
        assert_eq!(
            parse(&["--web-port", "9000", "--web-port", "9100"]).port,
            9100
        );
    }

    #[test]
    fn web_assets_implies_web_and_keeps_the_path() {
        let options = parse(&["--web-assets", "apps/flutter_app/build/web"]);
        assert!(options.enabled);
        assert_eq!(
            options.assets,
            Some(PathBuf::from("apps/flutter_app/build/web"))
        );
    }

    #[test]
    fn unknown_args_are_ignored() {
        assert_eq!(parse(&["--public-dht", "key-probe"]), WebOptions::default());
    }
}

#[cfg(test)]
mod public_dht_prompt_tests {
    use super::should_prompt_public_dht;
    use p2p_app::settings::PublicDhtChoice;

    #[test]
    fn prompt_is_owed_only_once_on_an_interactive_fresh_install() {
        assert!(should_prompt_public_dht(PublicDhtChoice::Unset, None, true));
        assert!(!should_prompt_public_dht(
            PublicDhtChoice::Unset,
            None,
            false
        ));
        assert!(!should_prompt_public_dht(
            PublicDhtChoice::Enabled,
            None,
            true
        ));
        assert!(!should_prompt_public_dht(
            PublicDhtChoice::Disabled,
            None,
            true
        ));
    }

    #[test]
    fn an_environment_override_answers_the_prompt() {
        assert!(!should_prompt_public_dht(
            PublicDhtChoice::Unset,
            Some(true),
            true
        ));
        assert!(!should_prompt_public_dht(
            PublicDhtChoice::Unset,
            Some(false),
            true
        ));
    }
}

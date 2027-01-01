//! TUI transcript export (`Ctrl+X` on the three chat tabs).
//!
//! The whole export is Rust-owned (`export::chat_transcript_text` renders
//! every line); this module only resolves the active tab's scope, picks the
//! deterministic output file name and writes the file under the working
//! directory, mirroring the GPX export's shape.

use super::state::AppState;
use p2p_app::tui_tabs::TabContent;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Whole Unix seconds for the output file name.
fn unix_seconds() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))
}

/// Sanitised, deterministic file name: no user text and no path separators.
#[must_use]
pub fn transcript_file_name(scope_tag: &str, epoch_secs: u64) -> String {
    let tag: String = scope_tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(*c, '-' | '_'))
        .collect();
    let safe_tag = if tag.is_empty() { "chat" } else { &tag };
    format!("transcript_{safe_tag}_{epoch_secs}.txt")
}

/// Export the active conversation's history under `root`, returning the
/// written path. The text itself comes from the canonical Rust formatter.
///
/// # Errors
/// Returns a human-readable error when the clock, query or file write fails.
pub fn write_transcript(
    root: &Path,
    peer_id: Option<&str>,
    group_id: Option<&str>,
) -> Result<PathBuf, String> {
    let text = p2p_app::export::chat_transcript_text(peer_id, group_id, usize::MAX)
        .map_err(|error| format!("Transcript query failed: {error}"))?;
    let epoch_secs = unix_seconds()?;
    let scope_tag = group_id
        .or(peer_id)
        .map_or_else(|| "broadcast".to_string(), p2p_app::fmt::short_peer_id);
    let path = root.join(transcript_file_name(&scope_tag, epoch_secs));
    std::fs::write(&path, text)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    Ok(path)
}

/// `Ctrl+X` exports the active conversation (broadcast, DM or group). Other
/// tabs are a no-op; the scope is captured from the tab so the export can
/// never mix two conversations.
pub fn export_active_conversation(state: &mut AppState, tab: &TabContent) {
    let (peer_id, group_id) = match tab {
        TabContent::Chat => (None, None),
        TabContent::Direct(peer) => (Some(peer.clone()), None),
        TabContent::GroupChat(group) => (None, Some(group.clone())),
        _ => return,
    };
    let root = super::location_export::default_export_root();
    match write_transcript(&root, peer_id.as_deref(), group_id.as_deref()) {
        Ok(path) => {
            state.popup = Some(format!("Transcript exported to {}", path.display()));
        }
        Err(error) => {
            state.popup = Some(error);
        }
    }
}

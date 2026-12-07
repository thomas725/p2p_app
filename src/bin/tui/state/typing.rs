//! Typing-indicator state (US-009).
//!
//! Extracted from `state.rs`: throttling outgoing signals, tracking received
//! deadlines, and forgetting a conversation's transient typing state. Pure
//! in-memory bookkeeping; no persistence.

use super::AppState;
use std::time::Instant;

impl AppState {
    /// Apply a received typing signal. Returns whether the visible state
    /// changed, so the caller can request a redraw.
    pub fn receive_typing(&mut self, peer_id: &str, is_typing: bool) -> bool {
        if is_typing {
            let deadline = Instant::now()
                .checked_add(super::TYPING_TTL)
                .unwrap_or_else(Instant::now);
            self.typing_peers.insert(peer_id.to_string(), deadline);
            true
        } else {
            self.typing_peers.remove(peer_id).is_some()
        }
    }

    /// Drop expired typing indicators and report whether anything changed.
    pub fn expire_typing(&mut self) -> bool {
        let now = Instant::now();
        let before = self.typing_peers.len();
        self.typing_peers.retain(|_, deadline| *deadline > now);
        self.typing_peers.len() != before
    }

    /// Throttle outgoing "started typing" signals; stops are always sent.
    pub fn note_typing_sent(&mut self, peer_id: &str, is_typing: bool) -> bool {
        if !is_typing {
            self.typing_sent_at.remove(peer_id);
            return true;
        }
        let now = Instant::now();
        if self
            .typing_sent_at
            .get(peer_id)
            .is_some_and(|last| last.elapsed() < super::TYPING_THROTTLE)
        {
            return false;
        }
        self.typing_sent_at.insert(peer_id.to_string(), now);
        true
    }

    /// Forget both sides of a conversation's transient typing state.
    pub fn clear_typing(&mut self, peer_id: &str) -> bool {
        let removed = self.typing_peers.remove(peer_id).is_some();
        self.typing_sent_at.remove(peer_id);
        removed
    }
}

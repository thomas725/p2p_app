use std::collections::VecDeque;

/// Trim a `VecDeque` to a maximum length, removing oldest (front) items.
pub fn trim_history<T>(queue: &mut VecDeque<T>, limit: usize) {
    while queue.len() > limit {
        queue.pop_front();
    }
}

/// Pick a valid active tab after `closed_idx` is removed.
///
/// A tab at or after the closed one shifts down by one; an earlier tab keeps
/// its position. `saturating_sub` keeps the focus valid when the first tab is
/// closed. Pure so the keyboard and mouse close paths cannot disagree.
pub(super) const fn focus_after_close(active_tab: usize, closed_idx: usize) -> usize {
    if active_tab >= closed_idx {
        active_tab.saturating_sub(1)
    } else {
        active_tab
    }
}

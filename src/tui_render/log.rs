//! Log tab rendering.

use crate::tui_render_state::{TuiRenderState, calc_visible_list_items};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders, List, ListItem},
};

/// Render log content.
pub fn render_log_content(f: &mut ratatui::Frame, area: Rect, state: &TuiRenderState) {
    let log_list = if state.log_messages.is_empty() {
        List::new(vec![ListItem::new(crate::fmt::logs_empty_notice())])
    } else {
        let usable_height = usize::from(area.height.saturating_sub(2));
        let (visible, effective_offset) = calc_visible_list_items(
            &state.log_messages,
            state.auto_scroll.log,
            state.log_scroll_offset,
            usable_height,
        );
        let visible_logs: Vec<ListItem> = state
            .log_messages
            .iter()
            .skip(effective_offset)
            .take(visible)
            .map(|line| ListItem::new(line.as_str()))
            .collect();
        List::new(visible_logs)
    }
    .block(
        Block::default()
            .title(format!("Log ({})", state.log_messages.len()))
            .borders(Borders::ALL),
    );
    f.render_widget(log_list, area);
}

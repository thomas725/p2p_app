use super::state::AppState;
use p2p_app::p2plog_debug;

/// Handles tab bar clicks and close button.
///
/// Mirrors how ratatui's `Tabs` widget lays a bar out: every tab renders as
/// `" " + title + " "`, and a `"|"` divider is drawn *between* tabs only. The
/// close button `[X]` occupies the last three display columns of a removable
/// title. Widths are measured in terminal columns (not UTF-8 bytes) so wide
/// glyphs in a title don't shift the hitboxes.
pub(in crate::tui) fn handle_tab_click(
    state: &mut AppState,
    mouse_column: u16,
    tab_titles: &[String],
) -> bool {
    use unicode_width::UnicodeWidthStr;

    let click_col = usize::from(mouse_column);
    let mut col_pos: usize = 0;
    for (idx, title) in tab_titles.iter().enumerate() {
        // " " + title + " "; the divider column after it is owned by neither tab.
        let title_end = col_pos
            .saturating_add(1)
            .saturating_add(title.as_str().width());
        let tab_end = title_end.saturating_add(1);
        if click_col >= col_pos && click_col < tab_end {
            let close_start = title_end.saturating_sub(3);
            if title.contains("[X]") && click_col >= close_start && click_col < title_end {
                let tab_content = state.dynamic_tabs.tab_index_to_content(idx);
                state.close_dynamic_tab(&tab_content);
                return true;
            }
            if idx != state.active_tab {
                state.switch_to_tab(idx);
                state.chat_scroll_offset = 0;
                p2plog_debug(format!(
                    "Switched to tab {} via mouse click",
                    state.active_tab
                ));
                return true;
            }
            return false;
        }
        col_pos = tab_end.saturating_add(1);
    }
    false
}

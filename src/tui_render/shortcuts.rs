//! Shortcut bar and help popup rendering.

use crate::tui_tabs::TabContent;
use ratatui::{layout::Rect, widgets::Paragraph};

/// Returns the shortcut bar text for the active tab.
///
/// Bindings are documented only where they are active: Ctrl+Up/Down moves the
/// message cursor on the three chat tabs (verbs then act on the selected row,
/// newest if none selected), Ctrl+P on every tab with a peer target (Contacts,
/// Direct, Chat, Group, Info), Ctrl+I (kitty) on a Direct/DM tab, `i` on
/// Contacts, `Ctrl+N` (owner-side contact name) on Contacts, `n` (local
/// nickname) on a Peer Info tab, `Ctrl+G` (canonical map link) on the three
/// chat tabs, `Ctrl+G`/`Ctrl+V` (generate/accept direct invite) on Settings,
/// `Ctrl+L` (GPX export) on a Direct tab, `Del` on the three chat tabs.
#[must_use]
pub const fn shortcuts_text(tab_content: &TabContent, kitty: bool) -> &'static str {
    match tab_content {
        TabContent::Contacts => {
            "Tab: next | Up/Down: select | Enter: open DM | i/Ctrl+P: Peer Info | c: call | d: link device | Ctrl+N: contact name | /: search | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::PeerInfo(_) => {
            "Tab: next | Enter: open DM | c: call | d: link device | b: block/unblock | n: set local nickname | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Groups => {
            "Tab: next | Up/Down: select | Enter: open chat | g: create/join | d: leave | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Settings => {
            "Tab: next | n: nickname | Ctrl+P: peer info | d: dial | Ctrl+D: find peer ID | Ctrl+F: friend request | Ctrl+G: generate invite | Ctrl+V: accept invite | b/r: add bootstrap/relay | x: remove | m/l/p: DHT mode | a: any IP | e: edit IPs | t: theme | c: accent | s: sound | o: desktop alert | v: read receipts | E: db encryption | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Direct(_) if kitty => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+I/Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+F: search | Ctrl+O: open file | Ctrl+G: open map | Ctrl+L: export GPX | Ctrl+X: export chat | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Direct(_) => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+F: search | Ctrl+O: open file | Ctrl+G: open map | Ctrl+L: export GPX | Ctrl+X: export chat | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Chat | TabContent::GroupChat(_) => {
            "Tab: next | Ctrl+Up/Down: select | Ctrl+P: Peer Info | Ctrl+R: reply | Ctrl+Y: react | Ctrl+C: copy | Ctrl+F: search | Ctrl+O: open file | Ctrl+G: open map | Ctrl+X: export chat | PgUp/PgDn: scroll | Home/End: jump | Enter: send | Del: delete sent | Ctrl+E: edit sent | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Log => {
            "Tab: next | PgUp/PgDn: scroll | Home/End: jump | Ctrl+C: copy all | c: clear logs | F12: mouse | ?: help | Ctrl+Q: quit"
        }
        TabContent::Shares => {
            "Tab: next | Up/Down: share | Left/Right: peer | Ctrl+Up/Down: grant | Ctrl+Left/Right: file | j/k: offer | Enter: accept | c: create | b: bind folder | A: add file | R: rename | s: snapshot | u: publish | f: discover | d: mark delete | Ctrl+D: publish deletions | D: delete share | a: add grant | x: revoke grant | m: refresh manifest | o: re-advertise | r: refresh | F12: mouse | ?: help | Ctrl+Q: quit"
        }
    }
}

/// Compact modal table shown when the TUI receives `?`.
///
/// Kept here (rather than in the binary) so the exact payload is testable and
/// the popup can be recognized when rendering. It deliberately names only
/// bindings that are live somewhere in the TUI; the full per-tab reference is
/// `KEYBOARD_SHORTCUTS.md`.
#[must_use]
pub const fn shortcuts_help_text() -> &'static str {
    r"Tab / Shift+Tab  Next / previous tab      Ctrl+W  Close transient tab
?  This help                             F12  Mouse   Ctrl+Q  Quit
Up/Down  Move   PgUp/PgDn  Page   Home/End  First / last
Ctrl+Up/Down  Message cursor (clamped; Esc clears)
Enter  Send / open / save   Shift+Enter  Newline   Esc  Cancel / back

Chat / DM / Group: click a message -> sender's Peer Info
Chat / DM / Group: verbs act on the selected row (newest if none selected)
DM: cursor targets the bottom DM pane; bare arrows/wheel still scroll the hovered pane
Chat / DM / Group: Ctrl+R -> reply | Ctrl+Y -> react | Ctrl+C -> copy (OSC 52)
Reaction prompt: 1-6 quick emoji | Enter custom token | Esc cancel
Chat / DM / Group: Ctrl+O -> open attachment | Ctrl+G -> open the selected row's canonical map | Del -> delete sent (local) | Ctrl+E -> edit sent (local)
Chat / DM / Group: /file <path> -> attach and send a local file
Chat / DM / Group: Ctrl+F -> search this conversation (j/k move | Enter jumps | Esc closes)
DM: Ctrl+I (kitty) / Ctrl+P -> partner's Peer Info
DM: Ctrl+L -> export this device's location track to GPX
Chat / Group: Ctrl+P -> newest/sender target (unchanged by selection) | Contacts: Ctrl+P -> selected peer
Info: Ctrl+P -> connected peer / bound device | click a peer row for its Peer Info

Contacts: i Info | e expand | c call | d link device | Ctrl+N edit contact name | / search | 1-5 sort | o reverse
Groups: g create/join | d leave | y confirm leave
Peer Info: n local nickname | c call | d link device | b block / unblock
Shares: Up/Down share | Left/Right peer | Ctrl+Up/Down grant | Ctrl+Left/Right file | c create | b bind/clear folder | A add file | R rename | s snapshot | u publish | p private/public | w anon writes | f discover | j/k offer | Enter accept | d mark delete | Ctrl+D publish deletions | D delete share | y copy ID | a add grant | x revoke | m manifest | o re-advertise | r refresh
Log: Ctrl+C copy all logs | c clear logs
Settings: n nickname | d dial | Ctrl+D find peer ID | Ctrl+F friend request | Ctrl+G generate invite | Ctrl+V accept invite | b/r add bootstrap/relay | x remove | m/l/p DHT mode | a any IP | e edit IPs | t dark/light | c accent | s sound | o desktop alert | E db encryption

Prompts own the input; Esc unwinds one layer: popup -> message-search results/query -> active prompt/editor -> reply draft -> message selection -> Chat. Full reference: KEYBOARD_SHORTCUTS.md"
}

/// Render the dedicated, larger popup used by [`shortcuts_help_text`].
pub fn render_shortcuts_help_popup(
    f: &mut ratatui::Frame,
    text: String,
    palette: crate::theme::Palette,
) {
    super::render_bordered_popup(
        f,
        text,
        90,
        80,
        "Keyboard shortcuts — any key to close",
        palette,
    );
}

/// Render shortcuts help, tailored to the active tab
pub fn render_shortcuts(f: &mut ratatui::Frame, area: Rect, tab_content: &TabContent, kitty: bool) {
    let shortcuts = Paragraph::new(shortcuts_text(tab_content, kitty));
    f.render_widget(shortcuts, area);
}

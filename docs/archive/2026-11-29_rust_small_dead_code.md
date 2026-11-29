> **ARCHIVED** — historical record, not current behaviour.

# Small Rust dead-code cleanup (2026-11-29)

A short audit of the Rust core found three harmless leftovers:

- `Accent::ALL` duplicated the canonical accent table and had no callers; its only
  reference was the doc comment on `Accent::next`, which now describes display
  order directly. `Palette::current` and the TUI accent cycle already read the
  same persisted `Accent` value, so nothing used the array.
- `Accent::as_str` tried `ACCENTS.first()` after an out-of-range index. A valid
  `Accent` can only come from `parse` or the fixed constructors, and
  `map_or("teal", …)` already handled the impossible case; the extra lookup made
  the fallback less obvious.
- `src/bin/tui/command_processor.rs` had a one-line `render_message_body`
  forwarder around `p2p_app::files::render_message_body`, used by the incoming
  broadcast/DM and group paths. Both call sites now use the canonical function
  directly.

No behaviour changed and no frontend surface moved.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` (exit 0,
no warnings) and `cargo test --features test-utils` (all suites pass, zero
failures) succeeded. The stricter `cargo ct` still cannot run in this
environment because `alsa-sys` needs the missing system ALSA `pkg-config`
package; that is an environment limitation unrelated to these edits.

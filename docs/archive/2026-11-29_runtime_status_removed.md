> **ARCHIVED** — historical record, not current behaviour.

# Always-true runtime status removed (2026-11-29)

`TuiRenderState` carried a `RuntimeStatus { connected, node_running }` struct
whose only constructors set both flags to `true`. No frontend or test ever set
either flag to `false`, so the `"Disconnected"` and `"Stopped"` branches were
unreachable: the TUI process is either running and rendering, or it is gone.

The struct and field are gone. `render_status_bar` now emits the same
`Connected [Mouse: …]` text directly, and the Settings info pane emits
`Node: Running`. The `AppState → TuiRenderState` projection helper was renamed
from `network_and_runtime_render_state` to `network_render_state` to match what
it still does.

The affected tests now assert the observable labels instead of the removed
flags: the status bar test checks `Connected [Mouse: OFF]`, the Settings
split-pane test checks `Node: Running`, and the render-state default tests
check real state such as `connected_peer_ids` and `peer_count`.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` (exit 0,
no warnings) and `cargo test --features test-utils` (all suites pass, zero
failures) succeeded. The stricter `cargo ct` still cannot run in this
environment because `alsa-sys` needs the missing system ALSA `pkg-config`
package; that is unrelated to these edits.

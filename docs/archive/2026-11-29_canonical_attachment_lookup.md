> **ARCHIVED** — historical record, not current behaviour.

# Consolidated the stored-attachment lookup (2026-11-29)

The TUI's `Ctrl+O` attachment opener resolved a persisted descriptor with two
nearly identical helpers: `messages::attachment_json_for_msg_id` and
`groups::attachment_json_for_msg_id`, combined at the only call site with
`or_else`. Both opened a database connection and swallowed query errors, and
the split made the messages-first fallback easy to miss when changing either
table.

`files::attachment_json_for_msg_id` is now the single lookup: it uses one
connection, checks `messages` first, falls through to `group_messages` when the
first row is missing or has no attachment, and returns `None` on a database
error so an unresolvable chip simply cannot be opened. The two table-specific
helpers and their call-site composition are gone. A direct unit test stores
different descriptors under the same wire id in both tables and asserts the
broadcast/DM descriptor wins, then checks group-only and never-persisted ids.

No wire, database, FRB, or web shape changed.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` all passed with no warnings or failures.

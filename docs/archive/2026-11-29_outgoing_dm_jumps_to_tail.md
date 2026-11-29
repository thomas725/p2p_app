> **ARCHIVED** — historical record, not current behaviour.

# Outgoing DMs return the conversation pane to the tail (2026-11-29)

Group sends and broadcast sends already mark their own message as seen: group
sends pin the transcript to the tail and clear its unread badge, while broadcast
sends advance the shared watermark. DM sends did neither. If the user had
scrolled up in a DM and then replied, the new line was appended but the pane
stayed at the old offset with an unread count that could never be cleared by
reading the message they had just written.

`push_outgoing_dm_to_state` now records the post-trim transcript length with
`auto_scroll = true` and removes that peer's unread count, matching the group
send path. The pure helper is the single state mutation for both direct sends
and `/file` sends, so both transports stay in step without frontend-side
scroll bookkeeping.

## Verification

- `test_send_dm_updates_state_and_sends_command` now starts with a stale,
  non-auto-scrolling offset and an unread count, then asserts the send pins the
  pane to the new tail and clears the unread marker.

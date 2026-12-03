> **ARCHIVED** — historical record, not current behaviour.

# Flutter direct-invite dialog lifecycle (2026-12-03)

The Settings direct-invite actions (`Generate direct invite`, `Accept direct
invite`) and the manual `Connect to peer` dialog each build a `TextField`. The
first cut created the `TextEditingController` inline in the `State` and disposed
it as soon as the `showDialog` future completed. That future resolves while the
route is still running its exit transition and the text field is still
rebuilding, so the framework asserted
`A TextEditingController was used after being disposed`. The `Connect to peer`
dialog had the mirror-image bug: it never disposed its controller at all.

## What shipped

- `_TextPromptDialog` owns its controller for the dialog state's lifetime
  (`dispose()`), covers the single-line dial prompt and the multi-line invite
  prompt, and refuses an empty submit instead of closing with no value.
- `_DirectInviteCandidatesDialog` owns the manual-address controller and the
  selected-address set, replacing the inline `StatefulBuilder`. Candidate
  checkboxes, the manual field, `Add address`, `Cancel` and `Generate` keep
  their existing keys.
- `apps/flutter_app/test/widget/settings_direct_invite_test.dart` pins the
  adapter: candidate selection plus a typed address reach Rust in one
  `generateDirectInvite` call, the signed string is copied to the clipboard and
  shown, an accepted invite surfaces Rust's notice, and a rejected invite shows
  the error without pretending it was dialed.
- The manual-dial card no longer swallows failures in a `debugPrint`: it
  confirms the queued dial and shows a rejected multiaddr in a SnackBar, the
  same way peer lookup reports errors. `settings_dial_peer_test.dart` covers the
  forwarded address, the empty-field no-op and the rejection path.

Rust still owns address validation, signing, expiry and dialing; the dialogs
only collect strings and render Rust-owned results.

> **ARCHIVED** — historical record, not current behaviour.

# Flutter nickname dialog lifecycle (2026-11-29)

The Settings nickname dialog created its `TextEditingController` in
`_SettingsState` and disposed it when `showDialog` completed. During the route's
exit animation the text field could still rebuild and use the disposed
controller, producing `A TextEditingController was used after being disposed`.
Its async save path also continued after Cancel: validation completed, called
`setDialogState` on an unmounted dialog and could still write the nickname.

The dialog is now a small stateful widget that owns and disposes its own
controller for exactly as long as the route exists. `_saveNickname` re-checks
`ctx.mounted` after Rust validation and after persistence, and an in-flight
`submitting` flag makes Save/idle state authoritative: repeat taps and Enter
submissions are ignored while validation or the write is pending, and the flag
is released on validation failure or error.

## Verification

- `settings_test.dart` adds a local gated `FakeNodeApi` whose validation future
  can be completed after the dialog closes.
- One regression cancels during validation and asserts no write and no exception.
- A second regression double-taps Save and asserts exactly one `setSelfNickname`
  call.
- `dart format`, `flutter analyze`, `flutter test test/widget/settings_test.dart`
  and the full 319-test suite pass.

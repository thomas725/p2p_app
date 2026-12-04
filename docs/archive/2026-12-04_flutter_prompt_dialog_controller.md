> **ARCHIVED** — historical record, not current behaviour.

# Shared Flutter prompt dialog owns its controller (2026-12-04)

Three Flutter dialogs had drifted apart:

- `settings.dart` held a private `_TextPromptDialog` (dial address, direct
  invite paste) that correctly owned its own `TextEditingController`.
- `messages.dart`'s `editSelectedMessage` built a controller in the caller,
  captured it in the `showDialog` builder and never disposed it. The edit
  dialog leaked a controller per open.

The edit dialog also wanted two things the settings prompt did not: a floating
field label (`Message` instead of a hint) and a caller-owned empty-submit
notice, because the caller shows "Message body cannot be empty" in a SnackBar.

## What changed

- New `apps/flutter_app/lib/src/util/text_prompt_dialog.dart` exposes
  `OwnedTextPromptDialog` — title, optional description, hint/label, field and
  confirm keys, max/min lines, optional initial text and `allowEmptySubmit`.
  It creates and disposes the controller with the route, and returns the
  trimmed text (or `null` on Cancel).
- `settings.dart` uses it for the dial and direct-invite prompts and drops its
  private copy; those flows keep their "empty submit keeps the dialog open"
  behaviour.
- `editSelectedMessage` uses it with `allowEmptySubmit: true`, so an empty edit
  still closes the prompt and surfaces the existing SnackBar instead of
  silently doing nothing.
- `test/widget/messages_test.dart` now captures the rendered `TextField`'s
  controller and asserts `addListener` throws `FlutterError` after the dialog
  closes (proving disposal, since `.text` still returns the last value), and
  adds an empty-edit rejection test (no `editMessage` call, notice shown).

`AGENTS.md` records the rule so future dialogs do not reintroduce a
caller-owned controller.

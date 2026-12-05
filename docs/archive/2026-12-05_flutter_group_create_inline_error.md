# Flutter group-create failure shows inline and keeps the name

**Date:** 2026-12-05

## Problem

`_CreateGroupDialog` stayed open on a Rust `createGroup` failure but reported
the error through a SnackBar. The dialog's modal barrier sits above the
Scaffold's SnackBar, so the retry prompt looked silent. The TUI keeps the group
name prompt open with a visible hint on the same failure.

## Change

The dialog now owns a `String? _error`, renders it through the field's
`InputDecoration.errorText`, clears it when the name changes and leaves the
submitting guard disabled only while the call is in flight. The rejected name
stays in the controller for a retry. Successful creation still pops with the
trimmed name, and `GroupList` shows the existing "Group … ready." SnackBar
after the route is gone.

## Tests

`group_list_test.dart` now asserts the inline error, the still-open dialog and
the retained name. The success and empty-name paths are unchanged.

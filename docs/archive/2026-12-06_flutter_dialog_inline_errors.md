# Flutter dialogs keep rejected input visible inline

**Date:** 2026-12-06

## Problem

Several Flutter dialogs surfaced Rust-side validation failures with a
`SnackBar` and then either closed the dialog or left the failure hidden behind
the modal barrier. That made the TUI and Flutter diverge: the TUI keeps the
active prompt open with a visible hint and preserves the typed value.

The affected dialogs were:

- peer local nickname (`PeerInfoScreen`)
- contact nickname (`ContactList`)
- create share (`ShareList`)
- add share grant (`ShareDetailScreen`)

## Change

Each dialog now owns a local `_error` string rendered as the field's
`errorText` (or an inline error row where there is no single field). On a
rejected submit the dialog stays open, the entered text remains intact, and the
next edit clears the stale error. Successful submits still close the dialog.

This matches the existing keep-open pattern used by direct-invite acceptance,
network-peer entry and group creation.

## Tests

Updated widget tests assert the inline error, the still-open dialog and the
retained text for the peer/contact nickname and share-create flows; the
share-grant add-failure test still verifies the dialog stays open with the
error row.

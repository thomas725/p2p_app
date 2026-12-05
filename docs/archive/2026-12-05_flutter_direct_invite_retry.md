# Flutter direct-invite accept keeps the rejected paste

**Date:** 2026-12-05

## Problem

The Settings "Accept direct invite" prompt closed as soon as the user
submitted. When Rust rejected the paste (tampered, expired, blocked or not an
invite at all) the dialog was already gone, so the SnackBar named the error but
the text was lost. The TUI has always kept the prompt open on a rejected invite
so the user can correct it.

## Change

`_acceptDirectInvite` now retries in a loop:

1. show `OwnedTextPromptDialog` prefilled with the previous text and Rust's
   error message;
2. call `acceptDirectInvite` only after a non-empty submit;
3. on success show the Rust-owned notice and close; on failure keep the editor
   open with the same text.

`OwnedTextPromptDialog` gained an optional `errorText` shown as
`InputDecoration.errorText`. Editing clears it, so the retry hint does not
follow the user's correction. Accepting still has no side effect until Rust
verifies the invite — verification and dialing remain one Rust operation.

## Tests

`settings_direct_invite_test.dart` now asserts the rejected text is still in
the field after the error, in addition to the surfaced Rust error. The shared
dialog's existing disposal and empty-submit tests are unchanged.

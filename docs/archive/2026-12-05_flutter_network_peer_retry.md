# Flutter network-peer dialog keeps a rejected address

**Date:** 2026-12-05

## Problem

The Settings "Add network peer" dialog closed before `addNetworkPeer` ran. Rust
validated the multiaddr after the dialog was gone, so a rejected address was
lost and only a SnackBar described the error. The TUI prompt has always kept a
rejected address open for correction.

## Change

`_addNetworkPeer` retries in a loop: it re-opens `_NetworkPeerDialog` with the
previous kind, address and Rust's error, then calls `addNetworkPeer` again only
after a non-empty submit. `_NetworkPeerDialog` now accepts `initialKind`,
`initialAddress` and `errorText`; the error renders through the field's
`InputDecoration.errorText` and clears when the text is edited. A successful
save still refreshes the list and shows the "applies on next node start"
notice; Cancel leaves everything unchanged.

## Tests

`settings_network_peers_test.dart` now asserts the rejected address is still in
the field, on top of the existing "no row added" and error-message checks.

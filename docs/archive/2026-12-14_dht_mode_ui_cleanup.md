# DHT mode 3-state + hide dead announcement UI

## Outcome

- Added a canonical DHT/discovery mode (`off` / `public` / `private`) in Rust
  settings with legacy-key migration (`lan_only` / `public_dht`) and synced
  legacy writes for downgrade safety (`src/settings.rs`).
- Exposed `getDhtMode` / `setDhtMode` through the Rust API, web dispatch, and
  FRB-generated bindings (`src/api/mod.rs`, `src/web/methods.rs`,
  `src/frb_generated.rs`, Flutter `NodeApi` impls).
- Replaced the Flutter Settings LAN-only + public-DHT toggles with a 3-state
  DHT mode selector; DHT announcement details are shown only in `private` mode
  (`apps/flutter_app/lib/src/screens/settings.dart`).
- TUI Settings shows one DHT mode row (`m`/`l`/`p` cycle) and hides the DHT
  announcement row unless mode is `private` (`src/bin/tui/settings_actions.rs`,
  `src/tui_render/settings.rs`).
- Public IPFS DHT custom `/p2p-chat/peer/...` record announcement remains
  disabled (public DHT rejects custom records; peer routing is used).

## Evidence

- `cargo check --lib`
- `cargo check --bin p2p_chat_tui`
- `cd apps/flutter_app && flutter test test/widget/public_dht_test.dart`

# Location sharing

Location sharing is a DM feature (not a broadcast/group feature). Rust owns
validation, the canonical message format, cadence/expiry decisions, recipient
resolution, track parsing and export rendering. Frontends only sample sensors,
render Rust-provided text/rows, and pass epoch seconds to Rust helpers.

## User stories

- As a user, I can share a one-time location in a DM so a contact gets a
  canonical map link/body.
- As a user, I can share a continued location session (limited or unlimited) so
  updates continue while I move, with Rust deciding when a sample/send is due
  and when the session is active.
- As a user, when location is unavailable or permission is denied, I see a
  clear reason instead of silent failure.
- As a user, I can view/export a received device location track as GPX.

## Canonical rules (Rust)

- `src/location.rs` is the source of truth for location policy/text:
  - canonical body builder/parser (`[Location] ...`) and map URL
  - coordinate/accuracy/cadence validation and session-active/due decisions
  - recipient resolution to other devices bound to the local user
  - track point rows, capped track URL, and GPX rendering
  - canonical device/browser unavailable reason strings
- `src/api/location.rs` exposes the FRB surface; `src/web/methods/location.rs`
  mirrors the same methods for the web transport.
- `src/mobile_node/chat.rs` stores/loads location-bearing DM messages as normal
  DM rows; track loading is device-scoped by sender peer id.

## Frontend responsibilities

- Flutter (`apps/flutter_app/lib/src/util/location*.dart`,
  `screens/location_share.dart`, `screens/location_track.dart`) samples device
  fixes/motion, asks Rust for validation/cadence decisions, and displays
  Rust-rendered track rows/GPX.
- Android sensor permission/sampling is platform code (`LocationSensor.kt`);
  policy and user-facing reason strings remain Rust-owned.
- TUI exports/previews the same device-scoped track using Rust formatting.

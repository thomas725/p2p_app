# Web (browser + Rust server) and TUI-only-tab parity analysis

Companion to `docs/sweep_plan.md` Phase A. Records two things the user asked
to settle: (1) whether the web frontend's rejected share operations are a real
gap, and (2) whether the TUI-only tabs (Info, Shares) hide features Flutter
lacks.

## 1. Web share operations are a gap, not a "by design" limit

The browser is a display client over a Rust node server
(`docs/web_frontend.md`). Today `src/web/methods.rs` rejects `bindShare`,
`snapshotShare` and `addFilesToShare` with `WEB_LOCAL_SHARE_ROOT_UNSUPPORTED`,
and `createShare` forces `local_root = None`. That makes the web frontend unable
to participate in folder sync at all, which breaks feature parity for the share
lane.

The right model is **browser + server as one unit**: the server owns a managed
folder on disk, the browser manages it over HTTP. Concretely:

- **One-time share (send a file):** browser uploads bytes to the server
  (`POST /api/upload` already exists for attachments); the server stores the
  blob, builds a manifest revision, and publishes it through the swarm handler.
  No server-local path is needed from the client.
- **Ongoing sync / read-write share:** the server keeps a managed folder per
  share (`<db>.shares/<share_id>/` or similar). The browser gets a small file
  manager UI over that folder: list, upload, download, delete, rename, move,
  create subfolder. The server applies the resulting manifest through the same
  `accept_submitted_manifest` path the native frontends use, so ACLs and
  revision checks stay in Rust.

Implementation sketch (not yet done):
- Add `GET/POST/DELETE/... /api/shares/{id}/files[/{path}]` endpoints in
  `src/web/mod.rs` that operate on the share's managed folder, reusing
  `shares::apply_manifest` / `files::store_path_for`.
- Add a Flutter-web-only file manager widget (or reuse the existing share
  detail screen with an injected HTTP-backed picker) that calls these endpoints.
- Keep `bindShare`/`snapshotShare` rejection for *arbitrary server paths* (that
  stays a path-escape guard), but allow the managed-folder operations.
- Add dispatch tests in `tests/unit/unit_web_mod.rs` for each new endpoint.

Status: **open (P-A-web-01)** — feature gap, not "by design".

## 2. TUI-only tabs vs Flutter

The TUI has two tabs Flutter does not render as tabs: `Info` (display label for
`TabContent::Settings`) and `Shares` (suffix tab). Neither hides a feature
Flutter lacks; both reorganise features Flutter reaches through its Settings
screen.

### Info tab (two-pane: Settings | Info)
TUI content (left pane): nickname, LAN, theme, notifications, network peers,
public DHT, bootstrap/relay peers.
TUI content (right pane): identity (user id, bound devices), status, network
details (interfaces, reachability, AutoNAT, DCUtR, relay, Kademlia, DHT
announcements), peer quality (RTT/loss), last connection lost.

Flutter equivalent: `SettingsScreen` (scrollable) exposes every one of these:
identity card (`getMyUserId`/`getUserDevices`), network peers card, public DHT
card, network details card (`getNetworkDetails`), peer quality (PeerInfo card),
last-connection-lost row. The two-pane layout is a TUI ergonomics choice; no
feature gap.

### Shares tab (suffix)
TUI: share list, detail (manifest, grants, visibility), create, bind/clear
folder, snapshot, add files (with symlink override), publish deletions, delete
share, discovery (f/j/k/Enter), re-advertise, manifest refresh, grant editor.

Flutter equivalent: `ShareListScreen` reached from Settings → "File shares",
with `ShareDetailScreen`, grant editor, discovery route, network actions,
publish-snapshot and delete-publish flows. Feature set matches; only the entry
point differs (tab vs. settings row).

### Verdict
No feature gap. The TUI tabs are **presentation differences**, not missing
features. The one real gap is the web share file manager (section 1).

## Consequence for the sweep

- Phase A matrix row "Shares: add files / web" should change from `W (by
  design)` to `❌` (open, P-A-web-01) until the upload + managed-folder work
  ships.
- Everything else in the matrix stays ✅ or `W (by design)` with a documented
  reason.

# Frontend parity (TUI ↔ Flutter)

Status matrix for the two supported frontends (TUI + Flutter). The web frontend
is a display client over the same Rust node and is noted only where it differs.
This is a living doc: update it in the same commit as a parity change.

Legend: ✅ parity / present, ⚠️ partial or different UX, ❌ missing, `N/A` not applicable.

## Core

| Area | TUI | Flutter | Notes |
|---|---:|---:|---|
| Broadcast chat (send/receive/history) | ✅ | ✅ | Same Rust message model. |
| DM chat | ✅ | ✅ | |
| Group chat (create/join/leave/invite) | ✅ | ✅ | |
| Replies / reactions / edit / delete-local | ✅ | ✅ | |
| Delivery/latency display | ✅ | ✅ | Rust-owned formatting. |
| Attachments | ✅ | ✅ | |
| Unread counts / jump to latest | ✅ | ✅ | TUI keyboard; Flutter button/banner. |
| Message-history search | ✅ | ✅ | Same Rust scoped query (`search_chat_messages`); TUI `Ctrl+F` + `j`/`k`/Enter jump, Flutter search dialog + tap-to-jump. |
| Logs view/copy/clear | ✅ | ✅ | |

## People / identity

| Area | TUI | Flutter | Notes |
|---|---:|---:|---|
| Contacts (friends/requests/discovered) | ✅ | ✅ | Rust-owned sort/filter/labels. |
| Contact search | ✅ | ✅ | |
| Peer info/stats | ✅ | ✅ | |
| Device binding/linking | ✅ | ✅ | |
| Direct invite generate/copy | ✅ | ✅ | |
| Direct invite paste/accept | ✅ | ✅ | |
| Direct invite QR render | ❌ | ✅ | Terminal limitation for TUI. |
| Direct invite QR scan (camera) | ❌ | ✅ | Terminal limitation for TUI; Flutter uses camera seam. |

## Shares / location / calls

| Area | TUI | Flutter | Notes |
|---|---:|---:|---|
| File shares (list/detail/grants/snapshot/publish/discovery) | ✅ | ✅ | Web is display-client limited for local paths. |
| Location sharing/track | ✅ | ✅ | Rust-owned policy/rows. |
| Calls signaling | ✅ | ✅ | |
| Call audio | ⚠️ | ⚠️ | TUI opt-in `tui-audio` (cpal); Flutter web/Android/Linux desktop adapters; native iOS/macOS/Windows transport-only. |

## Settings / system

| Area | TUI | Flutter | Notes |
|---|---:|---:|---|
| DHT/discovery mode + addresses | ✅ | ✅ | Mode subtitle/labels are Rust-owned (`fmt::dht_mode_subtitle` / NodeApi/web). |
| Network peers / dial / lookup | ✅ | ✅ | |
| Theme/accent | ✅ | ✅ | |
| Notifications settings | ✅ | ✅ | Platform delivery differs. |
| DB encryption mode | ✅ | ✅ | Web-server/remote-transport gated where applicable. |
| First-run setup (DHT + encryption on remote transport) | ✅ | ✅ | Flutter combined dialog; TUI startup popup directs to Settings when unset. |
| In-app key/help overlay | ✅ (`?`) | ✅ | TUI `?` popup; Flutter Settings → Help / controls dialog. |

## Known platform limitations (not parity bugs)

- Web frontend is a display client, not a libp2p node.
- QR camera scan requires a camera-capable Flutter platform; TUI cannot scan cameras.
- Call audio is adapter-dependent per platform (see Calls row).

## Next parity candidates (reasonable effort)

1. Keep this matrix updated with every parity change.

# Web frontend — Flutter Web as a display client over a node server

**Status: shipped.** This document records the decision and the wire
protocol. The code (`src/web/`, `apps/flutter_app/lib/src/data/http_node_api.dart`)
is the authority for current behaviour.

## Decision

The web frontend keeps the **node native on the server machine** and makes the browser a
pure display client:

- **Rust**: new `web` cargo feature (in `default`) adding an **axum** HTTP+WebSocket server
  (`src/web/`) that mirrors the whole FRB surface (`src/api/mod.rs` + the `mobile_api`
  helpers) as JSON methods over one WebSocket. Attachment bytes move over plain HTTP
  (upload `POST /api/upload`, download `GET /api/files/{file_id}`). The Flutter web build is
  served as static assets from the same origin. New binary `p2p_chat_server` starts the node
  exactly like the mobile path (`mobile_node::start_node_auto`: provisioning, group
  re-subscribe, GC sweep) and then serves.
- **Flutter**: screens keep their generated model types but call through a new `NodeApi`
  abstraction (`lib/src/data/node_api.dart`): `FrbNodeApi` (in-process FRB — unchanged
  Android behavior) and `HttpNodeApi` (WS/HTTP JSON — used when `kIsWeb`). Same screens,
  same Rust sorting/validation, zero WASM compilation of the core.

This was chosen over (a) a full WASM node in the browser and (b) naive Flutter-Web-with-FRB
because both require porting libp2p TCP/QUIC, mDNS, diesel/SQLite and the disk blob store
to WASM — a multi-week effort losing features — while the server-client split keeps 100 %
feature parity with TUI and mobile from day one.

## Wire protocol (WebSocket `/ws`)

- Request:  `{"id": <int>, "method": "<name>", "params": <any>}`
- Response: `{"id": <int>, "ok": <result>}` or `{"id": <int>, "err": "<message>"}`
- Push:     `{"event": <SwarmEventJson>}` (server polls the node's event queue at 50 ms and
  pushes; replaces Flutter's 200 ms `pollEvent` loop on web)

Method names mirror the FRB function names 1:1 (`loadDmMessages`, `saveOutgoingDm`,
`deleteMessage`, `getContactsWithStats`, …) so the Dart `HttpNodeApi` is a
mechanical mapping.

## HTTP routes

- `POST /api/upload?name=<filename>` — raw bytes body → stored content-addressed →
  `{"attachment": MessageAttachment}`.
- `GET /api/files/{file_id}` — blob download (Content-Type from name, attachment filename).
- `GET /api/status` — liveness for dev tooling.
- Static SPA: `--assets <dir>` serves the `flutter build web` output with index.html
  fallback for client-side routes.

## Security model

Single-user, shared-secret, browser-native: **HTTP Basic auth** (`RFC 7617`).

- Default bind `127.0.0.1` — no credentials required, same trust model as the TUI.
- Set `--password <secret>` (or, preferably, `P2P_WEB_PASSWORD`) to enable auth.
  The username is `p2p` unless `--user` / `P2P_WEB_USER` overrides it.
- The gate covers **everything**: `/ws`, `/api/*`, *and* the static SPA. A
  browser is challenged (`401` + `WWW-Authenticate: Basic realm="p2p_app"`)
  before it can load a single asset, and the browser's own credential dialog —
  not an app-provided login form — collects the secret.
- A successful login mints the `p2p_web_session` cookie
  (`HttpOnly; SameSite=Strict; Path=/`, 7-day `Max-Age`, refreshed on each
  login). It exists because **JavaScript cannot set headers on a `WebSocket`
  handshake**: the cookie rides the `/ws` upgrade and every attachment route,
  so the SPA never sees the password and never puts it in a URL.
- The cookie value is `expiry.MAC`, where the MAC is
  `SHA-256("p2p-web-session" ‖ user ‖ password ‖ expiry)`. Sessions are
  therefore **stateless** (nothing to store or prune) and **rotating the
  password invalidates every session**. Both the MAC and the Basic credential
  comparison hash to fixed-length digests before the constant-time check, so
  neither content nor secret length leaks through timing.
- With auth enabled, the `/ws` upgrade also checks that a browser `Origin`
  header matches the request `Host`, rejecting cross-site hijack (CSWSH)
  attempts that ride on cached Basic credentials. Non-browser clients (no
  `Origin`) are unaffected; the SPA connects same-origin by default.
- Attachments are accepted only as descriptors returned by `/api/upload`. The
  outgoing-send methods deliberately do **not** accept a server-local path, so
  a client cannot read arbitrary files off the server through the JSON surface.
- Secrets never appear in a URL: the old `?token=` query parameter is gone, so
  nothing lands in browser history, `Referer` headers, or proxy access logs.
- **There is no TLS of its own.** Basic credentials are base64 (not encrypted),
  so on an untrusted LAN put the server behind a TLS-terminating reverse proxy
  and bind it to loopback. `Secure` is deliberately not set on the cookie —
  that would break plain-HTTP LAN use.

Programmatic clients (curl, scripts, health checks) use the same credentials:

```bash
curl -u p2p:"$P2P_WEB_PASSWORD" http://127.0.0.1:8080/api/status
```

## Rust touch points

- `Cargo.toml`: `web` pulls in `dep:axum`, `dep:tower-http`, `dep:base64`,
  `dep:subtle`, `tokio/signal`, `dep:futures-util` and `mobile` (and is itself in
  `default`); `[[bin]] p2p_chat_server` declares
  `required-features = ["web"]`. `base64` and `subtle` were already in the tree;
  they are the Basic decoding and the constant-time comparison for the auth gate.
- Wire structs gain `Serialize` (+ `Deserialize` for sort inputs) — no FRB impact
  (`rust_input` is `api,mobile_api,mobile_node`; new fns stay `pub(crate)`).
- `files::store_outgoing_bytes` (upload handler), `mobile_node::save_outgoing_*_with_attachment`
  (path-based variants delegate to these).

## Flutter touch points

- `lib/src/data/node_api.dart` (interface), `frb_node_api.dart`, `http_node_api.dart`.
- `event_bus.dart` delegates event pumping to `NodeApi.startEventPump`.
- `attachments.dart`: web pick → HTTP upload; web open → browser download URL.
- `main.dart`/`home.dart`: `kIsWeb` boot branch (no FRB init, connect `HttpNodeApi` to
  same-origin `/ws`).
- New deps: `web_socket_channel`, `http`, `url_launcher`.

## Status

Implemented and verified end to end:

- Rust: `web` feature + `src/web/{mod,methods}.rs` (WS dispatch + HTTP routes), the
  `p2p_chat_server` binary, and unit tests inside `src/web/mod.rs` / `src/api/mod.rs`.
- Flutter: `NodeApi` abstraction with `FrbNodeApi`/`HttpNodeApi`/`FakeNodeApi`, the `kIsWeb`
  boot branch, web attachment pick/open, plus Dart transport tests.
- Every FRB-exposed method has a matching server arm. A generated-source guard in
  `src/web/mod.rs` parses the `wire__crate__…_impl` functions from `frb_generated.rs`,
  converts them to Dart method names and asserts each appears in `src/web/methods.rs`;
  only four native-only wires are exempt (Flutter bootstrap/poll, peer-id probe and the
  local attachment path, which web replaces with `/api/files/{file_id}`). The no-param
  arms keep their explicit drift list, and every parameterised arm is covered by a
  `methods::dispatch(name, Null)` routing test asserting `invalid params:`.
- Feature surface equals the union of the TUI and Flutter feature sets (group leave, per-peer
  local nickname, calls, device binding, files/attachments, backfill, stats), plus the Rust
  share-store facade (`createShare`, `listShares`, visibility, grants, manifests,
  `reviseShareManifestForDeletion`, offer re-advertising, publish), exposed
  through the same `NodeApi` on both Dart transports via
  `lib/src/data/shares_json.dart`. Re-advertising takes only IDs and deletion
  revisions take only a share id plus selected paths: Rust builds the canonical
  offer and the next manifest, so the browser never authors a `ShareOffer` or a
  manifest revision. Web calls cannot pass a server-local path:
  `createShare`/`snapshotShare` reject such parameters before touching the DB,
  `bindShare` is rejected outright (a browser has no folder to bind), and
  `addFilesToShare` takes the same `allowSymlinks` field as native for API consistency but is rejected because browsers cannot name server-local paths. Share
  objects use camelCase at the browser/event boundary — `src/shares_json.rs`
  converts explicitly so a name mismatch cannot silently default every field;
  the domain types stay snake_case for the wire protocol and stored JSON.
  `saveShareManifest` is also native-only: the raw store write skips ACLs and
  `base_revision` checks, so web clients must use `publishShareSnapshot`.

Verified by the in-module tests in `src/web/mod.rs`: frame protocol, every routed
method, the HTTP routes, HTTP Basic (denied / wrong pair / accepted + `Set-Cookie`),
session-cookie round trip with forged, expired and garbage values rejected, static-asset
gating, and a real `tokio-tungstenite` WebSocket upgrade authenticated by the session
cookie (and refused without one).

`flutter build web` prints a `Wasm dry run failed … invalid_runtime_check_with_js_interop_types`
warning from **flutter_rust_bridge 2.13.0 itself** (not this app's code); the build then
compiles to JS normally. Pass `--no-wasm-dry-run` to silence it.

## Building and running

```bash
scripts/build-all.sh              # TUI + web frontend in one go (release; --debug for a fast build)
scripts/build-web.sh              # web frontend only
./target/release/p2p_chat_tui     # the terminal frontend
./target/release/p2p_chat_server --assets apps/flutter_app/build/web
# Both frontends on ONE node (replaces the removed p2p_chat_combined binary):
./target/release/p2p_chat_tui --web --web-assets apps/flutter_app/build/web
# LAN exposure (auth required off loopback): the browser prompts for these
export P2P_WEB_PASSWORD='<secret>'   # P2P_WEB_USER defaults to `p2p`
./target/release/p2p_chat_server --bind 0.0.0.0 --assets apps/flutter_app/build/web
```

There are three modes:

| Mode | Build | Run |
|---|---|---|
| TUI only | `cargo build --bin p2p_chat_tui --no-default-features --features "tui,mobile,mdns,kad,relay,nat,quic,tracing,attachment-gc"` | `p2p_chat_tui` |
| Web server only | `cargo build --bin p2p_chat_server` | `p2p_chat_server --assets apps/flutter_app/build/web` |
| Both, one node | `cargo build --bin p2p_chat_tui` (default features include `web`) | `p2p_chat_tui --web --web-assets apps/flutter_app/build/web` |

TUI-only means web-free: the TUI-only build above leaves out the `web`
feature (and therefore the axum web server). The default feature set includes
`web`, so a plain `cargo build --bin p2p_chat_tui` is the "both, one node"
binary, not the TUI-only one. In that binary, `--web` serves the API on
`127.0.0.1:8080` (`--web-port` or `P2P_WEB_PORT`) and, with `--web-assets`
(or `P2P_WEB_ASSETS`), the Flutter bundle too, so the TUI and the browser
share one swarm in one process. `run_tui.sh` in the repo root runs the
web-free TUI-only build and forwards its arguments.

`scripts/build-all.sh` builds **both** desktop frontends: the TUI binary and the Flutter web
bundle, from a single `cargo build --bin p2p_chat_tui --bin p2p_chat_server` (one feature
resolution, shared dependency graph) plus `flutter build web`. The node stays native in the Rust
web server in both cases — the browser bundle is a display client only. `--tui-only` /
`--web-only` build one half. `--tui-audio` adds the opt-in `cpal` mic/speaker adapter to the TUI
and builds the server in a second invocation **without** it, so host audio libraries stay out of
the headless node (Linux needs `libasound2-dev` for that build).

## Out of scope

- Compiling the Rust core to WASM (browser-as-node); revisit only if a fully self-contained
  browser node is ever wanted.
- Device-level call audio on non-Android native Flutter targets. The μ-law
  media transport and the
  `startCallMedia`/`stopCallMedia`/`sendCallMedia`/`setCallMediaMute` JSON arms
  ship like every other frontend (in-process FRB on mobile, WS/HTTP in the
  browser). The **browser** owns a mic/speaker adapter (`getUserMedia` + Web
  Audio, raw `dart:js_interop`, no new deps; capture needs HTTPS/localhost), and
  **Android** owns one via `CallAudio.kt` (`AudioRecord`/`AudioTrack` at 16 kHz
  over two method channels). Both live under
  `apps/flutter_app/lib/src/util/call_audio*.dart`. The **TUI** has a `cpal`
  adapter behind the opt-in `tui-audio` feature (off by default, so server and
  Android builds stay free of host audio deps). Rust still owns framing, jitter
  and mute everywhere; adapters only move PCM.

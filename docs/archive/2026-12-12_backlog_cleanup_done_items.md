# Backlog cleanup — completed P1/P2 items archived (2026-12-12)

These items were recorded as done/shipped in `docs/backlog.md` but remained in
the live backlog body. They were moved here to keep the backlog focused on open
work. The authoritative per-feature records remain the linked archive docs.

## Flutter Linux desktop app (package + notifications + tray) — done (desktop-session tray click still manual)

The Flutter app already had a Linux desktop target (`apps/flutter_app/linux`, GTK) and CI builds it. Local build/package, notification fallback, and tray/minimize behavior are now implemented.

Scope:
- [x] Record the work and current gap here.
- [x] Add a local build/package script for the Flutter Linux desktop bundle (`flutter build linux` + bundled `libp2p_app.so`), and wire it into `scripts/build-all.sh` as an opt-in mode.
- [x] Make Linux desktop notifications reliable in the native Flutter build (keep best-effort sound; add a D-Bus/libnotify fallback path that works when `notify-send` is absent).
- [x] Add close/minimize-to-tray behavior on Linux desktop (tray icon with Show/Hide/Quit; closing the window hides to tray instead of exiting; quitting fully stops the node). Compile-verified in the GTK bundle; real tray click needs a desktop session.
- [x] Keep web/Android behavior unchanged; gate Linux-only code behind `isLinux` / native desktop checks.
- [x] Automated integration tests on Linux host for notification delivery/fallback (`apps/flutter_app/test/util/notifications_platform_linux_test.dart`, `linux_desktop_integration_test.dart`, `notifications_delivery_linux_test.dart`).
- [x] Automated tray smoke/integration test on Linux host (`scripts/test-linux-tray-smoke.sh`, headless Xvfb + GTK harness reusing `apps/flutter_app/linux/runner/tray_controller.h`) covering hide/minimize-to-tray, restore, close-to-tray, and quit.

Notes:
- Flutter Linux desktop is a native GTK build, so the Rust `libp2p_app.so` must be built and placed where `apps/flutter_app/linux/CMakeLists.txt` expects it (`target/release/libp2p_app.so`).
- System notifications on Linux remain best effort (no hard dependency on a desktop daemon in CI/headless runs).
- `scripts/build-linux-desktop.sh` builds the bundle; `scripts/build-all.sh --linux-desktop` includes it in the combined desktop build.

## Call media transport — transport shipped; browser + Android + Linux desktop + TUI adapters shipped; iOS/macOS/Windows waived

The transport half of US-044 shipped: G.711 μ-law voice frames over a dedicated
`/p2p-chat/call-media/1.0.0` lane, with Rust owning the session, jitter buffer
and mute state in `src/call_media.rs`. Both frontends hand raw 16 kHz mono PCM
to Rust and receive decoded PCM back. Full record:
[`2026-11-22_call_media_transport.md`](2026-11-22_call_media_transport.md).

Three Flutter device adapters now exist under
`apps/flutter_app/lib/src/util/call_audio*.dart`, all wired in `CallScreen`:

- **Flutter web browser** — `getUserMedia` + Web Audio capture resampled to
  16 kHz mono i16 frames, and `AudioBufferSourceNode` playback. Raw
  `dart:js_interop`, no new dependencies. Capture needs a secure context
  (HTTPS/localhost), so an HTTP LAN deployment gets playback only plus an
  actionable capture-error line.
- **Android** — `CallAudio.kt` drives `AudioRecord`/`AudioTrack` at the wire rate
  (16 kHz mono, no resampler) over two method channels (commands Dart->native,
  `pcm` events native->Dart). `RECORD_AUDIO` is requested at call start; denial
  still leaves playback running and shows an actionable error. Capture is
  activity-scoped — backgrounding the app ends it rather than leaving the mic
  open (no microphone foreground-service type).

- **Linux desktop (PipeWire)** — `call_audio_platform_linux.dart` drives
  `pw-record`/`pw-play` as child processes with raw 16 kHz mono s16le PCM, so
  no resampling or new dependency is needed. Capture failure leaves playback
  running and shows an actionable error (the same contract as Android). The
  command names are overridable for tests; the adapter is selected only on
  native Linux (`Platform.isLinux`) and never enters the web build.

- **TUI (opt-in)** — `src/bin/tui/call_audio.rs` drives `cpal`
  capture/playback on a dedicated thread, resampling the device rate to the
  16 kHz mono wire format and back. It lives behind the new `tui-audio`
  feature, which is deliberately **not** in `default` or `tui`: without it the
  TUI compiles a no-op handle (the frame counter remains the transport signal),
  and the headless server and Android library compile no audio code or `cpal`
  dependency at all. `scripts/build-all.sh --tui-audio` enables it for the TUI
  only and builds the server separately; Linux needs `libasound2-dev`.

Rust still owns framing, jitter and mute in every case; the adapters only move
PCM.

Waived (device adapters, not protocol work — iOS/macOS/Windows need platform audio plugins):

- **iOS / macOS / Windows Flutter audio** — `call_audio_platform.dart` falls
  back to a no-op stub on these native targets; they get transport only. Linux
  desktop now has a real PipeWire adapter.
- **Background mic on Android** — would need a microphone-type foreground
  service (and its notification), deliberately not part of the activity-scoped
  adapter.
- The `calls` Cargo feature is still **empty** — signaling and transport are
  both un-gated. Do **not** gate either behind it; that happened once and was
  corrected.

## Notification sounds (US-027) and desktop notifications (US-028) — shipped

Rust owns the notification payload, policy and display text; the TUI, Android
and browser are thin delivery adapters with one shared focus-suppression rule.
Full record: [`2026-11-21_notifications.md`](2026-11-21_notifications.md).

## Direct-invite QR (Flutter) — shipped

- Generate direct invite renders a QR code (qr_flutter, with text fallback).
- Accept direct invite can scan a QR code from camera (mobile_scanner seam; Android CAMERA permission declared, not required).

## Contacts tab parity (TUI) — shipped

- TUI contacts now show Friends/Requests/Discovered structure with friend-first ordering, a Friend requests block (including empty state), `Friends (N)` / `Discovered peers (M)` headers, and explicit empty-state rows (`9e9efc10`, `d829b1da`, `5b3eb4a1`, `706c1b7e`, `91428d2e`, `a86354c3`).

## FRB lib-test link conflict / codegen mismatch — fixed

- `mod frb_generated` is gated with `#[cfg(all(feature = "mobile", not(test)))]`, so the lib test harness no longer links duplicate FRB dispatchers; full `--lib` suite runs.
- FRB 2.13.0 regenerate path is stable again after API-shape fixes (notices submodules visibility, hand-written Dart import updates); `flutter analyze` and the Flutter test suite pass.

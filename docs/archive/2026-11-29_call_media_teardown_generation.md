> **ARCHIVED** — historical record, not current behaviour.

# Call media teardown survives an in-flight start (2026-11-29)

`CallScreen` opened the Rust media session and the device adapter as two
sequential awaits. A hang-up during either await ran teardown first; the start
then resumed and opened the microphone *after* the call had ended. Late PCM
callbacks could also reach Rust because the send guard only checked the phase,
which was still `inCall` until the route popped.

The screen now owns a `_mediaGeneration` counter. Every start captures it, and
each await rechecks it before touching the device. A stop invalidates the
generation synchronously; a start that opened the device after teardown is
closed again, while a newer session's adapter is left alone. `sendPcm` and
inbound audio playback both require a live media session, so callbacks from a
stale open are inert.

The browser adapter already had its own generation checks for the permission
prompt; this adds the screen-level guarantee for both transports and both exit
paths (hang-up and dispose).

## Verification

- `hang-up during a pending Rust start never opens the device` holds the
  `startCallMedia` seam open, hangs up, then releases it and asserts the
  adapter never starts.
- `hang-up during adapter open closes the late device and drops PCM` holds the
  device `start` open, hangs up, releases it, and asserts a second `stop` plus
  no PCM forwarded by the stale callback.
- Flutter analyze and the full widget suite pass.

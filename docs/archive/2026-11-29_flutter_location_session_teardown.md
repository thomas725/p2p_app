> **ARCHIVED** — historical record, not current behaviour.

# Location sessions survive disposal races (2026-11-29)

`LocationSessionController.dispose()` used to finalize only when a session was
active and idle. A DM screen popped while `startContinued()` or `tick()` was
awaiting permission, a sensor fix, a Rust cadence call or a send left `busy =
true`: `dispose()` did nothing, and the in-flight continuation could then
activate the session, sample the sensor, send a non-final fix and install a
repeating timer after the screen was gone.

Disposal is now a request recorded before teardown, not a best-effort snapshot
check:

- Every asynchronous step in `start` and `tick` re-checks disposal. Normal work
  is abandoned; no timer is installed and no further sensor/network work starts
  once the screen is gone.
- A coalesced `_finishFuture` owns teardown. Adapter close and `onFinished`
  happen exactly once, even when `dispose()` races an in-flight operation or is
  called repeatedly.
- A continued session still emits one final marker so recipients are not left
  waiting. A one-shot's initial send already is that marker: claiming the final
  before the Rust build prevents a second final when disposal lands mid-send.
- Post-dispose operator errors are suppressed; live callbacks are already
  guarded by the owning screen.

## Verification

- Four unit regressions cover disposal during permission, during a one-shot
  final send, during a continued tick's normal send, and repeated
  `stop`/`dispose` calls. They assert no post-dispose activation, one close and
  one `onFinished`, and exactly one final marker where owed.
- `dart format` touched only the controller and its test suite;
  `flutter analyze` reported no issues; focused suite 10/10 and full
  `flutter test` 335/335 passed.
- No FRB or web binding changed, so dispatch parity is unaffected.

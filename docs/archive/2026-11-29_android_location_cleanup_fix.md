> **ARCHIVED** — historical record, not current behaviour.

# Android location-update cleanup fixed (2026-11-29)

The nightly APK build exposed a Kotlin compile error that the main Rust/Flutter
gates do not cover. `LocationSensor.stopLocationRequest()` called
`LocationManager.unregisterListener(listener)`, but `unregisterListener` belongs
to `SensorManager`; `LocationManager` has no such method. The release build
failed at `:app:compileReleaseKotlin` with an unresolved-reference error and a
spurious type-inference error on the enclosing `let`.

The cleanup now uses `LocationManager.removeUpdates(listener)`, the exact inverse
of the `requestLocationUpdates(provider, minTime, minDistance, listener, looper)`
call made by `requestFromManager`. The sensor path still uses
`SensorManager.unregisterListener`. Cleanup is best-effort: a failure to remove
updates must not strand the pending Dart method-channel reply, so it is caught
and the request state is cleared unconditionally.

No Dart, Rust, wire, or policy code changed. A timed-out fix, a delivered fix,
and `close()` all keep their previous behavior; the Android build is simply
valid again.

## Verification

- `flutter analyze`
- `flutter test`
- `python3 scripts/check_docs_links.py`
- Nightly APK workflow rerun after the push (the only gate that compiles the
  production Kotlin source)

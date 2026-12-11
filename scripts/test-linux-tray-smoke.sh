#!/usr/bin/env bash
# Automated smoke/integration test for the Linux desktop tray controller.
#
# Runs a small GTK harness under Xvfb that exercises the same tray/window state
# machine used by apps/flutter_app/linux/runner/my_application.cc:
# show -> hide (minimize to tray) -> show (restore) -> close (hidden to tray)
# -> quit. This proves the close-to-tray/minimize/restore/quit behavior on a
# real Linux GTK/X11 session without needing a full Flutter engine.
#
# Usage:
#   scripts/test-linux-tray-smoke.sh
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

for cmd in Xvfb gcc pkg-config; do
  command -v "$cmd" >/dev/null 2>&1 || {
    printf 'error: required command not found: %s\n' "$cmd" >&2
    exit 1
  }
done

tmpdir=$(mktemp -d)
cleanup() { rm -rf "$tmpdir"; }
trap cleanup EXIT

cat >"$tmpdir/run.sh" <<'INNER'
set -euo pipefail
export DISPLAY=:99
Xvfb :99 -screen 0 1024x768x24 >/tmp/xvfb.log 2>&1 &
xvfb_pid=$!
trap 'kill "$xvfb_pid" 2>/dev/null || true; wait "$xvfb_pid" 2>/dev/null || true' EXIT
# Give Xvfb a moment to come up.
for _ in 1 2 3 4 5; do
  if [ -S /tmp/.X11-unix/X99 ] || xdpyinfo -display :99 >/dev/null 2>&1; then
    break
  fi
  sleep 0.2
done

"$1" --selftest
INNER
chmod +x "$tmpdir/run.sh"

src=apps/flutter_app/linux/runner/tray_smoke_test.c
bin="$tmpdir/tray_smoke_test"

printf '==> building tray smoke harness\n'
gcc -O2 -Wall -Werror -Iapps/flutter_app/linux/runner -o "$bin" "$src" $(pkg-config --cflags --libs gtk+-3.0)

printf '==> running tray smoke harness under Xvfb\n'
out="$tmpdir/out.txt"
"$tmpdir/run.sh" "$bin" >"$out" 2>"$tmpdir/err.txt" || {
  printf 'FAIL: harness exited non-zero\n' >&2
  printf '%s\n' '--- stdout ---' >&2
  cat "$out" >&2 || true
  printf '--- stderr ---\n' >&2
  cat "$tmpdir/err.txt" >&2 || true
  exit 1
}

printf '%s\n' '--- stdout ---'
cat "$out"

# Assert the expected state transitions.
grep -q '^TRAY=yes$' "$out" || { echo 'FAIL: tray icon not created' >&2; exit 1; }
grep -q '^TRAY_EMBEDDED=yes$' "$out" || { echo 'FAIL: tray icon not marked embedded for smoke test' >&2; exit 1; }
grep -q '^READY$' "$out" || { echo 'FAIL: harness not ready' >&2; exit 1; }
grep -q '^WINDOW_VISIBLE=1$' "$out" || { echo 'FAIL: window never shown' >&2; exit 1; }
grep -q '^WINDOW_VISIBLE=0$' "$out" || { echo 'FAIL: window never hidden (minimize-to-tray)' >&2; exit 1; }
# show after hide
awk '/WINDOW_VISIBLE=0/{seen=1} seen && /WINDOW_VISIBLE=1/{ok=1} END{exit ok?0:1}' "$out" \
  || { echo 'FAIL: window was not restored after hide' >&2; exit 1; }
grep -q '^CLOSE_ACTION=hide$' "$out" || { echo 'FAIL: close button did not hide to tray' >&2; exit 1; }
grep -q '^QUITTING=1$' "$out" || { echo 'FAIL: quit action did not set quitting state' >&2; exit 1; }
grep -q '^DONE$' "$out" || { echo 'FAIL: harness did not exit cleanly' >&2; exit 1; }

printf 'PASS: linux tray smoke test\n'

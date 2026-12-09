#!/usr/bin/env bash
# Build the Flutter Linux desktop (GTK) bundle.
#
# The Linux Flutter runner bundles the Rust native library from
# target/release/libp2p_app.so (see apps/flutter_app/linux/CMakeLists.txt), so
# this script builds that cdylib first, then runs `flutter build linux`.
#
# Usage:
#   scripts/build-linux-desktop.sh            # release bundle
#   scripts/build-linux-desktop.sh --debug    # debug bundle (still needs the
#                                             # release cdylib unless you copy it)
#
# Output:
#   apps/flutter_app/build/linux/x64/release/bundle/
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

profile=release
flutter_flags=()

usage() {
    awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "${BASH_SOURCE[0]}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --debug)
            profile=debug
            flutter_flags=(--debug)
            ;;
        --release)
            profile=release
            flutter_flags=()
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            printf 'unknown option: %s\n\n' "$1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

command -v cargo >/dev/null 2>&1 || { printf 'error: cargo not found in PATH\n' >&2; exit 1; }
command -v flutter >/dev/null 2>&1 || { printf 'error: flutter not found in PATH\n' >&2; exit 1; }

# The GTK bundle always loads libp2p_app.so from target/release (CMake installs
# it from that fixed location). Build the release cdylib unless it already exists.
if [[ ! -f target/release/libp2p_app.so ]]; then
    printf '==> cargo build --lib --release (libp2p_app.so for the Flutter Linux bundle)\n'
    cargo build --lib --release
else
    printf '==> reusing existing target/release/libp2p_app.so (rebuild with: cargo build --lib --release)\n'
fi

printf '==> flutter pub get\n'
(cd apps/flutter_app && flutter pub get)

printf '==> flutter build linux (%s)\n' "$profile"
(cd apps/flutter_app && flutter build linux "${flutter_flags[@]}")

bundle_dir="apps/flutter_app/build/linux/x64/${profile}/bundle"
if [[ ! -d "$bundle_dir" ]]; then
    # Flutter may place debug bundles under debug/; fall back to release layout.
    bundle_dir="apps/flutter_app/build/linux/x64/release/bundle"
fi

# Belt-and-suspenders: ensure the Rust cdylib is present in the bundle.
# CMake installs it from target/release/libp2p_app.so, but copy it explicitly
# so a stale/missing CMake install can't produce a bundle that fails at runtime
# with "Failed to load dynamic library 'libp2p_app.so'".
mkdir -p "${bundle_dir}/lib"
cp -f target/release/libp2p_app.so "${bundle_dir}/lib/libp2p_app.so" 
printf '\nBuilt Flutter Linux desktop bundle:\n'
printf '  %s/%s/p2p_app_flutter\n' "$repo_root" "$bundle_dir"
printf '\nRun it (from the repo root so the default DB path resolves as usual):\n'
printf '  ./%s/p2p_app_flutter\n' "$bundle_dir" 

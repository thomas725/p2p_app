#!/usr/bin/env bash
# Build the Flutter Linux desktop (GTK) bundle.
#
# The Linux Flutter runner bundles the Rust native library from
# target/release/libp2p_app.so (see apps/flutter_app/linux/CMakeLists.txt), so
# this script builds that cdylib first, then runs `flutter build linux`.
#
# Usage:
#   scripts/build-linux-desktop.sh              # release bundle (rebuilds Rust lib)
#   scripts/build-linux-desktop.sh --debug      # debug bundle
#   scripts/build-linux-desktop.sh --reuse-lib  # skip cargo build (faster, but
#                                                # risky if Rust code changed)
#   scripts/build-linux-desktop.sh --tox        # include Tox interop (builds
#                                                # Zoxcore toxcore if needed)
#
# Output:
#   apps/flutter_app/build/linux/x64/<profile>/bundle/
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

profile=release
flutter_flags=()
reuse_lib=0
tox=0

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
        --reuse-lib)
            reuse_lib=1
            ;;
        --tox)
            tox=1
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

tox_prefix="${TOXCORE_PREFIX:-$repo_root/target/toxcore/prefix}"
tox_lib_dir="$tox_prefix/lib64"
if [[ $tox -eq 1 && ! -f "$tox_lib_dir/libtoxcore.so" ]]; then
    printf '==> building Zoxcore toxcore (missing %s)\n' "$tox_lib_dir/libtoxcore.so"
    "$repo_root/scripts/build-toxcore.sh"
fi

# The GTK bundle loads libp2p_app.so (FRB stem "p2p_app") via dlopen.
# Always rebuild by default so the .so cannot be stale relative to the Dart
# FRB bindings (a stale .so causes "Content hash ... different from Rust side").
if [[ $reuse_lib -eq 1 && -f target/release/libp2p_app.so ]]; then
    printf '==> reusing existing target/release/libp2p_app.so (--reuse-lib; risky if Rust changed)\n'
else
    if [[ $tox -eq 1 ]]; then
        printf '==> cargo build --lib --release --features tox (libp2p_app.so with Tox interop)\n'
        TOXCORE_LIB_DIR="$tox_lib_dir" TOXCORE_INCLUDE_DIR="$tox_prefix/include" cargo build --lib --release --features tox
    else
        printf '==> cargo build --lib --release (libp2p_app.so for the Flutter Linux bundle)\n'
        cargo build --lib --release
    fi
fi

printf '==> flutter pub get\n'
(cd apps/flutter_app && flutter pub get)

# CMake caches embed absolute source/build paths. This checkout can be reached
# via either /home/user/project or its btrfs mount path; drop a cache created
# through the other spelling instead of failing the Flutter build.
linux_build_dir="apps/flutter_app/build/linux/x64/${profile}"
cmake_cache="${linux_build_dir}/CMakeCache.txt"
expected_cmake_home="${repo_root}/apps/flutter_app/linux"
if [[ -f "$cmake_cache" ]] && ! grep -qx "CMAKE_HOME_DIRECTORY:INTERNAL=${expected_cmake_home}" "$cmake_cache"; then
    printf '==> removing stale CMake cache for %s (created for a different checkout path)\n' "$linux_build_dir"
    rm -f "$cmake_cache"
    rm -rf "${linux_build_dir}/CMakeFiles"
fi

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

# The Dart FFI (dlopen) resolves libp2p_app.so via the loader search path.
# Some Flutter engine builds do not include $ORIGIN/lib in their dlopen search
# context, so provide a small launcher that sets LD_LIBRARY_PATH.
launcher="${bundle_dir}/run-p2p-chat.sh"
sodium_lib_dir=""
if [[ $tox -eq 1 ]]; then
    sodium_lib_dir=$(find /nix/store -maxdepth 4 -name 'libsodium.so.26' -path '*1.0.22*' 2>/dev/null | head -1 || true)
    if [[ -n "$sodium_lib_dir" ]]; then sodium_lib_dir="$(dirname "$sodium_lib_dir")"; fi
fi
cat > "${launcher}" <<LAUNCH
#!/usr/bin/env bash
set -euo pipefail
here="\$(cd "\$(dirname "\${BASH_SOURCE[0]}")" && pwd)"
extra_libs=""
if [[ $tox -eq 1 && -d "$tox_lib_dir" ]]; then extra_libs="$tox_lib_dir:"; fi
if [[ -n "$sodium_lib_dir" && -d "$sodium_lib_dir" ]]; then extra_libs="$sodium_lib_dir:\${extra_libs}"; fi
export LD_LIBRARY_PATH="\${extra_libs}\${here}/lib\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
exec "\${here}/p2p_app_flutter" "\$@"
LAUNCH
chmod +x "${launcher}"
printf '\nBuilt Flutter Linux desktop bundle:\n'
printf '  %s/%s/p2p_app_flutter\n' "$repo_root" "$bundle_dir"
printf '\nRun it (recommended launcher sets LD_LIBRARY_PATH for libp2p_app.so):\n'
printf '  ./%s/run-p2p-chat.sh\n' "$bundle_dir"
printf '\nOr run the binary directly (from repo root) with the lib on the path:\n'
printf '  LD_LIBRARY_PATH=%s/%s/lib ./%s/p2p_app_flutter\n' "$repo_root" "$bundle_dir" "$bundle_dir" 

#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/vendor/c-toxcore"
WORK="$ROOT/target/toxcore/src"
BUILD="$ROOT/target/toxcore/build"
PREFIX="$ROOT/target/toxcore/prefix"

if [ ! -d "$SRC/toxcore" ]; then
  echo "vendor/c-toxcore missing; run: git submodule update --init --depth 1 vendor/c-toxcore" >&2
  exit 1
fi

rm -rf "$WORK"
mkdir -p "$ROOT/target/toxcore"
cp -R "$SRC" "$WORK"
python3 -c "
p='$WORK/toxcore/group_chats.c'
s=open(p).read()
old='#include <string.h>'
if '#include <stdio.h>' not in s:
    s=s.replace(old, '#include <stdio.h>\n#include <string.h>', 1)
    open(p,'w').write(s)
    print('applied stdio patch')
else:
    print('patch already present')
"

export WORK BUILD PREFIX
nix --extra-experimental-features 'nix-command flakes' shell \
  nixpkgs#cmake nixpkgs#pkg-config nixpkgs#libsodium.dev nixpkgs#libsodium nixpkgs#gnumake nixpkgs#gcc \
  -c bash -lc '
set -euo pipefail
for d in /nix/store/*libsodium*-dev/lib/pkgconfig; do export PKG_CONFIG_PATH="$d:${PKG_CONFIG_PATH:-}"; done
cmake -S "$WORK" -B "$BUILD" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DBOOTSTRAP_DAEMON=OFF -DBUILD_TOXAV=OFF -DUNITTEST=OFF -DBUILD_MISC_TESTS=OFF -DAUTOTEST=OFF -DENABLE_SHARED=ON -DENABLE_STATIC=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build "$BUILD" -j4
cmake --install "$BUILD" --prefix "$PREFIX"
'
echo "Built toxcore prefix: $PREFIX"
echo "Use: TOXCORE_LIB_DIR=$PREFIX/lib64 TOXCORE_INCLUDE_DIR=$PREFIX/include"

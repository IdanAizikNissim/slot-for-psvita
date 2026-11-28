#!/usr/bin/env bash
# Builds vitaGL for slot with its GLSL shader cache turned on.
#
#   platform/vita/vitagl/build-vitagl.sh
#
# Output (picked up by platform/vita/CMakeLists.txt in place of the SDK's
# libvitaGL.a):
#   build/vita-vitagl/libvitaGL.a
#   build/vita-vitagl/include/vitaGL.h
#
# The vdpm package is built with `make NO_DEBUG=1` only, which leaves out
# HAVE_SHADER_CACHE: every boot then recompiles slot's GLSL through
# libshacccg (4.3 s on a Vita). This is the same commit as that package, with
#   HAVE_SHADER_CACHE=1  compiled GXP binaries cached under
#                        vglSetShaderCachePath (ux0:data/slot/Cache/shaders)
#   NO_SPLASHSCREEN=1    no vitaGL logo thread competing with slot's own boot
set -euo pipefail

VITAGL_COMMIT=ee075319f1a3220db2fd12f67ff69591e7db2ccc

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
out="${SLOT_VITAGL_OUT:-$repo/build/vita-vitagl}"
work="$out/work"
jobs="$(getconf _NPROCESSORS_ONLN)"

: "${VITASDK:?set VITASDK}"
export PATH="$VITASDK/bin:$PATH"

mkdir -p "$work" "$out/include"
tarball="$work/vitaGL-$VITAGL_COMMIT.tar.gz"
[ -f "$tarball" ] || curl -fsSL -o "$tarball" \
	"https://github.com/Rinnegatamante/vitaGL/archive/$VITAGL_COMMIT.tar.gz"
src="$work/vitaGL"
rm -rf "$src"
mkdir -p "$src"
tar -xzf "$tarball" -C "$src" --strip-components=1

echo "==> vitaGL ${VITAGL_COMMIT:0:7} (NO_DEBUG HAVE_SHADER_CACHE NO_SPLASHSCREEN)"
make -C "$src" -j"$jobs" NO_DEBUG=1 HAVE_SHADER_CACHE=1 NO_SPLASHSCREEN=1 >"$work/build.log" 2>&1 ||
	{ tail -40 "$work/build.log"; exit 1; }

cp "$src/libvitaGL.a" "$out/libvitaGL.a"
cp "$src/source/vitaGL.h" "$out/include/vitaGL.h"
arm-vita-eabi-strings "$out/libvitaGL.a" >"$work/strings.txt"
if ! grep -q '%s/v/%02X/%016llX.gxp' "$work/strings.txt"; then
	echo "error: the shader cache did not get compiled in" >&2
	exit 1
fi
echo "==> $out/libvitaGL.a"

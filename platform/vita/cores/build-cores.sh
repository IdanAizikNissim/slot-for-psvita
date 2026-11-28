#!/usr/bin/env bash
# Builds slot's libretro cores as static, symbol-isolated archives for the
# PS Vita and generates the registry that dl_static.c serves to slot-retro.
#
#   platform/vita/cores/build-cores.sh [gambatte] [gpsp] [mgba]    (default: all)
#
# Output (picked up by platform/vita/CMakeLists.txt):
#   build/vita-cores/libcore_<core>.a   one relocatable object per core where
#                                       only <core>_retro_* stay global
#   build/vita-cores/cores.c            {"retro_run", gpsp_retro_run}, ...
#
# Pins and patches come from upstream: taskfile.yml's *_COMMIT variables and
# cores/<core>/*.patch. gpSP's jit-cache-in-binary.patch is skipped: it puts
# the JIT cache in a writable+executable ELF section, which the Vita forbids;
# the Vita build gets its JIT memory from getVMBlock() (src/vm_block.c).
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
out="${SLOT_CORES_OUT:-$repo/build/vita-cores}"
work="$out/work"
jobs="$(getconf _NPROCESSORS_ONLN)"

: "${VITASDK:?set VITASDK}"
export PATH="$VITASDK/bin:$PATH"
LD=arm-vita-eabi-ld
NM=arm-vita-eabi-nm
OBJCOPY=arm-vita-eabi-objcopy
AR=arm-vita-eabi-ar

pin() { sed -n "s/^ *$1: *//p" "$repo/taskfile.yml" | head -1; }
MGBA_COMMIT="$(pin MGBA_COMMIT)"
GPSP_COMMIT="$(pin GPSP_COMMIT)"
GAMBATTE_COMMIT="$(pin GAMBATTE_COMMIT)"

mkdir -p "$work"

fetch() { # repo commit dir
	local tarball="$work/$1-$2.tar.gz"
	[ -f "$tarball" ] || curl -fsSL -o "$tarball" "https://github.com/libretro/$1/archive/$2.tar.gz"
	rm -rf "$3"
	mkdir -p "$3"
	tar -xzf "$tarball" -C "$3" --strip-components=1
}

apply_patches() { # src patchdir [skip...]
	local src="$1" dir="$2"
	shift 2
	for p in "$dir"/*.patch; do
		local name skip=""
		name="$(basename "$p")"
		for s in "$@"; do [ "$name" = "$s" ] && skip=1; done
		if [ -n "$skip" ]; then
			echo "    skip $name"
			continue
		fi
		echo "    patch $name"
		patch -p1 --batch --forward --quiet -d "$src" <"$p"
	done
}

# Turns <core>_libretro_vita.a into libcore_<core>.a: one partially linked
# object whose only globals are <core>_retro_*, so three cores that each
# define retro_run (and vendor their own libretro-common, zlib, ...) can
# share one eboot.
isolate() { # core archive
	local core="$1" archive="$2" obj="$work/$1.o"
	echo "  isolating $core"
	$LD -r --whole-archive "$archive" -o "$obj"
	$NM -g --defined-only "$obj" | awk '$3 ~ /^retro_/ {print $3}' | sort -u >"$work/$core.exports"
	if [ ! -s "$work/$core.exports" ]; then
		echo "$archive defines no retro_* symbols" >&2
		exit 1
	fi
	awk -v c="$core" '{print $1, c "_" $1}' "$work/$core.exports" >"$work/$core.rename"
	$OBJCOPY --keep-global-symbols="$work/$core.exports" "$obj"
	$OBJCOPY --redefine-syms="$work/$core.rename" "$obj"
	local leaked
	leaked="$($NM -g --defined-only "$obj" | awk -v p="${core}_retro_" 'index($3, p) != 1 {print $3}')"
	if [ -n "$leaked" ]; then
		echo "$core still exports non-prefixed globals:" >&2
		echo "$leaked" >&2
		exit 1
	fi
	rm -f "$out/libcore_$core.a"
	$AR rcs "$out/libcore_$core.a" "$obj"
	echo "  $core: $(wc -l <"$work/$core.exports" | tr -d ' ') entry points, undefined: $($NM -u "$obj" | wc -l | tr -d ' ')"
}

build_gambatte() {
	echo "gambatte @ ${GAMBATTE_COMMIT:0:7}"
	local src="$work/gambatte"
	fetch gambatte-libretro "$GAMBATTE_COMMIT" "$src"
	apply_patches "$src" "$repo/cores/gambatte"
	# Static builds leave libretro-common to the frontend (RetroArch links its
	# own). slot has none, and isolate() localizes the core's copy anyway, so
	# compile it in.
	sed -i.orig 's/^ifneq (\$(STATIC_LINKING), 1)$/ifneq ($(SLOT_FRONTEND_HAS_LIBRETRO_COMMON), 1)/' "$src/Makefile.common"
	grep -q SLOT_FRONTEND_HAS_LIBRETRO_COMMON "$src/Makefile.common" ||
		{ echo "gambatte: Makefile.common no longer gates libretro-common on STATIC_LINKING" >&2; exit 1; }
	make -C "$src" -f Makefile.libretro platform=vita -j"$jobs" \
		GIT_VERSION=" ${GAMBATTE_COMMIT:0:7}" >"$work/gambatte.log" 2>&1 ||
		{ tail -30 "$work/gambatte.log"; exit 1; }
	isolate gambatte "$src/gambatte_libretro_vita.a"
}

build_gpsp() {
	echo "gpsp @ ${GPSP_COMMIT:0:7}"
	local src="$work/gpsp"
	fetch gpsp "$GPSP_COMMIT" "$src"
	apply_patches "$src" "$repo/cores/gpsp" jit-cache-in-binary.patch
	make -C "$src" platform=vita -j"$jobs" \
		GIT_VERSION="\"${GPSP_COMMIT:0:7}\"" >"$work/gpsp.log" 2>&1 ||
		{ tail -30 "$work/gpsp.log"; exit 1; }
	isolate gpsp "$src/gpsp_libretro_vita.a"
}

build_mgba() {
	echo "mgba @ ${MGBA_COMMIT:0:7}"
	local src="$work/mgba" obj="$work/mgba-build"
	fetch mgba "$MGBA_COMMIT" "$src"
	# mGBA's patches are git diffs; upstream applies them with git apply. The
	# tree gets its own repository: build/ sits inside slot's, and git apply
	# run there would resolve (and silently skip) paths against slot's root.
	git init -q "$src"
	for p in "$repo"/cores/mgba/*.patch; do
		echo "    patch $(basename "$p")"
		git -C "$src" apply --whitespace=nowarn "$p"
	done
	rm -rf "$obj"
	cmake -S "$src" -B "$obj" -G Ninja \
		-DCMAKE_TOOLCHAIN_FILE="$VITASDK/share/vita.toolchain.cmake" \
		-DCMAKE_BUILD_TYPE=Release \
		-DLIBMGBA_ONLY=ON -DBUILD_LIBRETRO=ON \
		-DLIBRETRO_STATIC=ON -DLIBRETRO_SUFFIX=_vita >"$work/mgba.log" 2>&1 ||
		{ tail -30 "$work/mgba.log"; exit 1; }
	cmake --build "$obj" --target mgba_libretro -j"$jobs" >>"$work/mgba.log" 2>&1 ||
		{ tail -30 "$work/mgba.log"; exit 1; }
	isolate mgba "$(find "$obj" -name 'mgba_libretro_vita.a' | head -1)"
}

registry() {
	local file="$out/cores.c"
	{
		echo "/* Generated by platform/vita/cores/build-cores.sh. Do not edit. */"
		echo "#include <stddef.h>"
		echo "#include \"slot_vita_cores.h\""
		echo
		for core in "${built[@]}"; do
			while read -r sym; do echo "extern void ${core}_${sym}(void);"; done <"$work/$core.exports"
			echo "static const SvsStaticSym ${core}_syms[] = {"
			while read -r sym; do echo "	{\"$sym\", (void *)${core}_${sym}},"; done <"$work/$core.exports"
			echo "	{NULL, NULL},"
			echo "};"
			echo
		done
		echo "const SvsStaticCore svs_static_cores[] = {"
		for core in "${built[@]}"; do echo "	{\"$core\", ${core}_syms},"; done
		echo "	{NULL, NULL},"
		echo "};"
	} >"$file"
	echo "wrote $file (${built[*]})"
}

wanted=("$@")
[ ${#wanted[@]} -gt 0 ] || wanted=(gambatte gpsp mgba)
for core in "${wanted[@]}"; do
	"build_$core"
done

# The registry lists every core that has an isolated archive, including ones
# built by an earlier run.
built=()
for core in gambatte gpsp mgba; do
	[ -f "$out/libcore_$core.a" ] && [ -f "$work/$core.exports" ] && built+=("$core")
done
registry

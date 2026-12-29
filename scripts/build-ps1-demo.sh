#!/usr/bin/env sh
# Builds the free 3D demo, "spinning cube" of ps1-bare-metal (MIT), into
# tests/roms/ps1/demo (gitignored), with the licences that have to go with it.
# Needs Linux or WSL with git, python3 and Ubuntu's package
# g++-mipsel-linux-gnu. Run from anywhere: `sh scripts/build-ps1-demo.sh`
#
# The author offers no ready-made file. Their own build needs a newer CMake than
# most systems have, so the few files are compiled here with the same flags.
set -eu
cd "$(dirname "$0")/.."
project=$(pwd -P)

COMMIT=8acb8d09e98b216e9a2e8d78d390f5c2da16b9a9
PREFIX=mipsel-linux-gnu
SOURCES="src/08_spinningCube/main.c src/common/gpu.c src/common/trig.c
  src/libc/clz.s src/libc/crt0.c src/libc/cxxsupport.cpp src/libc/malloc.c
  src/libc/setjmp.s src/libc/stdio.c src/libc/string.c src/libc/string.s
  src/ps1/kernel.s src/vendor/arith64.c src/vendor/printf.c"
# From cmake/setup.cmake, and what CMake adds to a release build.
FLAGS="-O3 -DNDEBUG -ffreestanding -fno-builtin -fno-pic -nostdlib -fdata-sections
  -ffunction-sections -fsigned-char -fno-strict-overflow -march=r3000 -mabi=32
  -mfp32 -mno-mt -mno-llsc -mno-abicalls -mgpopt -mno-extern-sdata -G8
  -mno-check-zero-division"
CPP_FLAGS="-std=gnu++20 -fno-exceptions -fno-rtti -fno-unwind-tables
  -fno-threadsafe-statics -fno-use-cxa-atexit"
command -v "$PREFIX-g++" >/dev/null || {
  echo "$PREFIX-g++ not found: install g++-mipsel-linux-gnu" >&2
  exit 1
}

work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
case "$work/" in
  "$project"/*)
    echo "$work is inside the project; set TMPDIR to a folder outside it" >&2
    exit 1
    ;;
esac

(
  cd "$work"
  git init -q
  git remote add origin https://github.com/spicyjpeg/ps1-bare-metal
  git config remote.origin.promisor true
  git config remote.origin.partialclonefilter blob:none
  git sparse-checkout set --no-cone /LICENSE /cmake/ /tools/ /src/08_spinningCube/ \
    /src/common/ /src/libc/ /src/ps1/ /src/vendor/
  git fetch -q --depth 1 --filter=blob:none origin "$COMMIT"
  git checkout -q FETCH_HEAD
  objects=
  for source in $SOURCES; do
    case $source in
      *.cpp) language=$CPP_FLAGS ;;
      *.c) language=-std=gnu17 ;;
      *) language= ;;
    esac
    object=$(echo "$source" | tr / _).o
    # The lists of flags are meant to be split into words.
    # shellcheck disable=SC2086
    "$PREFIX-gcc" $FLAGS $language -Isrc -Isrc/libc -c "$source" -o "$object"
    objects="$objects $object"
  done
  # shellcheck disable=SC2086
  "$PREFIX-gcc" $FLAGS -static -Wl,-gc-sections -Tcmake/executable.ld $objects -lgcc -o cube.elf
  python3 tools/convertExecutable.py cube.elf cube.psexe
)

out=tests/roms/ps1/demo
mkdir -p "$out"
cp "$work/cube.psexe" "$out/spinning-cube.ps-exe"
{
  echo "spinning-cube is example 08_spinningCube of ps1-bare-metal, unchanged:"
  echo "https://github.com/spicyjpeg/ps1-bare-metal/tree/$COMMIT"
  echo
  cat "$work/LICENSE"
  echo
  echo "It contains printf, https://github.com/mpaland/printf:"
  echo
  cat "$work/src/vendor/LICENSE.printf"
} >"$out/LICENSE-ps1-bare-metal"
sh scripts/check-no-bios-source.sh
echo "Demo ready in $out"

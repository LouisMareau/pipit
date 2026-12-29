#!/usr/bin/env sh
# Builds nugget's processor, transfer, timer, drawing and geometry test programs (MIT) into
# tests/roms/ps1/nugget (gitignored). Needs Linux or WSL with git, make and Ubuntu's package
# g++-mipsel-linux-gnu. Run from anywhere: `sh scripts/build-ps1-tests.sh`
#
# nugget also holds the source of a BIOS, which must never reach this project's
# folder (docs/research/ps1-test-programs.md). So it is checked out elsewhere, only
# the files the tests need, and only the finished programs are copied.
set -eu
cd "$(dirname "$0")/.."
project=$(pwd -P)

COMMIT=8c5f24f27c648ca947f102cf0ec603de82d72a15
PREFIX=mipsel-linux-gnu
TESTS="cpu/cpu cpu/load-delay cpu/icache
  dma/dma dma/list-end-window dma/rewrite2 dma/ram-edge dma/edges
  timers/timers timers/irq-modes
  gte/gte gte/read-delay gte/store-delay-branch gte/store-results gte/write-to-use"
RASTER="abr-matrix affine cross-primitive-mask cull-disambiguation cull-thresholds
  dither dither-classes dither-semi edge-walker-precision edge-walker-stress
  edges-clipping gouraud-color line-endpoints-mask-bit lines narrow-area quad-flat
  row-walk-drift semi-gate slanted-gouraud stride-sign-cross stride-sweep
  tex-depth-3 tex-rect tex-window-exhaustive texture-basic texture-window-8-15
  uv-boundary uv-overflow"
for test in $RASTER; do
  TESTS="$TESTS gpu/raster/$test"
done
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
  git remote add origin https://github.com/pcsx-redux/nugget
  git config remote.origin.promisor true
  git config remote.origin.partialclonefilter blob:none
  git sparse-checkout set --no-cone --stdin <<'FILES'
/LICENSE
/common.mk
/ps-exe.ld
/nooverlay.ld
/tests/common.mk
/tests/runtime/
/tests/cpu/cpu/
/tests/cpu/load-delay/
/tests/cpu/icache/
/tests/cpu/cop0/cester-cop0.c
/tests/cpu/cop0/exceptions.cpp
/tests/dma/
/tests/timers/
/tests/gpu/common/
/tests/gpu/raster/
/tests/gte/
/third_party/libcester
/common/crt0/args.c
/common/crt0/crt0.inc
/common/crt0/crt0cxx.s
/common/crt0/init-array.h
/common/crt0/memory-c.c
/common/crt0/memory-s.s
/common/hardware/
/common/kernel/pcdrv-probe.h
/common/kernel/pcdrv.h
/common/kernel/threads.h
/common/libc/alloc.c
/common/libc/alloc.h
/common/libc/xprintf.c
/common/libc/xprintf.h
/common/psxlibc/circularbuffer.h
/common/psxlibc/device.h
/common/psxlibc/handlers.h
/common/psxlibc/stdio.h
/common/psxlibc/string.h
/common/syscalls/printf.s
/common/syscalls/syscalls.h
/common/util/encoder.hh
/common/util/mips.hh
FILES
  git fetch -q --depth 1 --filter=blob:none origin "$COMMIT"
  git checkout -q FETCH_HEAD
  # nugget's commit pins the version of its test framework.
  git submodule --quiet update --init --depth 1 third_party/libcester
  [ ! -e openbios ] || {
    echo "nugget's BIOS source was checked out; the file list above is wrong" >&2
    exit 1
  }
  # One after another: they share object files.
  for test in $TESTS; do
    make -j "$(nproc)" -C "tests/$test" PREFIX="$PREFIX" FORMAT=elf32-tradlittlemips all
  done
)

out=tests/roms/ps1/nugget
mkdir -p "$out"
for test in $TESTS; do
  # The processor tests lie in the folder itself, the others in one per group,
  # because names repeat between groups.
  group=${test%/*}
  group=${group#gpu/}
  [ "$group" = cpu ] && to=$out || to=$out/$group
  mkdir -p "$to"
  # Some programs are named after their group as well.
  cp "$work/tests/$test/"*.ps-exe "$to/${test##*/}.ps-exe"
done
cp "$work/LICENSE" "$out/LICENSE-nugget"
cp "$work/third_party/libcester/LICENSE" "$out/LICENSE-libcester"
sh scripts/check-no-bios-source.sh
echo "Test programs ready in $out"

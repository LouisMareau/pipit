#!/usr/bin/env sh
# Builds nugget's processor test programs (MIT) into tests/roms/ps1/nugget
# (gitignored). Needs Linux or WSL with git, make and Ubuntu's package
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
/third_party/libcester
/common/crt0/args.c
/common/crt0/crt0.inc
/common/crt0/crt0cxx.s
/common/crt0/init-array.h
/common/crt0/memory-c.c
/common/crt0/memory-s.s
/common/hardware/counters.h
/common/hardware/dma.h
/common/hardware/hwregs.h
/common/hardware/hwregs.inc
/common/hardware/pcsxcmd.h
/common/hardware/pcsxhw.h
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
  for name in cpu load-delay icache; do
    make -C "tests/cpu/$name" PREFIX="$PREFIX" FORMAT=elf32-tradlittlemips all
  done
)

out=tests/roms/ps1/nugget
mkdir -p "$out"
for name in cpu load-delay icache; do
  cp "$work/tests/cpu/$name/$name.ps-exe" "$out/"
done
cp "$work/LICENSE" "$out/LICENSE-nugget"
cp "$work/third_party/libcester/LICENSE" "$out/LICENSE-libcester"
sh scripts/check-no-bios-source.sh
echo "Test programs ready in $out"

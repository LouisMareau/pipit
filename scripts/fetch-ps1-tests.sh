#!/usr/bin/env sh
# Downloads PlayStation test files into tests/roms/ps1 (gitignored):
# - the SingleStepTests r3000 processor test data (MIT);
# - eleven drawing programs of ps1-tests (MIT) with the pictures of video memory
#   they should leave, its geometry program and its turning triangle. They are
#   linked with PSn00bSDK; see docs/sources.md. They are only run, never part of
#   Pipit.
# `scripts/build-ps1-tests.sh` makes the other PlayStation test files. Run from
# anywhere: `sh scripts/fetch-ps1-tests.sh`
set -eu
cd "$(dirname "$0")/.."

R3000_COMMIT=51e227447d0b93882a8f13c87c6cee72819efdd3
PS1_TESTS=https://github.com/JaCzekanski/ps1-tests/releases/download/build-158/tests.zip
PS1_TESTS_SHA256=5de0e82854c1a511697a7ade381c2d778ec4b2fff4a7d7ac79e8098c35eb859b
# The archive has no licence in it.
PS1_TESTS_LICENSE=https://raw.githubusercontent.com/JaCzekanski/ps1-tests/f727802fead11f1daa7549285548392ef87749cb/LICENSE
PICTURES="clipping clut-cache lines quad rectangles texture-flip texture-overflow
  transparency triangle uv-interpolation vram-to-vram-overlap"

mkdir -p tests/roms/ps1
# Everything is unpacked beside its place and moved at the end, so a broken
# download never looks like a finished one.
part=tests/roms/ps1/download.part
trap 'rm -rf "$part"' EXIT

if [ ! -d tests/roms/ps1/r3000 ]; then
  rm -rf "$part"
  mkdir "$part"
  curl -fsSL --retry 3 "https://codeload.github.com/SingleStepTests/r3000/tar.gz/$R3000_COMMIT" -o "$part/r3000.tgz"
  (cd "$part" && tar -xzf r3000.tgz --strip-components=1 "r3000-$R3000_COMMIT/v1" "r3000-$R3000_COMMIT/LICENSE" && rm r3000.tgz)
  mv "$part" tests/roms/ps1/r3000
fi

# A folder from before the last program was added is made again.
if [ ! -d tests/roms/ps1/ps1-tests/animated-triangle ]; then
  rm -rf "$part"
  mkdir "$part"
  curl -fsSL --retry 3 "$PS1_TESTS" -o "$part/tests.zip"
  curl -fsSL --retry 3 "$PS1_TESTS_LICENSE" -o "$part/LICENSE"
  (
    cd "$part"
    echo "$PS1_TESTS_SHA256  tests.zip" | sha256sum -c - >/dev/null || {
      echo "the ps1-tests archive is not the one these tests were written for" >&2
      exit 1
    }
    # Only what is needed: the archive also holds tools.
    for name in $PICTURES; do
      mkdir "$name"
      unzip -p tests.zip "gpu/$name/$name.exe" >"$name/$name.ps-exe"
      unzip -p tests.zip "gpu/$name/vram.png" >"$name/vram.png"
    done
    mkdir test-all animated-triangle
    unzip -p tests.zip gte/test-all/test-all.exe >test-all/test-all.ps-exe
    unzip -p tests.zip gpu/animated-triangle/animated-triangle.exe >animated-triangle/animated-triangle.ps-exe
    rm tests.zip
  )
  rm -rf tests/roms/ps1/ps1-tests
  mv "$part" tests/roms/ps1/ps1-tests
fi
sh scripts/check-no-bios-source.sh
echo "Test data ready in tests/roms/ps1"

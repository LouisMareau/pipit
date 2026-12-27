#!/usr/bin/env sh
# Downloads the SingleStepTests r3000 processor test data (MIT) into
# tests/roms/ps1/r3000 (gitignored). `scripts/build-ps1-tests.sh` makes the other
# PlayStation test files. Run from anywhere: `sh scripts/fetch-ps1-tests.sh`
set -eu
cd "$(dirname "$0")/.."

COMMIT=51e227447d0b93882a8f13c87c6cee72819efdd3
if [ ! -d tests/roms/ps1/r3000 ]; then
  mkdir -p tests/roms/ps1
  # Unpacked beside its place and moved at the end, so a broken download never
  # looks like a finished one.
  part=tests/roms/ps1/r3000.part
  rm -rf "$part"
  mkdir "$part"
  trap 'rm -rf "$part"' EXIT
  curl -fsSL --retry 3 "https://codeload.github.com/SingleStepTests/r3000/tar.gz/$COMMIT" -o "$part/r3000.tgz"
  (cd "$part" && tar -xzf r3000.tgz --strip-components=1 "r3000-$COMMIT/v1" "r3000-$COMMIT/LICENSE" && rm r3000.tgz)
  mv "$part" tests/roms/ps1/r3000
fi
sh scripts/check-no-bios-source.sh
echo "r3000 test data ready in tests/roms/ps1/r3000"

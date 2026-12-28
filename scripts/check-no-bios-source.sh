#!/usr/bin/env sh
# Fails if the PlayStation test files brought in anything besides test programs,
# test data and licences, above all the source of a BIOS: Pipit's own BIOS has to
# be written without it. Also fails if git tracks a test program or test data.
# Run from anywhere: `sh scripts/check-no-bios-source.sh`
set -eu
# On Windows, System32 can come first in PATH, and its `find` is another program.
PATH="/usr/bin:/bin:$PATH"
cd "$(dirname "$0")/.."

problems=$(
  if [ -d tests/roms/ps1 ]; then
    find tests/roms/ps1 ! -type d ! -name '*.ps-exe' ! -name '*.json.bin' ! -name 'LICENSE*' \
      ! -path 'tests/roms/ps1/ps1-tests/*/vram.png' -print
  fi
  find . \( -name node_modules -o -path ./.git \) -prune -o -iname '*openbios*' -print
  git ls-files -- '*.ps-exe' '*.json.bin' '*vram.png'
)
if [ -n "$problems" ]; then
  echo "These must not be in the project folder:" >&2
  echo "$problems" >&2
  exit 1
fi
echo "No BIOS source, and no test program or test data in git"

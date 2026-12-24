#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# `just spike-step`: the STEP files of the flake's `step-export` check, opened
# in FreeCAD. See docs/milestone-0-plan.md, section 6B.
#
# The files are written by the packaged kerf-cli inside a Nix build. FreeCAD
# is not part of that build or of `nix flake check`: it is taken from PATH,
# so this runs on a machine that has FreeCAD installed.
#
# FreeCAD is run the way the header of crates/kerf-step/tests/verify_step.py
# says: a clean environment, a home folder of its own, nothing to read on
# standard input. A file passes only if all three hold:
#
#   - freecadcmd exits 0,
#   - its output has exactly one line that starts with "STEPCHECK ",
#   - that line holds "ok": true.
#
# No STEPCHECK line means FreeCAD itself failed, whatever its exit status.
#
#   exit 0  both files pass
#   exit 1  a file does not pass, FreeCAD is missing, or the build failed

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
script="$root/crates/kerf-step/tests/verify_step.py"

# A FreeCAD that hangs is a failure too. Each file takes a few seconds.
seconds_allowed=300

if ! command -v freecadcmd > /dev/null; then
  echo "spike-step: freecadcmd is not on PATH. Install FreeCAD (this check was written with 1.1.4) and run it again." >&2
  exit 1
fi
if [ ! -f "$script" ]; then
  echo "spike-step: there is no $script" >&2
  exit 1
fi

files="$(nix build --no-link --print-out-paths "$root#checks.x86_64-linux.step-export")"
echo "spike-step: the files are in $files"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

failed=0
for piece in jointed legs; do
  home="$work/home-$piece"
  mkdir "$home"

  status=0
  timeout "$seconds_allowed" \
    env -i PATH="$PATH" HOME="$home" PYTHONDONTWRITEBYTECODE=1 \
    freecadcmd "$script" --pass "$files/$piece.step" "$files/$piece.expect.json" \
    < /dev/null > "$work/$piece.out" || status=$?

  lines="$(grep -c '^STEPCHECK ' "$work/$piece.out" || true)"
  grep '^STEPCHECK ' "$work/$piece.out" || true

  if [ "$lines" -ne 1 ]; then
    if [ "$lines" -eq 0 ]; then
      echo "spike-step: FAIL $piece.step: FreeCAD printed no STEPCHECK line (freecadcmd exit $status). FreeCAD itself failed." >&2
    else
      echo "spike-step: FAIL $piece.step: FreeCAD printed $lines STEPCHECK lines where exactly one is required (freecadcmd exit $status)" >&2
    fi
    failed=1
  elif [ "$status" -ne 0 ]; then
    echo "spike-step: FAIL $piece.step: freecadcmd exit $status" >&2
    failed=1
  elif ! grep '^STEPCHECK ' "$work/$piece.out" | grep -q -F '"ok": true'; then
    echo "spike-step: FAIL $piece.step: freecadcmd exit 0, but its STEPCHECK line does not hold \"ok\": true" >&2
    failed=1
  else
    echo "spike-step: pass $piece.step"
  fi
done

if [ "$failed" -ne 0 ]; then
  echo "spike-step: FAILED" >&2
  exit 1
fi
echo "spike-step: both files pass"

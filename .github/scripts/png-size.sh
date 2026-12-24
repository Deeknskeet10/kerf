#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Fails unless a file is a PNG of the given size.
#
#   bash .github/scripts/png-size.sh <file.png> <width> <height>
#
# The size is read from the file itself, not from what the program that
# wrote it said. A PNG starts with eight fixed bytes. Then comes its first
# chunk, IHDR: four bytes of length, the four letters, then the width and
# the height as four bytes each, highest first. So the width is bytes 16 to
# 19 and the height bytes 20 to 23, counted from 0.
#
# Uses only bash and od, which the Windows and macOS runners both have.
#
#   exit 0  it is a PNG of that size
#   exit 1  it is not
#   exit 2  the command line is wrong

set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: png-size.sh <file.png> <width> <height>" >&2
  exit 2
fi
file="$1"
want_width="$2"
want_height="$3"

if [ ! -f "$file" ]; then
  echo "png-size: there is no file $file" >&2
  exit 1
fi

# The first 24 bytes as numbers, on one line.
read -r -a bytes <<< "$(od -An -v -tu1 -N24 "$file" | tr -s ' \n' '  ')"

if [ "${#bytes[@]}" -ne 24 ]; then
  echo "png-size: $file is ${#bytes[@]} bytes long, too short for a PNG" >&2
  exit 1
fi
if [ "${bytes[*]:0:8}" != "137 80 78 71 13 10 26 10" ]; then
  echo "png-size: $file does not start as a PNG does" >&2
  exit 1
fi
# The letters I, H, D, R.
if [ "${bytes[*]:12:4}" != "73 72 68 82" ]; then
  echo "png-size: the first chunk of $file is not IHDR" >&2
  exit 1
fi

width=$(( (bytes[16] << 24) | (bytes[17] << 16) | (bytes[18] << 8) | bytes[19] ))
height=$(( (bytes[20] << 24) | (bytes[21] << 16) | (bytes[22] << 8) | bytes[23] ))

if [ "$width" != "$want_width" ] || [ "$height" != "$want_height" ]; then
  echo "png-size: $file is $width x $height, expected $want_width x $want_height" >&2
  exit 1
fi
echo "png-size: $file is a PNG of $width x $height"

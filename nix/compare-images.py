# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Holds a picture against a reference picture.

The rule is the one in docs/milestone-0-plan.md, section 6C: "at most 0.1% of
pixels may differ by more than 2/255".

- A pixel differs if any one of its four channels (red, green, blue, alpha)
  is more than 2 away from the reference's value, out of 255. The channels
  are judged one by one. Their differences are never added up, so a pixel
  that is 2 off in all four channels does not differ.
- The pictures are the same if at most 0.1% of the pixels differ. For
  1280 x 720 = 921,600 pixels that is 921.6, so 921 pixels may differ and
  922 may not.

All of it is whole-number arithmetic on the bytes of the two files.

    python3 compare-images.py [--size WIDTH HEIGHT] <reference.png> <picture.png>
    python3 compare-images.py --self-test

Both files must be PNGs with 8 bits per channel and the four channels red,
green, blue and alpha, and must have the same size. With --size, that size
must be WIDTH x HEIGHT.

    exit 0  the pictures are the same by the rule
    exit 1  they are not
    exit 2  they could not be compared; one line on standard error says why

Needs the pypng package. The flake's `render-reference` check runs this.
"""

import argparse
import os
import sys
import tempfile

import png

# A channel may be this far from the reference's, out of 255.
CHANNEL_TOLERANCE = 2
# This many pixels in every thousand may differ: 0.1%.
ALLOWED_PER_THOUSAND = 1

CHANNELS = 4


class CannotCompare(Exception):
    """The pictures could not be compared at all: exit status 2."""


def allowed(pixels):
    """The largest number of differing pixels that is still at most 0.1%."""
    return pixels * ALLOWED_PER_THOUSAND // 1000


def differing(reference, picture):
    """Counts the pixels that differ, and finds the largest difference.

    Both arguments are bytes, four for each pixel. Returns the number of
    pixels with a channel more than CHANNEL_TOLERANCE away from the
    reference's, and the largest difference found in any channel.
    """
    if len(reference) != len(picture) or len(reference) % CHANNELS != 0:
        raise CannotCompare("the two pictures do not hold the same number of pixels")
    if reference == picture:
        return 0, 0
    count = 0
    largest = 0
    for start in range(0, len(reference), CHANNELS):
        ours = picture[start : start + CHANNELS]
        theirs = reference[start : start + CHANNELS]
        if ours == theirs:
            continue
        worst = max(abs(a - b) for a, b in zip(ours, theirs))
        if worst > largest:
            largest = worst
        if worst > CHANNEL_TOLERANCE:
            count += 1
    return count, largest


def read(path):
    """The width, the height and the bytes of the PNG file at `path`."""
    try:
        width, height, rows, info = png.Reader(filename=path).read()
        pixels = b"".join(bytes(row) for row in rows)
    except (OSError, png.Error) as error:
        raise CannotCompare("cannot read %s as a PNG: %s" % (path, error))
    if (
        info.get("bitdepth") != 8
        or info.get("planes") != CHANNELS
        or not info.get("alpha")
        or info.get("greyscale")
    ):
        raise CannotCompare(
            "%s is not a PNG with 8 bits for each of red, green, blue and alpha: "
            "it has %s bits and %s channels"
            % (path, info.get("bitdepth"), info.get("planes"))
        )
    if len(pixels) != width * height * CHANNELS:
        raise CannotCompare(
            "%s says it is %d x %d and holds %d bytes of pixels"
            % (path, width, height, len(pixels))
        )
    return width, height, pixels


def compare(reference_path, picture_path, size):
    """Compares two files. Returns whether they are the same, and a line
    that says what was found."""
    reference_width, reference_height, reference = read(reference_path)
    width, height, picture = read(picture_path)
    if size is not None and (reference_width, reference_height) != tuple(size):
        raise CannotCompare(
            "the reference %s is %d x %d, not %d x %d"
            % (reference_path, reference_width, reference_height, size[0], size[1])
        )
    if (width, height) != (reference_width, reference_height):
        raise CannotCompare(
            "%s is %d x %d and the reference %s is %d x %d"
            % (picture_path, width, height, reference_path, reference_width, reference_height)
        )
    pixels = width * height
    count, largest = differing(reference, picture)
    limit = allowed(pixels)
    same = count <= limit
    found = (
        "%d of %d pixels differ from the reference by more than %d of 255 in a "
        "channel, and at most %d may (0.1%%). The largest difference in any "
        "channel is %d of 255."
        % (count, pixels, CHANNEL_TOLERANCE, limit, largest)
    )
    return same, found


def self_test():
    """The rule's numbers, each worked by hand, and one trip through a file."""

    def check(what, got, want):
        if got != want:
            raise AssertionError("%s: got %r, expected %r" % (what, got, want))

    # 0.1% of 921,600 is 921.6. Of 1,000 it is 1; of 999 it is 0.999.
    check("allowed for 1280 x 720", allowed(1280 * 720), 921)
    check("allowed for 1,000", allowed(1000), 1)
    check("allowed for 999", allowed(999), 0)
    check("allowed for 1,999", allowed(1999), 1)
    check("allowed for 2,000", allowed(2000), 2)

    grey = bytes([100, 100, 100, 255])
    # One pixel each. A channel 2 away does not differ; 3 away does.
    check("2 away in red", differing(grey, bytes([102, 100, 100, 255])), (0, 2))
    check("3 away in red", differing(grey, bytes([103, 100, 100, 255])), (1, 3))
    check("2 below in blue", differing(grey, bytes([100, 100, 98, 255])), (0, 2))
    check("3 below in blue", differing(grey, bytes([100, 100, 97, 255])), (1, 3))
    # Alpha is a channel like the others.
    check("3 away in alpha only", differing(grey, bytes([100, 100, 100, 252])), (1, 3))
    # Channels are judged one by one: 2 away in every channel is 2 away.
    check("2 away in all four", differing(grey, bytes([102, 98, 102, 253])), (0, 2))
    # A pixel counts once, however many of its channels are out.
    check("out in all four", differing(grey, bytes([0, 0, 0, 0])), (1, 255))
    check("the same", differing(grey * 5, grey * 5), (0, 0))

    # A picture of 1280 x 720 with 921 pixels out is the same; with 922 it
    # is not. The pixels that are out are spread through the picture.
    pixels = 1280 * 720
    reference = grey * pixels

    def with_out(number):
        changed = bytearray(reference)
        for index in range(number):
            # 997 pixels apart: 921 x 997 = 918,237, inside the picture.
            changed[index * 997 * CHANNELS + 1] += 3
        return bytes(changed)

    check("921 out", differing(reference, with_out(921)), (921, 3))
    check("921 out is allowed", 921 <= allowed(pixels), True)
    check("922 out", differing(reference, with_out(922)), (922, 3))
    check("922 out is not allowed", 922 <= allowed(pixels), False)

    try:
        differing(grey, grey * 2)
    except CannotCompare:
        pass
    else:
        raise AssertionError("two pictures of different sizes were compared")

    # Through files: what is written is what is read, and the answers above
    # hold for files too.
    with tempfile.TemporaryDirectory() as folder:

        def write(name, width, height, data, alpha=True):
            path = os.path.join(folder, name)
            planes = CHANNELS if alpha else 3
            rows = [
                data[row * width * planes : (row + 1) * width * planes]
                for row in range(height)
            ]
            with open(path, "wb") as handle:
                png.Writer(
                    width=width, height=height, greyscale=False, alpha=alpha, bitdepth=8
                ).write(handle, rows)
            return path

        first = bytes(range(24))
        check("a file read back", read(write("first.png", 3, 2, first)), (3, 2, first))

        # 2,000 pixels, of which 2 may differ.
        base = grey * 2000
        two_out = bytearray(base)
        two_out[0] += 3
        two_out[4 * 1999 + 3] -= 3
        three_out = bytearray(two_out)
        three_out[4 * 1000 + 2] += 3
        base_path = write("base.png", 50, 40, base)
        same, found = compare(base_path, write("two.png", 50, 40, bytes(two_out)), (50, 40))
        check("2 of 2,000 out: " + found, same, True)
        same, found = compare(base_path, write("three.png", 50, 40, bytes(three_out)), None)
        check("3 of 2,000 out: " + found, same, False)

        refused = [
            ("another size", lambda: compare(base_path, write("tall.png", 40, 50, base), None)),
            ("not the size asked for", lambda: compare(base_path, base_path, (1280, 720))),
            (
                "no alpha channel",
                lambda: compare(
                    base_path, write("rgb.png", 50, 40, bytes(6000), alpha=False), None
                ),
            ),
            ("no such file", lambda: read(os.path.join(folder, "missing.png"))),
            ("not a PNG", lambda: read(__file__)),
        ]
        for what, attempt in refused:
            try:
                attempt()
            except CannotCompare:
                continue
            raise AssertionError("%s was not refused" % what)

    print("compare-images.py: its own tests pass")


def main():
    parser = argparse.ArgumentParser(description="Hold a picture against a reference.")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--size", nargs=2, type=int, metavar=("WIDTH", "HEIGHT"))
    parser.add_argument("files", nargs="*", metavar="PNG")
    arguments = parser.parse_args()

    if arguments.self_test:
        if arguments.files or arguments.size:
            parser.error("--self-test takes nothing else")
        self_test()
        return 0
    if len(arguments.files) != 2:
        parser.error("give the reference and the picture")

    try:
        same, found = compare(arguments.files[0], arguments.files[1], arguments.size)
    except CannotCompare as error:
        print("compare-images.py: %s" % error, file=sys.stderr)
        return 2
    print(("the same picture: " if same else "NOT the same picture: ") + found)
    return 0 if same else 1


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The model files of samples/reference-bench.kerf, STL and 3MF, opened in
# FreeCAD (docs/adr/0016-files-for-other-programs.md, "STL and 3MF"). Run by
# hand at the end of a milestone, like `just spike-step`; not a flake check.
#
# kerf-cli is built in a release build inside `nix develop` and writes each
# file with `--expect`, a JSON file of what it should hold: each part's
# name, volume and bounding box as kerf-geom measures the mesh it handed
# over, and the tolerances. FreeCAD is taken from PATH and run as
# spike-step runs it: a clean environment, a home folder of its own,
# nothing on standard input.
#
# What FreeCAD is asked, through its own mesh reader (Mesh.read):
#
#   - Both: the file reads without an error, and the box of the whole
#     model is the box round the parts.
#   - 3MF: the mesh read falls into one closed shell for each part (22);
#     each shell is matched, one to one, to a part by its bounding box and
#     volume; and the whole volume is the parts' added up. Then the names. FreeCAD 1.1.4's 3MF reader merges the
#     objects into one mesh and drops their names, so the names are read
#     from the same file by Python's own zip and XML readers, inside
#     freecadcmd: 22 <object> elements in the parts' order, each with the
#     part's name, and the box of each object's own corners equal to that
#     part's box. The shells FreeCAD finds are tied to the parts by box and
#     volume, and the parts to the names by the objects' boxes.
#
#   - STL: FreeCAD's reader joins corners that are in the same place, also
#     of two parts, and drops two facets that lie on each other. At zero
#     fit clearance a tenon's faces lie on its mortise's, so the shells it
#     reads are not the parts: the legs come out open and too large. So the
#     parts are taken from the file in the order written, by the count of
#     triangles kerf-cli gives for each, decoded with Python's struct, and
#     each made a mesh by FreeCAD, which says whether it is closed and
#     measures its box and volume. The count of shells FreeCAD's own
#     reading finds is printed, and not held to anything.
#
# Tolerances, written by kerf-cli into the JSON: 0.001 mm on a box and one
# part in 10,000 on a volume. FreeCAD holds a corner as a 32-bit float and
# sums a volume about the origin; a thin part far from it, such as the
# bench's edging, came to 2.6 parts in 100,000.
#
#   exit 0  both files pass
#   exit 1  a file fails, FreeCAD fails to read it, or a tool is missing

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
project="$root/samples/reference-bench.kerf"
seconds_allowed=300

if ! command -v freecadcmd > /dev/null; then
  echo "check-model-files: freecadcmd is not on PATH. Install FreeCAD (written with 1.1.4) and run it again." >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cd "$root"
nix develop -c cargo build --release --locked -q -p kerf-cli
target="$(nix develop -c bash -c 'echo "${CARGO_TARGET_DIR:-target}"')"
case "$target" in /*) ;; *) target="$root/$target" ;; esac
cli="$target/release/kerf-cli"

for kind in stl 3mf; do
  "$cli" export "$project" "$work/bench.$kind" --expect "$work/bench.$kind.json"
done

# The check, in FreeCAD's own Python. Its last line is
# `MODELCHECK {"ok": ..., ...}`.
cat > "$work/check.py" << 'EOF'
import json
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

import FreeCAD
import Mesh

kind, path, expect_path = sys.argv[-3:]
with open(expect_path) as handle:
    expected = json.load(handle)
rel, tol = expected["rel_tol"], expected["abs_tol_mm"]
bodies = expected["bodies"]
problems = []


def near_box(found, wanted):
    return all(abs(a - b) <= tol for a, b in zip(found, wanted))


def near_volume(found, wanted):
    return abs(found - wanted) <= rel * abs(wanted)


def box_of(mesh):
    b = mesh.BoundBox
    return [b.XMin, b.YMin, b.ZMin, b.XMax, b.YMax, b.ZMax]


report = {"kind": kind}
try:
    mesh = Mesh.read(path)
except Exception as error:  # FreeCAD's reader refused the file
    mesh = None
    problems.append("FreeCAD cannot read the file: %s" % error)

if mesh is not None:
    report["facets"] = mesh.CountFacets
    report["shells_as_read"] = len(mesh.getSeparateComponents())
    whole = [min(b["bbox_mm"][i] for b in bodies) for i in range(3)] + [
        max(b["bbox_mm"][i] for b in bodies) for i in range(3, 6)
    ]
    if not near_box(box_of(mesh), whole):
        problems.append("the model's box is %r, not %r" % (box_of(mesh), whole))
    if kind == "stl":
        # FreeCAD's STL reader joins corners in the same place, also of
        # two parts, and drops two facets that lie on each other. Where a
        # tenon fills its mortise exactly, at zero fit clearance, the faces
        # of the two parts coincide, so the shells as read are not the
        # parts. The parts are taken from the file in the order written,
        # so many triangles each, and each is made a mesh by FreeCAD.
        with open(path, "rb") as handle:
            data = handle.read()
        count = struct.unpack_from("<I", data, 80)[0]
        if len(data) != 84 + 50 * count or count != sum(b["triangles"] for b in bodies):
            problems.append("the file holds %d triangles in %d bytes" % (count, len(data)))
            shells = []
        else:
            shells = []
            at = 84
            for body in bodies:
                facets = []
                for _ in range(body["triangles"]):
                    numbers = struct.unpack_from("<12f", data, at)
                    facets.append([FreeCAD.Vector(*numbers[3 * k : 3 * k + 3]) for k in (1, 2, 3)])
                    at += 50
                shells.append(Mesh.Mesh(facets))
    else:
        shells = mesh.getSeparateComponents()
    report["shells"] = len(shells)
    if len(shells) != len(bodies):
        problems.append("%d shells where %d parts were written" % (len(shells), len(bodies)))
    for index, shell in enumerate(shells):
        if not shell.isSolid():
            problems.append("shell %d is not closed" % index)
        # STL has no indices, so two corners in one place are one corner.
        # A leg whose two mortises meet along a line then has edges of four
        # facets, and is still closed: that is counted, and is a fault
        # only in 3MF, which keeps each corner's own index.
        if shell.hasNonManifolds():
            if kind == "stl":
                report["parts_with_edges_of_four_facets"] = report.get("parts_with_edges_of_four_facets", 0) + 1
            else:
                problems.append("shell %d has edges shared by more than two facets" % index)
    unused = list(range(len(shells)))
    for body in bodies:
        match = next(
            (
                index
                for index in unused
                if near_box(box_of(shells[index]), body["bbox_mm"])
                and near_volume(shells[index].Volume, body["volume_mm3"])
            ),
            None,
        )
        if match is None:
            problems.append("no shell has the box and volume of %r %s" % (body["name"], body["bbox_mm"]))
        else:
            unused.remove(match)
    total = sum(shell.Volume for shell in shells)
    report["volume_mm3"] = total
    if not near_volume(total, expected["total_volume_mm3"]):
        problems.append("the volume is %r, and %r was written" % (total, expected["total_volume_mm3"]))

if kind == "3mf":
    space = "{http://schemas.microsoft.com/3dmanufacturing/core/2015/02}"
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        report["members"] = names
        if sorted(names) != sorted(["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"]):
            problems.append("the archive holds %r" % names)
        model = ET.fromstring(archive.read("3D/3dmodel.model"))
    if model.get("unit") != "millimeter":
        problems.append("the unit is %r" % model.get("unit"))
    objects = model.findall("%sresources/%sobject" % (space, space))
    items = model.findall("%sbuild/%sitem" % (space, space))
    report["objects"] = len(objects)
    if len(objects) != len(bodies) or len(items) != len(bodies):
        problems.append("%d objects and %d items where %d parts were written" % (len(objects), len(items), len(bodies)))
    for thing, body in zip(objects, bodies):
        if thing.get("name") != body["name"]:
            problems.append("object %s is named %r, not %r" % (thing.get("id"), thing.get("name"), body["name"]))
        corners = [
            [float(v.get(axis)) for axis in "xyz"]
            for v in thing.findall("%smesh/%svertices/%svertex" % (space, space, space))
        ]
        box = [min(c[i] for c in corners) for i in range(3)] + [max(c[i] for c in corners) for i in range(3)]
        if not near_box(box, body["bbox_mm"]):
            problems.append("object %r has the box %r, not %r" % (body["name"], box, body["bbox_mm"]))

report["ok"] = not problems
report["problems"] = problems[:20]
print("\nMODELCHECK " + json.dumps(report))
EOF

failed=0
for kind in stl 3mf; do
  home="$work/home-$kind"
  mkdir "$home"
  status=0
  timeout "$seconds_allowed" \
    env -i PATH="$PATH" HOME="$home" PYTHONDONTWRITEBYTECODE=1 \
    freecadcmd "$work/check.py" --pass "$kind" "$work/bench.$kind" "$work/bench.$kind.json" \
    < /dev/null > "$work/$kind.out" 2>&1 || status=$?
  lines="$(grep -c '^MODELCHECK ' "$work/$kind.out" || true)"
  grep '^MODELCHECK ' "$work/$kind.out" || true
  if [ "$lines" -ne 1 ]; then
    echo "check-model-files: FAIL bench.$kind: FreeCAD printed $lines MODELCHECK lines (freecadcmd exit $status):" >&2
    tail -20 "$work/$kind.out" >&2
    failed=1
  elif [ "$status" -ne 0 ]; then
    echo "check-model-files: FAIL bench.$kind: freecadcmd exit $status" >&2
    failed=1
  elif grep -v '^MODELCHECK ' "$work/$kind.out" | grep -qi 'error\|exception\|failed to load'; then
    echo "check-model-files: FAIL bench.$kind: FreeCAD reported an error" >&2
    failed=1
  elif ! grep '^MODELCHECK ' "$work/$kind.out" | grep -q -F '"ok": true'; then
    echo "check-model-files: FAIL bench.$kind: its MODELCHECK line does not hold \"ok\": true" >&2
    failed=1
  else
    echo "check-model-files: pass bench.$kind"
  fi
done

if [ "$failed" -ne 0 ]; then
  echo "check-model-files: FAILED" >&2
  exit 1
fi
echo "check-model-files: both files pass"

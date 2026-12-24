# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Checks a STEP file by opening it in FreeCAD, with no window.

Run it with a clean environment and a writable home folder. FreeCAD crashes
at start-up when it cannot write its settings. PYTHONDONTWRITEBYTECODE keeps
FreeCAD from leaving a __pycache__ folder beside this script, in the source
tree.

    env -i PATH="$PATH" HOME=<writable folder> PYTHONDONTWRITEBYTECODE=1 \
        freecadcmd /abs/verify_step.py --pass /abs/file.step [/abs/expect.json] \
        </dev/null

Output: exactly one line on stdout that starts with "STEPCHECK " and holds
one JSON document. FreeCAD may print lines of its own around it.

    exit 0  every check passed            "ok": true
    exit 1  a check failed                "ok": false, see "failures"
    exit 2  the check could not be made   "ok": false, see "error"

**No STEPCHECK line means FreeCAD itself failed.** Treat that as a broken
tool, never as a pass, whatever the exit status.

Every solid in the file must be: not null, valid, exactly one solid, with
every shell closed and a volume above zero. The file is also read a second
time with FreeCAD's plain STEP reader, and both readings must agree on the
number of solids and the total volume.

expect.json adds what the file must hold. Every key but "solids" is optional:

    {
      "rel_tol": 1e-6,       volume tolerance, relative (default 1e-6)
      "abs_tol_mm": 0.001,   tolerance in mm for the bounding box and the
                             centre of mass (default 0.001)
      "solids": [
        {
          "name": "Leg",              the label FreeCAD shows
          "volume_mm3": 216000.0,
          "bbox_mm": [xmin, ymin, zmin, xmax, ymax, zmax],
          "centre_of_mass_mm": [x, y, z],
          "faces": 11,
          "all_flat": true            every face is a plane
        }
      ]
    }

Every length is where FreeCAD shows the solid: after the placement of the
object and of every container it is in.

The centre of mass is there because the other three cannot say where a cut
is. A mortise at the wrong end of a part leaves the volume, the number of
faces and the bounding box as they were, and moves the centre of mass.

The file must hold exactly as many solid objects as "solids" lists. If every
entry has a "name", entries are matched to objects by label, and the labels
must be exactly those names. FreeCAD renames the second of two equal labels,
so two parts named "Leg" are expected as "Leg" and "Leg001". If no entry has
a name, entries are matched in the order of the file. Naming only some of
them is an error in expect.json.

Tested with FreeCAD 1.1.4.
"""

import json
import os
import sys
import time

MARKER = "STEPCHECK "
DEFAULT_REL_TOL = 1e-6
DEFAULT_ABS_TOL_MM = 0.001


class CannotCheck(Exception):
    """The check could not be made at all: exit status 2."""


def read_arguments():
    arguments = sys.argv[sys.argv.index("--pass") + 1:] if "--pass" in sys.argv else []
    if len(arguments) not in (1, 2):
        raise CannotCheck(
            "usage: freecadcmd verify_step.py --pass <file.step> [expect.json]"
        )
    path = arguments[0]
    if not os.path.isfile(path):
        raise CannotCheck("no such file: " + path)
    expect = None
    if len(arguments) == 2:
        try:
            # Said outright: with a clean environment Python would take the
            # file for ASCII, and a name may hold any letter.
            with open(arguments[1], encoding="utf-8") as handle:
                expect = json.load(handle)
        except (OSError, ValueError) as error:
            raise CannotCheck("cannot read %s: %s" % (arguments[1], error))
        entries = expect.get("solids")
        if not isinstance(entries, list) or not entries:
            raise CannotCheck('expect.json needs a "solids" list with at least one entry')
        named = sum(1 for entry in entries if "name" in entry)
        if named not in (0, len(entries)):
            raise CannotCheck("expect.json names some solids and not others")
    return path, expect


def describe(obj):
    """What FreeCAD holds for one object, as shown: in its global position."""
    shape = obj.Shape
    placement = obj.getGlobalPlacement()
    if not placement.isSame(obj.Placement, 1e-9):
        # Inside an assembly container the object's own shape is still in
        # the container's frame. Move a copy to where the object is shown.
        shape = shape.copy()
        shape.Placement = placement.multiply(obj.Placement.inverse()).multiply(shape.Placement)
    box = shape.BoundBox
    # Only a solid has a centre of mass by volume. Anything else is reported
    # as having none, and fails the check if one was expected.
    centre = None
    if len(shape.Solids) == 1:
        point = shape.Solids[0].CenterOfMass
        centre = [point.x, point.y, point.z]
    return {
        "name": obj.Name,
        "label": obj.Label,
        "parents": [parent.Label for parent in obj.InList if parent.TypeId == "App::Part"],
        "type": obj.TypeId,
        "shape_type": shape.ShapeType,
        "n_solids": len(shape.Solids),
        "n_shells": len(shape.Shells),
        "n_faces": len(shape.Faces),
        "face_types": sorted(set(type(face.Surface).__name__ for face in shape.Faces)),
        "is_null": shape.isNull(),
        "is_valid": shape.isValid(),
        "is_closed": bool(shape.Shells) and all(shell.isClosed() for shell in shape.Shells),
        "volume_mm3": shape.Volume,
        "area_mm2": shape.Area,
        "bbox_mm": [box.XMin, box.YMin, box.ZMin, box.XMax, box.YMax, box.ZMax],
        "centre_of_mass_mm": centre,
        "placement": {
            "base_mm": [placement.Base.x, placement.Base.y, placement.Base.z],
            "axis": [placement.Rotation.Axis.x, placement.Rotation.Axis.y, placement.Rotation.Axis.z],
            "angle_deg": placement.Rotation.Angle * 57.29577951308232,
        },
    }


def check_soundness(solid, failures):
    """The rules every solid must meet, whatever expect.json says."""
    label = solid["label"]
    if solid["is_null"] or not solid["is_valid"]:
        failures.append("%s: the shape is not valid" % label)
    if solid["n_solids"] != 1 or solid["shape_type"] != "Solid":
        failures.append(
            "%s: expected exactly one Solid, got a %s with %d solids"
            % (label, solid["shape_type"], solid["n_solids"])
        )
    # FreeCAD calls a shell with a face missing valid, so this is its own check.
    if not solid["is_closed"]:
        failures.append("%s: the shell is not closed" % label)
    if not solid["volume_mm3"] > 0:
        failures.append("%s: the volume is not above zero (%r)" % (label, solid["volume_mm3"]))


def check_against(entry, solid, rel_tol, abs_tol_mm, failures):
    """One entry of expect.json against the object it was matched to."""
    label = solid["label"]
    if "volume_mm3" in entry:
        want = entry["volume_mm3"]
        got = solid["volume_mm3"]
        if abs(got - want) > rel_tol * abs(want):
            failures.append(
                "%s: volume %.9g mm3, expected %.9g mm3 (relative error %.3g, allowed %.3g)"
                % (label, got, want, abs(got - want) / abs(want), rel_tol)
            )
    if "bbox_mm" in entry:
        want = entry["bbox_mm"]
        got = solid["bbox_mm"]
        worst = max(abs(a - b) for a, b in zip(got, want))
        if len(want) != 6 or worst > abs_tol_mm:
            failures.append(
                "%s: bounding box %r, expected %r (off by %.3g mm, allowed %.3g mm)"
                % (label, got, want, worst, abs_tol_mm)
            )
    if "centre_of_mass_mm" in entry:
        want = entry["centre_of_mass_mm"]
        got = solid["centre_of_mass_mm"]
        if got is None:
            failures.append("%s: it has no centre of mass, expected %r" % (label, want))
        elif len(want) != 3:
            failures.append("%s: expect.json gives a centre of mass of %r" % (label, want))
        else:
            worst = max(abs(a - b) for a, b in zip(got, want))
            if worst > abs_tol_mm:
                failures.append(
                    "%s: centre of mass %r, expected %r (off by %.3g mm, allowed %.3g mm)"
                    % (label, got, want, worst, abs_tol_mm)
                )
    if "faces" in entry and solid["n_faces"] != entry["faces"]:
        failures.append("%s: %d faces, expected %d" % (label, solid["n_faces"], entry["faces"]))
    if entry.get("all_flat") and solid["face_types"] != ["Plane"]:
        failures.append("%s: faces are %r, expected only Plane" % (label, solid["face_types"]))


def check(path, expect):
    import FreeCAD as App
    import Import  # the reader that keeps product names as labels
    import Part

    document = App.newDocument("verify")
    try:
        Import.insert(path, document.Name)
    except Exception as error:
        raise CannotCheck("FreeCAD could not import the file: %r" % (error,))
    document.recompute()

    solids = []
    others = []
    for obj in document.Objects:
        # Only real geometry. FreeCAD makes an App::Part container for each
        # assembly product, with datum planes and axes of its own inside,
        # and those carry a shape too.
        if obj.isDerivedFrom("Part::Feature"):
            solids.append(describe(obj))
        else:
            others.append({"name": obj.Name, "label": obj.Label, "type": obj.TypeId})

    failures = []
    if not solids:
        failures.append("the file holds no shape")
    for solid in solids:
        check_soundness(solid, failures)

    # A second reading by another route: the plain reader, which gives one
    # shape for the whole file and knows nothing of names.
    plain = Part.Shape()
    plain.read(path)
    plain_reading = {
        "shape_type": plain.ShapeType,
        "n_solids": len(plain.Solids),
        "is_valid": plain.isValid(),
        "volume_mm3": plain.Volume,
    }
    rel_tol = DEFAULT_REL_TOL
    abs_tol_mm = DEFAULT_ABS_TOL_MM
    if expect is not None:
        rel_tol = expect.get("rel_tol", rel_tol)
        abs_tol_mm = expect.get("abs_tol_mm", abs_tol_mm)
    total_solids = sum(solid["n_solids"] for solid in solids)
    total_volume = sum(solid["volume_mm3"] for solid in solids)
    if plain_reading["n_solids"] != total_solids:
        failures.append(
            "the plain reader finds %d solids, the named reader %d"
            % (plain_reading["n_solids"], total_solids)
        )
    if abs(plain_reading["volume_mm3"] - total_volume) > rel_tol * abs(total_volume):
        failures.append(
            "the plain reader finds %.9g mm3 in all, the named reader %.9g mm3"
            % (plain_reading["volume_mm3"], total_volume)
        )
    if not plain_reading["is_valid"]:
        failures.append("the plain reader finds the file's shape not valid")

    if expect is not None:
        entries = expect["solids"]
        if len(solids) != len(entries):
            failures.append(
                "the file holds %d solid objects, expected exactly %d"
                % (len(solids), len(entries))
            )
        if "name" in entries[0]:
            want = sorted(entry["name"] for entry in entries)
            got = sorted(solid["label"] for solid in solids)
            if want != got:
                failures.append("labels are %r, expected %r" % (got, want))
            by_label = {solid["label"]: solid for solid in solids}
            pairs = [(entry, by_label.get(entry["name"])) for entry in entries]
        else:
            pairs = list(zip(entries, solids))
        for entry, solid in pairs:
            if solid is not None:
                check_against(entry, solid, rel_tol, abs_tol_mm, failures)

    return {
        "ok": not failures,
        "file": path,
        "freecad": ".".join(App.Version()[0:3]),
        "occt": getattr(Part, "OCC_VERSION", "?"),
        "n_objects": len(solids),
        "n_solids": total_solids,
        "solids": solids,
        "plain_reader": plain_reading,
        "other_objects": others,
        "rel_tol": rel_tol,
        "abs_tol_mm": abs_tol_mm,
        "failures": failures,
    }


def main():
    started = time.time()
    try:
        path, expect = read_arguments()
        result = check(path, expect)
        status = 0 if result["ok"] else 1
    except CannotCheck as error:
        result = {"ok": False, "error": str(error)}
        status = 2
    except Exception as error:  # a fault in this script or in FreeCAD's Python
        import traceback

        traceback.print_exc()
        result = {"ok": False, "error": "%s: %s" % (type(error).__name__, error)}
        status = 2
    result["seconds"] = round(time.time() - started, 3)
    print(MARKER + json.dumps(result))
    return status


STATUS = main()
sys.stdout.flush()
sys.stderr.flush()
# Without this FreeCAD would exit with its own status, which is 0.
os._exit(STATUS)

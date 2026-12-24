// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The test pieces, each with what it must measure, worked out by hand.
//!
//! Two programs include this file: `tests/export.rs`, which holds
//! OpenCASCADE's own measurements against these numbers, and
//! `examples/step_examples.rs`, which writes the same pieces to files with
//! the same numbers beside them for FreeCAD to check. So both checks rest
//! on one piece of arithmetic, and it is the arithmetic in the comments
//! below. No number here came from running the exporter.
//!
//! Every size is a plain round number of millimetres. None is a lumber
//! size: those come from the catalogue, which this crate may not read.

// Each of the two programs uses most of this file and not all of it.
#![allow(dead_code)]
// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them. They are given constants that are known to
// be good, and a failure here is a fault in this file.
#![allow(clippy::unwrap_used)]

use kerf_core::{Axis, Length, Point3};
use kerf_geom::{Cuboid, Prism, RigidMm, Solid, SolidMm, stock_blank};
use kerf_step::StepPart;

/// The time every test file is stamped with.
pub const TIME: &str = "2026-12-24T00:00:00";

/// What a part must measure, where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Expected {
    /// The label FreeCAD must show for the part.
    pub label: &'static str,
    pub volume_mm3: f64,
    /// Every face of every piece here is flat.
    pub faces: usize,
    pub bounds_mm: ([f64; 3], [f64; 3]),
    pub centre_of_mass_mm: [f64; 3],
}

/// One part of a piece.
#[derive(Debug, Clone)]
pub struct PiecePart {
    pub name: &'static str,
    pub solid: SolidMm,
    pub placement: RigidMm,
    pub expected: Expected,
}

/// What goes into one file.
#[derive(Debug, Clone)]
pub struct Piece {
    /// The file's name, without an ending.
    pub file: &'static str,
    pub parts: Vec<PiecePart>,
}

impl Piece {
    /// The parts as the exporter takes them.
    pub fn step_parts(&self) -> Vec<StepPart<'_>> {
        self.parts
            .iter()
            .map(|part| StepPart {
                name: part.name,
                solid: &part.solid,
                placement: part.placement,
            })
            .collect()
    }
}

/// A whole number of millimetres.
pub fn mm(value: i64) -> Length {
    Length::from_nm(value * Length::NM_PER_MM)
}

/// A box between two corners given in whole millimetres.
pub fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    let corner = |[x, y, z]: [i64; 3]| Point3::new(mm(x), mm(y), mm(z));
    Cuboid::new(corner(min), corner(max)).unwrap().into()
}

/// The pieces written to files and read back by FreeCAD: the brief's tests
/// 1 to 4, the first of them twice, and one more for the names that
/// OpenCASCADE would spoil.
pub fn all() -> Vec<Piece> {
    vec![
        jointed("jointed-flush", 0),
        jointed("jointed-past", 1),
        two_legs(),
        escaped_name(),
        mitered(),
        awkward_names(),
    ]
}

// ---------------------------------------------------------------------------
// 1. A jointed piece: a blank with a tenon on its top end and a mortise
//    through it.
//
// The blank is 90 wide, 40 thick and 600 long. In a part's own frame the
// width is centred on X, the thickness on Y, and the length runs up Z from
// zero (docs/adr/0001-frames-and-the-grid.md):
//
//   X -45..45,  Y -20..20,  Z 0..600        90 x 40 x 600 = 2,160,000 mm3
//
// The tenon is 60 x 12 and 25 long, centred on the top end, and joined to
// the blank as a union. The two touch in the top face and do not overlap:
//
//   X -30..30,  Y -6..6,  Z 600..625        60 x 12 x 25 = 18,000 mm3
//
// The mortise is 12 wide and 50 along the grain, centred on the width, right
// through the 40 thickness, and starts 150 from the bottom:
//
//   X -6..6,  Y -20..20,  Z 150..200        12 x 40 x 50 = 24,000 mm3
//
// The cutter that makes it comes in two forms. One stops exactly in the two
// faces of the blank, at Y = -20 and Y = 20. The other reaches `past` = 1 mm
// beyond each, from Y = -21 to Y = 21. Both remove the same wood, so
// everything below holds for both.
//
//   volume   2,160,000 + 18,000 - 24,000 = 2,154,000 mm3
//
//   faces    the blank's 6 (the top now has the tenon standing on it, and
//            the two wide faces have the mortise opening in them)
//            + the tenon's 4 sides and its end       5
//            + the mortise's 4 walls                 4
//            = 15, all flat
//
//   bounds   the blank's, with the tenon on top:
//            X -45..45,  Y -20..20,  Z 0..625        90 x 40 x 625
//
//   centre of mass
//            The blank, the tenon and the mortise are each centred on the
//            Z axis, so X = 0 and Y = 0.
//            Along Z the centres are at 600 / 2 = 300 for the blank,
//            600 + 25 / 2 = 612.5 for the tenon and 150 + 50 / 2 = 175 for
//            the mortise:
//
//              2,160,000 x 300   =  648,000,000
//              +  18,000 x 612.5 =   11,025,000
//              -  24,000 x 175   =    4,200,000
//                                   -----------
//                                   654,825,000
//
//              654,825,000 / 2,154,000 = 304.004178... mm
//
// The wrong answers are far away. Without the mortise the volume is
// 2,178,000 and the centre is at 302.58; with the mortise at the wrong end,
// 400 to 450 from the bottom, the volume is right and the centre is at
// 301.22, 2.8 mm from where it belongs.
// ---------------------------------------------------------------------------

/// The jointed piece, with a mortise cutter that reaches `past` millimetres
/// beyond each face of the blank.
pub fn jointed(file: &'static str, past: i64) -> Piece {
    let blank: Solid = stock_blank(mm(90), mm(40), mm(600)).unwrap().into();
    let tenon = cuboid([-30, -6, 600], [30, 6, 625]);
    let mortise = cuboid([-6, -20 - past, 150], [6, 20 + past, 200]);
    let solid = Solid::Difference(Box::new(Solid::Union(vec![blank, tenon])), vec![mortise]);
    Piece {
        file,
        parts: vec![PiecePart {
            name: "Stile",
            solid: solid.to_mm(),
            placement: RigidMm::IDENTITY,
            expected: Expected {
                label: "Stile",
                volume_mm3: 2_154_000.0,
                faces: 15,
                bounds_mm: ([-45.0, -20.0, 0.0], [45.0, 20.0, 625.0]),
                centre_of_mass_mm: [0.0, 0.0, 654_825_000.0 / 2_154_000.0],
            },
        }],
    }
}

// ---------------------------------------------------------------------------
// 2. Two parts with one name, one of them turned and moved.
//
// A leg is a blank 40 wide, 30 thick and 500 long with a notch out of one
// corner of its top end. The notch makes the leg lopsided, so that its
// centre of mass tells a turn from a mirror image and one direction of
// turning from the other; a plain box would look the same either way.
//
//   blank    X -20..20,  Y -15..15,  Z 0..500     40 x 30 x 500 = 600,000 mm3
//   notch    X 10..20,   Y 5..15,    Z 400..500   10 x 10 x 100 =  10,000 mm3
//
// The cutter for the notch reaches 1 mm past the blank on its three open
// sides (to X = 21, Y = 16 and Z = 501), which removes nothing more.
//
//   volume   600,000 - 10,000 = 590,000 mm3
//
//   faces    the blank's 6 (three of them now have a corner missing)
//            + the notch's 2 walls and its floor = 9, all flat
//
//   bounds   the blank's. The notch takes away one corner of eight, and
//            each of the six sides still has corners left on it.
//
//   centre of mass, in the leg's own frame
//            The blank's centre is at (0, 0, 250). The notch's is at
//            (15, 10, 450).
//
//              x = (600,000 x 0   - 10,000 x 15)  / 590,000
//                =   -150,000 / 590,000              = -0.254237...
//              y = (600,000 x 0   - 10,000 x 10)  / 590,000
//                =   -100,000 / 590,000              = -0.169491...
//              z = (600,000 x 250 - 10,000 x 450) / 590,000
//                = 145,500,000 / 590,000             = 246.610169...
//
// The first leg stands where it is. In the world it is as above.
//
// The second leg is turned a quarter turn about X and then moved by
// (100, 200, 300). The quarter turn takes Y to Z and Z to -Y, so a point
// (x, y, z) of the leg lands at
//
//   (x + 100,  -z + 200,  y + 300)
//
// As a matrix, by rows: (1, 0, 0), (0, 0, -1), (0, 1, 0).
//
//   bounds   X  -20 + 100 .. 20 + 100            =   80..120
//            Y  -500 + 200 .. 0 + 200            = -300..200
//            Z  -15 + 300 .. 15 + 300            =  285..315
//
//   centre of mass
//            x = -0.254237 + 100                 =  99.745763...
//            y = -246.610169 + 200               = -46.610169...
//            z = -0.169491 + 300                 = 299.830508...
//
// Turned the other way the leg would lie from Y = 200 to Y = 700, and as a
// mirror image its centre would be at Z = 300.169, 0.34 mm off.
//
// FreeCAD shows the second of two equal names with "001" added.
// ---------------------------------------------------------------------------

/// Two legs named "Leg", the second turned a quarter turn and moved.
pub fn two_legs() -> Piece {
    let leg = Solid::Difference(
        Box::new(stock_blank(mm(40), mm(30), mm(500)).unwrap().into()),
        vec![cuboid([10, 5, 400], [21, 16, 501])],
    )
    .to_mm();
    let centre = [
        -150_000.0 / 590_000.0,
        -100_000.0 / 590_000.0,
        145_500_000.0 / 590_000.0,
    ];
    let turned_and_moved = RigidMm {
        rotation: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        translation: [100.0, 200.0, 300.0],
    };
    Piece {
        file: "two-legs",
        parts: vec![
            PiecePart {
                name: "Leg",
                solid: leg.clone(),
                placement: RigidMm::IDENTITY,
                expected: Expected {
                    label: "Leg",
                    volume_mm3: 590_000.0,
                    faces: 9,
                    bounds_mm: ([-20.0, -15.0, 0.0], [20.0, 15.0, 500.0]),
                    centre_of_mass_mm: centre,
                },
            },
            PiecePart {
                name: "Leg",
                solid: leg,
                placement: turned_and_moved,
                expected: Expected {
                    label: "Leg001",
                    volume_mm3: 590_000.0,
                    faces: 9,
                    bounds_mm: ([80.0, -300.0, 285.0], [120.0, 200.0, 315.0]),
                    centre_of_mass_mm: [centre[0] + 100.0, -centre[2] + 200.0, centre[1] + 300.0],
                },
            },
        ],
    }
}

// ---------------------------------------------------------------------------
// 3. A name that a STEP file cannot hold as it is.
//
// An apostrophe ends a string in a STEP file and has to be doubled, and
// letters beyond ASCII have to be written in a coded form. The name has
// both: "Tête d'épaule".
//
// The part is a plain box, off the origin, with three different sizes:
//
//   X 10..40,  Y 20..40,  Z 30..40          30 x 20 x 10 = 6,000 mm3
//   faces    6
//   centre   (10 + 40) / 2 = 25,  (20 + 40) / 2 = 30,  (30 + 40) / 2 = 35
// ---------------------------------------------------------------------------

/// The name of the part in [`escaped_name`].
pub const NAME_TO_ESCAPE: &str = "Tête d'épaule";

/// A box with a name that needs escaping.
pub fn escaped_name() -> Piece {
    Piece {
        file: "escaped-name",
        parts: vec![PiecePart {
            name: NAME_TO_ESCAPE,
            solid: cuboid([10, 20, 30], [40, 40, 40]).to_mm(),
            placement: RigidMm::IDENTITY,
            expected: Expected {
                label: NAME_TO_ESCAPE,
                volume_mm3: 6_000.0,
                faces: 6,
                bounds_mm: ([10.0, 20.0, 30.0], [40.0, 40.0, 40.0]),
                centre_of_mass_mm: [25.0, 30.0, 35.0],
            },
        }],
    }
}

// ---------------------------------------------------------------------------
// 3b. Names that OpenCASCADE would spoil if it were handed them
//     (src/text.rs says how), each on a part of its own in one file.
//
// Every part is the same box, 10 x 20 x 30, and they stand in a row, each
// 100 further along X than the one before. For part n, counted from zero:
//
//   X 100n..100n + 10,  Y 0..20,  Z 0..30   10 x 20 x 30 = 6,000 mm3
//   faces    6
//   centre   (100n + 5, 10, 15)
// ---------------------------------------------------------------------------

/// A name longer than the 72 characters of a line in a STEP file from
/// OpenCASCADE.
pub const LONG_NAME: &str = "A long name, a good deal longer than the seventy-two characters \
                             that a line of a STEP file from OpenCASCADE holds";

/// A name of 33 characters, none of them ASCII. In the file each takes four
/// hexadecimal digits, so the name is far longer than a line there too.
pub const LONG_NAME_BEYOND_ASCII: &str =
    "日本語の名前はとても長い名前でありまして七十二文字を超えるはずです";

/// The names of the parts in [`awkward_names`], in order: a backslash; a
/// backslash that looks like the start of a directive; spaces at both ends;
/// the two long names; and a character beyond the first 65,536.
pub const AWKWARD_NAMES: [&str; 6] = [
    "a\\b",
    "\\S\\B",
    " Leg ",
    LONG_NAME,
    LONG_NAME_BEYOND_ASCII,
    "𝄞 clef",
];

/// Six boxes in a row, each with a name that is hard to write.
pub fn awkward_names() -> Piece {
    let parts = AWKWARD_NAMES
        .iter()
        .zip([0.0, 100.0, 200.0, 300.0, 400.0, 500.0])
        .map(|(name, along)| PiecePart {
            name,
            solid: cuboid([0, 0, 0], [10, 20, 30]).to_mm(),
            placement: RigidMm {
                translation: [along, 0.0, 0.0],
                ..RigidMm::IDENTITY
            },
            expected: Expected {
                label: name,
                volume_mm3: 6_000.0,
                faces: 6,
                bounds_mm: ([along, 0.0, 0.0], [along + 10.0, 20.0, 30.0]),
                centre_of_mass_mm: [along + 5.0, 10.0, 15.0],
            },
        })
        .collect();
    Piece {
        file: "awkward-names",
        parts,
    }
}

// ---------------------------------------------------------------------------
// 4. A part cut by a prism: a blank with its top end mitered at 45 degrees.
//
// The blank is 80 wide, 20 thick and 300 long:
//
//   X -40..40,  Y -10..10,  Z 0..300        80 x 20 x 300 = 480,000 mm3
//
// The miter runs across the width. Seen from the front, along Y, the saw
// line goes from the top corner at X = 40, Z = 300 down to X = -40,
// Z = 220: for every millimetre across, one millimetre down, which is 45
// degrees. Everything above that line comes off.
//
// What comes off is a triangle with corners (X, Z) = (-40, 220), (40, 300)
// and (-40, 300), through the whole thickness. Its two short sides are both
// 80 long:
//
//   area     80 x 80 / 2 = 3,200 mm2
//   volume   3,200 x 20 = 64,000 mm3
//   centre   the mean of the corners:
//            X = (-40 + 40 - 40) / 3 = -40 / 3,   Z = (220 + 300 + 300) / 3
//            = 820 / 3,   and Y = 0
//
// The cutter is a prism along Y with a larger triangle on the same line, so
// that it reaches past the blank everywhere but on the saw line itself:
// corners (X, Z) = (-50, 210), (50, 310), (-50, 310), from Y = -11 to
// Y = 11. Both (-50, 210) and (50, 310) lie on the saw line Z = X + 260.
// A prism along Y takes its outline as (Z, X) pairs.
//
//   volume   480,000 - 64,000 = 416,000 mm3
//
//   faces    the bottom, the two edges (one now 220 long, one still 300),
//            the two wide faces, and the miter. The top is gone: the saw
//            line ends in its far edge. 6, all flat.
//
//   bounds   the blank's. The corner at X = 40, Z = 300 is still there, as
//            the point of the miter.
//
//   centre of mass
//            x = (480,000 x 0 - 64,000 x (-40 / 3)) / 416,000
//              = (2,560,000 / 3) / 416,000 = 80 / 39        =   2.051282...
//            y = 0
//            z = (480,000 x 150 - 64,000 x 820 / 3) / 416,000
//              = (72,000,000 - 52,480,000 / 3) / 416,000
//              = 163,520,000 / 1,248,000 = 5,110 / 39       = 131.025641...
//
// A miter the other way, down to the other edge, would give the same volume
// and bounds, and a centre at x = -2.05.
// ---------------------------------------------------------------------------

/// A blank with a 45 degree miter, cut by a prism.
pub fn mitered() -> Piece {
    let blank: Solid = stock_blank(mm(80), mm(20), mm(300)).unwrap().into();
    let above_the_saw_line = Prism::new(
        Axis::Y,
        vec![[mm(210), mm(-50)], [mm(310), mm(50)], [mm(310), mm(-50)]],
        mm(-11),
        mm(11),
    )
    .unwrap();
    let solid = Solid::Difference(Box::new(blank), vec![above_the_saw_line.into()]);
    Piece {
        file: "mitered",
        parts: vec![PiecePart {
            name: "Mitered rail",
            solid: solid.to_mm(),
            placement: RigidMm::IDENTITY,
            expected: Expected {
                label: "Mitered rail",
                volume_mm3: 416_000.0,
                faces: 6,
                bounds_mm: ([-40.0, -10.0, 0.0], [40.0, 10.0, 300.0]),
                centre_of_mass_mm: [80.0 / 39.0, 0.0, 5_110.0 / 39.0],
            },
        }],
    }
}

// ---------------------------------------------------------------------------
// What FreeCAD is told to expect.
// ---------------------------------------------------------------------------

/// The plan's tolerances for the FreeCAD check: volume within one part in a
/// million, lengths within a thousandth of a millimetre.
pub const FREECAD_RELATIVE_TOLERANCE: f64 = 1e-6;
pub const FREECAD_LENGTH_TOLERANCE_MM: f64 = 0.001;

/// A text as JSON writes one.
fn json_string(text: &str) -> String {
    let mut json = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            control if control.is_control() => {
                json.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => json.push(other),
        }
    }
    json.push('"');
    json
}

/// Numbers as a JSON list. `{:?}` writes a float with every digit it has,
/// and always with a decimal point.
fn json_numbers(numbers: &[f64]) -> String {
    let items: Vec<String> = numbers.iter().map(|number| format!("{number:?}")).collect();
    format!("[{}]", items.join(", "))
}

/// What `tests/verify_step.py` must find for one part.
fn expected_solid(expected: &Expected) -> String {
    let (low, high) = expected.bounds_mm;
    let bounds: Vec<f64> = low.into_iter().chain(high).collect();
    format!(
        "    {{\n      \
           \"name\": {},\n      \
           \"volume_mm3\": {:?},\n      \
           \"bbox_mm\": {},\n      \
           \"centre_of_mass_mm\": {},\n      \
           \"faces\": {},\n      \
           \"all_flat\": true\n    \
         }}",
        json_string(expected.label),
        expected.volume_mm3,
        json_numbers(&bounds),
        json_numbers(&expected.centre_of_mass_mm),
        expected.faces,
    )
}

/// The whole of a piece's `expect.json` for `tests/verify_step.py`: the
/// hand-calculated numbers above, and nothing the exporter measured.
pub fn expectations(piece: &Piece) -> String {
    let solids: Vec<String> = piece
        .parts
        .iter()
        .map(|part| expected_solid(&part.expected))
        .collect();
    format!(
        "{{\n  \
           \"rel_tol\": {FREECAD_RELATIVE_TOLERANCE:e},\n  \
           \"abs_tol_mm\": {FREECAD_LENGTH_TOLERANCE_MM},\n  \
           \"solids\": [\n{}\n  ]\n\
         }}\n",
        solids.join(",\n")
    )
}

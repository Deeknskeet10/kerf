// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, spike B: `export_step` turns named, placed parts into the
//! text of one STEP file (`docs/milestone-0-plan.md`, section 6B).
//!
//! These tests need OpenCASCADE, so they are compiled only with the `step`
//! feature. The flake's checks always build with that feature, so its
//! `test` check runs them inside the Nix sandbox, which is what shows that
//! the bridge builds and works there.
//!
//! What is held against hand arithmetic here is OpenCASCADE's own measure
//! of each solid it wrote. Whether another program reads the same solids
//! out of the file is FreeCAD's part of the check, outside these tests:
//! `examples/step_examples.rs` writes the pieces of `tests/pieces/mod.rs`
//! to files, and `tests/verify_step.py` holds each file against the same
//! hand-calculated numbers.

#![cfg(feature = "step")]
// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used)]

use std::process::Command;

use kerf_core::Axis;
use kerf_geom::{MAX_COORDINATE_MM, MAX_DEPTH, RigidMm, Solid, SolidMm};
use kerf_step::{PartReport, StepError, StepFile, StepHeader, StepPart, export_step};

mod pieces;

use pieces::{Expected, Piece, cuboid};

const HEADER: StepHeader<'static> = StepHeader {
    time_stamp: pieces::TIME,
};

/// How near OpenCASCADE's measurements must come to the hand arithmetic.
///
/// Every face in these tests is flat, and on flat faces OpenCASCADE's sums
/// for volume and centre of mass are exact but for the rounding of floats.
/// So the tests ask for much more than FreeCAD's check does (one part in a
/// million, and a thousandth of a millimetre): a volume within one part in
/// a thousand million, and a length within a millionth of a millimetre,
/// which is ten times the 1e-7 mm inside which OpenCASCADE itself takes two
/// points for one.
const VOLUME_TOLERANCE: f64 = 1e-9;
const LENGTH_TOLERANCE_MM: f64 = 1e-6;

fn near(got: [f64; 3], want: [f64; 3]) -> bool {
    got.iter()
        .zip(want)
        .all(|(got, want)| (got - want).abs() <= LENGTH_TOLERANCE_MM)
}

/// Holds one part's report against its hand-calculated numbers.
fn assert_measures(report: &PartReport, name: &str, expected: &Expected) {
    assert_eq!(report.name, name);
    assert!(
        (report.volume_mm3 - expected.volume_mm3).abs() <= VOLUME_TOLERANCE * expected.volume_mm3,
        "{name}: OpenCASCADE measures {} mm3, and the hand value is {} mm3",
        report.volume_mm3,
        expected.volume_mm3
    );
    assert_eq!(report.faces, expected.faces, "{name}: faces");
    assert!(
        near(report.bounds_mm.0, expected.bounds_mm.0)
            && near(report.bounds_mm.1, expected.bounds_mm.1),
        "{name}: bounds {:?}, and the hand value is {:?}",
        report.bounds_mm,
        expected.bounds_mm
    );
    assert!(
        near(report.centre_of_mass_mm, expected.centre_of_mass_mm),
        "{name}: centre of mass {:?}, and the hand value is {:?}",
        report.centre_of_mass_mm,
        expected.centre_of_mass_mm
    );
}

/// Exports a piece and holds every part against its numbers.
fn export_and_measure(piece: &Piece) -> StepFile {
    let file = export_step(&piece.step_parts(), &HEADER).unwrap();
    assert_eq!(file.parts.len(), piece.parts.len());
    for (report, part) in file.parts.iter().zip(&piece.parts) {
        assert_measures(report, part.name, &part.expected);
    }
    assert_is_a_whole_step_file(&file.text, piece.parts.len());
    file
}

/// One part with no move, under the header every test uses.
fn export_one(name: &str, solid: &SolidMm) -> Result<StepFile, StepError> {
    export_placed(name, solid, RigidMm::IDENTITY)
}

fn export_placed(name: &str, solid: &SolidMm, placement: RigidMm) -> Result<StepFile, StepError> {
    export_step(
        &[StepPart {
            name,
            solid,
            placement,
        }],
        &HEADER,
    )
}

fn block(min: [f64; 3], max: [f64; 3]) -> SolidMm {
    SolidMm::Cuboid { min, max }
}

/// How many times `word` opens a record in a STEP file, such as
/// `#12 = ADVANCED_FACE(...)`.
fn records(text: &str, word: &str) -> usize {
    text.matches(&format!("= {word}(")).count()
}

/// The file starts and ends as a STEP file does, is plain ASCII, and holds
/// one assembly with `parts` parts in it, each a solid of its own.
fn assert_is_a_whole_step_file(text: &str, parts: usize) {
    assert!(text.starts_with("ISO-10303-21;\n"), "not a STEP file");
    assert!(text.ends_with("END-ISO-10303-21;\n"), "cut short");
    assert!(text.is_ascii(), "a STEP file is plain ASCII");
    assert_eq!(records(text, "MANIFOLD_SOLID_BREP"), parts);
    assert_eq!(records(text, "NEXT_ASSEMBLY_USAGE_OCCURRENCE"), parts);
    // One product for each part, and one for the assembly they are in.
    assert_eq!(records(text, "PRODUCT"), parts + 1);
    assert!(text.contains("= PRODUCT('Assembly','Assembly','',("));
    // In millimetres.
    assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"));
}

// ---------------------------------------------------------------------------
// 1. A jointed piece, with the mortise cutter stopping exactly in the two
//    faces and reaching 1 mm past each. The arithmetic is in
//    tests/pieces/mod.rs.
// ---------------------------------------------------------------------------

#[test]
fn a_jointed_piece_measures_what_the_hand_arithmetic_says() {
    let flush = export_and_measure(&pieces::jointed("jointed-flush", 0));
    let past = export_and_measure(&pieces::jointed("jointed-past", 1));

    // One closed shell of fifteen faces in each file.
    for file in [&flush, &past] {
        assert_eq!(records(&file.text, "CLOSED_SHELL"), 1);
        assert_eq!(records(&file.text, "ADVANCED_FACE"), 15);
        assert_eq!(records(&file.text, "PLANE"), 15);
    }

    // Both cutters remove the same wood, so both reports are the same: to
    // the last face, and to within the tolerances above in the floats.
    let (flush, past) = (&flush.parts[0], &past.parts[0]);
    assert_eq!(flush.faces, past.faces);
    assert!((flush.volume_mm3 - past.volume_mm3).abs() <= VOLUME_TOLERANCE * 2_154_000.0);
    assert!(near(flush.bounds_mm.0, past.bounds_mm.0));
    assert!(near(flush.bounds_mm.1, past.bounds_mm.1));
    assert!(near(flush.centre_of_mass_mm, past.centre_of_mass_mm));
}

// ---------------------------------------------------------------------------
// 2. Two parts with one name, the second turned a quarter turn and moved.
// ---------------------------------------------------------------------------

#[test]
fn two_parts_with_one_name_each_stand_where_they_were_put() {
    let file = export_and_measure(&pieces::two_legs());

    assert_eq!(file.parts[0].name, "Leg");
    assert_eq!(file.parts[1].name, "Leg");
    // Each leg is a product of its own, named on the product and on its use
    // in the assembly, and the uses are numbered from one.
    assert_eq!(file.text.matches("= PRODUCT('Leg','Leg','',(").count(), 2);
    assert_eq!(
        file.text
            .matches("= NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','Leg','',")
            .count(),
        1
    );
    assert_eq!(
        file.text
            .matches("= NEXT_ASSEMBLY_USAGE_OCCURRENCE('2','Leg','',")
            .count(),
        1
    );
}

// ---------------------------------------------------------------------------
// 3. A name that needs escaping.
//
// By the standard's rules (src/text.rs) the apostrophe is doubled, and ê
// and é, which are characters EA and E9 in hexadecimal, are written as
// \X2\00EA\X0\ and \X2\00E9\X0\.
// ---------------------------------------------------------------------------

#[test]
fn a_name_is_written_by_the_standards_rules() {
    let file = export_and_measure(&pieces::escaped_name());
    assert_eq!(file.parts[0].name, "Tête d'épaule");

    let written = r"'T\X2\00EA\X0\te d''\X2\00E9\X0\paule'";
    assert!(
        file.text
            .contains(&format!("= PRODUCT({written},{written},'',(")),
        "the product is not named as expected"
    );
    assert!(
        file.text.contains(&format!(
            "= NEXT_ASSEMBLY_USAGE_OCCURRENCE('1',{written},'',"
        )),
        "the use of the product is not named as expected"
    );
}

/// Names OpenCASCADE would spoil if it were handed them (src/text.rs says
/// how), each on a part of its own, and each as the file must hold it:
///
/// - a backslash is doubled, also where it and what follows look like a
///   directive;
/// - spaces at the ends stay;
/// - a name longer than a line of 72 characters is in one piece;
/// - a character beyond ASCII is its number in hexadecimal, four digits in
///   `\X2\`, or eight in `\X4\` for one beyond the first 65,536, such as the
///   musical sign 𝄞, which is character 1D11E.
///
/// The long name beyond ASCII, character by character from the Unicode
/// tables for kana and for the ideographs:
///
/// ```text
/// 日 65E5  本 672C  語 8A9E  の 306E  名 540D  前 524D  は 306F  と 3068
/// て 3066  も 3082  長 9577  い 3044  名 540D  前 524D  で 3067  あ 3042
/// り 308A  ま 307E  し 3057  て 3066  七 4E03  十 5341  二 4E8C  文 6587
/// 字 5B57  を 3092  超 8D85  え 3048  る 308B  は 306F  ず 305A  で 3067
/// す 3059
/// ```
#[test]
fn names_opencascade_would_spoil_are_written_whole() {
    assert!(pieces::LONG_NAME.len() > 72);
    assert_eq!(pieces::LONG_NAME_BEYOND_ASCII.chars().count(), 33);
    let written = [
        r"'a\\b'".to_owned(),
        r"'\\S\\B'".to_owned(),
        "' Leg '".to_owned(),
        format!("'{}'", pieces::LONG_NAME),
        concat!(
            r"'\X2\",
            "65E5672C8A9E306E540D524D306F3068",
            "3066308295773044540D524D30673042",
            "308A307E305730664E0353414E8C6587",
            "5B5730928D853048308B306F305A3067",
            "3059",
            r"\X0\'"
        )
        .to_owned(),
        r"'\X4\0001D11E\X0\ clef'".to_owned(),
    ];

    let piece = pieces::awkward_names();
    let file = export_and_measure(&piece);

    assert_eq!(piece.parts.len(), written.len());
    for ((part, report), written) in piece.parts.iter().zip(&file.parts).zip(&written) {
        // The report carries the name as it was given.
        assert_eq!(report.name, part.name);
        assert_eq!(
            file.text
                .matches(&format!("= PRODUCT({written},{written},'',("))
                .count(),
            1,
            "{:?} is not written as {written}",
            part.name
        );
    }
    // The use of each part in the assembly is named as well. The fifth is
    // the long name beyond ASCII.
    assert!(file.text.contains(&format!(
        "= NEXT_ASSEMBLY_USAGE_OCCURRENCE('5',{},'',",
        written[4]
    )));
    // Nothing of a stand-in is left behind.
    assert!(!file.text.contains("kerf-step-name"));
}

/// Many parts in one file, so that the stand-ins for their names have one,
/// two and three digits and the file's own numbering runs to five.
///
/// Part n, counted from zero, is a cube of 1 mm standing 2n mm along X, and
/// is named "Part n" with an é after it, so that every name needs coding:
///
///   volume   1 mm3
///   bounds   X 2n..2n + 1,  Y 0..1,  Z 0..1
///   centre   (2n + 0.5, 0.5, 0.5)
///
/// Each name must be in the file as its product once, and no part may have
/// taken another's: part 1 is not part 10, 11 or 100.
#[test]
fn many_parts_each_keep_their_own_name() {
    const PARTS: u32 = 120;
    let unit = block([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let names: Vec<String> = (0..PARTS).map(|n| format!("Part {n}é")).collect();
    let parts: Vec<StepPart<'_>> = names
        .iter()
        .zip(0..PARTS)
        .map(|(name, n)| StepPart {
            name,
            solid: &unit,
            placement: RigidMm {
                translation: [2.0 * f64::from(n), 0.0, 0.0],
                ..RigidMm::IDENTITY
            },
        })
        .collect();

    let file = export_step(&parts, &HEADER).unwrap();

    assert_eq!(file.parts.len(), names.len());
    assert_is_a_whole_step_file(&file.text, names.len());
    for ((report, name), n) in file.parts.iter().zip(&names).zip(0..PARTS) {
        let along = 2.0 * f64::from(n);
        assert_eq!(&report.name, name);
        assert!((report.volume_mm3 - 1.0).abs() <= VOLUME_TOLERANCE);
        assert!(near(report.bounds_mm.0, [along, 0.0, 0.0]));
        assert!(near(report.bounds_mm.1, [along + 1.0, 1.0, 1.0]));
        assert!(near(report.centre_of_mass_mm, [along + 0.5, 0.5, 0.5]));

        // é is character E9.
        let written = format!(r"'Part {n}\X2\00E9\X0\'");
        assert_eq!(
            file.text
                .matches(&format!("= PRODUCT({written},{written},'',("))
                .count(),
            1,
            "{name}"
        );
        // The use numbered n + 1 is the use of part n.
        assert!(file.text.contains(&format!(
            "= NEXT_ASSEMBLY_USAGE_OCCURRENCE('{}',{written},'',",
            n + 1
        )));
    }
    assert!(!file.text.contains("kerf-step-name"));
}

// ---------------------------------------------------------------------------
// 4. A part cut by a prism.
// ---------------------------------------------------------------------------

#[test]
fn a_blank_mitered_by_a_prism_measures_what_the_hand_arithmetic_says() {
    let file = export_and_measure(&pieces::mitered());
    assert_eq!(records(&file.text, "ADVANCED_FACE"), 6);
}

/// A prism along each axis, so that a wrong reading of which coordinates an
/// outline has, or of which way round it runs, shows up for all three.
///
/// The outline is the right triangle (0, 0), (30, 0), (0, 60), pushed from
/// 10 to 50 along the axis:
///
///   area     30 x 60 / 2 = 900 mm2
///   volume   900 x (50 - 10) = 36,000 mm3
///   centre   in the outline, the mean of the corners: (10, 20);
///            along the axis, (10 + 50) / 2 = 30
///   faces    the two ends and the three sides = 5
///
/// The outline's two coordinates are the two axes that follow the prism's
/// own in the order X, Y, Z, X: so (X, Y) along Z, (Y, Z) along X and
/// (Z, X) along Y. That puts the solid here:
///
///   along Z   X 0..30,   Y 0..60,   Z 10..50    centre (10, 20, 30)
///   along X   X 10..50,  Y 0..30,   Z 0..60     centre (30, 10, 20)
///   along Y   X 0..60,   Y 10..50,  Z 0..30     centre (20, 30, 10)
#[test]
fn a_prism_along_each_axis_lies_where_its_outline_says() {
    let prism = |axis| SolidMm::Prism {
        axis,
        outline: vec![[0.0, 0.0], [30.0, 0.0], [0.0, 60.0]],
        from: 10.0,
        to: 50.0,
    };
    let expected = |label, bounds_mm, centre_of_mass_mm| Expected {
        label,
        volume_mm3: 36_000.0,
        faces: 5,
        bounds_mm,
        centre_of_mass_mm,
    };
    let (along_z, along_x, along_y) = (prism(Axis::Z), prism(Axis::X), prism(Axis::Y));
    let parts = [
        ("Along Z", &along_z),
        ("Along X", &along_x),
        ("Along Y", &along_y),
    ]
    .map(|(name, solid)| StepPart {
        name,
        solid,
        placement: RigidMm::IDENTITY,
    });

    let file = export_step(&parts, &HEADER).unwrap();

    assert_measures(
        &file.parts[0],
        "Along Z",
        &expected(
            "Along Z",
            ([0.0, 0.0, 10.0], [30.0, 60.0, 50.0]),
            [10.0, 20.0, 30.0],
        ),
    );
    assert_measures(
        &file.parts[1],
        "Along X",
        &expected(
            "Along X",
            ([10.0, 0.0, 0.0], [50.0, 30.0, 60.0]),
            [30.0, 10.0, 20.0],
        ),
    );
    assert_measures(
        &file.parts[2],
        "Along Y",
        &expected(
            "Along Y",
            ([0.0, 10.0, 0.0], [60.0, 50.0, 30.0]),
            [20.0, 30.0, 10.0],
        ),
    );
    assert_is_a_whole_step_file(&file.text, 3);
}

// ---------------------------------------------------------------------------
// The other kinds of node: a move inside a tree, a move around a tree, and
// an intersection.
// ---------------------------------------------------------------------------

/// A cutter that is turned and moved before it cuts.
///
/// The part is a cube from (0, 0, 0) to (40, 40, 40): 64,000 mm3.
///
/// The cutter is the box (0, 0, 0) to (10, 20, 30), turned a quarter turn
/// about Z and then moved 50 along X. The quarter turn takes X to Y and Y
/// to -X, so a point (x, y, z) lands at (-y + 50, x, z), and the cutter
/// lies at
///
///   X -20 + 50 .. 0 + 50 = 30..50,   Y 0..10,   Z 0..30
///
/// Inside the cube that is X 30..40, Y 0..10, Z 0..30: a notch of
/// 10 x 10 x 30 = 3,000 mm3 along one bottom edge, centred at (35, 5, 15).
///
///   volume   64,000 - 3,000 = 61,000 mm3
///   faces    the cube's 6 + the notch's 2 walls and its top = 9
///   bounds   the cube's
///   centre   x = (64,000 x 20 - 3,000 x 35) / 61,000 = 1,175,000 / 61,000
///            y = (64,000 x 20 - 3,000 x 5)  / 61,000 = 1,265,000 / 61,000
///            z = (64,000 x 20 - 3,000 x 15) / 61,000 = 1,235,000 / 61,000
///
/// Turned the other way the cutter would lie at X 50..70, clear of the
/// cube, and the volume would be 64,000.
#[test]
fn a_cutter_is_moved_before_it_cuts() {
    let quarter_turn_about_z = RigidMm {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [50.0, 0.0, 0.0],
    };
    let solid = SolidMm::Difference(
        Box::new(block([0.0, 0.0, 0.0], [40.0, 40.0, 40.0])),
        vec![SolidMm::Moved(
            Box::new(block([0.0, 0.0, 0.0], [10.0, 20.0, 30.0])),
            quarter_turn_about_z,
        )],
    );

    let file = export_one("Notched cube", &solid).unwrap();

    assert_measures(
        &file.parts[0],
        "Notched cube",
        &Expected {
            label: "Notched cube",
            volume_mm3: 61_000.0,
            faces: 9,
            bounds_mm: ([0.0, 0.0, 0.0], [40.0, 40.0, 40.0]),
            centre_of_mass_mm: [
                1_175_000.0 / 61_000.0,
                1_265_000.0 / 61_000.0,
                1_235_000.0 / 61_000.0,
            ],
        },
    );
}

/// A tree whose outermost node is a move, under a placement.
///
/// The box (0, 0, 0) to (10, 20, 30), 6,000 mm3, is turned and moved as the
/// cutter above was: it lies at X 30..50, Y 0..10, Z 0..30 in the part's
/// own frame. The part then stands at (1000, 2000, 3000):
///
///   bounds   X 1030..1050,  Y 2000..2010,  Z 3000..3030
///   centre   (1040, 2005, 3015)
///
/// The file holds the part in its own frame, with the move worked into its
/// corners, and the placement as it was given: (1000, 2000, 3000) with no
/// turn. The points of that frame are checked below: the far corner of the
/// box in the part's frame, (50, 10, 30), is in the file, and the far
/// corner in the world, (1050, 2010, 3030), is not, because the placement
/// is kept apart from the solid.
#[test]
fn a_move_around_a_whole_tree_is_part_of_the_solid() {
    let quarter_turn_about_z = RigidMm {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [50.0, 0.0, 0.0],
    };
    let solid = SolidMm::Moved(
        Box::new(block([0.0, 0.0, 0.0], [10.0, 20.0, 30.0])),
        quarter_turn_about_z,
    );
    let stands_at = RigidMm {
        translation: [1000.0, 2000.0, 3000.0],
        ..RigidMm::IDENTITY
    };

    let file = export_placed("Turned block", &solid, stands_at).unwrap();

    assert_measures(
        &file.parts[0],
        "Turned block",
        &Expected {
            label: "Turned block",
            volume_mm3: 6_000.0,
            faces: 6,
            bounds_mm: ([1030.0, 2000.0, 3000.0], [1050.0, 2010.0, 3030.0]),
            centre_of_mass_mm: [1040.0, 2005.0, 3015.0],
        },
    );
    assert!(file.text.contains("CARTESIAN_POINT('',(50.,10.,30.))"));
    assert!(
        file.text
            .contains("CARTESIAN_POINT('',(1.E+03,2.E+03,3.E+03))")
    );
    assert!(!file.text.contains("(1.05E+03,2.01E+03,3.03E+03)"));
}

/// What two boxes share.
///
/// (0, 0, 0)..(40, 40, 40) and (10, 20, 30)..(50, 60, 70) share the box
/// from the higher of each pair of low corners to the lower of each pair of
/// high ones: (10, 20, 30)..(40, 40, 40).
///
///   volume   30 x 20 x 10 = 6,000 mm3
///   centre   (25, 30, 35)
///   faces    6
///
/// A third box that covers that whole box changes nothing, and a third box
/// clear of it leaves nothing.
#[test]
fn an_intersection_is_what_all_its_solids_share() {
    let first = block([0.0, 0.0, 0.0], [40.0, 40.0, 40.0]);
    let second = block([10.0, 20.0, 30.0], [50.0, 60.0, 70.0]);
    let all_around = block([-5.0, -5.0, -5.0], [100.0, 100.0, 100.0]);
    let elsewhere = block([200.0, 200.0, 200.0], [300.0, 300.0, 300.0]);
    let shared = Expected {
        label: "Shared",
        volume_mm3: 6_000.0,
        faces: 6,
        bounds_mm: ([10.0, 20.0, 30.0], [40.0, 40.0, 40.0]),
        centre_of_mass_mm: [25.0, 30.0, 35.0],
    };

    let two = SolidMm::Intersection(vec![first.clone(), second.clone()]);
    assert_measures(
        &export_one("Shared", &two).unwrap().parts[0],
        "Shared",
        &shared,
    );

    let three = SolidMm::Intersection(vec![first.clone(), second.clone(), all_around]);
    assert_measures(
        &export_one("Shared", &three).unwrap().parts[0],
        "Shared",
        &shared,
    );

    let nothing = SolidMm::Intersection(vec![first, second, elsewhere]);
    assert_eq!(
        export_one("Shared", &nothing),
        Err(StepError::EmptyPart {
            part: "Shared".to_owned()
        })
    );
}

// ---------------------------------------------------------------------------
// The first probe's piece, kept from the probe this crate began as: a box
// with a pocket in its top.
//
// Stock: (10, 20, 30) to (50, 80, 130). It is off the origin and its three
// sizes differ, so a shifted or turned result shows in the bounds.
//
//   size    50 - 10 = 40,  80 - 20 = 60,  130 - 30 = 100
//   volume  40 x 60 x 100 = 240,000 mm3,  centred at (30, 50, 80)
//
// Cut: (20, 35, 90) to (40, 65, 140). It lies inside the stock in X and Y
// and reaches 10 mm past its top in Z, so it makes a pocket open at the
// top.
//
//   inside the stock, Z from 90 to 130:  20 x 30 x 40 = 24,000 mm3,
//   centred at (30, 50, 110)
//
// What is left:
//
//   volume   240,000 - 24,000 = 216,000 mm3
//   bounds   the stock's
//   faces    6 of the stock (the top now has a hole in it)
//            + 4 walls of the pocket + 1 floor = 11
//   centre   X = 30 and Y = 50, where both centres are;
//            Z = (240,000 x 80 - 24,000 x 110) / 216,000
//              = 16,560,000 / 216,000 = 76.666...
// ---------------------------------------------------------------------------

#[test]
fn the_first_probes_box_with_a_pocket_still_measures_the_same() {
    let solid = SolidMm::Difference(
        Box::new(block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0])),
        vec![block([20.0, 35.0, 90.0], [40.0, 65.0, 140.0])],
    );

    let file = export_one("Pocketed block", &solid).unwrap();

    assert_measures(
        &file.parts[0],
        "Pocketed block",
        &Expected {
            label: "Pocketed block",
            volume_mm3: 216_000.0,
            faces: 11,
            bounds_mm: ([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]),
            centre_of_mass_mm: [30.0, 50.0, 16_560_000.0 / 216_000.0],
        },
    );
    assert_is_a_whole_step_file(&file.text, 1);
    assert_eq!(records(&file.text, "ADVANCED_FACE"), 11);
}

// ---------------------------------------------------------------------------
// 5. Errors. Each is its typed error, there is no text with it, and the
//    process lives to export the next piece.
// ---------------------------------------------------------------------------

fn refused(result: Result<StepFile, StepError>) -> String {
    match result {
        Err(StepError::InvalidInput(reason)) => reason,
        other => panic!("expected the input to be refused, got {other:?}"),
    }
}

/// After whatever went before, a good piece is still exported and still
/// measures what it should.
fn assert_the_exporter_still_works() {
    export_and_measure(&pieces::mitered());
}

#[test]
fn no_parts_is_an_error() {
    assert_eq!(
        refused(export_step(&[], &HEADER)),
        "there are no parts to export"
    );
    assert_the_exporter_still_works();
}

/// The stock is 40 x 60 x 100 from (10, 20, 30). The cutter covers it with
/// 1 mm to spare on every side, so nothing is left. So does a part made of
/// nothing to begin with: a union of no solids is the empty solid.
#[test]
fn a_cut_that_removes_everything_is_an_error() {
    let stock = block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]);
    let all = block([9.0, 19.0, 29.0], [51.0, 81.0, 131.0]);
    let nothing_left = SolidMm::Difference(Box::new(stock.clone()), vec![all.clone()]);
    let empty = || {
        Err(StepError::EmptyPart {
            part: "Rail".to_owned(),
        })
    };

    assert_eq!(export_one("Rail", &nothing_left), empty());
    assert_eq!(export_one("Rail", &SolidMm::Union(Vec::new())), empty());
    // Nothing, with something cut out of it; and nothing, moved.
    let cut_from_nothing = SolidMm::Difference(Box::new(SolidMm::Union(Vec::new())), vec![all]);
    assert_eq!(export_one("Rail", &cut_from_nothing), empty());
    let nothing_moved = SolidMm::Moved(Box::new(nothing_left), RigidMm::IDENTITY);
    assert_eq!(export_one("Rail", &nothing_moved), empty());

    // Cutting nothing out of the stock, and joining nothing to it, leave
    // the stock: 40 x 60 x 100 = 240,000 mm3.
    let untouched = SolidMm::Union(vec![
        SolidMm::Union(Vec::new()),
        SolidMm::Difference(Box::new(stock), vec![SolidMm::Union(Vec::new())]),
    ]);
    let file = export_one("Rail", &untouched).unwrap();
    assert!((file.parts[0].volume_mm3 - 240_000.0).abs() <= VOLUME_TOLERANCE * 240_000.0);
    assert_eq!(file.parts[0].faces, 6);

    assert_the_exporter_still_works();
}

/// A slab 10 mm thick right through the middle of the 100 mm length leaves
/// two pieces. Three such slabs leave four.
#[test]
fn a_cut_that_splits_the_part_is_an_error() {
    let stock = block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]);
    let slab = |from: f64| block([0.0, 10.0, from], [60.0, 90.0, from + 10.0]);

    let in_two = SolidMm::Difference(Box::new(stock.clone()), vec![slab(75.0)]);
    assert_eq!(
        export_one("Rail", &in_two),
        Err(StepError::SplitPart {
            part: "Rail".to_owned(),
            pieces: 2
        })
    );

    let in_four = SolidMm::Difference(Box::new(stock), vec![slab(50.0), slab(75.0), slab(100.0)]);
    assert_eq!(
        export_one("Rail", &in_four),
        Err(StepError::SplitPart {
            part: "Rail".to_owned(),
            pieces: 4
        })
    );

    assert_the_exporter_still_works();
}

#[test]
fn a_placement_that_is_not_a_rotation_is_an_error() {
    let unit = block([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    // Twice the size, and a mirror image.
    for rotation in [
        [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
    ] {
        let placement = RigidMm {
            rotation,
            translation: [0.0, 0.0, 0.0],
        };
        assert_eq!(
            refused(export_placed("Leg", &unit, placement)),
            "part 1 (`Leg`): its placement cannot be used: a move is not a rotation and a shift"
        );
    }
    assert_the_exporter_still_works();
}

#[test]
fn a_coordinate_that_is_not_a_number_is_an_error() {
    let unit = block([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);

    // In a box, in a prism's outline, in a move inside the tree, and in the
    // placement.
    assert_eq!(
        refused(export_one(
            "Leg",
            &block([10.0, f64::NAN, 30.0], [50.0, 80.0, 130.0])
        )),
        "part 1 (`Leg`): the solid cannot be evaluated: \
         a box has a corner that is not a finite number"
    );
    assert_eq!(
        refused(export_one(
            "Leg",
            &SolidMm::Prism {
                axis: Axis::Z,
                outline: vec![[0.0, 0.0], [f64::INFINITY, 0.0], [0.0, 60.0]],
                from: 10.0,
                to: 50.0,
            }
        )),
        "part 1 (`Leg`): the solid cannot be evaluated: \
         a prism has a coordinate that is not a finite number"
    );
    let nowhere = RigidMm {
        translation: [0.0, f64::NAN, 0.0],
        ..RigidMm::IDENTITY
    };
    assert_eq!(
        refused(export_one(
            "Leg",
            &SolidMm::Moved(Box::new(unit.clone()), nowhere)
        )),
        "part 1 (`Leg`): the solid cannot be evaluated: \
         a move has a number that is not a finite number"
    );
    assert_eq!(
        refused(export_placed("Leg", &unit, nowhere)),
        "part 1 (`Leg`): its placement cannot be used: \
         a move has a number that is not a finite number"
    );

    assert_the_exporter_still_works();
}

/// A box that is not a box never reaches OpenCASCADE: no thickness, and
/// corners the wrong way round.
#[test]
fn a_box_with_no_size_is_an_error() {
    assert_eq!(
        refused(export_one(
            "Leg",
            &block([10.0, 20.0, 30.0], [50.0, 80.0, 30.0])
        )),
        "part 1 (`Leg`): the solid cannot be evaluated: a box has no size along Z"
    );
    let stock = block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]);
    let inside_out = block([40.0, 35.0, 90.0], [20.0, 65.0, 140.0]);
    assert_eq!(
        refused(export_one(
            "Leg",
            &SolidMm::Difference(Box::new(stock), vec![inside_out])
        )),
        "part 1 (`Leg`): the solid cannot be evaluated: a box has no size along X"
    );
    assert_the_exporter_still_works();
}

/// A chain of `levels` solids, each inside a move of 1 mm along X, with the
/// box (0, 0, 0) to (10, 20, 30) at the bottom. The box is one level and
/// each move is one more.
fn nested(levels: usize) -> SolidMm {
    let step = RigidMm {
        translation: [1.0, 0.0, 0.0],
        ..RigidMm::IDENTITY
    };
    let mut solid = block([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
    for _ in 1..levels {
        solid = SolidMm::Moved(Box::new(solid), step);
    }
    solid
}

/// kerf-geom allows a tree `MAX_DEPTH` levels deep and no deeper. The limit
/// is read from kerf-geom here and written as a number in neither crate.
///
/// One level too deep is refused before OpenCASCADE sees it.
///
/// Exactly as deep as allowed is exported: with the limit at 128, the box
/// is inside 127 moves of 1 mm, so it lies 127 mm along X.
///
///   bounds   X 127..137,  Y 0..20,  Z 0..30
///   volume   10 x 20 x 30 = 6,000 mm3
///   centre   (132, 10, 15)
#[test]
fn a_tree_deeper_than_kerf_geom_allows_is_an_error() {
    assert_eq!(
        refused(export_one("Deep", &nested(MAX_DEPTH + 1))),
        format!(
            "part 1 (`Deep`): the solid cannot be evaluated: \
             it is nested more than {MAX_DEPTH} levels deep"
        )
    );

    #[expect(
        clippy::cast_precision_loss,
        reason = "the depth limit is a small whole number"
    )]
    let moved = (MAX_DEPTH - 1) as f64;
    let file = export_one("Deep", &nested(MAX_DEPTH)).unwrap();
    assert_measures(
        &file.parts[0],
        "Deep",
        &Expected {
            label: "Deep",
            volume_mm3: 6_000.0,
            faces: 6,
            bounds_mm: ([moved, 0.0, 0.0], [moved + 10.0, 20.0, 30.0]),
            centre_of_mass_mm: [moved + 5.0, 10.0, 15.0],
        },
    );
}

/// A finite number is not yet a safe one. OpenCASCADE 7.9.3 was given a box
/// from `f64::MIN` to `f64::MAX`, whose corners are finite and whose size
/// overflows, and had not returned after five minutes. It threw nothing, so
/// no handler could turn that into an error. The check therefore stops at
/// the reach of kerf-geom's solids, `kerf_geom::MAX_COORDINATE_MM`. The
/// limit is read from that constant here, as it is in the library, and is
/// written as a number in neither.
#[test]
fn a_solid_beyond_the_reach_of_kerfs_solids_is_an_error() {
    let stock = block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]);
    let too_far = "part 1 (`Far`): the solid cannot be evaluated: \
                   a box has a corner more than 2^40 nm from the origin";

    // The case that hung, as the part and as a cutter.
    let everything = block([f64::MIN; 3], [f64::MAX; 3]);
    assert_eq!(refused(export_one("Far", &everything)), too_far);
    assert_eq!(
        refused(export_one(
            "Far",
            &SolidMm::Difference(Box::new(stock), vec![everything])
        )),
        too_far
    );

    // Just beyond: the very next float after the limit, along one axis
    // only, with every other corner well inside. Once on the far side of
    // the origin and once on the near side.
    let one_step_too_far = block([0.0, 0.0, 0.0], [40.0, MAX_COORDINATE_MM.next_up(), 100.0]);
    let one_step_too_far_back = block(
        [0.0, 0.0, -MAX_COORDINATE_MM.next_up()],
        [40.0, 60.0, 100.0],
    );
    assert_eq!(refused(export_one("Far", &one_step_too_far)), too_far);
    assert_eq!(refused(export_one("Far", &one_step_too_far_back)), too_far);

    assert_the_exporter_still_works();
}

/// The limit itself is allowed, so a box whose far corner lies exactly on it
/// is just inside the reach.
///
/// The stock is 40 x 60 x 100 mm with its far corner at the limit on all
/// three axes. The cut is a pocket 10 x 10 mm that starts 50 mm below the
/// top and ends flush with it, because anything past the top would be
/// beyond the reach:
///
///   40 x 60 x 100 - 10 x 10 x 50 = 240,000 - 5,000 = 235,000 mm3
///
/// Expected: a file, and OpenCASCADE's own measure of the solid is
/// 235,000 mm3 within one part in a million, with the 11 faces of a box
/// with a pocket.
///
/// The tolerance is the plan's for a volume, and wider than the one the
/// other tests use: this far out a float holds a coordinate to about
/// 2e-10 mm, which is one part in 10^11 of a 40 mm side, and the sums for a
/// volume carry products of three coordinates of a million millimetres.
///
/// This shows that the check lets a box at the limit through and that this
/// one shape comes out with the hand volume. It is one shape. It is not a
/// measure of how accurate OpenCASCADE is at that distance: the bound is
/// there to rule out the hang and the overflow, and nothing more.
#[test]
fn a_solid_just_inside_the_reach_of_kerfs_solids_is_written() {
    let limit = MAX_COORDINATE_MM;
    let far_stock = ([limit - 40.0, limit - 60.0, limit - 100.0], [limit; 3]);
    let far_cut = (
        [limit - 30.0, limit - 40.0, limit - 50.0],
        [limit - 20.0, limit - 30.0, limit],
    );
    // The hand arithmetic needs the sizes to be exactly what they are
    // called. They are: floats this far out are 2^-32 mm apart, and a whole
    // millimetre is a whole number of those steps, so no subtraction above
    // rounds.
    let sizes = |(min, max): ([f64; 3], [f64; 3])| [0, 1, 2].map(|axis| max[axis] - min[axis]);
    assert_eq!(sizes(far_stock), [40.0, 60.0, 100.0]);
    assert_eq!(sizes(far_cut), [10.0, 10.0, 50.0]);

    let solid = SolidMm::Difference(
        Box::new(block(far_stock.0, far_stock.1)),
        vec![block(far_cut.0, far_cut.1)],
    );
    let file = export_one("Far", &solid).unwrap();

    let volume = file.parts[0].volume_mm3;
    assert!(
        (volume - 235_000.0).abs() <= 1e-6 * 235_000.0,
        "OpenCASCADE measures {volume} mm3 at the limit, and the hand value is 235000 mm3"
    );
    assert_eq!(file.parts[0].faces, 11);
    assert_is_a_whole_step_file(&file.text, 1);
}

/// With several parts, the first at fault is the one reported, by name, and
/// no file comes back for the good ones.
#[test]
fn the_first_part_at_fault_is_the_one_reported() {
    let good = block([0.0, 0.0, 0.0], [40.0, 60.0, 100.0]);
    let split = SolidMm::Difference(
        Box::new(good.clone()),
        vec![block([-1.0, -1.0, 40.0], [41.0, 61.0, 50.0])],
    );
    let empty = SolidMm::Union(Vec::new());
    let flat = block([0.0, 0.0, 0.0], [40.0, 60.0, 0.0]);
    let part = |name, solid| StepPart {
        name,
        solid,
        placement: RigidMm::IDENTITY,
    };

    assert_eq!(
        export_step(
            &[part("A", &good), part("B", &split), part("C", &empty)],
            &HEADER
        ),
        Err(StepError::SplitPart {
            part: "B".to_owned(),
            pieces: 2
        })
    );
    assert_eq!(
        export_step(
            &[part("A", &good), part("C", &empty), part("B", &split)],
            &HEADER
        ),
        Err(StepError::EmptyPart {
            part: "C".to_owned()
        })
    );
    // What the checks on this side refuse comes before anything
    // OpenCASCADE finds, wherever in the list it is.
    assert_eq!(
        refused(export_step(
            &[part("B", &split), part("A", &good), part("D", &flat)],
            &HEADER
        )),
        "part 3 (`D`): the solid cannot be evaluated: a box has no size along Z"
    );
}

/// A rotation written in floats is never exactly one, and kerf-geom lets a
/// matrix through that misses by up to 1e-9. OpenCASCADE reads any miss as a
/// change of size and will not place a shape with one, so the shim sets it
/// aside. Here the first row is too long by 4 parts in 10^10, which is
/// inside kerf-geom's allowance: its length squared is 1 + 8e-10.
///
/// Expected: the box is written at its own size, 40 x 60 x 100 =
/// 240,000 mm3, where it was, both when the matrix is the placement and
/// when it is a move in the tree.
#[test]
fn a_rotation_that_is_off_by_rounding_changes_no_size() {
    let nearly = RigidMm {
        rotation: [[1.0 + 4e-10, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [0.0, 0.0, 0.0],
    };
    let stock = block([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]);
    let expected = Expected {
        label: "Rail",
        volume_mm3: 240_000.0,
        faces: 6,
        bounds_mm: ([10.0, 20.0, 30.0], [50.0, 80.0, 130.0]),
        centre_of_mass_mm: [30.0, 50.0, 80.0],
    };

    let placed = export_placed("Rail", &stock, nearly).unwrap();
    assert_measures(&placed.parts[0], "Rail", &expected);

    let moved = export_one("Rail", &SolidMm::Moved(Box::new(stock), nearly)).unwrap();
    assert_measures(&moved.parts[0], "Rail", &expected);
}

// ---------------------------------------------------------------------------
// 6. The same input gives the same bytes.
// ---------------------------------------------------------------------------

/// The header OpenCASCADE 7.9.3 writes, with the time the caller gave.
///
/// Nothing in it comes from the machine, the user or the clock: the time is
/// the caller's and the rest is fixed text from OpenCASCADE, which changes
/// only with OpenCASCADE's version. It is written out here in full so that
/// such a change is noticed. "Author" and "Open CASCADE" stand where a
/// person's name and organisation would go.
const HEADER_TEXT: &str = "ISO-10303-21;\n\
    HEADER;\n\
    FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');\n\
    FILE_NAME('Open CASCADE Shape Model','2026-12-24T00:00:00',('Author'),(\n    \
    'Open CASCADE'),'Open CASCADE STEP processor 7.9','Open CASCADE 7.9'\n  \
    ,'Unknown');\n\
    FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\n\
    ENDSEC;\n\
    DATA;\n";

#[test]
fn the_same_input_gives_the_same_bytes() {
    let legs = pieces::two_legs();
    let first = export_step(&legs.step_parts(), &HEADER).unwrap();
    // Another export in between. OpenCASCADE numbers the uses of a part
    // from a counter that runs on for as long as the process does, and
    // without the shim's own numbering the third file would differ from
    // the first.
    let between = export_step(&pieces::jointed("between", 1).step_parts(), &HEADER).unwrap();
    let again = export_step(&legs.step_parts(), &HEADER).unwrap();

    assert_eq!(first, again);
    assert_ne!(first.text, between.text);
    assert!(
        first.text.starts_with(HEADER_TEXT),
        "the header has changed"
    );

    // The time is the caller's, and nothing else in the file depends on it:
    // with another time, the files differ in those characters alone.
    let later = StepHeader {
        time_stamp: "2031-01-02T03:04:05",
    };
    let stamped_later = export_step(&legs.step_parts(), &later).unwrap();
    assert_ne!(stamped_later.text, first.text);
    assert_eq!(
        stamped_later
            .text
            .replace("2031-01-02T03:04:05", pieces::TIME),
        first.text
    );
    assert_eq!(stamped_later.parts, first.parts);
}

// ---------------------------------------------------------------------------
// 7. A closed hollow, and pieces that touch.
//
// These pin what OpenCASCADE 7.9.3 does, so that a change is noticed. The
// numbers are still worked by hand.
// ---------------------------------------------------------------------------

/// A cube of 30 with a cube of 10 cut out of its middle, closed in on all
/// sides.
///
/// OpenCASCADE calls that one valid solid, with the hollow as a second,
/// inner shell, and so it is exported. Nothing here says a part must be
/// possible to make.
///
///   volume   30 x 30 x 30 - 10 x 10 x 10 = 27,000 - 1,000 = 26,000 mm3
///   faces    6 outside + 6 inside = 12
///   bounds   the cube's
///   centre   (15, 15, 15), where both cubes have theirs
#[test]
fn a_closed_hollow_is_exported_as_one_solid_with_a_void() {
    let solid = SolidMm::Difference(
        Box::new(block([0.0, 0.0, 0.0], [30.0, 30.0, 30.0])),
        vec![block([10.0, 10.0, 10.0], [20.0, 20.0, 20.0])],
    );

    let file = export_one("Hollow", &solid).unwrap();

    assert_measures(
        &file.parts[0],
        "Hollow",
        &Expected {
            label: "Hollow",
            volume_mm3: 26_000.0,
            faces: 12,
            bounds_mm: ([0.0, 0.0, 0.0], [30.0, 30.0, 30.0]),
            centre_of_mass_mm: [15.0, 15.0, 15.0],
        },
    );
    // In the file it is a solid with a void, and not a plain one: two
    // shells, the inner one marked as turned inside out.
    assert_eq!(records(&file.text, "BREP_WITH_VOIDS"), 1);
    assert_eq!(records(&file.text, "MANIFOLD_SOLID_BREP"), 0);
    assert_eq!(records(&file.text, "CLOSED_SHELL"), 2);
    assert_eq!(records(&file.text, "ORIENTED_CLOSED_SHELL"), 1);
    assert_eq!(records(&file.text, "ADVANCED_FACE"), 12);
}

/// Pieces that touch without sharing any wood.
///
/// A slab 20 x 20 x 10 loses two opposite quarters, each cut right through
/// it. The two quarters that are left, X 0..10 with Y 10..20 and X 10..20
/// with Y 0..10, meet along the one edge X = 10, Y = 10 and nowhere else.
///
/// OpenCASCADE counts two solids, and so the part is refused as split. The
/// same two quarters built up as a union of two boxes are counted the same
/// way, and so are two cubes that meet at a single corner.
#[test]
fn pieces_that_touch_along_an_edge_or_at_a_corner_are_split() {
    let split_in_two = || {
        Err(StepError::SplitPart {
            part: "Touching".to_owned(),
            pieces: 2,
        })
    };

    let cut_down_to_an_edge = SolidMm::Difference(
        Box::new(block([0.0, 0.0, 0.0], [20.0, 20.0, 10.0])),
        vec![
            block([-1.0, -1.0, -1.0], [10.0, 10.0, 11.0]),
            block([10.0, 10.0, -1.0], [21.0, 21.0, 11.0]),
        ],
    );
    assert_eq!(export_one("Touching", &cut_down_to_an_edge), split_in_two());

    let joined_at_an_edge = SolidMm::Union(vec![
        block([0.0, 10.0, 0.0], [10.0, 20.0, 10.0]),
        block([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
    ]);
    assert_eq!(export_one("Touching", &joined_at_an_edge), split_in_two());

    let joined_at_a_corner = SolidMm::Union(vec![
        block([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        block([10.0, 10.0, 10.0], [20.0, 20.0, 20.0]),
    ]);
    assert_eq!(export_one("Touching", &joined_at_a_corner), split_in_two());
}

/// Two boxes that share a whole face are one piece, and the faces that run
/// on from one box into the other are merged.
///
/// (0, 0, 0)..(10, 10, 10) joined to (10, 0, 0)..(20, 10, 10) is the box
/// (0, 0, 0)..(20, 10, 10):
///
///   volume   20 x 10 x 10 = 2,000 mm3
///   faces    6, and not the 10 of two boxes less the pair that met
///   centre   (10, 5, 5)
#[test]
fn boxes_that_share_a_face_are_one_piece_with_merged_faces() {
    let solid = SolidMm::Union(vec![
        block([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        block([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
    ]);

    let file = export_one("Joined", &solid).unwrap();

    assert_measures(
        &file.parts[0],
        "Joined",
        &Expected {
            label: "Joined",
            volume_mm3: 2_000.0,
            faces: 6,
            bounds_mm: ([0.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
            centre_of_mass_mm: [10.0, 5.0, 5.0],
        },
    );
    assert_eq!(records(&file.text, "ADVANCED_FACE"), 6);
}

// ---------------------------------------------------------------------------
// OpenCASCADE prints nothing.
// ---------------------------------------------------------------------------

/// Does one export and nothing else. `an_export_prints_nothing` runs this
/// test alone in a process of its own and reads what that process printed.
#[test]
fn child_one_export_and_nothing_else() {
    export_step(&pieces::two_legs().step_parts(), &HEADER).unwrap();
}

/// OpenCASCADE reports the progress of every transfer on standard output,
/// in several lines of stars, unless its printer is taken away. A program
/// that prints the file there would have it spoiled.
///
/// Expected: the process that did one export printed the test harness's
/// own lines and not one line more, and nothing at all on standard error.
#[test]
fn an_export_prints_nothing() {
    let child = "child_one_export_and_nothing_else";
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", child, "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let printed = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success(), "{printed}");
    let lines: Vec<&str> = printed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(lines.len(), 3, "{printed}");
    assert_eq!(lines[0], "running 1 test");
    assert_eq!(lines[1], format!("test {child} ... ok"));
    assert!(
        lines[2].starts_with("test result: ok. 1 passed;"),
        "{printed}"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

// ---------------------------------------------------------------------------
// What FreeCAD is told to expect.
// ---------------------------------------------------------------------------

/// The lines of an `expect.json` that hold a centre of mass, as numbers, and
/// the text with `HAND` in the place of each such list.
fn centres_apart(json: &str) -> (Vec<[f64; 3]>, String) {
    let key = "\"centre_of_mass_mm\": ";
    let mut centres = Vec::new();
    let mut rest = String::new();
    for line in json.lines() {
        if let Some((before, list)) = line.split_once(key) {
            let numbers: Vec<f64> = list
                .trim_end_matches(',')
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(", ")
                .map(|number| number.parse().unwrap())
                .collect();
            centres.push(<[f64; 3]>::try_from(numbers).unwrap());
            rest.push_str(&format!("{before}{key}HAND,\n"));
        } else {
            rest.push_str(line);
            rest.push('\n');
        }
    }
    (centres, rest)
}

/// The expectations handed to FreeCAD are the hand-calculated numbers of
/// tests/pieces/mod.rs. Checked on the piece with two parts, a repeated
/// name and a placement.
///
/// Every number but the centres of mass is a whole number of millimetres,
/// and is held to the text, digit for digit.
///
/// The centres of mass are fractions with 59 below the line, since
/// 590,000 = 59 x 10,000. By long division, to twelve places:
///
///   15 / 59      = 0.254237288135593...
///   10 / 59      = 0.169491525423728...
///   14,550 / 59  = 246 and 36 / 59 = 246.610169491525423...
///
/// so the first leg, which stands where it was made, has its centre at
///
///   (-150,000 / 590,000, -100,000 / 590,000, 145,500,000 / 590,000)
///     = (-0.254237288136, -0.169491525424, 246.610169491525)
///
/// and the second, turned so that (x, y, z) lands at (x, -z, y) and then
/// moved by (100, 200, 300), has its centre at
///
///   x = 100 - 0.254237288135593   =  99.745762711864
///   y = 200 - 246.610169491525423 = -46.610169491525
///   z = 300 - 0.169491525423728   = 299.830508474576
///
/// The file holds each as a float with every digit it has, so these are
/// held to within a millionth of a millimetre, as the measurements are.
#[test]
fn the_expectations_for_freecad_hold_the_hand_values() {
    let (centres, rest) = centres_apart(&pieces::expectations(&pieces::two_legs()));

    assert_eq!(
        rest,
        "{\n  \
           \"rel_tol\": 1e-6,\n  \
           \"abs_tol_mm\": 0.001,\n  \
           \"solids\": [\n    \
             {\n      \
               \"name\": \"Leg\",\n      \
               \"volume_mm3\": 590000.0,\n      \
               \"bbox_mm\": [-20.0, -15.0, 0.0, 20.0, 15.0, 500.0],\n      \
               \"centre_of_mass_mm\": HAND,\n      \
               \"faces\": 9,\n      \
               \"all_flat\": true\n    \
             },\n    \
             {\n      \
               \"name\": \"Leg001\",\n      \
               \"volume_mm3\": 590000.0,\n      \
               \"bbox_mm\": [80.0, -300.0, 285.0, 120.0, 200.0, 315.0],\n      \
               \"centre_of_mass_mm\": HAND,\n      \
               \"faces\": 9,\n      \
               \"all_flat\": true\n    \
             }\n  \
           ]\n\
         }\n"
    );
    assert_eq!(centres.len(), 2);
    assert!(
        near(
            centres[0],
            [-0.254_237_288_136, -0.169_491_525_424, 246.610_169_491_525]
        ),
        "{:?}",
        centres[0]
    );
    assert!(
        near(
            centres[1],
            [99.745_762_711_864, -46.610_169_491_525, 299.830_508_474_576]
        ),
        "{:?}",
        centres[1]
    );
}

/// The pieces written for FreeCAD are the brief's tests 1 to 4 and the
/// piece with the awkward names, and each tree is built from kerf-geom's
/// own solids.
#[test]
fn the_pieces_for_freecad_are_the_four_tests_and_the_names() {
    let files: Vec<&str> = pieces::all().iter().map(|piece| piece.file).collect();
    assert_eq!(
        files,
        [
            "jointed-flush",
            "jointed-past",
            "two-legs",
            "escaped-name",
            "mitered",
            "awkward-names"
        ]
    );
    // The helper that makes a box is kerf-geom's constructor in millimetres.
    assert_eq!(
        cuboid([1, 2, 3], [4, 5, 6]).to_mm(),
        block([1.0, 2.0, 3.0], [4.0, 5.0, 6.0])
    );
    let _: Solid = cuboid([0, 0, 0], [1, 1, 1]);
}

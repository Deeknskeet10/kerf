// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The corner between two whole-face growths of one part
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`), worked by hand on
//! kinds made up for these tests.
//!
//! The rule: where two growths of one part, at two faces that share an
//! edge, each keep a piece that covers the whole of its face (a box that
//! spans the part's stored box across both of the face's own directions),
//! the block between them is part of the part: as far out past the one
//! face as that growth's piece reaches, as far past the other as its
//! piece does, and the part's whole size along the edge they share. A
//! growth that keeps less than its whole face, a tenon or a tongue, gets
//! no corner.
//!
//! The parts, in sixty-fourths of an inch (1/64 in = 396,875 nm):
//!
//! - The panel, of stock 12 in wide and 1/4 in thick, drawn 10 in wide
//!   and 25 in long, standing with its own axes along the world's, its
//!   low corner at (0, 1/4, 0). In its own frame its width runs from -5 in
//!   to 5 in (-127,000,000 to 127,000,000 nm), its thickness from -1/8 to
//!   1/8 in (-3,175,000 to 3,175,000), its length from 0 to 25 in
//!   (635,000,000).
//! - A stile, 2 1/2 x 3/4 in, 25 in tall, against the panel's right edge:
//!   its low corner at (10, 0, 0). The panel meets it with its right edge,
//!   the narrower.
//! - A rail, 2 1/2 x 3/4 in on edge, 10 in long along the world's X,
//!   against the panel's top end: its low corner at (0, 0, 25). The panel
//!   meets it with its end.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Face, Joint, Length, PartId, Point3, Setting, Value};
use kerf_geom::{Cuboid, Extent, Solid, box_volume};
use kerf_joints::made_up::{self, STANDING, inches_64, lying, part, part_at, plus, put_at, stock};
use kerf_joints::{
    Case, Deed, Finding, Growth, JointKind, JointResult, JointState, Param, ParamKind, PartCut,
    Piece, Refusal, Registry, Resolved, Says, Site, Step, Values, derive, detect, new_joint,
};

const PANEL: PartId = PartId::new(1);
const STILE: PartId = PartId::new(2);
const RAIL: PartId = PartId::new(3);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;

/// A kind for these tests: the part that meets grows past the face it
/// meets with by `by`, and keeps the whole of that face carried out so far,
/// or with `half` only the half of it at the low end of its own X or Z.
/// With `slot`, it also removes [`SLOT`] from that part.
struct Grows {
    key: &'static str,
    half: bool,
    slot: bool,
}

/// A slot through the panel's top end, in its own frame: across its width
/// from 4 3/4 in to 5 1/4 in (120,650,000 to 133,350,000 nm), past its
/// right edge at 5 in into the growth there; through its whole thickness;
/// and up its length from 24 in to 25 1/8 in (609,600,000 to 638,175,000),
/// out past its top end at 25 in.
const SLOT: ([i64; 3], [i64; 3]) = (
    [120_650_000, -3_175_000, 609_600_000],
    [133_350_000, 3_175_000, 638_175_000],
);

const BY: &[Param] = &[Param {
    key: "by",
    label: "Growth",
    help: "How far the part grows.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
}];

impl JointKind for Grows {
    fn key(&self) -> &'static str {
        self.key
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        self.key
    }
    fn about(&self) -> &'static str {
        "A growth over a face, for tests."
    }
    fn params(&self) -> &'static [Param] {
        BY
    }
    fn accepts(&self, _site: &Site) -> Result<(), Says> {
        Ok(())
    }
    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let by = match joint.setting("by") {
            Some(Value::Length(by)) => *by,
            _ => inches_64(16),
        };
        Values(vec![Resolved {
            key: "by",
            value: Value::Length(by),
            set: joint.setting("by").is_some(),
            limits: kerf_joints::Limits::None,
            applies: true,
        }])
    }
    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let by = values.length("by").unwrap();
        let face = site.parts[0].face;
        let outward = face.outward();
        let own = site.own_box(0);
        let at = |extent: Extent, way: Direction| extent.max_or_min(way);
        let stored = at(own, outward);
        let reached = if outward.positive {
            Length::from_nm(stored.nm() + by.nm())
        } else {
            Length::from_nm(stored.nm() - by.nm())
        };
        let mut slab = own;
        slab.min = slab.min.with(outward.axis, stored.min(reached));
        slab.max = slab.max.with(outward.axis, stored.max(reached));
        if self.half {
            // Half of the face, along the first of its own directions.
            let across = Axis::ALL
                .into_iter()
                .find(|axis| *axis != outward.axis && *axis != Axis::Y)
                .unwrap();
            let middle = Length::from_nm(
                (own.min.along(across).nm() + own.max.along(across).nm()).div_euclid(2),
            );
            slab.max = slab.max.with(across, middle);
        }
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face,
                        by,
                        keeps: vec![Piece {
                            label: "slab",
                            solid: Cuboid::new(slab.min, slab.max).unwrap().into(),
                        }],
                    }],
                    removes: if self.slot {
                        vec![Piece {
                            label: "slot",
                            solid: cuboid(SLOT.0, SLOT.1),
                        }]
                    } else {
                        Vec::new()
                    },
                },
                PartCut::default(),
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: outward.reversed(),
                travel: by,
            }],
        })
    }
    fn cases(&self) -> Vec<Case> {
        Vec::new()
    }
    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

/// The face of `extent` that looks along `way`, as a coordinate.
trait FaceOf {
    fn max_or_min(&self, way: Direction) -> Length;
}

impl FaceOf for Extent {
    fn max_or_min(&self, way: Direction) -> Length {
        if way.positive {
            self.max.along(way.axis)
        } else {
            self.min.along(way.axis)
        }
    }
}

const WHOLE: Grows = Grows {
    key: "whole-face",
    half: false,
    slot: false,
};
const HALF: Grows = Grows {
    key: "half-face",
    half: true,
    slot: false,
};
const SLOTTED: Grows = Grows {
    key: "whole-face-slotted",
    half: false,
    slot: true,
};

/// The panel, its stile and its rail, the panel joined to the stile by
/// `edge` growing it `by[0]` and to the rail by `end` growing it `by[1]`.
fn panel(edge: &Grows, end: &Grows, by: [i64; 2]) -> Document {
    panel_in_order(edge, end, by, false)
}

/// [`panel`], with the joint to the rail first in the document if
/// `end_first`.
fn panel_in_order(edge: &Grows, end: &Grows, by: [i64; 2], end_first: bool) -> Document {
    let board = stock("panel", inches_64(768), inches_64(16));
    let frame = stock("frame", inches_64(160), inches_64(48));
    let mut drawn = part(
        1,
        "Panel",
        &board,
        inches_64(1600),
        STANDING,
        Point3::default(),
    );
    drawn.width = kerf_core::Sizing::Own(inches_64(640));
    let on_edge = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let at = |x, y, z| Point3::new(inches_64(x), inches_64(y), inches_64(z));
    let parts = vec![
        put_at(drawn, &board, at(0, 16, 0)),
        part_at(2, "Stile", &frame, inches_64(1600), STANDING, at(640, 0, 0)),
        part_at(3, "Rail", &frame, inches_64(640), on_edge, at(0, 0, 1600)),
    ];
    let loose = made_up::document(vec![board, frame], parts, Vec::new()).unwrap();
    let mut contents = loose.contents().clone();
    let mut joints = [(edge, STILE, by[0]), (end, RAIL, by[1])];
    if end_first {
        joints.reverse();
    }
    for (number, (kind, other, grows)) in joints.into_iter().enumerate() {
        let meeting = detect(&loose, PANEL, other).unwrap();
        let mut joint = new_joint(&loose, kind, meeting);
        joint.id = kerf_core::JointId::new(number as u64 + 1);
        joint.settings = vec![Setting::new("by", Value::Length(inches_64(grows)))];
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

fn registry() -> Registry {
    Registry::of(vec![Box::new(WHOLE), Box::new(HALF), Box::new(SLOTTED)])
}

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

/// The panel grows 1/4 in past its right edge into the stile and 3/8 in
/// past its top end into the rail, each over the whole face. The corner
/// between, from x = 5 in to 5 1/4 in (127,000,000 to 133,350,000), the
/// whole thickness, and from z = 25 in to 25 3/8 in (635,000,000 to
/// 644,525,000), is kept: 1/4 x 1/4 x 3/8 = 0.0234375 in3. So the panel is
/// one block of its blank, 10 1/4 x 1/4 x 25 3/8 in, 65.0234375 in3, and the
/// blank less the finished part is nothing.
#[test]
fn two_whole_face_growths_keep_the_corner_between_them() {
    let document = panel(&WHOLE, &WHOLE, [16, 24]);
    let derived = derive(&document, &registry());
    for joint in document.joints() {
        assert_eq!(derived.joints[&joint.id].state, JointState::Fits);
    }
    let shaped = &derived.parts[&PANEL];
    assert_eq!(
        shaped.growth,
        [(Face::Right, inches_64(16)), (Face::Top, inches_64(24))]
    );
    let corners: Vec<_> = shaped
        .features
        .iter()
        .filter(|feature| feature.piece.label == "corner")
        .collect();
    assert_eq!(corners.len(), 1);
    assert_eq!(corners[0].deed, Deed::Kept);
    assert_eq!(
        corners[0].piece.solid,
        cuboid(
            [127_000_000, -3_175_000, 635_000_000],
            [133_350_000, 3_175_000, 644_525_000]
        )
    );
    assert_eq!(
        box_volume(&corners[0].piece.solid).unwrap() * 10_000_000,
        234_375 * CUBIC_INCH
    );
    assert_eq!(
        box_volume(&shaped.solid).unwrap() * 10_000_000,
        650_234_375 * CUBIC_INCH
    );
    assert_eq!(
        shaped.solid.bounds().unwrap(),
        Extent {
            min: Point3::from_nm(-127_000_000, -3_175_000, 0),
            max: Point3::from_nm(133_350_000, 3_175_000, 644_525_000),
        }
    );
}

/// Grown over the right edge whole and over the top end by half its width
/// only, as a tenon would be: no corner. The panel is its stored 10 x 1/4 x
/// 25 in (62.5 in3), the strip 1/4 x 1/4 x 25 in (1.5625 in3), and half
/// the top end, 5 x 1/4 x 3/8 in (0.46875 in3): 64.53125 in3, and no piece
/// is called a corner.
#[test]
fn a_growth_over_part_of_its_face_gets_no_corner() {
    for (edge, end) in [(&WHOLE, &HALF), (&HALF, &WHOLE)] {
        let document = panel(edge, end, [16, 24]);
        let derived = derive(&document, &registry());
        let shaped = &derived.parts[&PANEL];
        assert!(
            shaped
                .features
                .iter()
                .all(|feature| feature.piece.label != "corner")
        );
        let expected = if edge.half {
            // Half the edge, 1/4 x 1/4 x 12 1/2 in, 0.78125 in3, and the
            // whole end, 10 x 1/4 x 3/8 in, 0.9375 in3: 64.21875 in3.
            642_187_500
        } else {
            645_312_500
        };
        assert_eq!(
            box_volume(&shaped.solid).unwrap() * 10_000_000,
            expected * CUBIC_INCH,
            "{} then {}",
            edge.key,
            end.key
        );
    }
}

/// The corner is both joints' wood: a removal by either that runs out
/// through the end cuts it, whichever joint it is filed under and in
/// whatever order the joints stand. The panel grows 1/4 in past its right
/// edge and 3/8 in past its top end, each over the whole face, as in the
/// first test: 62.5 in3 stored, the edge's strip 1/4 x 1/4 x 25 = 1.5625
/// in3, the end's 10 x 1/4 x 3/8 = 0.9375 in3, and the corner 1/4 x 1/4 x
/// 3/8 = 0.0234375 in3, 65.0234375 in3 in all. One of the joints also cuts
/// [`SLOT`], 1/2 in across (4 3/4 to 5 1/4 in), the whole 1/4 in
/// thickness, from 24 in up and out through the top end, where it is
/// carried on through what is kept past the end:
///
/// - from the stored panel, x 4 3/4 to 5 in, 1 in up to its end: 1/4 x
///   1/4 x 1 = 0.0625 in3, whichever joint cuts it;
/// - from the corner, x 5 to 5 1/4 in, wholly within the slot, its whole
///   0.0234375 in3, whichever joint cuts it;
/// - from the end's strip, x 4 3/4 to 5 in, 1/4 x 1/4 x 3/8 = 0.0234375
///   in3, if the stile's joint cuts the slot; the rail's own strip is
///   never cut by its own slot;
/// - from the edge's strip nothing: it stops at the end, z = 25 in, and a
///   removal is taken from the stored box and carried on only past the
///   end.
///
/// Cut by the stile's joint, 65.0234375 - 0.0625 - 0.0234375 - 0.0234375 =
/// 64.9140625 in3; by the rail's, 65.0234375 - 0.0625 - 0.0234375 =
/// 64.9375 in3. The corner is filed under the stile's joint, whose face,
/// the right edge, comes first in the order of faces: before this rule,
/// the stile's own slot passed over it.
#[test]
fn a_removal_by_either_joint_cuts_the_corner_between_them() {
    for (edge, end, expected) in [
        (&SLOTTED, &WHOLE, 649_140_625),
        (&WHOLE, &SLOTTED, 649_375_000),
    ] {
        for end_first in [false, true] {
            let document = panel_in_order(edge, end, [16, 24], end_first);
            let derived = derive(&document, &registry());
            for joint in document.joints() {
                assert_eq!(derived.joints[&joint.id].state, JointState::Fits);
            }
            let shaped = &derived.parts[&PANEL];
            let what = format!("{} then {}, the rail first: {end_first}", edge.key, end.key);
            let corners: Vec<_> = shaped
                .features
                .iter()
                .filter(|feature| feature.piece.label == "corner")
                .collect();
            assert_eq!(corners.len(), 1, "{what}");
            assert_eq!(box_volume(&corners[0].piece.solid), Some(0), "{what}");
            assert_eq!(
                box_volume(&shaped.solid).unwrap() * 10_000_000,
                expected * CUBIC_INCH,
                "{what}"
            );
        }
    }
}

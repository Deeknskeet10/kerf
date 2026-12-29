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
struct Grows {
    key: &'static str,
    half: bool,
}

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
                    removes: Vec::new(),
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
};
const HALF: Grows = Grows {
    key: "half-face",
    half: true,
};

/// The panel, its stile and its rail, the panel joined to the stile by
/// `edge` growing it `by[0]` and to the rail by `end` growing it `by[1]`.
fn panel(edge: &Grows, end: &Grows, by: [i64; 2]) -> Document {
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
    for (number, (kind, other, grows)) in [(edge, STILE, by[0]), (end, RAIL, by[1])]
        .into_iter()
        .enumerate()
    {
        let meeting = detect(&loose, PANEL, other).unwrap();
        let mut joint = new_joint(&loose, kind, meeting);
        joint.id = kerf_core::JointId::new(number as u64 + 1);
        joint.settings = vec![Setting::new("by", Value::Length(inches_64(grows)))];
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

fn registry() -> Registry {
    Registry::of(vec![Box::new(WHOLE), Box::new(HALF)])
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

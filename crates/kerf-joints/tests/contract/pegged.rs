// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A kind made up for the contract suite, "pegged stub": a joint that
//! brings a peg that locks and a dowel that does not, so that the
//! suite's checks of accessories can be run, and shown to fail, before
//! any real kind has one (`docs/adr/0014-the-joint-contract.md`, "The
//! suite must be able to fail"). It is not in the registry.
//!
//! A rail's end against a post's side, away from its ends. In the rail's
//! frame, with its end at `z0` and `s` the sign of the way into the post:
//!
//! - a stub tenon, x from 1/4 to 1 1/2 in, y from -1/4 to 1/4 in, 2 in
//!   into the post, kept by the rail, and its mortise in the post;
//! - a peg 1/4 in across, along the rail's Y, centred at x = 7/8 in and
//!   1 in into the post, through the post from face to face and through
//!   the tenon: it sits in the post, comes out along the post's own way
//!   that is the rail's +Y, 3 1/2 in, and locks;
//! - a dowel 3/8 in across, along the rail's grain, centred at x = -1 in,
//!   1 in into the rail and 1 in into the post: it sits in the rail and
//!   comes out of the rail's end, 1 in, and does not lock;
//! - with "dowel" switched off, the dowel and its holes are left out.
//!
//! The rail comes away from the post, 2 in, once the peg is out. The
//! entry "Peg alone" switches the dowel off; its picture is the second
//! case.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Point3, Setting, Value};
use kerf_geom::{Cuboid, Solid};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{
    Accessory, Case, Finding, Growth, JointKind, JointResult, Limits, Param, ParamKind, PartCut,
    Piece, REACH, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Variant, says,
};

pub struct PeggedStub;

const DOWEL: &str = "dowel";
const PARAMS: &[Param] = &[Param {
    key: DOWEL,
    label: "Dowel",
    help: "Whether a dowel goes in beside the tenon.",
    group: "",
    kind: ParamKind::Toggle,
    only_where_it_applies: false,
}];

fn i(sixty_fourths: i64) -> i64 {
    inches_64(sixty_fourths).nm()
}

/// A round along `axis` about the line through `centre`, from `from` to
/// `to` along it, in either order.
fn round_along(axis: Axis, centre: Point3, radius: i64, from: i64, to: i64) -> Solid {
    kerf_geom::round(
        axis,
        [centre.along(axis.next()), centre.along(axis.next().next())],
        Length::from_nm(radius),
        Length::from_nm(from.min(to)),
        Length::from_nm(from.max(to)),
    )
    .unwrap()
}

fn cuboid(min: Point3, max: Point3) -> Solid {
    Cuboid::new(min, max).unwrap().into()
}

impl JointKind for PeggedStub {
    fn key(&self) -> &'static str {
        "pegged-stub"
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        "Pegged stub"
    }
    fn about(&self) -> &'static str {
        "A stub tenon with a peg through it and a dowel beside it, for the contract suite."
    }
    fn params(&self) -> &'static [Param] {
        PARAMS
    }
    fn accepts(&self, site: &Site) -> Result<(), Says> {
        match site.meeting {
            Meeting::Butt { meets, .. } if meets.face.is_end() => Ok(()),
            _ => Err(says![
                "A pegged stub needs an end against a side, away from a corner."
            ]),
        }
    }
    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let set = match joint.setting(DOWEL) {
            Some(Value::Toggle(on)) => Some(*on),
            _ => None,
        };
        Values(vec![Resolved {
            key: DOWEL,
            value: Value::Toggle(set.unwrap_or(true)),
            set: set.is_some(),
            limits: Limits::None,
            applies: true,
        }])
    }
    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let n = site.parts[0].face.outward();
        let own = site.own_box(0);
        let post = site.box_in(1, 0);
        let s: i64 = if n.positive { 1 } else { -1 };
        let z0 = if n.positive {
            own.max.z.nm()
        } else {
            own.min.z.nm()
        };
        let into = |depth: i64| z0 + s * depth;
        let reach = REACH.nm();

        // The tenon, 2 in into the post.
        let tenon_box = |back: i64| {
            let (a, b) = (into(-back), into(i(128)));
            cuboid(
                Point3::from_nm(i(16), -i(16), a.min(b)),
                Point3::from_nm(i(96), i(16), a.max(b)),
            )
        };
        // The peg: along Y, 7/8 in up the rail's width, 1 in into the post.
        let peg_centre = Point3::from_nm(i(56), 0, into(i(64)));
        let peg_radius = i(8);
        let (post_front, post_back) = (post.min.y.nm(), post.max.y.nm());
        let peg = round_along(Axis::Y, peg_centre, peg_radius, post_front, post_back);
        let peg_hole = round_along(
            Axis::Y,
            peg_centre,
            peg_radius,
            post_front - reach,
            post_back + reach,
        );
        let tenon = Solid::Difference(Box::new(tenon_box(0)), vec![peg_hole.clone()]);
        let mortise = tenon_box(reach);

        let carry = |solid: &Solid| site.stance(0).solid(solid).unwrap();
        let mut rail_removes = Vec::new();
        let mut post_removes = vec![
            Piece {
                label: "mortise",
                solid: carry(&mortise),
            },
            Piece {
                label: "peg hole",
                solid: carry(&peg_hole),
            },
        ];
        let peg_out = site.direction_in(0, Direction::plus(Axis::Y), 1);
        let mut accessories = vec![Accessory {
            label: "peg",
            source: Source::Made,
            size: Size::Round {
                diameter: Length::from_nm(2 * peg_radius),
                length: Length::from_nm(post_back - post_front),
            },
            trimmed: false,
            within: 1,
            solid: Some(carry(&peg)),
            out: peg_out,
            travel: Length::from_nm(post_back - post_front),
            locks: true,
        }];

        if values.toggle(DOWEL) == Some(true) {
            let centre = Point3::from_nm(-i(64), 0, z0);
            let radius = i(12);
            rail_removes.push(Piece {
                label: "dowel hole",
                solid: round_along(Axis::Z, centre, radius, into(-i(64)), into(reach)),
            });
            post_removes.push(Piece {
                label: "dowel hole",
                solid: carry(&round_along(
                    Axis::Z,
                    centre,
                    radius,
                    into(-reach),
                    into(i(64)),
                )),
            });
            accessories.push(Accessory {
                label: "dowel",
                source: Source::Bought,
                size: Size::Round {
                    diameter: Length::from_nm(2 * radius),
                    length: inches_64(128),
                },
                trimmed: false,
                within: 0,
                solid: Some(round_along(
                    Axis::Z,
                    centre,
                    radius,
                    into(-i(64)),
                    into(i(64)),
                )),
                out: n,
                travel: inches_64(64),
                locks: false,
            });
        }

        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(n),
                        by: inches_64(128),
                        keeps: vec![Piece {
                            label: "tenon",
                            solid: tenon,
                        }],
                    }],
                    removes: rail_removes,
                },
                PartCut {
                    grows: Vec::new(),
                    removes: post_removes,
                },
            ],
            voids: Vec::new(),
            accessories,
            steps: vec![Step {
                moves: 0,
                along: n.reversed(),
                travel: inches_64(128),
            }],
        })
    }
    fn cases(&self) -> Vec<Case> {
        vec![
            case(self, "a rail into a post, defaults", 1600, Vec::new()),
            case(
                self,
                "a rail into a post, the peg alone",
                1600,
                vec![Setting::new(DOWEL, Value::Toggle(false))],
            ),
        ]
    }
    fn refusals(&self) -> Vec<Refusal> {
        vec![Refusal {
            case: case(
                self,
                "a rail level with the top of the post",
                1920,
                Vec::new(),
            ),
            says: "A pegged stub needs an end against a side, away from a corner.".to_owned(),
        }]
    }
    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Peg alone",
            about: "The pegged stub with no dowel.",
            settings: vec![Setting::new(DOWEL, Value::Toggle(false))],
            case: 1,
        }]
    }
}

/// The rail of `rail_and_post`, 3 1/2 by 1 1/2 in on edge, its upper edge
/// `top` sixty-fourths up a 3 1/2 in square post 30 in tall.
fn case(kind: &PeggedStub, name: &str, top: i64, settings: Vec<Setting>) -> Case {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let parts = rail_and_post(
        &rail,
        &post,
        inches_64(1280),
        inches_64(1920),
        inches_64(top),
        false,
    );
    Case {
        name: name.to_owned(),
        document: made_up::joined(kind, vec![rail, post], parts, settings).unwrap(),
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A kind made up for the contract suite, "dropped stub": a joint whose
//! part comes out in two legs, as a wedged half dovetail does, so that
//! check 5's rule for a move in legs can be run and shown to fail
//! (`docs/adr/0014-the-joint-contract.md`). It is not in the registry.
//!
//! A rail's end against a post's side, away from its ends. In the rail's
//! frame, with its end at `z0` and `s` the sign of the way into the post:
//!
//! - a stub tenon, x from -1/2 to 1/2 in, y from -1/4 to 1/4 in, 2 in into
//!   the post, kept by the rail;
//! - its mortise 1/4 in taller, x from -1/2 to 3/4 in: the room above the
//!   tenon, x from 1/2 to 3/4 in, is a void;
//! - the rail comes out in two legs: up the rail's +X by 1/4 in, which
//!   leaves it still held across the rail's Y, then back out of the post
//!   by 2 in.
//!
//! `Legs` changes one thing at a time, for the tests that show the rule
//! failing: the first leg 1/64 in too long, or the second leg left out.

use kerf_core::{Axis, Direction, Face, Joint, Meeting, Point3};
use kerf_geom::{Cuboid, Solid};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{
    Case, Finding, Growth, JointKind, JointResult, Param, PartCut, Piece, REACH, Refusal, Says,
    Site, Step, Values, Void, says,
};

/// Which way the stub's steps are given.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Legs {
    /// Up 1/4 in, then out 2 in.
    Both,
    /// Up 1/4 in and 1/64 in more, into the mortise's top, then out.
    FirstTooLong,
    /// Up 1/4 in, and nothing after.
    FirstOnly,
}

pub struct DroppedStub(pub Legs);

fn i(sixty_fourths: i64) -> i64 {
    inches_64(sixty_fourths).nm()
}

fn cuboid(min: Point3, max: Point3) -> Solid {
    Cuboid::new(min, max).unwrap().into()
}

impl JointKind for DroppedStub {
    fn key(&self) -> &'static str {
        "dropped-stub"
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        "Dropped stub"
    }
    fn about(&self) -> &'static str {
        "A stub tenon that drops into a taller mortise, for the contract suite."
    }
    fn params(&self) -> &'static [Param] {
        &[]
    }
    fn accepts(&self, site: &Site) -> Result<(), Says> {
        match site.meeting {
            Meeting::Butt { meets, .. } if meets.face.is_end() => Ok(()),
            _ => Err(says![
                "A dropped stub needs an end against a side, away from a corner."
            ]),
        }
    }
    fn resolve(&self, _site: &Site, _joint: &Joint) -> Values {
        Values(Vec::new())
    }
    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }
    fn cut(&self, site: &Site, _values: &Values) -> Result<JointResult, Says> {
        let n = site.parts[0].face.outward();
        let own = site.own_box(0);
        let s: i64 = if n.positive { 1 } else { -1 };
        let z0 = if n.positive {
            own.max.z.nm()
        } else {
            own.min.z.nm()
        };
        let into = |depth: i64| z0 + s * depth;
        let span = |back: i64, depth: i64| {
            let (a, b) = (into(-back), into(depth));
            (a.min(b), a.max(b))
        };
        let (low, high) = span(0, i(128));
        let tenon = cuboid(
            Point3::from_nm(-i(32), -i(16), low),
            Point3::from_nm(i(32), i(16), high),
        );
        let (low, high) = span(REACH.nm(), i(128));
        let mortise = cuboid(
            Point3::from_nm(-i(32), -i(16), low),
            Point3::from_nm(i(48), i(16), high),
        );
        let (low, high) = span(0, i(128));
        let room = cuboid(
            Point3::from_nm(i(32), -i(16), low),
            Point3::from_nm(i(48), i(16), high),
        );
        let carry = |solid: &Solid| site.stance(0).solid(solid).unwrap();
        let up = Step {
            moves: 0,
            along: Direction::plus(Axis::X),
            travel: inches_64(match self.0 {
                Legs::FirstTooLong => 17,
                Legs::Both | Legs::FirstOnly => 16,
            }),
        };
        let out = Step {
            moves: 0,
            along: n.reversed(),
            travel: inches_64(128),
        };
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
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "mortise",
                        solid: carry(&mortise),
                    }],
                },
            ],
            voids: vec![Void {
                within: 1,
                solid: carry(&room),
            }],
            accessories: Vec::new(),
            steps: if self.0 == Legs::FirstOnly {
                vec![up]
            } else {
                vec![up, out]
            },
        })
    }
    fn cases(&self) -> Vec<Case> {
        let rail = stock("rail", inches_64(224), inches_64(96));
        let post = stock("post", inches_64(224), inches_64(224));
        let parts = rail_and_post(
            &rail,
            &post,
            inches_64(1280),
            inches_64(1920),
            inches_64(1600),
            false,
        );
        vec![Case {
            name: "a rail into a post".to_owned(),
            document: made_up::joined(self, vec![rail, post], parts, Vec::new()).unwrap(),
        }]
    }
    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

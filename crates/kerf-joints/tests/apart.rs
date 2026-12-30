// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `pulled_apart`, worked by hand: how a joint is laid out for a picture.
//!
//! The joint is the butt's first case with a made-up locking peg, as
//! `kerf-cli`'s tests of the pictures have it: the butt under another key,
//! with a round peg through the post (the second part) at the middle of its
//! length, standing out a post's width and a half each way of the post's
//! middle, drawn out by three post widths. Made up here, not in the
//! registry.
//!
//! A 1/64 in is 396,875 nm. A part's box across a size `s` runs from
//! `-(s div 2)` to `s - s div 2` in its own frame, and from 0 to its length
//! along it.
//!
//! - The post, 225/64 square (89,296,875) and 1920/64 tall (762,000,000),
//!   stands at the origin: x and y from -44,648,437 to 44,648,438, z from 0
//!   to 762,000,000.
//! - The rail, 223/64 wide (88,503,125) and 97/64 thick (38,496,875),
//!   1280/64 long (508,000,000), lies along +X from the post's right face,
//!   44,648,438, its width upright and its top at 1600/64 (635,000,000):
//!   x from 44,648,438 to 552,648,438, y from -19,248,438 to 19,248,437, z
//!   from 546,496,875 to 635,000,000.
//! - Where they meet: x 44,648,438 both ways (they touch, flush: a box
//!   with no size along x), y -19,248,438 to 19,248,437, z 546,496,875 to
//!   635,000,000. Its sides are 0, 38,496,875 and 88,503,125: the middle is
//!   38,496,875, less than the thicker part's thickness, the post's
//!   89,296,875, so `reach` starts from 89,296,875.
//! - The butt's one step moves the rail (part 0) along +X, the way out of
//!   the post's face, by its travel, which is nothing.
//! - The peg, of radius 89,296,875 / 6 = 14,882,812 (rounded down), runs
//!   along X from -(89,296,875 x 3 / 2) = -133,945,312 (rounded toward
//!   nothing) to 133,945,312, about the line y = 0, z = 762,000,000 / 2 =
//!   381,000,000: across y and z it is within the post. It sits in the post
//!   (part 1), locks, and comes out along +X, the face the rail meets, by
//!   three post widths, 267,890,625. Half of that is 133,945,312.

// A test file: its helpers may unwrap, as its tests may (`clippy.toml`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Joint, JointId, Length, Point3};
use kerf_geom::{Extent, round};
use kerf_joints::{
    Accessory, Butt, Carried, Case, Derived, Finding, JointKind, JointResult, JointState, Laid,
    NotLaid, Param, Pull, Refusal, Registry, Says, Site, Size, Source, Values, derive,
    pulled_apart,
};

/// The made-up kind: the butt with a peg in its second part. `solid` is
/// whether the peg has a solid (a screw has none); `along` is the axis of
/// the post's frame it runs along and comes out along, X as above or Y.
struct Pegged {
    solid: bool,
    along: Axis,
}

const KEY: &str = "made-up-pegged-butt";

impl JointKind for Pegged {
    fn key(&self) -> &'static str {
        KEY
    }
    fn rules(&self) -> u32 {
        Butt.rules()
    }
    fn name(&self) -> &'static str {
        "Made-up pegged butt"
    }
    fn about(&self) -> &'static str {
        "Made up for the tests of a joint laid out for a picture."
    }
    fn params(&self) -> &'static [Param] {
        Butt.params()
    }
    fn accepts(&self, site: &Site) -> Result<(), Says> {
        Butt.accepts(site)
    }
    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        Butt.resolve(site, joint)
    }
    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        Butt.check(site, values)
    }
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let mut result = Butt.cut(site, values)?;
        let size = site.parts[1].size;
        let radius = Length::from_nm(size.thickness.nm() / 6);
        let half = Length::from_nm(size.length.nm() / 2);
        // The round's centre is given across the two axes after `along`:
        // (y, z) for X, (z, x) for Y.
        let (centre, out) = match self.along {
            Axis::X => ([Length::ZERO, half], site.parts[1].face.outward()),
            _ => ([half, Length::ZERO], Direction::plus(Axis::Y)),
        };
        let solid = self.solid.then(|| {
            round(
                self.along,
                centre,
                radius,
                Length::from_nm(-size.width.nm() * 3 / 2),
                Length::from_nm(size.width.nm() * 3 / 2),
            )
            .unwrap()
        });
        result.accessories.push(Accessory {
            label: "peg",
            source: Source::Made,
            size: Size::Round {
                diameter: Length::from_nm(radius.nm() * 2),
                length: Length::from_nm(size.width.nm() * 3),
            },
            trimmed: false,
            within: 1,
            solid,
            out,
            travel: Length::from_nm(size.width.nm() * 3),
            locks: true,
        });
        Ok(result)
    }
    fn cases(&self) -> Vec<Case> {
        Butt.cases()
            .into_iter()
            .map(|case| Case {
                name: case.name,
                document: as_pegged(&case.document),
            })
            .collect()
    }
    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

/// `document` with every joint made one of [`Pegged`].
fn as_pegged(document: &Document) -> Document {
    let mut contents = document.contents().clone();
    for joint in &mut contents.joints {
        KEY.clone_into(&mut joint.kind);
    }
    Document::new(contents).unwrap()
}

/// The butt's first case with the peg, worked out.
fn first_case(solid: bool, along: Axis) -> (Document, Derived, JointId) {
    let kind = Pegged { solid, along };
    let document = kind.cases().remove(0).document;
    let derived = derive(
        &document,
        &Registry::of(vec![Box::new(Pegged { solid, along })]),
    );
    let joint = document.joints()[0].id;
    (document, derived, joint)
}

fn laid(pull: Pull) -> Laid {
    let (document, derived, joint) = first_case(true, Axis::X);
    pulled_apart(&document, &derived, joint, pull).unwrap()
}

fn frame(min: [i64; 3], max: [i64; 3]) -> Extent {
    Extent {
        min: Point3::from_nm(min[0], min[1], min[2]),
        max: Point3::from_nm(max[0], max[1], max[2]),
    }
}

/// Pulled to be seen: past each step by half the largest width or
/// thickness of either part, 89,296,875 / 2 = 44,648,437 (rounded down).
///
/// - The rail goes its travel, nothing, and that along +X: moved
///   (44,648,437, 0, 0), to x 89,296,875 .. 597,296,875. The post stays.
/// - `pulled` is 44,648,437, so `reach` is 89,296,875 + 44,648,437 =
///   133,945,312.
/// - The peg rides with the post, which stays, and goes half its travel
///   out along +X: (133,945,312, 0, 0), to x 0 .. 267,890,624.
/// - Everything drawn: x -44,648,437 (the post) .. 597,296,875 (the rail),
///   y -44,648,437 .. 44,648,438 (the post), z 0 .. 762,000,000 (the post).
/// - Cut to the meeting box and `reach` each way: x from max(-44,648,437,
///   44,648,438 - 133,945,312 = -89,296,874) = -44,648,437 to
///   min(597,296,875, 44,648,438 + 133,945,312 = 178,593,750) =
///   178,593,750; y from max(-44,648,437, -19,248,438 - 133,945,312 =
///   -153,193,750) = -44,648,437 to min(44,648,438, 19,248,437 +
///   133,945,312 = 153,193,749) = 44,648,438; z from max(0, 546,496,875 -
///   133,945,312 = 412,551,563) = 412,551,563 to min(762,000,000,
///   635,000,000 + 133,945,312 = 768,945,312) = 762,000,000.
#[test]
fn pulled_to_see_the_parts_go_half_the_largest_size_past_each_step() {
    assert_eq!(
        laid(Pull::ToSee),
        Laid {
            parts: [Point3::from_nm(44_648_437, 0, 0), Point3::default()],
            accessories: vec![Carried {
                within: 1,
                by: Point3::from_nm(133_945_312, 0, 0),
            }],
            frame: frame(
                [-44_648_437, -44_648_437, 412_551_563],
                [178_593_750, 44_648_438, 762_000_000]
            ),
            past: Some(Length::from_nm(44_648_437)),
        }
    );
}

/// Pulled 1 in (25,400,000) past each step.
///
/// - The rail: moved (25,400,000, 0, 0), to x 70,048,438 .. 578,048,438.
/// - `pulled` is 25,400,000, so `reach` is 89,296,875 + 25,400,000 =
///   114,696,875.
/// - The peg goes half its travel out, as it does pulled to be seen:
///   (133,945,312, 0, 0), to x 0 .. 267,890,624, inside what else is
///   drawn.
/// - Everything drawn: x -44,648,437 .. 578,048,438, y -44,648,437 ..
///   44,648,438, z 0 .. 762,000,000.
/// - Cut down: x from max(-44,648,437, 44,648,438 - 114,696,875 =
///   -70,048,437) = -44,648,437 to min(578,048,438, 44,648,438 +
///   114,696,875 = 159,345,313) = 159,345,313; y from max(-44,648,437,
///   -19,248,438 - 114,696,875 = -133,945,313) = -44,648,437 to
///   min(44,648,438, 19,248,437 + 114,696,875 = 133,945,312) = 44,648,438;
///   z from max(0, 546,496,875 - 114,696,875 = 431,800,000) = 431,800,000
///   to min(762,000,000, 635,000,000 + 114,696,875 = 749,696,875) =
///   749,696,875.
#[test]
fn pulled_by_a_length_the_parts_go_that_far_past_each_step() {
    assert_eq!(
        laid(Pull::By(Length::from_nm(25_400_000))),
        Laid {
            parts: [Point3::from_nm(25_400_000, 0, 0), Point3::default()],
            accessories: vec![Carried {
                within: 1,
                by: Point3::from_nm(133_945_312, 0, 0),
            }],
            frame: frame(
                [-44_648_437, -44_648_437, 431_800_000],
                [159_345_313, 44_648_438, 749_696_875]
            ),
            past: Some(Length::from_nm(25_400_000)),
        }
    );
}

/// Together nothing moves, the peg neither, and the frame is cut down to
/// the joint's mark, not the meeting box.
///
/// - The mark is the middle of the rail's end, where it meets the post,
///   rounded towards the low corner in the rail's own frame. There the
///   end runs from -44,251,562 to 44,251,563 across the rail's width
///   (88,503,125 div 2 = 44,251,562), its middle 0; from -19,248,437 to
///   19,248,438 across its thickness, its middle 0; and lies at 0 along
///   its grain. The rail's origin is at (44,648,438, 0, 635,000,000 -
///   44,251,563 = 590,748,437), its width upright: the mark is
///   (44,648,438, 0, 590,748,437).
/// - `reach` is twice the largest width or thickness, 2 x 89,296,875 =
///   178,593,750.
/// - Everything drawn: x from -133,945,312 (the peg) to 552,648,438 (the
///   rail), y -44,648,437 .. 44,648,438, z 0 .. 762,000,000.
/// - Cut down: x from max(-133,945,312, 44,648,438 - 178,593,750 =
///   -133,945,312) = -133,945,312 (the two meet, flush) to
///   min(552,648,438, 44,648,438 + 178,593,750 = 223,242,188) =
///   223,242,188; y from max(-44,648,437, -178,593,750) = -44,648,437 to
///   min(44,648,438, 178,593,750) = 44,648,438; z from
///   max(0, 590,748,437 - 178,593,750 = 412,154,687) = 412,154,687 to
///   min(762,000,000,
///   590,748,437 + 178,593,750 = 769,342,187) = 762,000,000.
#[test]
fn together_nothing_moves() {
    assert_eq!(
        laid(Pull::Together),
        Laid {
            parts: [Point3::default(); 2],
            accessories: vec![Carried {
                within: 1,
                by: Point3::default(),
            }],
            frame: frame(
                [-133_945_312, -44_648_437, 412_154_687],
                [223_242_188, 44_648_438, 762_000_000]
            ),
            past: None,
        }
    );
}

/// The peg along the post's Y instead, standing out of the post's front
/// and back faces: y from -133,945,312 to 133,945,312, x and z within the
/// post. It comes out along the post's +Y, three post widths. Pulled to
/// be seen, the rail goes as
/// [`pulled_to_see_the_parts_go_half_the_largest_size_past_each_step`]
/// works out, and the peg half its travel out, (0, 133,945,312, 0), to y
/// 0 .. 267,890,624.
///
/// - With its solid it widens what is drawn across y to -44,648,437 (the
///   post) .. 267,890,624, cut down to max(-44,648,437, -153,193,750) =
///   -44,648,437 .. min(267,890,624, 19,248,437 + 133,945,312 =
///   153,193,749) = 153,193,749.
/// - With no solid it is carried just as far, and the frame across y is
///   the post's, -44,648,437 .. 44,648,438.
/// - Along x and z the frame is the one worked out there, the peg within
///   the post: x -44,648,437 .. 178,593,750, z 412,551,563 .. 762,000,000.
#[test]
fn an_accessory_with_no_solid_is_carried_and_frames_nothing() {
    let pull = |solid| {
        let (document, derived, joint) = first_case(solid, Axis::Y);
        pulled_apart(&document, &derived, joint, Pull::ToSee).unwrap()
    };
    let (with, bare) = (pull(true), pull(false));
    let carried = vec![Carried {
        within: 1,
        by: Point3::from_nm(0, 133_945_312, 0),
    }];
    assert_eq!(with.accessories, carried);
    assert_eq!(bare.accessories, carried);
    assert_eq!(
        with.frame,
        frame(
            [-44_648_437, -44_648_437, 412_551_563],
            [178_593_750, 153_193_749, 762_000_000]
        )
    );
    assert_eq!(
        bare.frame,
        frame(
            [-44_648_437, -44_648_437, 412_551_563],
            [178_593_750, 44_648_438, 762_000_000]
        )
    );
}

/// A pull of nearly the most nanometres 64 bits hold moves the rail's
/// origin, 44,648,438 along x, past them: the typed error, not a
/// saturated length and not a panic. So does the most there is.
#[test]
fn a_pull_too_far_is_refused() {
    let (document, derived, joint) = first_case(true, Axis::X);
    for far in [i64::MAX - 10, i64::MAX] {
        assert_eq!(
            pulled_apart(&document, &derived, joint, Pull::By(Length::from_nm(far))),
            Err(NotLaid::TooFar),
            "{far}"
        );
    }
    assert_eq!(
        pulled_apart(&document, &derived, joint, Pull::By(Length::from_nm(-1))),
        Err(NotLaid::Backwards)
    );
}

/// A joint that does not fit is refused with its reason: the butt's
/// refusal, a rail pushed into its post, worked out as the pegged kind.
#[test]
fn a_joint_that_does_not_fit_is_refused_with_its_reason() {
    let refusal = Butt.refusals().remove(0);
    let document = as_pegged(&refusal.case.document);
    let derived = derive(
        &document,
        &Registry::of(vec![Box::new(Pegged {
            solid: true,
            along: Axis::X,
        })]),
    );
    let joint = document.joints()[0].id;
    let JointState::DoesNotFit(why) = &derived.joints[&joint].state else {
        panic!("the refusal fits");
    };
    assert_eq!(
        pulled_apart(&document, &derived, joint, Pull::ToSee),
        Err(NotLaid::DoesNotFit(Some(why.clone())))
    );
}

/// A joint the document does not hold, or that `derived` does not have, is
/// refused, each in its own words.
#[test]
fn a_joint_not_there_or_not_worked_out_is_refused() {
    let (document, derived, joint) = first_case(true, Axis::X);
    assert_eq!(
        pulled_apart(&document, &derived, JointId::new(9_999), Pull::ToSee),
        Err(NotLaid::NoJoint)
    );
    let mut forgotten = derived.clone();
    forgotten.joints.clear();
    assert_eq!(
        pulled_apart(&document, &forgotten, joint, Pull::ToSee),
        Err(NotLaid::NotWorkedOut)
    );
    let mut shapeless = derived;
    shapeless.parts.clear();
    assert_eq!(
        pulled_apart(&document, &shapeless, joint, Pull::ToSee),
        Err(NotLaid::NoShape)
    );
}

/// An accessory said to sit in a third part, which `derive` refuses, put
/// into a worked-out joint by hand: refused, not masked to part 0 or 1.
#[test]
fn an_accessory_in_a_third_part_is_refused() {
    let (document, mut derived, joint) = first_case(true, Axis::X);
    let result = derived
        .joints
        .get_mut(&joint)
        .and_then(|worked| worked.result.as_mut())
        .unwrap();
    result.accessories[0].within = 3;
    assert_eq!(
        pulled_apart(&document, &derived, joint, Pull::ToSee),
        Err(NotLaid::ThirdPart)
    );
}

/// The mortise and tenon's case named `name`, worked out and laid out
/// pulled to be seen.
fn laid_case(name: &str) -> (Laid, kerf_joints::JointResult, Document) {
    let document = kerf_joints::MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap()
        .document;
    let derived = derive(&document, &Registry::builtin());
    let joint = document.joints()[0].id;
    let result = derived.joints[&joint].result.clone().unwrap();
    (
        pulled_apart(&document, &derived, joint, Pull::ToSee).unwrap(),
        result,
        document,
    )
}

/// `by` plus `far` nanometres along `way`.
fn plus_along(by: Point3, way: kerf_core::Direction, far: i64) -> Point3 {
    let far = if way.positive { far } else { -far };
    by.with(way.axis, Length::from_nm(by.along(way.axis).nm() + far))
}

/// The wedged through tenon (`tests/wedged.rs` has its frame): a rail 3
/// 1/2 by 1 1/2 in behind a post 3 1/2 in square, its tenon through the
/// post to its far face at y = 1 3/4 in. Pulled to be seen, the parts go
/// past their travel by half the largest size of either, 3 1/2 / 2 = 1 3/4
/// in: the rail comes away along -Y by its tenon's 3 5/8 in and that, 5 3/8
/// in = 136,525,000 nm; the post stays. Each wedge sits in the tenon's
/// part, but stands wholly inside the post's box, driven into the flare:
/// it is drawn with the post, which does not move, and half its travel, 2
/// 5/8 / 2 = 1 5/16 in = 33,337,500 nm, out along its way, +Y, out of the
/// far face: (0, 33,337,500, 0).
#[test]
fn a_wedge_driven_into_the_post_is_drawn_where_it_is_driven() {
    let (laid, result, _) = laid_case("a wedged through tenon, rail into a post from the far side");
    assert_eq!(laid.parts[0], Point3::from_nm(0, -136_525_000, 0));
    assert_eq!(laid.parts[1], Point3::default());
    let wedges: Vec<_> = result
        .accessories
        .iter()
        .zip(&laid.accessories)
        .filter(|(accessory, _)| accessory.label == "wedge")
        .collect();
    assert_eq!(wedges.len(), 2);
    for (accessory, carried) in wedges {
        assert_eq!(accessory.within, 0);
        assert_eq!(carried.within, 0);
        assert_eq!(carried.by, Point3::from_nm(0, 33_337_500, 0));
    }
}

/// The tusk stands proud of the post's far face, outside the post's box:
/// it still rides with the rail, half its travel out along its own way.
/// The pegs of the pegged tenon sit in the post and ride with it.
#[test]
fn a_tusk_rides_with_the_rail_and_pegs_with_the_post() {
    let tusked = kerf_joints::MortiseAndTenon
        .variants()
        .into_iter()
        .find(|variant| variant.name == "Tusked tenon")
        .unwrap()
        .case;
    let name = kerf_joints::MortiseAndTenon.cases()[tusked].name.clone();
    let (laid, result, document) = laid_case(&name);
    let rail = document
        .part(document.joints()[0].meeting.parts()[0])
        .unwrap();
    let stance = kerf_geom::Stance::of(&rail.placement).unwrap();
    let mut tusks = 0;
    for (accessory, carried) in result.accessories.iter().zip(&laid.accessories) {
        if accessory.label == "tusk" {
            tusks += 1;
            assert_eq!(
                carried.by,
                plus_along(
                    laid.parts[0],
                    stance.direction(accessory.out),
                    accessory.travel.nm() / 2
                )
            );
        }
    }
    assert_eq!(tusks, 1);

    let pegged = kerf_joints::MortiseAndTenon
        .variants()
        .into_iter()
        .find(|variant| variant.name == "Pegged tenon")
        .unwrap()
        .case;
    let name = kerf_joints::MortiseAndTenon.cases()[pegged].name.clone();
    let (laid, result, document) = laid_case(&name);
    let post = document
        .part(document.joints()[0].meeting.parts()[1])
        .unwrap();
    let stance = kerf_geom::Stance::of(&post.placement).unwrap();
    let mut pegs = 0;
    for (accessory, carried) in result.accessories.iter().zip(&laid.accessories) {
        if accessory.label == "peg" {
            pegs += 1;
            assert_eq!(accessory.within, 1);
            assert_eq!(
                carried.by,
                plus_along(
                    laid.parts[1],
                    stance.direction(accessory.out),
                    accessory.travel.nm() / 2
                )
            );
        }
    }
    assert!(pegs > 0);
}

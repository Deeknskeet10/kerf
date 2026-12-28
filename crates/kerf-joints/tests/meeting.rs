// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How two parts meet: what `detect` proposes, what a `Site` holds the
//! stored meeting to, the other reading `swapped` gives, and what `offers`
//! tells the chooser.
//!
//! The stock is made up and on the 1/64 in grid: a rail 3 1/2 by 1 1/2 in
//! and a post 3 1/2 in square, the sizes of the reviewer's worked example,
//! and odd sixty-fourths elsewhere. None is a size taken from a mill.
//!
//! The scene of `made_up::rail_and_post`: the post stands at the origin,
//! its own axes along the world's, so its right face is at x = 1 3/4 in.
//! The rail lies along the world's +X with its bottom end on that face,
//! its width upright (its own X is the world's +Z) and its thickness
//! across the world's Y.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{
    Angle, Axis, Document, Face, Length, Meeting, Member, Orientation, Part, PartId, Point3,
    Square, Stock,
};
use kerf_joints::made_up::{self, inches_64, lying, minus, part, plus, rail_and_post, stock};
use kerf_joints::{
    Butt, JointKind, MortiseAndTenon, Registry, Site, detect, new_joint, offers, swapped,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

fn rail() -> Stock {
    stock("rail", inches_64(224), inches_64(96))
}

fn post() -> Stock {
    stock("post", inches_64(224), inches_64(224))
}

/// The rail and the post, the rail's upper edge `top` sixty-fourths up.
fn scene(top: i64, flat: bool) -> Vec<Part> {
    rail_and_post(
        &rail(),
        &post(),
        inches_64(1280),
        inches_64(1920),
        inches_64(top),
        flat,
    )
}

fn doc(stock: Vec<Stock>, parts: Vec<Part>) -> Document {
    made_up::document(stock, parts, Vec::new()).unwrap()
}

fn loose(top: i64) -> Document {
    doc(vec![rail(), post()], scene(top, false))
}

fn shown(document: &Document, result: Result<Meeting, kerf_joints::Says>) -> String {
    result.unwrap_err().show(document)
}

/// The rail's bottom end (it looks along the world's -X, towards the
/// post) meets the post's right face, 4 in below the post's top: a butt.
/// The two parts come in that order whichever is given first.
#[test]
fn an_end_against_a_side_is_a_butt_met_by_the_end() {
    let document = loose(1664);
    let butt = Meeting::Butt {
        meets: Member::new(RAIL, Face::Bottom),
        receives: Member::new(POST, Face::Right),
    };
    assert_eq!(detect(&document, RAIL, POST), Ok(butt));
    assert_eq!(detect(&document, POST, RAIL), Ok(butt));
    let site = Site::of(&document, &butt).unwrap();
    // In the post's frame the shared rectangle is on its right face, x =
    // 1 3/4 in = 44,450,000 nm, from 22 1/2 in to 26 in up and across
    // the rail's thickness, 3/4 in each way of the middle.
    let shared = site.shared(1);
    assert_eq!(
        shared.min,
        Point3::from_nm(44_450_000, -19_050_000, 571_500_000)
    );
    assert_eq!(
        shared.max,
        Point3::from_nm(44_450_000, 19_050_000, 660_400_000)
    );
    // From the post's ends: 22 1/2 in from its bottom and 4 in from its
    // top (30 in less 26 in).
    assert_eq!(site.from_ends(1), [inches_64(1440), inches_64(256)]);
    // The post's grain runs along the rail's X, its width.
    assert_eq!(site.grain_in(1, 0), Axis::X);
}

/// With the rail's upper edge level with the post's top, 30 in up, it is
/// a corner at the post's top end.
#[test]
fn an_end_level_with_the_end_of_the_other_part_is_a_corner() {
    let document = loose(1920);
    assert_eq!(
        detect(&document, RAIL, POST),
        Ok(Meeting::Corner {
            meets: Member::new(RAIL, Face::Bottom),
            receives: Member::new(POST, Face::Right),
            end: Face::Top,
        })
    );
}

/// Two rails end to end along X: the left one's top end meets the right
/// one's bottom end. Either way round is a splice, and `swapped` gives
/// the other.
#[test]
fn ends_together_are_a_splice_either_way_round() {
    let along = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let length = inches_64(640);
    let document = doc(
        vec![rail()],
        vec![
            part(1, "Left", &rail(), length, along, Point3::default()),
            part(
                2,
                "Right",
                &rail(),
                length,
                along,
                Point3::new(length, Length::ZERO, Length::ZERO),
            ),
        ],
    );
    let splice = Meeting::Splice {
        one: Member::new(PartId::new(1), Face::Top),
        other: Member::new(PartId::new(2), Face::Bottom),
    };
    assert_eq!(
        detect(&document, PartId::new(1), PartId::new(2)),
        Ok(splice)
    );
    let other_way = Meeting::Splice {
        one: Member::new(PartId::new(2), Face::Bottom),
        other: Member::new(PartId::new(1), Face::Top),
    };
    assert_eq!(swapped(&document, &splice), Some(other_way));
    assert_eq!(swapped(&document, &other_way), Some(splice));
}

/// Two boards 4 61/64 in by 45/64 in (made up) lie flat side by side,
/// their grain along Y. Their edges touch: edge to edge, either way
/// round. A board stood on edge on another is a butt, the edge meeting;
/// two boards face to face are no joint Kerf has.
#[test]
fn sides_together_with_the_grain_one_way() {
    let board = stock("board", inches_64(317), inches_64(45));
    let flat = lying(plus(Axis::X), plus(Axis::Y)).unwrap();
    let length = inches_64(1000);
    let side_by_side = doc(
        vec![board.clone()],
        vec![
            part(1, "Left", &board, length, flat, Point3::default()),
            part(
                2,
                "Right",
                &board,
                length,
                flat,
                Point3::new(inches_64(317), Length::ZERO, Length::ZERO),
            ),
        ],
    );
    let edges = Meeting::EdgeToEdge {
        one: Member::new(PartId::new(1), Face::Right),
        other: Member::new(PartId::new(2), Face::Left),
    };
    assert_eq!(
        detect(&side_by_side, PartId::new(1), PartId::new(2)),
        Ok(edges)
    );
    assert!(swapped(&side_by_side, &edges).is_some());

    // On edge: its width runs up the world's Z, so its own left face looks
    // down onto the flat board's upper face. The flat board's thickness
    // runs down Z (its own Y is the world's -Z), so that face is its back,
    // 45/64 in = 17,859,375 nm div 2 = 8,929,687 nm up; the upright's
    // left face is 317/64 in = 125,809,375 nm div 2 = 62,904,687 nm below
    // its origin. Their ends are level, but that makes no corner: the
    // grain runs the same way.
    let upright = lying(plus(Axis::Z), plus(Axis::Y)).unwrap();
    let lift = inches_64(45).nm() / 2 + inches_64(317).nm() / 2;
    let on_edge = doc(
        vec![board.clone()],
        vec![
            part(1, "Bottom", &board, length, flat, Point3::default()),
            part(
                2,
                "Upright",
                &board,
                length,
                upright,
                Point3::from_nm(0, 0, lift),
            ),
        ],
    );
    assert_eq!(
        detect(&on_edge, PartId::new(1), PartId::new(2)),
        Ok(Meeting::Butt {
            meets: Member::new(PartId::new(2), Face::Left),
            receives: Member::new(PartId::new(1), Face::Back),
        })
    );

    let face_to_face = doc(
        vec![board.clone()],
        vec![
            part(1, "Under", &board, length, flat, Point3::default()),
            part(
                2,
                "Over",
                &board,
                length,
                flat,
                Point3::new(Length::ZERO, Length::ZERO, inches_64(45)),
            ),
        ],
    );
    assert_eq!(
        shown(
            &face_to_face,
            detect(&face_to_face, PartId::new(1), PartId::new(2))
        ),
        "Under and Over lie face to face with their grain the same way. Kerf has no joint for \
         gluing boards face to face yet: stand one on its edge, or turn it across the other."
    );
}

/// Two edges are edge to edge only where they are as wide as each other,
/// the parts as thick. A stile 3 1/2 in wide and 1 1/2 in thick stands at
/// the world's origin, its box x from 0 to 3 1/2 in, y from 0 to 1 1/2 in
/// and z from 0 to 24 in: its right face, at x = 3 1/2 in, is an edge
/// 1 1/2 in wide. A panel 1/2 in thick, of made-up 12 in stock cut 11 in
/// wide, stands beside it with its grain the same way, its box x from
/// 3 1/2 to 14 1/2 in and y from 1/2 to 1 in, centred on the stile's
/// edge: its left face, an edge 1/2 in wide, lies on the stile's right.
/// That is a butt, the narrower edge meeting, whichever part is given
/// first, and a groove fits it. (Before, it was called edge to edge, which
/// no housing takes, and its other reading was edge to edge again.)
#[test]
fn a_narrow_edge_on_a_wider_edge_is_a_butt_met_by_the_narrower() {
    let stile = rail();
    let panel = stock("panel", inches_64(768), inches_64(32));
    let mut board = part(
        1,
        "Panel",
        &panel,
        inches_64(1536),
        made_up::STANDING,
        Point3::default(),
    );
    board.width = kerf_core::Sizing::Own(inches_64(704));
    let document = doc(
        vec![panel.clone(), stile.clone()],
        vec![
            made_up::put_at(
                board,
                &panel,
                Point3::new(inches_64(224), inches_64(32), Length::ZERO),
            ),
            made_up::part_at(
                2,
                "Stile",
                &stile,
                inches_64(1536),
                made_up::STANDING,
                Point3::default(),
            ),
        ],
    );
    let butt = Meeting::Butt {
        meets: Member::new(PartId::new(1), Face::Left),
        receives: Member::new(PartId::new(2), Face::Right),
    };
    assert_eq!(detect(&document, PartId::new(1), PartId::new(2)), Ok(butt));
    assert_eq!(detect(&document, PartId::new(2), PartId::new(1)), Ok(butt));
    let site = Site::of(&document, &butt).unwrap();
    assert_eq!(kerf_joints::Groove.accepts(&site), Ok(()));
}

/// Two parts lying flat across each other, broad face on broad face, the
/// grain square: the narrower side meets. A rail 1 1/2 in thick lying
/// flat shows 3 1/2 in of side; across a board 4 61/64 in wide, the rail
/// meets. Two of the same stock tie, and the first given meets.
#[test]
fn sides_together_with_the_grain_square_meet_by_the_narrower() {
    let board = stock("board", inches_64(317), inches_64(45));
    let board_flat = lying(plus(Axis::X), plus(Axis::Y)).unwrap();
    let rail_flat = lying(plus(Axis::Y), plus(Axis::X)).unwrap();
    // The board's upper face is at 45/64 in div 2 = 8,929,687 nm. The
    // rail's thickness runs up Z from -(96/64 in div 2) = -19,050,000 nm.
    let lift = inches_64(45).nm() / 2 + inches_64(96).nm() / 2;
    let document = doc(
        vec![board.clone(), rail()],
        vec![
            part(
                1,
                "Board",
                &board,
                inches_64(1000),
                board_flat,
                Point3::from_nm(0, -inches_64(300).nm(), 0),
            ),
            part(
                2,
                "Batten",
                &rail(),
                inches_64(1000),
                rail_flat,
                Point3::from_nm(-inches_64(500).nm(), 0, lift),
            ),
        ],
    );
    assert_eq!(
        detect(&document, PartId::new(1), PartId::new(2)),
        Ok(Meeting::Butt {
            meets: Member::new(PartId::new(2), Face::Back),
            receives: Member::new(PartId::new(1), Face::Back),
        })
    );
    // The batten's side against the board is its back: it may be read
    // the other way, the board meeting the batten.
    let flipped = swapped(
        &document,
        &detect(&document, PartId::new(1), PartId::new(2)).unwrap(),
    )
    .unwrap();
    assert_eq!(flipped.parts(), [PartId::new(1), PartId::new(2)]);

    let same = doc(
        vec![board.clone()],
        vec![
            part(
                1,
                "One",
                &board,
                inches_64(1000),
                board_flat,
                Point3::from_nm(0, -inches_64(300).nm(), 0),
            ),
            part(
                2,
                "Two",
                &board,
                inches_64(1000),
                lying(plus(Axis::Y), plus(Axis::X)).unwrap(),
                Point3::from_nm(-inches_64(500).nm(), 0, inches_64(45).nm() / 2 * 2),
            ),
        ],
    );
    let found = detect(&same, PartId::new(1), PartId::new(2)).unwrap();
    assert_eq!(found.parts()[0], PartId::new(1), "{found:?}");
}

/// Boards lying flat across each other, level: they share their whole
/// thickness where they cross, so it is a cross. Level, the first is
/// taken as the lower: it is cut from the face that looks up the world's
/// Z, its front (its own Y is the world's +Z), and the second from the
/// face that looks down, also its front (its own Y is the world's -Z).
/// Flipped, both are cut from their backs. Raised by one nanometre, the
/// second part is above, and only the first reading stands.
///
/// The boards are 46/64 in thick, an even number of nanometres
/// (18,256,250), so that both are centred on the world's Z = 0 exactly:
/// one of 45/64 in would stand half a nanometre up one way and the other
/// half a nanometre down, and they would not be level.
#[test]
fn parts_through_each_other_cross_and_level_ones_flip() {
    let board = stock("board", inches_64(317), inches_64(46));
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap();
    let along_y = lying(plus(Axis::X), plus(Axis::Y)).unwrap();
    let crossing = |raise: i64| {
        doc(
            vec![board.clone()],
            vec![
                part(
                    1,
                    "Across",
                    &board,
                    inches_64(1000),
                    along_x,
                    Point3::from_nm(-inches_64(500).nm(), 0, 0),
                ),
                part(
                    2,
                    "Along",
                    &board,
                    inches_64(1000),
                    along_y,
                    Point3::from_nm(0, -inches_64(500).nm(), raise),
                ),
            ],
        )
    };
    let level = crossing(0);
    let cross = Meeting::Cross {
        one: Member::new(PartId::new(1), Face::Front),
        other: Member::new(PartId::new(2), Face::Front),
    };
    assert_eq!(detect(&level, PartId::new(1), PartId::new(2)), Ok(cross));
    let flipped = Meeting::Cross {
        one: Member::new(PartId::new(1), Face::Back),
        other: Member::new(PartId::new(2), Face::Back),
    };
    assert_eq!(swapped(&level, &cross), Some(flipped));
    assert!(Site::of(&level, &flipped).is_ok());

    let raised = crossing(1);
    assert_eq!(detect(&raised, PartId::new(1), PartId::new(2)), Ok(cross));
    assert_eq!(swapped(&raised, &cross), None);
    assert_eq!(
        Site::of(&raised, &flipped).unwrap_err().show(&raised),
        "Across and Along have changed sides: each would be cut from the face turned away from \
         the other. Swap the faces of the joint."
    );
    // The second given first: it is the higher, so it is cut from the
    // face that looks down.
    assert_eq!(
        detect(&raised, PartId::new(2), PartId::new(1)),
        Ok(Meeting::Cross {
            one: Member::new(PartId::new(2), Face::Front),
            other: Member::new(PartId::new(1), Face::Front),
        })
    );
}

/// Parts that do not meet, with the reason in words a woodworker can act
/// on.
#[test]
fn parts_that_do_not_meet_say_why() {
    // Moved 1/4 in along X, away from the post.
    let mut apart = scene(1664, false);
    apart[0].placement.origin.x =
        Length::from_nm(apart[0].placement.origin.x.nm() + inches_64(16).nm());
    let document = doc(vec![rail(), post()], apart.clone());
    assert_eq!(
        shown(&document, detect(&document, RAIL, POST)),
        "Rail and Post are 1/4\" apart, side to side. Move one so that they touch."
    );
    // And raised 31 in, above the post's top, as well.
    apart[0].placement.origin.z =
        Length::from_nm(apart[0].placement.origin.z.nm() + inches_64(1984).nm());
    let document = doc(vec![rail(), post()], apart);
    let said = shown(&document, detect(&document, RAIL, POST));
    assert!(
        said.starts_with("Rail and Post are apart: 1/4\" side to side and "),
        "{said}"
    );

    // The rail's lower edge on the post's top, the rail moved out so that
    // only the post's top edge touches it.
    let mut edge = scene(1920 + 224, false);
    edge[0].placement.origin.x = Length::from_nm(edge[0].placement.origin.x.nm());
    let document = doc(vec![rail(), post()], edge.clone());
    assert_eq!(
        shown(&document, detect(&document, RAIL, POST)),
        "Rail and Post touch only along an edge. Move one so that a face of it lies against \
         the other."
    );
    // Moved sideways too, past the post's back face: a corner.
    edge[0].placement.origin.y = Length::from_nm(-inches_64(112 + 48).nm());
    let document = doc(vec![rail(), post()], edge);
    assert_eq!(
        shown(&document, detect(&document, RAIL, POST)),
        "Rail and Post touch only at a corner. Move one so that a face of it lies against the \
         other."
    );

    let document = loose(1664);
    assert_eq!(
        shown(&document, detect(&document, RAIL, RAIL)),
        "Rail cannot be joined to itself. Pick two parts."
    );

    // Two rails along X, the second sliding 1 in into the first.
    let along = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let overlapping = doc(
        vec![rail()],
        vec![
            part(1, "Left", &rail(), inches_64(640), along, Point3::default()),
            part(
                2,
                "Right",
                &rail(),
                inches_64(640),
                along,
                Point3::new(inches_64(576), Length::ZERO, Length::ZERO),
            ),
        ],
    );
    assert_eq!(
        shown(
            &overlapping,
            detect(&overlapping, PartId::new(1), PartId::new(2))
        ),
        "Left and Right lie along each other and overlap by 1\". Kerf has no joint for parts \
         that share wood with their grain the same way: move one so that they touch."
    );

    let mut turned = scene(1664, false);
    turned[0].placement.orientation =
        Orientation::default().turned(Axis::Z, Angle::from_degrees(30));
    let document = doc(vec![rail(), post()], turned);
    assert_eq!(
        shown(&document, detect(&document, RAIL, POST)),
        "Rail is turned to a free angle. Only parts that stand square to each other can be \
         joined: turn it back to a square angle."
    );
}

/// A meeting stored when the parts stood one way is held to it: a part
/// that has moved or turned gives the reason, not another meeting.
#[test]
fn a_site_holds_the_parts_to_the_stored_meeting() {
    let butt = Meeting::Butt {
        meets: Member::new(RAIL, Face::Bottom),
        receives: Member::new(POST, Face::Right),
    };
    let moved = |by: Point3, top: i64| {
        let mut parts = scene(top, false);
        parts[0].placement.origin = parts[0].placement.origin.checked_add(by).unwrap();
        doc(vec![rail(), post()], parts)
    };
    let said = |document: &Document, meeting: &Meeting| {
        Site::of(document, meeting).unwrap_err().show(document)
    };
    let x = |sixty_fourths: i64| Point3::new(inches_64(sixty_fourths), Length::ZERO, Length::ZERO);
    assert_eq!(
        said(&moved(x(16), 1664), &butt),
        "Rail stops 1/4\" short of Post."
    );
    assert_eq!(
        said(&moved(x(-8), 1664), &butt),
        "Rail goes 1/8\" into Post."
    );
    let up = Point3::new(Length::ZERO, Length::ZERO, inches_64(2000));
    assert_eq!(
        said(&moved(up, 1664), &butt),
        "Rail has moved off Post: the faces this joint was made for no longer share any wood."
    );

    let corner = Meeting::Corner {
        meets: Member::new(RAIL, Face::Bottom),
        receives: Member::new(POST, Face::Right),
        end: Face::Top,
    };
    let z = |sixty_fourths: i64| Point3::new(Length::ZERO, Length::ZERO, inches_64(sixty_fourths));
    // The end of one part against a side of the other is one stored
    // relation: whether it is at a corner is taken from where the parts
    // stand, either way round.
    let standing =
        |document: &Document, meeting: &Meeting| Site::of(document, meeting).unwrap().meeting;
    assert_eq!(standing(&moved(z(0), 1920), &corner), corner);
    assert_eq!(standing(&moved(z(0), 1920), &butt), corner);
    assert_eq!(standing(&moved(z(4), 1920), &corner), butt);
    assert_eq!(standing(&moved(z(-4), 1920), &corner), butt);
    assert_eq!(standing(&moved(z(0), 1664), &corner), butt);

    // Turned end for end in place: its top end now faces the post.
    let mut parts = scene(1664, false);
    parts[0].placement.orientation =
        Orientation::from_square(lying(plus(Axis::Z), minus(Axis::X)).unwrap());
    parts[0].placement.origin.x =
        Length::from_nm(parts[0].placement.origin.x.nm() + inches_64(1280).nm());
    let document = doc(vec![rail(), post()], parts);
    assert_eq!(
        said(&document, &butt),
        "Rail and Post no longer meet with the faces this joint was made for: one of them has \
         been turned."
    );
    assert_eq!(
        detect(&document, RAIL, POST),
        Ok(Meeting::Butt {
            meets: Member::new(RAIL, Face::Top),
            receives: Member::new(POST, Face::Right),
        })
    );

    let mut parts = scene(1664, false);
    parts[1].placement.orientation =
        Orientation::from_square(Square::IDENTITY).turned(Axis::Z, Angle::from_degrees(10));
    let document = doc(vec![rail(), post()], parts);
    assert_eq!(
        said(&document, &butt),
        "Post is turned to a free angle. Only parts that stand square to each other can be \
         joined: turn it back to a square angle."
    );
}

/// What the chooser is offered: the meeting, and each kind of the
/// registry in order, with its reason where it does not fit.
#[test]
fn the_chooser_is_offered_every_kind_with_its_reason() {
    let registry = Registry::builtin();
    let document = loose(1664);
    let offered = offers(&document, &registry, RAIL, POST);
    assert!(offered.meeting.is_ok());
    // Every kind of the registry, in its order, whatever kinds it holds:
    // a kind added to the registry changes nothing here.
    let keys: Vec<&str> = offered.kinds.iter().map(|offer| offer.key).collect();
    let registered: Vec<&str> = registry.kinds().map(|kind| kind.key()).collect();
    assert_eq!(keys, registered);
    let offer = |offered: &kerf_joints::Offers, key: &str| {
        offered
            .kinds
            .iter()
            .find(|offer| offer.key == key)
            .unwrap()
            .clone()
    };
    assert!(offer(&offered, "butt").fits.is_ok());
    assert!(offer(&offered, "mortise-and-tenon").fits.is_ok());

    let along = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let length = inches_64(640);
    let spliced = doc(
        vec![rail()],
        vec![
            part(1, "Left", &rail(), length, along, Point3::default()),
            part(
                2,
                "Right",
                &rail(),
                length,
                along,
                Point3::new(length, Length::ZERO, Length::ZERO),
            ),
        ],
    );
    let offered = offers(&spliced, &registry, PartId::new(1), PartId::new(2));
    assert!(offer(&offered, "butt").fits.is_ok());
    assert_eq!(
        offer(&offered, "mortise-and-tenon")
            .fits
            .unwrap_err()
            .show(&spliced),
        "Left and Right meet end to end. A mortise and tenon joins the end of one part to the \
         side of another."
    );

    let mut apart = scene(1664, false);
    apart[0].placement.origin.x =
        Length::from_nm(apart[0].placement.origin.x.nm() + inches_64(16).nm());
    let document = doc(vec![rail(), post()], apart);
    let offered = offers(&document, &registry, RAIL, POST);
    for offer in &offered.kinds {
        assert_eq!(
            offer.fits.clone().unwrap_err().show(&document),
            "Rail and Post are 1/4\" apart, side to side. Move one so that they touch."
        );
    }
}

/// A new joint takes the next free number and the kind's present rules,
/// with nothing set.
#[test]
fn a_new_joint_has_the_next_number_and_the_kinds_rules() {
    let document = loose(1664);
    let meeting = detect(&document, RAIL, POST).unwrap();
    let joint = new_joint(&document, &MortiseAndTenon, meeting);
    assert_eq!(joint.id.get(), 1);
    assert_eq!(joint.kind, "mortise-and-tenon");
    assert_eq!(joint.rules, MortiseAndTenon.rules());
    assert!(joint.settings.is_empty());
    let butt = new_joint(&document, &Butt, meeting);
    assert_eq!(butt.kind, Butt.key());
}

/// A site says what sort of wood each part is, from its species and not
/// from how its stock is sold: the made-up wood is a hardwood, and the
/// same parts made of a softwood are seen as softwood.
#[test]
fn a_site_tells_the_sort_of_wood() {
    use kerf_core::{Colour, Species, SpeciesId, SpeciesKind};
    let (rail, post) = (rail(), post());
    let parts = rail_and_post(
        &rail,
        &post,
        inches_64(1280),
        inches_64(1920),
        inches_64(1600),
        false,
    );
    let document = made_up::joined(&Butt, vec![rail, post], parts, Vec::new()).unwrap();
    let joint = &document.joints()[0];
    let site = Site::of(&document, &joint.meeting).unwrap();
    assert_eq!(site.parts[0].wood, SpeciesKind::Hardwood);

    let mut contents = document.contents().clone();
    let pine = SpeciesId::new("pine");
    contents.species.push(Species {
        id: pine.clone(),
        name: "Pine".to_owned(),
        kind: SpeciesKind::Softwood,
        colour: Colour::new(220, 190, 140),
    });
    contents.parts[0].species = pine;
    let softwood = Document::new(contents).unwrap();
    let site = Site::of(&softwood, &joint.meeting).unwrap();
    assert_eq!(site.parts[0].wood, SpeciesKind::Softwood);
    assert_eq!(site.parts[1].wood, SpeciesKind::Hardwood);
}

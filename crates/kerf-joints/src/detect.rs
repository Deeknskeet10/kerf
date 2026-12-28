// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How two parts meet, proposed from where they stand.
//!
//! Detection only proposes (`docs/adr/0012-joints-in-the-document.md`).
//! The meeting it finds is stored in the joint, and the joint is checked
//! against it from then on. It works on the exact world boxes of the two
//! parts, with the one contact test `kerf_geom::contact`, and compares
//! whole nanometres with no tolerance: snapping and joints agree about
//! what touches.

use kerf_core::{
    Axis, Direction, Document, Face, Joint, Length, Meeting, Member, Part, PartId, PartSize, Square,
};
use kerf_geom::{Extent, Which, contact, extent, overlaps};

use crate::boxes::{face, shared, size};
use crate::site::stance_of;
use crate::{JointKind, Level, Registry, Says, Site, says};

/// A part that can be joined: its sizes, its facing and its world box.
struct Placed<'a> {
    part: &'a Part,
    size: PartSize,
    square: Square,
    world: Extent,
}

/// The part `id`, standing square, or why it cannot be joined.
fn placed(document: &Document, id: PartId) -> Result<Placed<'_>, Says> {
    let part = document
        .part(id)
        .ok_or_else(|| says![id, " is not in the project."])?;
    let size = document
        .size_of(id)
        .ok_or_else(|| says![id, " is not in the project."])?;
    let square = stance_of(part)?.facing;
    let world = extent(size, &part.placement)
        .ok_or_else(|| says![id, " is turned to a free angle and cannot be joined."])?;
    Ok(Placed {
        part,
        size,
        square,
        world,
    })
}

/// Whether `face` is an edge of a part of `size`: one of the narrower pair
/// of sides, or either pair where the stock is square.
const fn is_edge(face: Face, size: PartSize) -> bool {
    match face.axis() {
        Axis::X => size.thickness.nm() <= size.width.nm(),
        Axis::Y => size.width.nm() <= size.thickness.nm(),
        Axis::Z => false,
    }
}

/// How wide the side `face` of a part of `size` is, across its grain.
const fn side_width(face: Face, size: PartSize) -> Length {
    match face.axis() {
        Axis::X => size.thickness,
        Axis::Y => size.width,
        Axis::Z => size.width,
    }
}

/// A world axis in the words of someone standing at the bench.
const fn way(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "side to side",
        Axis::Y => "front to back",
        Axis::Z => "up and down",
    }
}

/// Proposes how the parts `first` and `second` meet.
///
/// - Touching, both with an end: a splice.
/// - Touching, one with an end: that part meets the other. A corner where
///   its far side is exactly level with an end of the other part, named;
///   otherwise a butt.
/// - Touching side to side with the grain the same way: edge to edge when
///   both sides are edges of one width, the parts as thick as each other;
///   an edge on a wider edge, as a panel's in a stile's, or on a broad
///   face, is a butt, the narrower edge meeting.
/// - Touching side to side with the grain square: a butt, met by the part
///   whose side at the joint is the narrower; a tie goes to `first`.
/// - Passing through each other with the grain square: a cross. Each is
///   cut from its face turned towards the other, so the lower of the two
///   along the axis square to both grains is cut from its face that looks
///   up that axis. Where they are level, `first` is taken as the lower:
///   it is cut from its face that looks along the world's positive
///   direction of that axis (up, for parts that cross flat on a bench).
///
/// # Errors
///
/// Why they do not meet, in words a woodworker can act on: the same part
/// twice, a part at a free angle, how far apart they are and along which
/// way, only an edge or a corner touching, lying along each other and
/// overlapping, or lying face to face.
pub fn detect(document: &Document, first: PartId, second: PartId) -> Result<Meeting, Says> {
    if first == second {
        return Err(says![first, " cannot be joined to itself. Pick two parts."]);
    }
    let one = placed(document, first)?;
    let two = placed(document, second)?;
    let same_grain = one.square.direction_of(Axis::Z).axis == two.square.direction_of(Axis::Z).axis;

    if let Some(touch) = contact(one.world, two.world) {
        // The world direction from the first part to the second.
        let towards = Direction {
            axis: touch.axis,
            positive: touch.low == Which::One,
        };
        let one_face = one.square.face_towards(towards);
        let two_face = two.square.face_towards(towards.reversed());
        let member = |placed: &Placed<'_>, face| Member::new(placed.part.id, face);
        return match (one_face.is_end(), two_face.is_end()) {
            (true, true) => Ok(Meeting::Splice {
                one: member(&one, one_face),
                other: member(&two, two_face),
            }),
            (true, false) => Ok(butt_or_corner(&one, one_face, &two, two_face)),
            (false, true) => Ok(butt_or_corner(&two, two_face, &one, one_face)),
            (false, false) if same_grain => {
                let (mine, theirs) = (
                    side_width(one_face, one.size),
                    side_width(two_face, two.size),
                );
                match (is_edge(one_face, one.size), is_edge(two_face, two.size)) {
                    (true, true) if mine == theirs => Ok(Meeting::EdgeToEdge {
                        one: member(&one, one_face),
                        other: member(&two, two_face),
                    }),
                    // Edges of two widths: the narrower stands on the
                    // wider, as a panel's edge on a stile's.
                    (true, true) if theirs < mine => {
                        Ok(butt_or_corner(&two, two_face, &one, one_face))
                    }
                    (true, _) => Ok(butt_or_corner(&one, one_face, &two, two_face)),
                    (false, true) => Ok(butt_or_corner(&two, two_face, &one, one_face)),
                    (false, false) => Err(says![
                        first,
                        " and ",
                        second,
                        " lie face to face with their grain the same way. Kerf has no joint \
                         for gluing boards face to face yet: stand one on its edge, or turn it \
                         across the other."
                    ]),
                }
            }
            (false, false) => {
                let (mine, theirs) = (
                    side_width(one_face, one.size),
                    side_width(two_face, two.size),
                );
                if theirs < mine {
                    Ok(butt_or_corner(&two, two_face, &one, one_face))
                } else {
                    Ok(butt_or_corner(&one, one_face, &two, two_face))
                }
            }
        };
    }

    if overlaps(one.world, two.world) {
        if same_grain {
            let deepest = shared(one.world, two.world).map_or(Length::ZERO, |both| {
                Axis::ALL
                    .into_iter()
                    .map(|axis| size(both, axis))
                    .min()
                    .unwrap_or(Length::ZERO)
            });
            return Err(says![
                first,
                " and ",
                second,
                " lie along each other and overlap by ",
                deepest,
                ". Kerf has no joint for parts that share wood with their grain the same way: \
                 move one so that they touch."
            ]);
        }
        return Ok(cross(&one, &two));
    }

    Err(apart(first, second, one.world, two.world))
}

/// A butt, or a corner where the far side of the part that meets is level
/// with an end of the part it meets.
fn butt_or_corner(
    meets: &Placed<'_>,
    meets_face: Face,
    receives: &Placed<'_>,
    receives_face: Face,
) -> Meeting {
    let meets_member = Member::new(meets.part.id, meets_face);
    let receives_member = Member::new(receives.part.id, receives_face);
    for end in [Face::Top, Face::Bottom] {
        let towards = receives.square.facing(end);
        // The far side of the part that meets is a side of it. Where its
        // grain runs the same way as the other's, what looks towards that
        // end is its own end, and two ends level make no corner.
        let far_side_is_a_side = !meets.square.face_towards(towards).is_end();
        if far_side_is_a_side && face(meets.world, towards) == face(receives.world, towards) {
            return Meeting::Corner {
                meets: meets_member,
                receives: receives_member,
                end,
            };
        }
    }
    Meeting::Butt {
        meets: meets_member,
        receives: receives_member,
    }
}

/// The cross of two parts that pass through each other with their grain
/// square.
fn cross(one: &Placed<'_>, two: &Placed<'_>) -> Meeting {
    let (one_grain, two_grain) = (
        one.square.direction_of(Axis::Z).axis,
        two.square.direction_of(Axis::Z).axis,
    );
    let across = Axis::ALL
        .into_iter()
        .find(|axis| *axis != one_grain && *axis != two_grain)
        .unwrap_or(Axis::Z);
    let sum = |world: Extent| {
        i128::from(world.min.along(across).nm()) + i128::from(world.max.along(across).nm())
    };
    // The first part is the lower, or level with the second.
    let first_lower = sum(one.world) <= sum(two.world);
    let up = Direction::plus(across);
    let (one_looks, two_looks) = if first_lower {
        (up, up.reversed())
    } else {
        (up.reversed(), up)
    };
    Meeting::Cross {
        one: Member::new(one.part.id, one.square.face_towards(one_looks)),
        other: Member::new(two.part.id, two.square.face_towards(two_looks)),
    }
}

/// Why two parts that neither touch nor cross do not meet.
fn apart(first: PartId, second: PartId, one: Extent, two: Extent) -> Says {
    let mut gaps = Vec::new();
    let mut level = 0;
    for axis in Axis::ALL {
        let gap = (two.min.along(axis).nm() - one.max.along(axis).nm())
            .max(one.min.along(axis).nm() - two.max.along(axis).nm());
        if gap > 0 {
            gaps.push((axis, Length::from_nm(gap)));
        } else if gap == 0 {
            level += 1;
        }
    }
    match gaps.as_slice() {
        [] if level >= 3 => says![
            first,
            " and ",
            second,
            " touch only at a corner. Move one so that a face of it lies against the other."
        ],
        [] => says![
            first,
            " and ",
            second,
            " touch only along an edge. Move one so that a face of it lies against the other."
        ],
        [(axis, gap)] => says![
            first,
            " and ",
            second,
            " are ",
            *gap,
            " apart, ",
            way(*axis),
            ". Move one so that they touch."
        ],
        [(axis, gap), (other_axis, other_gap)] => says![
            first,
            " and ",
            second,
            " are apart: ",
            *gap,
            " ",
            way(*axis),
            " and ",
            *other_gap,
            " ",
            way(*other_axis),
            ". Move one so that they touch."
        ],
        _ => says![
            first,
            " and ",
            second,
            " are apart every way: ",
            gaps[0].1,
            " side to side, ",
            gaps[1].1,
            " front to back and ",
            gaps[2].1,
            " up and down. Move one so that they touch."
        ],
    }
}

/// The other reading of the same standing parts, where there is one: the
/// two parts of a splice or of an edge joint the other way round, the
/// faces of a level cross flipped, the parts of a butt of side on side
/// the other way round. For the app's "swap" button. `None` where the
/// parts allow only the one reading.
#[must_use]
pub fn swapped(document: &Document, meeting: &Meeting) -> Option<Meeting> {
    let candidates: Vec<Meeting> = match *meeting {
        Meeting::Splice { one, other } => vec![Meeting::Splice {
            one: other,
            other: one,
        }],
        Meeting::EdgeToEdge { one, other } => vec![Meeting::EdgeToEdge {
            one: other,
            other: one,
        }],
        Meeting::Cross { one, other } => vec![Meeting::Cross {
            one: Member::new(one.part, one.face.opposite()),
            other: Member::new(other.part, other.face.opposite()),
        }],
        Meeting::Butt { meets, receives }
        | Meeting::Corner {
            meets, receives, ..
        } => {
            if receives.face.is_end() || meets.face.is_end() {
                Vec::new()
            } else {
                let mut found: Vec<Meeting> = [Face::Top, Face::Bottom]
                    .into_iter()
                    .map(|end| Meeting::Corner {
                        meets: receives,
                        receives: meets,
                        end,
                    })
                    .collect();
                found.push(Meeting::Butt {
                    meets: receives,
                    receives: meets,
                });
                found
            }
        }
    };
    candidates
        .into_iter()
        .find(|candidate| Site::of(document, candidate).is_ok())
}

/// Whether one named entry of a kind fits two parts, for the chooser
/// (`docs/adr/0021-the-library-and-joining-several.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What the entry is called.
    pub name: &'static str,
    /// Whether a joint made from it fits: the kind fits, and with the
    /// entry's settings nothing is wrong. Otherwise why not.
    pub fits: Result<(), Says>,
}

/// Whether one kind fits two parts, for the chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The kind's key.
    pub key: &'static str,
    /// What the kind is called.
    pub name: &'static str,
    /// Whether it fits, or why not.
    pub fits: Result<(), Says>,
    /// The kind's named entries, in the order of
    /// [`JointKind::variants`]: an entry's place here is its place there.
    pub entries: Vec<Entry>,
}

/// What can join two parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offers {
    /// How the parts meet, or why they do not.
    pub meeting: Result<Meeting, Says>,
    /// Every kind of the registry, in its order.
    pub kinds: Vec<Offer>,
}

/// The meeting [`detect`] proposes for `first` and `second`, and for every
/// kind in `registry`, in order, whether it and each of its named entries
/// fit that meeting or why not. Where the parts do not meet, every kind
/// and entry gives that reason.
#[must_use]
pub fn offers(document: &Document, registry: &Registry, first: PartId, second: PartId) -> Offers {
    let meeting = detect(document, first, second);
    let site = meeting
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|meeting| Site::of(document, meeting));
    let kinds = registry
        .kinds()
        .map(|kind| {
            let fits = site
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|site| kind.accepts(site));
            let entries = kind
                .variants()
                .into_iter()
                .enumerate()
                .map(|(place, variant)| Entry {
                    name: variant.name,
                    fits: fits.clone().and_then(|()| {
                        let site = site.as_ref().map_err(Clone::clone)?;
                        let joint = new_joint_as(document, kind, Some(place), site.meeting);
                        let values = kind.resolve(site, &joint);
                        kind.check(site, &values)
                            .into_iter()
                            .find(|finding| finding.level == Level::Wrong)
                            .map_or(Ok(()), |finding| Err(finding.says))
                    }),
                })
                .collect();
            Offer {
                key: kind.key(),
                name: kind.name(),
                fits,
                entries,
            }
        })
        .collect();
    Offers { meeting, kinds }
}

/// A new joint of `kind` for `meeting`: the next free number, the kind's
/// key and its present rules number, and nothing set.
#[must_use]
pub fn new_joint(document: &Document, kind: &dyn JointKind, meeting: Meeting) -> Joint {
    new_joint_as(document, kind, None, meeting)
}

/// A new joint of `kind` for `meeting`, as [`new_joint`] makes it, with
/// the settings of the kind's named entry at `entry` set
/// ([`JointKind::variants`]). With no entry, or one the kind does not
/// have, nothing is set.
#[must_use]
pub fn new_joint_as(
    document: &Document,
    kind: &dyn JointKind,
    entry: Option<usize>,
    meeting: Meeting,
) -> Joint {
    let settings = entry
        .and_then(|place| kind.variants().into_iter().nth(place))
        .map_or_else(Vec::new, |variant| variant.settings);
    Joint {
        id: document.next_joint_id(),
        kind: kind.key().to_owned(),
        rules: kind.rules(),
        meeting,
        settings,
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a dragged part snaps.
//!
//! The SPEC asks that "parts snap end to face, face to face, flush edge to
//! edge, and to centres". All four come out of three ways two boxes can line
//! up along one world axis ([`SnapKind`]), worked out on the exact world
//! boxes of parts that stand square ([`crate::extent`]):
//!
//! - **Against**: a face of the moving box meets a face of the other from
//!   the opposite side. Along the axis a part's grain runs, that is its end
//!   against the other's face; along another axis it is face to face.
//! - **Flush**: a face of the moving box comes level with the same face of
//!   the other. With the two parts against each other across one axis, this
//!   is what brings their edges flush across a second.
//! - **Centre**: the middles of the two boxes come in line.
//!
//! Everything is whole nanometres. After a snap the two faces are at the
//! same number, not near it, so [`crate::contact`] sees the touch and a
//! saved project reopens with it.
//!
//! # The rules of [`snap_move`]
//!
//! 1. **Each axis is settled on its own**, from the position given. What
//!    one axis does is not known to the others.
//! 2. **Only nearby boxes count.** A box is considered along an axis only if
//!    it is near the moving box across the other two: the gap between them
//!    along each of those is at most the reach. Boxes that overlap or touch
//!    there have no gap. A part across the room is not snapped to because it
//!    happens to be level.
//! 3. **Five candidates for each nearby box**: the moving box's low face
//!    against the other's high face, its high face against the other's low
//!    face, low face flush with low face, high face flush with high face,
//!    and middle on middle. With the ground on, the moving box's low Z face
//!    against the plane Z = 0 is one more, whatever is nearby.
//! 4. **The smallest move wins**, if it is no more than the reach. A move of
//!    nothing counts: a box that already lines up is reported as snapped,
//!    with nothing to add.
//! 5. **Ties** go to against, then flush, then centre, then the ground; then
//!    to the part with the lowest number; then to the candidate that names
//!    the moving box's low face. So the same boxes give the same answer in
//!    whatever order they are listed, as long as each part is listed once.
//!
//! # A middle that is not on the grid
//!
//! The middle of a box whose size is an odd number of nanometres falls
//! between two of them. If exactly one of the two boxes is like that, the
//! middles cannot be made to coincide, and they end half a nanometre apart:
//! **the middle of the odd-sized box ends half a nanometre above the
//! other's.** That is where `docs/adr/0001-frames-and-the-grid.md` puts an
//! odd size centred on a point (the low face at the point less `size div
//! 2`), and it is the same whichever of the two boxes was the one dragged.
//!
//! # What this does not promise
//!
//! - **It does not keep parts from overlapping.** A flush or a centred box
//!   can share volume with the one it lined up with, as a lap joint will
//!   need. [`crate::overlaps`] says whether it does.
//! - **Snapping a snapped box again can move it.** With one other box and
//!   no ground it never does, and names the same snaps. With several boxes,
//!   or one and the ground, a move along one axis can take a box out of
//!   reach across it, or bring one within reach, and the candidates are then
//!   not the ones the first answer was chosen from. Snap from where the
//!   pointer has the part, each time, and not from the last answer.
//! - **Parts at a free angle do not snap**: they have no exact box
//!   (`docs/adr/0009-placement.md`).

use kerf_core::{Axis, Length, PartId, Point3};

use crate::Extent;

/// How two boxes line up along an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    /// Face against face: the two boxes are on opposite sides of one plane.
    Against,
    /// Two faces in one plane, with both boxes on the same side of it.
    Flush,
    /// The middles of the two boxes in line.
    Centre,
}

/// What a part snapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapTarget {
    /// Another part.
    Part(PartId),
    /// The ground: the world plane Z = 0.
    Ground,
}

/// One snap, along one world axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisSnap {
    /// The world axis the snap is along. The plane where the two meet is
    /// square to it.
    pub axis: Axis,
    /// How the two line up.
    pub kind: SnapKind,
    /// What was snapped to.
    pub target: SnapTarget,
    /// The world coordinate, along `axis`, where the two meet: the plane of
    /// the two faces for [`SnapKind::Against`] and [`SnapKind::Flush`], zero
    /// for the ground, and the middle of the box snapped to for
    /// [`SnapKind::Centre`]. Where that middle falls between two nanometres
    /// this is the lower one.
    pub plane: Length,
}

/// Where a dragged part ends up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapped {
    /// What to add to the moving part's origin. Zero along an axis that did
    /// not snap, and along one that already lined up.
    pub by: Point3,
    /// The snaps that hold after the move: at most one for each axis, in the
    /// order X, Y, Z.
    pub snaps: Vec<AxisSnap>,
}

/// One way the moving box, or a dragged face, could line up along an axis.
struct Candidate {
    /// What it would add along the axis, in nanometres. Differences of two
    /// 64-bit numbers do not fit in 64 bits, so candidates are worked out in
    /// 128.
    by: i128,
    kind: SnapKind,
    target: SnapTarget,
    plane: Length,
}

impl Candidate {
    /// What decides between candidates: the one for which this is smallest
    /// wins. It is the tie order of the module documentation, written as
    /// numbers: the length of the move, then the kind, then the part.
    ///
    /// The last step of that order is not here. Two candidates of one kind
    /// for one part can only tie for the smallest move when both faces come
    /// flush by the same move, and then the first one listed wins:
    /// [`candidates`] lists the one that names the moving box's low face
    /// first.
    fn order(&self) -> (u128, u8, u64) {
        let (rank, part) = match (self.target, self.kind) {
            (SnapTarget::Part(part), SnapKind::Against) => (0, part.get()),
            (SnapTarget::Part(part), SnapKind::Flush) => (1, part.get()),
            (SnapTarget::Part(part), SnapKind::Centre) => (2, part.get()),
            (SnapTarget::Ground, _) => (3, 0),
        };
        (self.by.unsigned_abs(), rank, part)
    }
}

/// The low face of a box along an axis, in 128 bits.
fn low(extent: Extent, axis: Axis) -> i128 {
    i128::from(extent.min.along(axis).nm())
}

/// The high face of a box along an axis, in 128 bits.
fn high(extent: Extent, axis: Axis) -> i128 {
    i128::from(extent.max.along(axis).nm())
}

/// How far apart two boxes are along an axis. Nothing if they overlap or
/// touch there.
fn gap(one: Extent, other: Extent, axis: Axis) -> i128 {
    (low(other, axis) - high(one, axis))
        .max(low(one, axis) - high(other, axis))
        .max(0)
}

/// Whether two boxes are within `reach` of each other across the two axes
/// other than `axis`.
fn near(one: Extent, other: Extent, axis: Axis, reach: i128) -> bool {
    [axis.next(), axis.next().next()]
        .into_iter()
        .all(|across| gap(one, other, across) <= reach)
}

/// How far to move a box so that its middle is on another's, given twice
/// the middle of each (the sum of its two faces, which is a whole number
/// where the middle is not).
///
/// If the two sums differ by an odd number, exactly one box has an odd size
/// and the middles can only come within half a nanometre. The box with the
/// odd size gets its middle half a nanometre above the other's, as the
/// module documentation says.
fn step_to_centre(moving_twice: i128, other_twice: i128) -> i128 {
    let apart = other_twice - moving_twice;
    if apart.rem_euclid(2) == 0 {
        apart / 2
    } else if moving_twice.rem_euclid(2) == 1 {
        // The moving box is the odd one: it stops half a nanometre above.
        (apart + 1) / 2
    } else {
        // The other box is the odd one: the moving box stops half a
        // nanometre below.
        (apart - 1) / 2
    }
}

/// The five ways the moving box could line up with one other along `axis`.
/// Within a kind, the one that names the moving box's low face comes first:
/// [`winner`] takes the first of candidates that tie in everything else.
fn candidates(axis: Axis, moving: Extent, part: PartId, other: Extent) -> [Candidate; 5] {
    let (moving_low, moving_high) = (low(moving, axis), high(moving, axis));
    let (other_low, other_high) = (low(other, axis), high(other, axis));
    let (low_plane, high_plane) = (other.min.along(axis), other.max.along(axis));
    let target = SnapTarget::Part(part);
    // The middle of the other box, rounded down. It lies between the box's
    // two faces, so it fits in 64 bits, and the fallback is never taken.
    let middle =
        i64::try_from((other_low + other_high).div_euclid(2)).map_or(low_plane, Length::from_nm);
    [
        Candidate {
            by: other_high - moving_low,
            kind: SnapKind::Against,
            target,
            plane: high_plane,
        },
        Candidate {
            by: other_low - moving_high,
            kind: SnapKind::Against,
            target,
            plane: low_plane,
        },
        Candidate {
            by: other_low - moving_low,
            kind: SnapKind::Flush,
            target,
            plane: low_plane,
        },
        Candidate {
            by: other_high - moving_high,
            kind: SnapKind::Flush,
            target,
            plane: high_plane,
        },
        Candidate {
            by: step_to_centre(moving_low + moving_high, other_low + other_high),
            kind: SnapKind::Centre,
            target,
            plane: middle,
        },
    ]
}

/// The candidate that wins, if its move is within reach, and that move as a
/// length. Of candidates that tie in everything [`Candidate::order`] looks
/// at, the first one given wins.
fn winner(candidates: impl Iterator<Item = Candidate>, reach: i128) -> Option<(Length, Candidate)> {
    let best = candidates.min_by_key(Candidate::order)?;
    if best.by.abs() > reach {
        return None;
    }
    // A move within the reach is no longer than the reach, which is a
    // length, so it fits in 64 bits.
    let by = i64::try_from(best.by).ok()?;
    Some((Length::from_nm(by), best))
}

/// Where a dragged part snaps.
///
/// `moving` is the part's box where the pointer has it. `others` are the
/// boxes it may snap to, each with its part's number; the moving part itself
/// is not among them. `reach` is how near counts, which the app works out
/// from a distance on the screen. With `ground`, the part also snaps down
/// onto the world plane Z = 0.
///
/// The answer says what to add to the part's origin, and which snaps then
/// hold. After that move the faces a snap names are at exactly the same
/// coordinate. The module documentation has the rules, and what is not
/// promised.
///
/// A reach below zero snaps nothing. No box and no reach makes this panic:
/// boxes at the ends of the 64 bits are only ever too far to snap.
#[must_use]
pub fn snap_move(
    moving: Extent,
    others: &[(PartId, Extent)],
    reach: Length,
    ground: bool,
) -> Snapped {
    let reach = i128::from(reach.nm());
    let mut snapped = Snapped {
        by: Point3::default(),
        snaps: Vec::new(),
    };
    for axis in Axis::ALL {
        let to_parts = others
            .iter()
            .filter(|(_, other)| near(moving, *other, axis, reach))
            .flat_map(|(part, other)| candidates(axis, moving, *part, *other));
        let to_ground = (ground && axis == Axis::Z).then(|| Candidate {
            by: -low(moving, Axis::Z),
            kind: SnapKind::Against,
            target: SnapTarget::Ground,
            plane: Length::ZERO,
        });
        if let Some((by, best)) = winner(to_parts.chain(to_ground), reach) {
            snapped.by = snapped.by.with(axis, by);
            snapped.snaps.push(AxisSnap {
                axis,
                kind: best.kind,
                target: best.target,
                plane: best.plane,
            });
        }
    }
    snapped
}

/// Where one dragged face snaps, for the length handle.
///
/// The face is square to the world axis `axis`, and the pointer has it at
/// the coordinate `at`. `part` is the box of the part the face belongs to,
/// and `others` and `reach` are as for [`snap_move`]. Returns the coordinate
/// the face snaps to, and the snap, or `None` if nothing is within reach.
///
/// The face snaps to the plane of a face of a nearby box, the nearest one
/// within reach. A box is nearby if it is within `reach` of `part` across
/// the other two axes, which a change of length does not alter. Ties go to
/// against, then flush, then the part with the lowest number. A dragged
/// face never snaps to a middle, so the kind is never [`SnapKind::Centre`],
/// and it does not snap to the ground.
///
/// **Which face it is.** The face is taken to be the part's high face along
/// `axis` if `at` is at or above the middle of `part`, and its low face
/// otherwise. That decides only what the snap is called: a high face meets
/// another box's low face [`SnapKind::Against`] and comes
/// [`SnapKind::Flush`] with its high face, and a low face the other way
/// round. The coordinate is the same either way. Give `part` as the part's
/// box with the face where the pointer has it, and the face is always taken
/// rightly.
///
/// Nothing here knows where the part's other end is fixed, so the face can
/// snap onto it or past it. The command that sets the length refuses a
/// length of nothing or less.
#[must_use]
pub fn snap_face(
    axis: Axis,
    at: Length,
    part: Extent,
    others: &[(PartId, Extent)],
    reach: Length,
) -> Option<(Length, AxisSnap)> {
    let reach = i128::from(reach.nm());
    let at = i128::from(at.nm());
    let is_high_face = 2 * at >= low(part, axis) + high(part, axis);
    let planes = others
        .iter()
        .filter(|(_, other)| near(part, *other, axis, reach))
        .flat_map(|(other_part, other)| {
            let (low_plane, high_plane) = (other.min.along(axis), other.max.along(axis));
            // The face of the other box that looks the opposite way to ours
            // is the one ours meets from the far side.
            let (facing, level) = if is_high_face {
                (low_plane, high_plane)
            } else {
                (high_plane, low_plane)
            };
            [(SnapKind::Against, facing), (SnapKind::Flush, level)].map(|(kind, plane)| Candidate {
                by: i128::from(plane.nm()) - at,
                kind,
                target: SnapTarget::Part(*other_part),
                plane,
            })
        });
    let (_, best) = winner(planes, reach)?;
    Some((
        best.plane,
        AxisSnap {
            axis,
            kind: best.kind,
            target: best.target,
            plane: best.plane,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Contact, Which, contact, overlaps};

    const X: Axis = Axis::X;
    const Y: Axis = Axis::Y;
    const Z: Axis = Axis::Z;

    fn nm(nm: i64) -> Length {
        Length::from_nm(nm)
    }

    fn part(number: u64) -> PartId {
        PartId::new(number)
    }

    fn box_nm(min: [i64; 3], max: [i64; 3]) -> Extent {
        Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        }
    }

    fn snap(axis: Axis, kind: SnapKind, to: u64, plane: i64) -> AxisSnap {
        AxisSnap {
            axis,
            kind,
            target: SnapTarget::Part(part(to)),
            plane: nm(plane),
        }
    }

    /// A box with the given faces along `axis`, and the two spans given
    /// along the next axis and the one after.
    fn spans(axis: Axis, along: [i64; 2], next: [i64; 2], after: [i64; 2]) -> Extent {
        let mut found = Extent {
            min: Point3::default(),
            max: Point3::default(),
        };
        for (which, span) in [
            (axis, along),
            (axis.next(), next),
            (axis.next().next(), after),
        ] {
            found.min = found.min.with(which, nm(span[0]));
            found.max = found.max.with(which, nm(span[1]));
        }
        found
    }

    /// A moving box for a test about one axis: the faces given along `axis`,
    /// and from 1000 to 1300 and from 1000 to 1700 along the other two.
    fn mover(axis: Axis, low: i64, high: i64) -> Extent {
        spans(axis, [low, high], [1000, 1300], [1000, 1700])
    }

    /// A box for the mover to snap to along `axis` and along no other: the
    /// faces given along `axis`, and from 0 to 5000 and from 0 to 9000 along
    /// the other two. The mover is inside those spans, so the two are near
    /// each other, and along them nothing is within any reach these tests
    /// use:
    ///
    /// - 1000 to 1300 against 0 to 5000: 5000 - 1000 = 4000 and 0 - 1300 =
    ///   -1300 against, 0 - 1000 = -1000 and 5000 - 1300 = 3700 flush, and
    ///   (5000 - 2300) / 2 = 1350 to the centre;
    /// - 1000 to 1700 against 0 to 9000: 8000 and -1700 against, -1000 and
    ///   7300 flush, and (9000 - 2700) / 2 = 3150 to the centre;
    /// - the ground is 1000 below a low Z face at 1000.
    fn wall(axis: Axis, low: i64, high: i64) -> Extent {
        spans(axis, [low, high], [0, 5000], [0, 9000])
    }

    const REACH: Length = Length::from_nm(5);

    fn nothing() -> Snapped {
        Snapped {
            by: Point3::default(),
            snaps: Vec::new(),
        }
    }

    #[test]
    fn with_nothing_to_snap_to_nothing_happens() {
        let moving = box_nm([3, 3, 3], [13, 13, 13]);
        assert_eq!(snap_move(moving, &[], REACH, false), nothing());
        assert_eq!(snap_move(moving, &[], nm(i64::MAX), false), nothing());
    }

    /// The fixed box reaches X = 100 and the moving one starts at X = 103.
    /// Along X the five candidates are: low face against its high face,
    /// 100 - 103 = -3; high face against its low face, 0 - 153 = -153;
    /// flush low, 0 - 103 = -103; flush high, 100 - 153 = -53; centre,
    /// (100 - 256) / 2 = -78. The smallest move is -3, within the reach of
    /// 5.
    ///
    /// Along Y (100 to 130 against 0 to 400) they are 300, -130, -100, 270
    /// and (400 - 230) / 2 = 85, and along Z (-50 to 150 against 0 to 20)
    /// they are 70, -150, 50, -130 and (20 - 100) / 2 = -40: none within 5.
    ///
    /// After the move the box starts at X = 100 exactly, and the two touch
    /// in the plane X = 100, over the rectangle they share: Y from 100 to
    /// 130 and Z from 0 to 20.
    #[test]
    fn a_face_snaps_against_a_face_and_then_the_boxes_touch() {
        let fixed = box_nm([0, 0, 0], [100, 400, 20]);
        let moving = box_nm([103, 100, -50], [153, 130, 150]);
        let others = [(part(1), fixed)];
        assert_eq!(contact(moving, fixed), None);

        let snapped = snap_move(moving, &others, REACH, false);
        assert_eq!(
            snapped,
            Snapped {
                by: Point3::from_nm(-3, 0, 0),
                snaps: vec![snap(X, SnapKind::Against, 1, 100)],
            }
        );
        let moved = moving.moved_by(snapped.by).unwrap();
        assert_eq!(moved.min.x, fixed.max.x);
        assert_eq!(
            contact(moved, fixed),
            Some(Contact {
                axis: X,
                low: Which::Other,
                plane: nm(100),
                min: Point3::from_nm(100, 100, 0),
                max: Point3::from_nm(100, 130, 20),
            })
        );
        assert!(!overlaps(moved, fixed));

        // Snapped again from there, it moves no further, and the snap that
        // holds is still named.
        assert_eq!(
            snap_move(moved, &others, REACH, false),
            Snapped {
                by: Point3::default(),
                snaps: vec![snap(X, SnapKind::Against, 1, 100)],
            }
        );
    }

    /// From the other side: the moving box ends at X = -2 and the fixed one
    /// starts at X = 0. High face against low face is 0 - -2 = 2. The moving
    /// box is then the one on the low side of the plane X = 0.
    #[test]
    fn a_high_face_snaps_against_a_low_face() {
        let fixed = box_nm([0, 0, 0], [100, 400, 20]);
        let moving = box_nm([-52, 100, -50], [-2, 130, 150]);
        let snapped = snap_move(moving, &[(part(1), fixed)], REACH, false);
        assert_eq!(
            snapped,
            Snapped {
                by: Point3::from_nm(2, 0, 0),
                snaps: vec![snap(X, SnapKind::Against, 1, 0)],
            }
        );
        let moved = moving.moved_by(snapped.by).unwrap();
        assert_eq!(moved.max.x, fixed.min.x);
        let touch = contact(moved, fixed).unwrap();
        assert_eq!((touch.axis, touch.low, touch.plane), (X, Which::One, nm(0)));
    }

    /// The wall reaches 100 along the axis. A box 5 away snaps, and one 6
    /// away does not: the reach is 5. A box that has gone 5 into the wall is
    /// pushed back out, and one that has gone 6 in is left. The same along
    /// each axis.
    #[test]
    fn nothing_beyond_the_reach_snaps() {
        for axis in Axis::ALL {
            let others = [(part(1), wall(axis, 0, 100))];
            let step = |low: i64| {
                let snapped = snap_move(mover(axis, low, low + 50), &others, REACH, false);
                (snapped.by.along(axis).nm(), snapped.snaps.len())
            };
            // 100 - 105 = -5, and 100 - 106 = -6.
            assert_eq!(step(105), (-5, 1), "{axis:?}");
            assert_eq!(step(106), (0, 0), "{axis:?}");
            // 100 - 95 = 5, and 100 - 94 = 6.
            assert_eq!(step(95), (5, 1), "{axis:?}");
            assert_eq!(step(94), (0, 0), "{axis:?}");
        }
    }

    /// The fixed box reaches Y = 400. The moving box is 3 from it along X,
    /// as before, but starts at Y = 406: 6 away across, which is beyond the
    /// reach of 5, so it is not snapped to along X although it is only 3
    /// away there. Along Y the nearest candidate is 400 - 406 = -6, also out
    /// of reach.
    ///
    /// Starting at Y = 405 it is 5 away across, which counts as near. Along
    /// X it snaps by -3, and along Y, where the fixed box is near too (3
    /// away along X), by 400 - 405 = -5. Each axis is settled on its own:
    /// the box ends corner to corner with the fixed one, sharing only an
    /// edge, and that is not a touch.
    #[test]
    fn a_box_far_away_across_is_not_snapped_to() {
        let fixed = box_nm([0, 0, 0], [100, 400, 20]);
        let others = [(part(1), fixed)];
        let far = box_nm([103, 406, -50], [153, 436, 150]);
        assert_eq!(snap_move(far, &others, REACH, false), nothing());

        let near = box_nm([103, 405, -50], [153, 435, 150]);
        let snapped = snap_move(near, &others, REACH, false);
        assert_eq!(
            snapped,
            Snapped {
                by: Point3::from_nm(-3, -5, 0),
                snaps: vec![
                    snap(X, SnapKind::Against, 1, 100),
                    snap(Y, SnapKind::Against, 1, 400),
                ],
            }
        );
        assert_eq!(contact(near.moved_by(snapped.by).unwrap(), fixed), None);

        // A box level with the moving one and across the room is ignored
        // along every axis.
        let across_the_room = box_nm([103, 100_000, -50], [153, 100_030, 150]);
        assert_eq!(snap_move(across_the_room, &others, REACH, false), nothing());
    }

    /// Three axes, three answers, from two boxes.
    ///
    /// The moving box runs from (103, 100, -50) to (153, 130, 150). Part 1
    /// is the box of the tests above, from (0, 0, 0) to (100, 400, 20).
    /// Part 2 sits on top of the moving box, from (120, 98, 150) to
    /// (220, 500, 200).
    ///
    /// - Along X: part 1 gives -3, as above. Part 2 (120 to 220) gives
    ///   220 - 103 = 117, 120 - 153 = -33, 120 - 103 = 17, 220 - 153 = 67
    ///   and (340 - 256) / 2 = 42. So -3, against part 1.
    /// - Along Y: part 1 gives nothing within reach, as above. Part 2 (98 to
    ///   500) gives 500 - 100 = 400, 98 - 130 = -32, flush low 98 - 100 =
    ///   -2, 500 - 130 = 370 and (598 - 230) / 2 = 184. So -2, flush with
    ///   part 2.
    /// - Along Z: part 1 gives nothing within reach. Part 2 (150 to 200)
    ///   gives 200 - -50 = 250, high face against its low face 150 - 150 =
    ///   0, 150 - -50 = 200, 200 - 150 = 50 and (350 - 100) / 2 = 125. So a
    ///   move of nothing, against part 2: it already sits there.
    #[test]
    fn each_axis_is_settled_on_its_own() {
        let moving = box_nm([103, 100, -50], [153, 130, 150]);
        let others = [
            (part(1), box_nm([0, 0, 0], [100, 400, 20])),
            (part(2), box_nm([120, 98, 150], [220, 500, 200])),
        ];
        let expected = Snapped {
            by: Point3::from_nm(-3, -2, 0),
            snaps: vec![
                snap(X, SnapKind::Against, 1, 100),
                snap(Y, SnapKind::Flush, 2, 98),
                snap(Z, SnapKind::Against, 2, 150),
            ],
        };
        assert_eq!(snap_move(moving, &others, REACH, false), expected);
        // The order the boxes are listed in changes nothing.
        let reversed = [others[1], others[0]];
        assert_eq!(snap_move(moving, &reversed, REACH, false), expected);
    }

    /// Flush: the moving box (10 to 20) and a wall from 12 to 40. Low face
    /// to low face is 12 - 10 = 2; the others are 40 - 10 = 30, 12 - 20 =
    /// -8, 40 - 20 = 20 and (52 - 30) / 2 = 11. After the move both start at
    /// 12.
    ///
    /// And high face to high face: a wall from -40 to 18 gives 18 - 20 = -2;
    /// the others are 18 - 10 = 8, -40 - 20 = -60, -40 - 10 = -50 and
    /// (-22 - 30) / 2 = -26. After the move both end at 18.
    #[test]
    fn a_face_comes_flush_with_the_same_face_of_the_other() {
        for axis in Axis::ALL {
            let moving = mover(axis, 10, 20);
            let low_to_low = snap_move(moving, &[(part(1), wall(axis, 12, 40))], REACH, false);
            assert_eq!(low_to_low.by, Point3::default().with(axis, nm(2)));
            assert_eq!(low_to_low.snaps, [snap(axis, SnapKind::Flush, 1, 12)]);

            let high_to_high = snap_move(moving, &[(part(1), wall(axis, -40, 18))], REACH, false);
            assert_eq!(high_to_high.by, Point3::default().with(axis, nm(-2)));
            assert_eq!(high_to_high.snaps, [snap(axis, SnapKind::Flush, 1, 18)]);
        }
    }

    /// Centre: the moving box (10 to 20) has its middle at 15, and a wall
    /// from -13 to 47 has its at 17. The move is 2: (34 - 30) / 2. The
    /// others are 47 - 10 = 37, -13 - 20 = -33, -13 - 10 = -23 and 47 - 20 =
    /// 27. After the move the box runs from 12 to 22, with its middle at 17.
    #[test]
    fn a_middle_comes_onto_the_middle_of_the_other() {
        for axis in Axis::ALL {
            let snapped = snap_move(
                mover(axis, 10, 20),
                &[(part(1), wall(axis, -13, 47))],
                REACH,
                false,
            );
            assert_eq!(snapped.by, Point3::default().with(axis, nm(2)));
            assert_eq!(snapped.snaps, [snap(axis, SnapKind::Centre, 1, 17)]);
        }
    }

    /// Middles that cannot coincide. The wall runs from -13 to 47, 60 long,
    /// with its middle at 17.
    ///
    /// The moving box is 11 long, from 10 to 21, with its middle at 15.5.
    /// It is the odd one, so its middle goes half a nanometre above 17, to
    /// 17.5: it moves by 2 and runs from 12 to 23. That is where the grid
    /// rule puts a size of 11 centred on 17: 17 - (11 div 2) = 12.
    ///
    /// The other way round, the wall is the odd one: from -13 to 48, 61
    /// long, with its middle at 17.5, and the moving box is 10 to 20. The
    /// moving box stops with its middle half a nanometre below, at 17: it
    /// moves by 2, to 12. The wall is then where the grid rule puts a size
    /// of 61 centred on 17: 17 - (61 div 2) = -13. The plane named is the
    /// wall's middle rounded down, 17.
    ///
    /// Below zero the half nanometre still goes upwards: a box from -21 to
    /// -10 (middle -15.5) on a wall from -47 to 13 (middle -17) moves by -1,
    /// to run from -22 to -11 with its middle at -16.5, and -17 - (11 div 2)
    /// = -22.
    #[test]
    fn a_middle_between_two_nanometres_ends_half_a_nanometre_above() {
        let centre = |moving: [i64; 2], fixed: [i64; 2]| {
            let snapped = snap_move(
                mover(X, moving[0], moving[1]),
                &[(part(1), wall(X, fixed[0], fixed[1]))],
                REACH,
                false,
            );
            assert_eq!(snapped.snaps.len(), 1, "{snapped:?}");
            assert_eq!(snapped.snaps[0].kind, SnapKind::Centre);
            (snapped.by.x.nm(), snapped.snaps[0].plane.nm())
        };
        assert_eq!(centre([10, 21], [-13, 47]), (2, 17));
        assert_eq!(centre([10, 20], [-13, 48]), (2, 17));
        assert_eq!(centre([-21, -10], [-47, 13]), (-1, -17));
        // Snapped again from where each ended, nothing moves.
        assert_eq!(centre([12, 23], [-13, 47]), (0, 17));
        assert_eq!(centre([12, 22], [-13, 48]), (0, 17));
        assert_eq!(centre([-22, -11], [-47, 13]), (0, -17));
        // Two odd sizes have middles half way between nanometres both, and
        // those can coincide: 10 to 21 (15.5) onto -13 to 48 (17.5) moves by
        // 2. The plane named is 17.5 rounded down.
        assert_eq!(centre([10, 21], [-13, 48]), (2, 17));
    }

    /// Whichever of two boxes is dragged onto the other's middle, they end
    /// the same way round. A box 11 long and one 60 long: dragging the short
    /// one (10 to 21) onto the long one (-13 to 47) leaves it starting 12 -
    /// -13 = 25 above the long one's low face, as worked out above.
    ///
    /// Dragging the long one (-10 to 50, middle 20) onto the short one
    /// (10 to 21, middle 15.5): the long one is not the odd one, so its
    /// middle stops half a nanometre below, at 15. It moves by -5, to run
    /// from -15 to 45, and the short one starts 10 - -15 = 25 above its low
    /// face. The same 25.
    #[test]
    fn centring_comes_out_the_same_whichever_box_is_dragged() {
        let short_onto_long = snap_move(
            mover(X, 10, 21),
            &[(part(1), wall(X, -13, 47))],
            REACH,
            false,
        );
        assert_eq!(10 + short_onto_long.by.x.nm() - -13, 25);

        // The long box is the mover here, so it takes the mover's spans
        // across, and the short one the wall's.
        let long_onto_short = snap_move(
            mover(X, -10, 50),
            &[(part(1), wall(X, 10, 21))],
            REACH,
            false,
        );
        assert_eq!(long_onto_short.by.x.nm(), -5);
        assert_eq!(long_onto_short.snaps, [snap(X, SnapKind::Centre, 1, 15)]);
        assert_eq!(10 - (-10 + long_onto_short.by.x.nm()), 25);
    }

    /// Against wins a tie with flush, although the flush box has the lower
    /// number. The moving box runs from 10 to 20. Part 5 ends at 8: low face
    /// against its high face is 8 - 10 = -2 (its others: 0 - 20 = -20,
    /// 0 - 10 = -10, 8 - 20 = -12, (8 - 30) / 2 = -11). Part 3 starts at 12:
    /// flush low is 12 - 10 = 2 (its others: 30, -8, 20 and 11, as worked
    /// out above). Two moves of 2: against wins, and the box moves by -2.
    #[test]
    fn against_wins_a_tie_with_flush() {
        let others = [(part(5), wall(X, 0, 8)), (part(3), wall(X, 12, 40))];
        let snapped = snap_move(mover(X, 10, 20), &others, REACH, false);
        assert_eq!(snapped.by, Point3::from_nm(-2, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Against, 5, 8)]);
    }

    /// Flush wins a tie with centre, although the centred box has the lower
    /// number. Part 5, from -13 to 47, gives a move of 2 to its middle, as
    /// above. Part 9, from -40 to 18, gives flush high 18 - 20 = -2, as
    /// above. Flush wins.
    #[test]
    fn flush_wins_a_tie_with_centre() {
        let others = [(part(5), wall(X, -13, 47)), (part(9), wall(X, -40, 18))];
        let snapped = snap_move(mover(X, 10, 20), &others, REACH, false);
        assert_eq!(snapped.by, Point3::from_nm(-2, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Flush, 9, 18)]);
    }

    /// A smaller move wins whatever its kind: a move of 1 to a middle beats
    /// a move of 2 against a face. Part 1 ends at 8, as above: -2. Part 2
    /// runs from -14 to 46, with its middle at 16: (32 - 30) / 2 = 1 (its
    /// others: 46 - 10 = 36, -14 - 20 = -34, -14 - 10 = -24, 46 - 20 = 26).
    #[test]
    fn the_smallest_move_wins_whatever_its_kind() {
        let others = [(part(1), wall(X, 0, 8)), (part(2), wall(X, -14, 46))];
        let snapped = snap_move(mover(X, 10, 20), &others, REACH, false);
        assert_eq!(snapped.by, Point3::from_nm(1, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Centre, 2, 16)]);
    }

    /// Two boxes of one kind at one distance: the lower number wins. One
    /// box ends at 8, 2 below the moving box's low face at 10 (-2), and one
    /// starts at 22, 2 above its high face at 20 (22 - 20 = 2; its others:
    /// 30 - 10 = 20, 22 - 10 = 12, 30 - 20 = 10, (52 - 30) / 2 = 11). The
    /// box moves towards whichever has the lower number, in whatever order
    /// they are listed.
    #[test]
    fn the_lowest_part_number_wins_a_tie_within_a_kind() {
        let below = wall(X, 0, 8);
        let above = wall(X, 22, 30);
        let moving = mover(X, 10, 20);

        let above_is_lower = [(part(7), below), (part(4), above)];
        let snapped = snap_move(moving, &above_is_lower, REACH, false);
        assert_eq!(snapped.by, Point3::from_nm(2, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Against, 4, 22)]);
        let listed_the_other_way = [above_is_lower[1], above_is_lower[0]];
        assert_eq!(
            snap_move(moving, &listed_the_other_way, REACH, false),
            snapped
        );

        let below_is_lower = [(part(4), below), (part(7), above)];
        let snapped = snap_move(moving, &below_is_lower, REACH, false);
        assert_eq!(snapped.by, Point3::from_nm(-2, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Against, 4, 8)]);
    }

    /// One box, one kind, one distance: two boxes of the same length, 10 to
    /// 20 and 12 to 22. Flush low is 2, flush high is 2 and the centre is
    /// (34 - 30) / 2 = 2; against gives 22 - 10 = 12 and 12 - 20 = -8. Flush
    /// wins over centre, and of the two flush candidates the one that names
    /// the moving box's low face: the plane is 12, not 22.
    #[test]
    fn the_low_face_is_named_when_both_faces_come_flush() {
        let snapped = snap_move(
            mover(X, 10, 20),
            &[(part(1), wall(X, 12, 22))],
            REACH,
            false,
        );
        assert_eq!(snapped.by, Point3::from_nm(2, 0, 0));
        assert_eq!(snapped.snaps, [snap(X, SnapKind::Flush, 1, 12)]);
    }

    /// The ground is the plane Z = 0, and takes the low Z face. A box from Z
    /// = 3 drops by 3, one from Z = -4 rises by 4, and one from Z = 6 is out
    /// of the reach of 5. Nothing has to be nearby, and without the ground
    /// nothing happens.
    #[test]
    fn a_part_snaps_down_onto_the_ground() {
        let on_ground = AxisSnap {
            axis: Z,
            kind: SnapKind::Against,
            target: SnapTarget::Ground,
            plane: Length::ZERO,
        };
        let drop = |low: i64, ground: bool| snap_move(mover(Z, low, low + 10), &[], REACH, ground);
        assert_eq!(
            drop(3, true),
            Snapped {
                by: Point3::from_nm(0, 0, -3),
                snaps: vec![on_ground],
            }
        );
        assert_eq!(
            drop(-4, true),
            Snapped {
                by: Point3::from_nm(0, 0, 4),
                snaps: vec![on_ground],
            }
        );
        assert_eq!(drop(6, true), nothing());
        assert_eq!(drop(3, false), nothing());
        // Standing on it already: a move of nothing, and the snap is named.
        assert_eq!(
            drop(0, true),
            Snapped {
                by: Point3::default(),
                snaps: vec![on_ground],
            }
        );
    }

    /// The ground is square to Z only. A box whose low X and Y faces are 3
    /// from zero, and whose low Z face is far from it, snaps nowhere.
    #[test]
    fn the_ground_takes_no_face_but_the_low_z_face() {
        let moving = box_nm([3, 3, 1000], [13, 13, 1010]);
        assert_eq!(snap_move(moving, &[], REACH, true), nothing());
        // Nor the high Z face: a box hanging just under the ground, its top
        // 3 below it, stays.
        let hanging = box_nm([0, 0, -1003], [10, 10, -3]);
        assert_eq!(snap_move(hanging, &[], REACH, true), nothing());
    }

    /// The ground loses a tie to any part. The moving box runs from Z = 2 to
    /// 12, so the ground is a move of -2. Part 1 runs from -91 to 109, with
    /// its middle at 9: the centre is (18 - 14) / 2 = 2 (its others:
    /// 109 - 2 = 107, -91 - 12 = -103, -91 - 2 = -93, 109 - 12 = 97). Two
    /// moves of 2: the part wins, although centre comes last among the
    /// kinds. Without the part, the ground has it.
    #[test]
    fn the_ground_loses_a_tie_to_a_part() {
        let moving = mover(Z, 2, 12);
        let others = [(part(1), wall(Z, -91, 109))];
        let snapped = snap_move(moving, &others, REACH, true);
        assert_eq!(snapped.by, Point3::from_nm(0, 0, 2));
        assert_eq!(snapped.snaps, [snap(Z, SnapKind::Centre, 1, 9)]);

        let alone = snap_move(moving, &[], REACH, true);
        assert_eq!(alone.by, Point3::from_nm(0, 0, -2));
        assert_eq!(alone.snaps[0].target, SnapTarget::Ground);
        // A nearer ground wins over a part further off: from Z = 1 the
        // ground is -1, and the part's centre is (18 - 12) / 2 = 3.
        let nearer = snap_move(mover(Z, 1, 11), &others, REACH, true);
        assert_eq!(nearer.by, Point3::from_nm(0, 0, -1));
        assert_eq!(nearer.snaps[0].target, SnapTarget::Ground);
    }

    /// With a reach of nothing only what already lines up is named, and
    /// nothing moves. With a reach below nothing, nothing is named at all.
    #[test]
    fn a_reach_of_nothing_names_only_what_already_lines_up() {
        let others = [(part(1), wall(X, 0, 100))];
        let touching = mover(X, 100, 150);
        assert_eq!(
            snap_move(touching, &others, Length::ZERO, false),
            Snapped {
                by: Point3::default(),
                snaps: vec![snap(X, SnapKind::Against, 1, 100)],
            }
        );
        let one_away = mover(X, 101, 151);
        assert_eq!(snap_move(one_away, &others, Length::ZERO, false), nothing());
        assert_eq!(snap_move(touching, &others, nm(-1), true), nothing());
        assert_eq!(snap_move(touching, &others, nm(i64::MIN), true), nothing());
    }

    /// Snapping a snapped box again can move it, when there are several
    /// boxes: the limit the module documentation states. The reach is 5.
    ///
    /// The moving box runs from (103, 100) to (153, 130) along X and Y.
    ///
    /// - Part 1 is diagonal to it: X from 0 to 100, which is 3 below the
    ///   moving box, and Y from 134 to 500, which is 4 above it.
    /// - Part 2 has its low Y face at 98, 2 below the moving box's, and runs
    ///   from 110 to 190 along X.
    /// - Part 3 has its low X face at 98, 5 below the moving box's, and runs
    ///   from 0 to 5000 along Y.
    ///
    /// First answer. Along X: part 1 is near (4 away across) and gives
    /// 100 - 103 = -3 against; part 3 gives 98 - 103 = -5 flush; part 2
    /// gives nothing nearer than 110 - 103 = 7. So -3. Along Y: part 1 gives
    /// 134 - 130 = 4 against; part 2 gives 98 - 100 = -2 flush. So -2.
    ///
    /// The box is now at (100, 98) to (150, 128). Part 1 is 134 - 128 = 6
    /// away across Y, out of reach, so along X it no longer counts. Part 3
    /// still does, and gives 98 - 100 = -2 flush: the box moves again.
    #[test]
    fn snapping_a_snapped_box_again_can_move_it_when_boxes_fall_out_of_reach() {
        let moving = spans(X, [103, 153], [100, 130], [1000, 1700]);
        let others = [
            (part(1), spans(X, [0, 100], [134, 500], [0, 9000])),
            (part(2), spans(X, [110, 190], [98, 600], [0, 9000])),
            (part(3), spans(X, [98, 300], [0, 5000], [0, 9000])),
        ];
        let first = snap_move(moving, &others, REACH, false);
        assert_eq!(
            first,
            Snapped {
                by: Point3::from_nm(-3, -2, 0),
                snaps: vec![
                    snap(X, SnapKind::Against, 1, 100),
                    snap(Y, SnapKind::Flush, 2, 98),
                ],
            }
        );
        let again = snap_move(moving.moved_by(first.by).unwrap(), &others, REACH, false);
        assert_eq!(
            again,
            Snapped {
                by: Point3::from_nm(-2, 0, 0),
                snaps: vec![
                    snap(X, SnapKind::Flush, 3, 98),
                    snap(Y, SnapKind::Flush, 2, 98),
                ],
            }
        );
    }

    /// The same with one box and the ground. The moving box runs from X =
    /// 102 and from Z = -3 to 7. The one part ends at X = 100, 2 away, and
    /// hangs from Z = 14 to 30: 14 - 7 = 7 above the moving box, out of the
    /// reach of 5, so along X it does not count.
    ///
    /// First answer: only Z snaps. The ground is a move of 3; the part gives
    /// 30 - -3 = 33, 14 - 7 = 7, 14 - -3 = 17, 30 - 7 = 23 and (44 - 4) / 2 =
    /// 20.
    ///
    /// The box now runs from Z = 0 to 10, and the part is 14 - 10 = 4 above
    /// it: within reach. Along X it counts now, and gives 100 - 102 = -2
    /// against. The box moves again. Along Z the ground, a move of nothing,
    /// still wins over the part's 4.
    #[test]
    fn snapping_a_snapped_box_again_can_move_it_when_the_ground_brings_a_box_within_reach() {
        let moving = box_nm([102, 1000, -3], [152, 1300, 7]);
        let others = [(part(1), box_nm([0, 0, 14], [100, 5000, 30]))];
        let on_ground = AxisSnap {
            axis: Z,
            kind: SnapKind::Against,
            target: SnapTarget::Ground,
            plane: Length::ZERO,
        };
        let first = snap_move(moving, &others, REACH, true);
        assert_eq!(
            first,
            Snapped {
                by: Point3::from_nm(0, 0, 3),
                snaps: vec![on_ground],
            }
        );
        let again = snap_move(moving.moved_by(first.by).unwrap(), &others, REACH, true);
        assert_eq!(
            again,
            Snapped {
                by: Point3::from_nm(-2, 0, 0),
                snaps: vec![snap(X, SnapKind::Against, 1, 100), on_ground],
            }
        );
    }

    /// Boxes at the ends of the 64 bits, and the longest reach there is:
    /// the differences do not fit in 64 bits, and nothing panics. A move
    /// that would be longer than any length is simply out of reach.
    #[test]
    fn the_largest_numbers_do_not_panic() {
        let (lowest, highest) = (i64::MIN, i64::MAX);
        let bottom = box_nm(
            [lowest, lowest, lowest],
            [lowest + 10, lowest + 10, lowest + 10],
        );
        let top = box_nm(
            [highest - 10, highest - 10, highest - 10],
            [highest, highest, highest],
        );
        let everything = box_nm([lowest, lowest, lowest], [highest, highest, highest]);
        for reach in [Length::ZERO, REACH, nm(highest), nm(lowest)] {
            for moving in [bottom, top, everything] {
                let others = [(part(1), bottom), (part(2), top), (part(3), everything)];
                let snapped = snap_move(moving, &others, reach, true);
                assert!(snapped.snaps.len() <= 3);
                for axis in Axis::ALL {
                    let _ = snap_face(axis, nm(lowest), moving, &others, reach);
                    let _ = snap_face(axis, nm(highest), moving, &others, reach);
                }
            }
        }
        // The low Z face at the lowest number is 2^63 below the ground: one
        // more than the longest reach.
        assert_eq!(snap_move(bottom, &[], nm(highest), true), nothing());
    }

    /// The length handle on the top end of a part that runs from Z = 0 to
    /// 600. The pointer has the face at 600.
    ///
    /// - Part 1 hangs above, from 603: its low face looks down at ours, 3
    ///   away. Against, at 603. (Its high face, at 650, is 50 away.)
    /// - With part 2 beside it, ending at 598, 2 away: our face comes level
    ///   with its high face. Flush, at 598, and nearer than part 1.
    #[test]
    fn a_dragged_high_face_meets_a_low_face_and_comes_flush_with_a_high_one() {
        let dragged = mover(Z, 0, 600);
        let above = (part(1), wall(Z, 603, 650));
        let beside = (part(2), wall(Z, 100, 598));
        assert_eq!(
            snap_face(Z, nm(600), dragged, &[above], REACH),
            Some((nm(603), snap(Z, SnapKind::Against, 1, 603)))
        );
        assert_eq!(
            snap_face(Z, nm(600), dragged, &[above, beside], REACH),
            Some((nm(598), snap(Z, SnapKind::Flush, 2, 598)))
        );
    }

    /// The handle on the bottom end of the same part: the pointer has the
    /// face at 0, which is below the middle of the part, so it is the low
    /// face. A part below that ends at -2 looks up at it: against, at -2. A
    /// part beside that starts at 3 has its low face level with ours: flush,
    /// at 3.
    #[test]
    fn a_dragged_low_face_meets_a_high_face_and_comes_flush_with_a_low_one() {
        let dragged = mover(Z, 0, 600);
        let below = (part(1), wall(Z, -50, -2));
        let beside = (part(2), wall(Z, 3, 900));
        assert_eq!(
            snap_face(Z, nm(0), dragged, &[below], REACH),
            Some((nm(-2), snap(Z, SnapKind::Against, 1, -2)))
        );
        assert_eq!(
            snap_face(Z, nm(0), dragged, &[beside], REACH),
            Some((nm(3), snap(Z, SnapKind::Flush, 2, 3)))
        );
    }

    /// The same along X and Y, and with the part's box given as it is with
    /// the face where the pointer has it. A part from 0 to 600 whose high
    /// face is dragged down to 203: its box is then 0 to 203. A box that
    /// ends at 200 is 3 away: flush, at 200.
    #[test]
    fn a_dragged_face_snaps_along_any_axis() {
        for axis in Axis::ALL {
            let dragged = mover(axis, 0, 203);
            let beside = (part(1), wall(axis, -80, 200));
            assert_eq!(
                snap_face(axis, nm(203), dragged, &[beside], REACH),
                Some((nm(200), snap(axis, SnapKind::Flush, 1, 200))),
                "{axis:?}"
            );
        }
    }

    /// A dragged face snaps to nothing more than the reach away, and to no
    /// box that is far off across. The face is at 600 and the box starts at
    /// 605 (5 away, within reach) or at 606 (6 away, out of it).
    #[test]
    fn a_dragged_face_snaps_only_within_reach() {
        let dragged = mover(Z, 0, 600);
        let at = |low: i64| snap_face(Z, nm(600), dragged, &[(part(1), wall(Z, low, 900))], REACH);
        assert_eq!(at(605), Some((nm(605), snap(Z, SnapKind::Against, 1, 605))));
        assert_eq!(at(606), None);
        assert_eq!(snap_face(Z, nm(600), dragged, &[], REACH), None);

        // The dragged part spans 1000 to 1300 along X. A box that starts at
        // X = 1306 is 6 away across, and is not snapped to although its low
        // Z face is 3 away. One that starts at X = 1305 is.
        let across = |x: i64| {
            let other = spans(Z, [603, 650], [x, x + 100], [0, 9000]);
            snap_face(Z, nm(600), dragged, &[(part(1), other)], REACH)
        };
        assert_eq!(across(1306), None);
        assert_eq!(
            across(1305),
            Some((nm(603), snap(Z, SnapKind::Against, 1, 603)))
        );

        // A reach below nothing snaps nothing, and a reach of nothing names
        // a face that is already there.
        let touching = [(part(1), wall(Z, 600, 900))];
        assert_eq!(snap_face(Z, nm(600), dragged, &touching, nm(-1)), None);
        assert_eq!(
            snap_face(Z, nm(600), dragged, &touching, Length::ZERO),
            Some((nm(600), snap(Z, SnapKind::Against, 1, 600)))
        );
    }

    /// Ties for a dragged face: against before flush, then the lowest part
    /// number. The face is at 600. Part 8 starts at 603 (against, 3 above)
    /// and part 2 ends at 597 (flush, 3 below): against wins. Two boxes that
    /// both start at 603: the lower number is named.
    #[test]
    fn a_dragged_face_breaks_ties_the_same_way() {
        let dragged = mover(Z, 0, 600);
        let above = wall(Z, 603, 650);
        let level = wall(Z, 100, 597);
        assert_eq!(
            snap_face(
                Z,
                nm(600),
                dragged,
                &[(part(2), level), (part(8), above)],
                REACH
            ),
            Some((nm(603), snap(Z, SnapKind::Against, 8, 603)))
        );
        assert_eq!(
            snap_face(
                Z,
                nm(600),
                dragged,
                &[(part(8), above), (part(3), above)],
                REACH
            ),
            Some((nm(603), snap(Z, SnapKind::Against, 3, 603)))
        );
    }
}

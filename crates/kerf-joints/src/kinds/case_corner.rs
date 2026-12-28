// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The corner of a case, which the box joint and the dovetail share: two
//! boards whose ends interlock across their thicknesses, as at the corner
//! of a box or a drawer.
//!
//! The board that meets (the first part) stands with its end on the inner
//! face of the other, and its outer face is level with the other's end:
//! the corner the detection calls a corner. In the first part's frame its
//! end looks along `n`; the other's end looks along `towards`, the first
//! part's thickness axis; the third axis, `t`, runs along the joint, across
//! both boards' widths. Seen along `t`, the two boards would overlap in a
//! square, the first part's thickness by the other's: the first grows past
//! its end across that square, by the other's thickness, and the two share
//! it out between them in pieces side by side along `t`, fingers or tails
//! and pins (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! # What it needs
//!
//! - A corner of two ends, as for the miter. A butt away from the end is
//!   refused with how far off the end it stands.
//! - The boards meet across their thicknesses, as in a box. Two boards
//!   meeting across their widths, a frame laid flat, are refused: the
//!   fingers would run through the boards' widths.
//! - The boards overlap along the joint. The joint runs where they do, and
//!   the rest of the wider board is left whole: a drawer's back is
//!   narrower than its sides, to stand above the bottom, and a lipped front
//!   is taller than them. Boards that do not overlap at all are refused.
//! - The other board reaches past the inside corner, so that the square
//!   is all within it and something of the board is left beyond it: one
//!   only as long as the first board is thick would be cut into loose
//!   pieces.

use kerf_core::{Axis, Direction, Face, Length, Meeting, Point3};
use kerf_geom::Extent;

use crate::boxes::{beyond, face};
use crate::{Says, Site, says};

/// A case corner laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Corner {
    /// The way the first part's end looks.
    pub n: Direction,
    /// The way the other part's end looks: across the first part's
    /// thickness, from its inner face to its outer.
    pub towards: Direction,
    /// The axis along the joint.
    pub t: Axis,
    /// The first part's inner face and its outer face, along `towards`.
    pub inner: Length,
    pub outer: Length,
    /// The first part's end, the other part's inner face, along `n`.
    pub shoulder: Length,
    /// The other part's outer face, along `n`.
    pub far: Length,
    /// Where the joint starts and ends along `t`: where the two boards'
    /// widths overlap.
    pub from: Length,
    pub to: Length,
}

impl Corner {
    /// How long the joint is along `t`: the boards' width.
    pub(crate) const fn width(&self) -> Length {
        Length::from_nm(self.to.nm() - self.from.nm())
    }

    /// How thick the other board is: how far the first grows.
    pub(crate) const fn depth(&self) -> Length {
        Length::from_nm((self.far.nm() - self.shoulder.nm()).abs())
    }

    /// How thick the first board is.
    pub(crate) const fn thickness(&self) -> Length {
        Length::from_nm((self.outer.nm() - self.inner.nm()).abs())
    }

    /// The point `by` past the first part's end along `n`, `across` along
    /// `t` and `up` along `towards`'s axis, as given.
    pub(crate) fn point(&self, by: i64, across: Length, up: Length) -> Point3 {
        let along_n = if self.n.positive {
            self.shoulder.nm() + by
        } else {
            self.shoulder.nm() - by
        };
        Point3::default()
            .with(self.n.axis, Length::from_nm(along_n))
            .with(self.t, across)
            .with(self.towards.axis, up)
    }

    /// The box from the first part's end to `by` past it along `n`, from
    /// `low` to `high` along `t`, and across the first part's thickness.
    pub(crate) fn slab(&self, by: Length, low: Length, high: Length) -> Extent {
        let (one, other) = (
            self.point(0, low, self.inner),
            self.point(by.nm(), high, self.outer),
        );
        let mut found = Extent { min: one, max: one };
        for axis in Axis::ALL {
            let (a, b) = (one.along(axis), other.along(axis));
            found.min = found.min.with(axis, a.min(b));
            found.max = found.max.with(axis, a.max(b));
        }
        found
    }

    /// The face the first part grows past.
    pub(crate) const fn end(&self) -> Face {
        Face::looking(self.n)
    }
}

/// How the parts of `site` make a case corner for a joint called `word`
/// ("box joint") whose ends are cut into `pieces` ("fingers"), or why they
/// do not.
pub(crate) fn corner(site: &Site, (word, pieces): (&str, &str)) -> Result<Corner, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let joins = format!("A {word} joins the ends of two boards at the corner of a box.");
    let (meets, end) = match site.meeting {
        Meeting::Corner { meets, end, .. } => (meets, Some(end)),
        Meeting::Butt { meets, .. } => (meets, None),
        Meeting::Splice { .. } => {
            return Err(says![one, " and ", other, " meet end to end. ", joins]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![one, " and ", other, " lie side by side. ", joins]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " pass through each other. ",
                joins,
                " Move them apart so that they touch."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            one,
            " meets ",
            other,
            " with its side, not its end. ",
            joins
        ]);
    }
    let (mine, theirs) = (site.own_box(0), site.box_in(1, 0));
    let Some(end) = end else {
        let nearest = [Face::Top, Face::Bottom]
            .into_iter()
            .map(|end| site.face_in(1, end, 0))
            .filter(|towards| towards.axis != Axis::Z)
            .map(|towards| beyond(face(theirs, towards), face(mine, towards), towards))
            .min_by_key(|off| off.nm().unsigned_abs());
        let needs = format!(" A {word} needs a corner.");
        return Err(match nearest {
            Some(off) if off.is_positive() => says![
                one,
                " does not end level with the end of ",
                other,
                ": it stops ",
                off,
                " short of it.",
                needs
            ],
            Some(off) if off < Length::ZERO => says![
                one,
                " does not end level with the end of ",
                other,
                ": it stands ",
                Length::from_nm(-off.nm()),
                " past it.",
                needs
            ],
            _ => says![
                one,
                " meets ",
                other,
                " away from its end. A ",
                word.to_owned(),
                " needs both boards to end at the corner: make the end of ",
                other,
                " level with the outer face of ",
                one,
                "."
            ],
        });
    };
    let n = meets.face.outward();
    let towards = site.face_in(1, end, 0);
    // Across the thicknesses: the other's end looks across the first
    // part's thickness, and the other's thickness runs along `n`.
    let other_thickness = site.direction_in(1, Direction::plus(Axis::Y), 0).axis;
    if towards.axis != Axis::Y || other_thickness != n.axis {
        return Err(says![
            one,
            " and ",
            other,
            " meet across their widths, as in a frame laid flat. A ",
            word.to_owned(),
            format!(
                "'s {pieces} run through the boards' thickness, as at the corner of a box: \
                 stand both on edge, or choose a miter or a half lap."
            )
        ]);
    }
    let t = Axis::X;
    // The joint runs where the two widths overlap; the rest of the wider
    // board is left whole.
    let from = mine.min.along(t).max(theirs.min.along(t));
    let to = mine.max.along(t).min(theirs.max.along(t));
    if to <= from {
        return Err(says![
            one,
            " and ",
            other,
            " do not overlap along the corner: one stands past the other's edge. A ",
            word.to_owned(),
            " needs the two boards side by side along it, for at least some of their widths."
        ]);
    }
    let inside = towards.reversed();
    let short = beyond(face(mine, inside), face(theirs, inside), inside);
    if short.is_positive() {
        return Err(says![
            other,
            " is ",
            short,
            " shorter than ",
            one,
            " is thick, so it does not reach the inside corner. Make ",
            other,
            " longer."
        ]);
    }
    if short == Length::ZERO {
        return Err(says![
            other,
            " is only as long as ",
            one,
            " is thick, so the joint would cut it into loose pieces. Make ",
            other,
            " longer."
        ]);
    }
    Ok(Corner {
        n,
        towards,
        t,
        inner: face(mine, inside),
        outer: face(mine, towards),
        shoulder: face(mine, n),
        far: face(theirs, n),
        from,
        to,
    })
}

/// The widths of `count` pieces sharing `total` as evenly as whole
/// nanometres allow, the same read from either end: each is `total`
/// divided by `count`, rounded down, and the nanometres left over go one
/// each to pairs of pieces at the same place from either end, from the
/// middle out, and one to the middle piece where an odd number is left.
/// `None` where an odd number is left over and `count` is even, so that
/// no piece is in the middle.
pub(crate) fn even_shares(total: i64, count: usize) -> Option<Vec<i64>> {
    let pieces = i64::try_from(count).ok().filter(|count| *count > 0)?;
    let (base, mut left) = (total.div_euclid(pieces), total.rem_euclid(pieces));
    let mut found = vec![base; count];
    if left % 2 == 1 {
        if count.is_multiple_of(2) {
            return None;
        }
        found[count / 2] += 1;
        left -= 1;
    }
    // Pairs from the middle out.
    let mut pair = 0;
    while left > 0 {
        let low = count / 2 - 1 - pair;
        let high = count - 1 - low;
        found[low] += 1;
        found[high] += 1;
        left -= 2;
        pair += 1;
    }
    Some(found)
}

/// A box corner for a kind's cases: a side standing on its edge along the
/// world's Y, its box from the origin with its thickness along X, and a
/// front on its edge along +X with its bottom end on the side's inner face
/// and its back face level with the side's far end. Both stand as tall as
/// their stock is wide. The front is part 1 and meets; the side is part 2.
pub(crate) fn boxed(
    kind: &dyn crate::JointKind,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{self, inches_64, lying, part_at, plus};
    let [front, side] = stocks;
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Front",
            front,
            inches_64(lengths[0]),
            along_x,
            Point3::new(
                side.thickness.starting(),
                Length::from_nm(inches_64(lengths[1]).nm() - front.thickness.starting().nm()),
                Length::ZERO,
            ),
        ),
        part_at(
            2,
            "Side",
            side,
            inches_64(lengths[1]),
            along_y,
            Point3::default(),
        ),
    ];
    let stock = if front.id == side.id {
        vec![front.clone()]
    } else {
        vec![front.clone(), side.clone()]
    };
    made_up::joined(kind, stock, parts, settings)
}

/// One board of a made-up box corner: its name, its stock, its length and
/// the height of its lower edge, in 1/64 in.
pub(crate) struct Board<'a> {
    pub name: &'a str,
    pub stock: &'a kerf_core::Stock,
    pub length: i64,
    pub lift: i64,
}

impl<'a> Board<'a> {
    /// A board standing on the ground.
    pub(crate) const fn new(name: &'a str, stock: &'a kerf_core::Stock, length: i64) -> Self {
        Self {
            name,
            stock,
            length,
            lift: 0,
        }
    }

    /// The board with its lower edge `lift` above the ground.
    pub(crate) const fn lifted(self, lift: i64) -> Self {
        Self { lift, ..self }
    }
}

/// A box corner for a kind's cases, turned so that the view's camera,
/// which stands at the world's +X and +Y and above, sees it from outside:
/// the board that meets, part 1, on its edge along X from the origin, its
/// thickness along Y with its outer face at the far end of the other; the
/// board it meets, part 2, on its edge along Y from the origin, its
/// thickness along X from the first's end. Both stand as tall as their
/// stock is wide, from their lifts. The camera sees the first's outer face
/// and the second's end, side by side, and the second's outer face.
pub(crate) fn turned(
    kind: &dyn crate::JointKind,
    [meets, met]: [Board; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{self, inches_64, lying, part_at, plus};
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            meets.name,
            meets.stock,
            inches_64(meets.length),
            along_x,
            Point3::new(
                Length::ZERO,
                Length::from_nm(inches_64(met.length).nm() - meets.stock.thickness.starting().nm()),
                inches_64(meets.lift),
            ),
        ),
        part_at(
            2,
            met.name,
            met.stock,
            inches_64(met.length),
            along_y,
            Point3::new(inches_64(meets.length), Length::ZERO, inches_64(met.lift)),
        ),
    ];
    let stock = if meets.stock.id == met.stock.id {
        vec![meets.stock.clone()]
    } else {
        vec![meets.stock.clone(), met.stock.clone()]
    };
    made_up::joined(kind, stock, parts, settings)
}

/// `document` with its one made-up wood of `kind`: a softwood or a panel
/// in place of the hardwood it is made of.
pub(crate) fn of_wood(
    document: Result<kerf_core::Document, String>,
    kind: kerf_core::SpeciesKind,
) -> Result<kerf_core::Document, String> {
    let mut contents = document?.contents().clone();
    for species in &mut contents.species {
        species.kind = kind;
    }
    kerf_core::Document::new(contents).map_err(|error| error.to_string())
}

/// A frame laid flat for a kind's refusals: a stile 24 in long along the
/// world's Y with its box from the origin, and a rail 18 in long along +X,
/// its end on the stile's edge and its far side level with the stile's
/// top end, both lying on a broad face. Part 1 is the rail.
pub(crate) fn flat(
    kind: &dyn crate::JointKind,
    board: &kerf_core::Stock,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{self, inches_64, lying, part_at, plus};
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let width = board.width.starting();
    let parts = vec![
        part_at(
            1,
            "Rail",
            board,
            inches_64(1152),
            along_x,
            Point3::new(
                width,
                Length::from_nm(inches_64(1536).nm() - width.nm()),
                Length::ZERO,
            ),
        ),
        part_at(
            2,
            "Stile",
            board,
            inches_64(1536),
            along_y,
            Point3::default(),
        ),
    ];
    made_up::joined(kind, vec![board.clone()], parts, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 shared by 3 is 3 each and 1 left, to the middle: 3, 4, 3. 11 by
    /// 3 is 3 each and 2 left, to the pair beside the middle, which of three
    /// pieces are the two ends: 4, 3, 4. 13 by 5 is 2 each and 3
    /// left: 1 to the middle and a pair beside it, 2, 3, 3, 3, 2. 9 by 4
    /// leaves 1 with no middle piece.
    #[test]
    fn shares_are_even_and_read_the_same_from_either_end() {
        assert_eq!(even_shares(10, 3), Some(vec![3, 4, 3]));
        assert_eq!(even_shares(11, 3), Some(vec![4, 3, 4]));
        assert_eq!(even_shares(13, 5), Some(vec![2, 3, 3, 3, 2]));
        assert_eq!(even_shares(10, 4), Some(vec![2, 3, 3, 2]));
        assert_eq!(even_shares(9, 4), None);
        assert_eq!(even_shares(12, 4), Some(vec![3, 3, 3, 3]));
        assert_eq!(even_shares(5, 0), None);
    }
}

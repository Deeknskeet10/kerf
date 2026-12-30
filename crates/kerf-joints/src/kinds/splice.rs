// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the splices share: two timbers of one section end to end, and the
//! sums that cut a shape drawn on the side of the joint into both.
//!
//! # The two timbers
//!
//! A splice joins two parts that meet end to end (`Meeting::Splice`),
//! their grain in one line and every side of one level with the side of
//! the other. Anything else is refused in the words of the kind that asks.
//!
//! # Both timbers grow
//!
//! The stored ends meet at the joint line. A splice whose two halves each
//! reach past that line, a scarf, a finger splice, a lapped splice, grows
//! each timber past its stored end by its own share of the joint
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`): the wood each keeps
//! there stands inside the other's stored box, and the same space is cut
//! out of the other. So the two stored lengths together are the length of
//! the spliced timber, and each is cut longer by its share.
//!
//! # A shape on the side
//!
//! Each splice here is drawn on one plane, the plane of the timbers' length
//! and one axis across them (the *cut axis*), and pushed square across the
//! other (`docs/adr/0022-round-and-slanted-cuts.md`: nothing slants two
//! ways). A point on that plane is given as how far it lies along the
//! first part's length past its stored end (`by`, below nothing inside the
//! first part) and how far up the cut axis (`up`, from the face the cut
//! axis starts at). Every corner is on the nanometre grid.
//!
//! A cut along a slope is made as a parallelogram on the slope's line,
//! carried far enough past both of its ends by whole steps of the slope
//! that its corners stay on the grid, cut down to a box that reaches past
//! every face the cut opens through ([`crate::REACH`]). So a sloped face is
//! one plane through two corners that both timbers share exactly, and no
//! face of a cut lies in a face of the stock.

use kerf_core::{Axis, Direction, Length, Meeting, Point3};
use kerf_geom::{Extent, Prism, Solid};

use crate::boxes::{REACH, face, reach_out, solid, step, with_face};
use crate::made_up::{self, inches_64, lying, part_at, plus};
use crate::{Says, Site, says};

/// Two timbers end to end, laid out in the first one's frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ends {
    /// The first part's stored box.
    pub one: Extent,
    /// The second part's stored box, in the first part's frame.
    pub other: Extent,
    /// The way the first part's end at the joint looks.
    pub n: Direction,
}

impl Ends {
    /// Where the joint line is along the first part's length.
    pub(crate) const fn line(&self) -> Length {
        face(self.one, self.n)
    }

    /// How long each part is, the first then the second.
    pub(crate) fn lengths(&self) -> [Length; 2] {
        [
            crate::boxes::size(self.one, self.n.axis),
            crate::boxes::size(self.other, self.n.axis),
        ]
    }

    /// The box across the whole section from `from` to `to` past the
    /// joint line, `from` below `to`.
    pub(crate) fn span(&self, from: Length, to: Length) -> Extent {
        let line = self.line();
        let (a, b) = (step(line, from, self.n), step(line, to, self.n));
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        let found = with_face(self.one, Direction::minus(self.n.axis), low);
        with_face(found, Direction::plus(self.n.axis), high)
    }
}

/// The two parts of `site`, end to end with every side level, or why
/// `kind_says` cannot join them: `joins` is the sentence that says what
/// the kind joins, "A scarf joins two timbers of one size end to end."
pub(crate) fn ends(site: &Site, joins: &str) -> Result<Ends, Says> {
    let (one_id, other_id) = (site.parts[0].part, site.parts[1].part);
    let Meeting::Splice { one: member, .. } = site.meeting else {
        let how = match site.meeting {
            Meeting::EdgeToEdge { .. } => " lie side by side. ",
            Meeting::Cross { .. } => " pass through each other. ",
            _ => " meet end to side, not end to end. ",
        };
        return Err(says![one_id, " and ", other_id, how, joins.to_owned()]);
    };
    let one = site.own_box(0);
    let other = site.box_in(1, 0);
    let n = member.face.outward();
    for axis in Axis::ALL.into_iter().filter(|axis| *axis != n.axis) {
        for outward in [Direction::plus(axis), Direction::minus(axis)] {
            let off = face(other, outward).nm() - face(one, outward).nm();
            if off != 0 {
                return Err(says![
                    one_id,
                    " and ",
                    other_id,
                    " are not the same size across, lined up: their sides are ",
                    Length::from_nm(off.abs()),
                    " apart. ",
                    joins.to_owned()
                ]);
            }
        }
    }
    Ok(Ends { one, other, n })
}

/// A plane of a splice's shape: the first part's length and the cut axis
/// `c` across it, pushed along the third axis `w`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plane {
    /// The first part's end at the joint, and where the joint line is.
    pub n: Direction,
    /// Where the joint line is along `n`.
    pub line: Length,
    /// The cut axis, and the face it is measured up from: `up` looks from
    /// that face towards the other.
    pub up: Direction,
    /// Where the face `up` starts at lies along the cut axis.
    pub base: Length,
    /// The axis the shape is pushed along.
    pub w: Axis,
}

impl Plane {
    /// The plane of `ends` with the cut axis `up`, measured from the face
    /// of the first part that looks the other way.
    pub(crate) fn of(ends: &Ends, up: Direction) -> Self {
        let w = Axis::ALL
            .into_iter()
            .find(|axis| *axis != ends.n.axis && *axis != up.axis)
            .unwrap_or(Axis::X);
        Self {
            n: ends.n,
            line: ends.line(),
            up,
            base: face(ends.one, up.reversed()),
            w,
        }
    }

    /// The point `by` past the joint line and `up` up the cut axis, in
    /// the order a prism along `w` takes its outline.
    pub(crate) fn corner(&self, (by, up): (i64, i64)) -> [Length; 2] {
        let point = Point3::default()
            .with(self.n.axis, step(self.line, Length::from_nm(by), self.n))
            .with(self.up.axis, step(self.base, Length::from_nm(up), self.up));
        [
            point.along(self.w.next()),
            point.along(self.w.next().next()),
        ]
    }

    /// The outline of `corners`, with any corner that repeats the one
    /// before it left out, pushed along `w` from `from` to `to`.
    pub(crate) fn prism(
        &self,
        corners: &[(i64, i64)],
        from: Length,
        to: Length,
    ) -> Result<Solid, Says> {
        let mut outline: Vec<[Length; 2]> = Vec::new();
        for corner in corners {
            let at = self.corner(*corner);
            if outline.last() != Some(&at) && outline.first() != Some(&at) {
                outline.push(at);
            }
        }
        Prism::new(self.w, outline, from, to)
            .map(Solid::from)
            .map_err(|_| fault())
    }

    /// The prism of `corners` across the whole of `section`'s width along
    /// `w`, exactly.
    pub(crate) fn across(&self, corners: &[(i64, i64)], section: Extent) -> Result<Solid, Says> {
        self.prism(
            corners,
            section.min.along(self.w),
            section.max.along(self.w),
        )
    }

    /// A parallelogram on one side of the line through `from` and `to`
    /// that covers all of `bounds` there: on the side `up` looks to where
    /// `above`, the other where not. The line is carried past both of its
    /// points by whole steps from one to the other, far enough to cross the
    /// bounds, so that the corners stay on the grid; `bounds` are those of
    /// the cut, already reached out past every face it opens through. The
    /// line must not run along `up`.
    pub(crate) fn half(
        &self,
        from: (i64, i64),
        to: (i64, i64),
        above: bool,
        bounds: Extent,
    ) -> Result<Solid, Says> {
        let step_by = to.0 - from.0;
        if step_by == 0 {
            return Err(fault());
        }
        let reach = REACH.nm();
        let bounds_long = crate::boxes::size(bounds, self.n.axis).nm()
            + crate::boxes::size(bounds, self.up.axis).nm();
        let steps = (bounds_long + 2 * reach) / step_by.abs() + 2;
        let far_from = (from.0 - steps * step_by, from.1 - steps * (to.1 - from.1));
        let far_to = (to.0 + steps * step_by, to.1 + steps * (to.1 - from.1));
        let rise = (far_from.1 - far_to.1).abs() + bounds_long + 4 * reach;
        let lift = if above { rise } else { -rise };
        let (w0, w1) = (
            Length::from_nm(bounds.min.along(self.w).nm() - 2 * reach),
            Length::from_nm(bounds.max.along(self.w).nm() + 2 * reach),
        );
        self.prism(
            &[
                far_from,
                far_to,
                (far_to.0, far_to.1 + lift),
                (far_from.0, far_from.1 + lift),
            ],
            w0,
            w1,
        )
    }

    /// Where `bounds` lie on the plane: from and to along the length past
    /// the joint line, then up the cut axis.
    pub(crate) fn span_of(&self, bounds: Extent) -> [(i64, i64); 2] {
        let along = |at: Length, from: Length, way: Direction| {
            if way.positive {
                at.nm() - from.nm()
            } else {
                from.nm() - at.nm()
            }
        };
        let measure = |axis: Axis, from: Length, way: Direction| {
            let (a, b) = (
                along(bounds.min.along(axis), from, way),
                along(bounds.max.along(axis), from, way),
            );
            (a.min(b), a.max(b))
        };
        [
            measure(self.n.axis, self.line, self.n),
            measure(self.up.axis, self.base, self.up),
        ]
    }

    /// Everything within `bounds` on the side of the line through `from`
    /// and `to` that `inside` lies on, the line steep or shallow. The line
    /// is carried past both points by whole steps from one to the other
    /// along the way it mostly runs, far enough to cross the bounds, and
    /// the parallelogram on it is pushed across that way: every corner is
    /// on the grid, and none lies further out than the bounds' own size.
    /// `inside` must not lie on the line.
    pub(crate) fn cover(
        &self,
        from: (i64, i64),
        to: (i64, i64),
        inside: (i64, i64),
        bounds: Extent,
    ) -> Result<Solid, Says> {
        let reach = 4 * REACH.nm();
        let spans = self.span_of(bounds);
        let d = [to.0 - from.0, to.1 - from.1];
        let start = [from.0, from.1];
        let major = usize::from(d[0].abs() < d[1].abs());
        let minor = 1 - major;
        if d[major] == 0 {
            return Err(fault());
        }
        let (lo, hi) = spans[major];
        let k = ((lo - start[major]).abs() + (hi - start[major]).abs() + 2 * reach)
            / d[major].abs()
            + 2;
        let point = |at: [i64; 2], by: i64| [at[0] + by * d[0], at[1] + by * d[1]];
        let far_from = point(start, -k);
        let far_to = point([to.0, to.1], k);
        let (mlo, mhi) = spans[minor];
        let off = [far_from[minor], far_to[minor]]
            .into_iter()
            .flat_map(|at| [(at - mlo).abs(), (at - mhi).abs()])
            .max()
            .unwrap_or(0)
            + 2 * reach;
        let numerator = i128::from(inside.1 - from.1) * i128::from(d[0])
            - i128::from(inside.0 - from.0) * i128::from(d[1]);
        // The sign of how far `inside` lies off the line along the minor
        // way, measured at its place along the major way.
        let across = if major == 0 {
            numerator.signum() * i128::from(d[0].signum())
        } else {
            -numerator.signum() * i128::from(d[1].signum())
        };
        if across == 0 {
            return Err(fault());
        }
        let push = |at: [i64; 2]| {
            let mut moved = at;
            moved[minor] += if across > 0 { off } else { -off };
            (moved[0], moved[1])
        };
        let side = self.prism(
            &[
                (far_from[0], far_from[1]),
                (far_to[0], far_to[1]),
                push(far_to),
                push(far_from),
            ],
            Length::from_nm(bounds.min.along(self.w).nm() - reach),
            Length::from_nm(bounds.max.along(self.w).nm() + reach),
        )?;
        Ok(Solid::Intersection(vec![
            side,
            solid(bounds).map_err(|_| fault())?,
        ]))
    }

    /// [`Plane::half`] cut down to `bounds`.
    pub(crate) fn beside(
        &self,
        from: (i64, i64),
        to: (i64, i64),
        above: bool,
        bounds: Extent,
    ) -> Result<Solid, Says> {
        Ok(Solid::Intersection(vec![
            self.half(from, to, above, bounds)?,
            solid(bounds).map_err(|_| fault())?,
        ]))
    }
}

/// `cut`, a box of the part whose box is `part`, reached out past every
/// face of `part` it lies in.
pub(crate) fn bounds(cut: Extent, part: Extent) -> Extent {
    reach_out(cut, part)
}

/// Why a splice could not be built after its check found nothing wrong.
pub(crate) fn fault() -> Says {
    says!["Kerf could not build the shape of the splice. Please report it."]
}

/// Two timbers end to end along the world's X, the first `lengths[0]`
/// sixty-fourths long from the origin and the second from where it ends,
/// named Left and Right: on edge, their width up the world's Z, or lying
/// flat with their thickness up. The stock is `stock` for both.
pub(crate) fn end_to_end(
    kind: &dyn crate::JointKind,
    stock: &kerf_core::Stock,
    lengths: [i64; 2],
    on_edge: bool,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    end_to_end_of(kind, [stock, stock], lengths, on_edge, settings)
}

/// [`end_to_end`] with a stock for each.
pub(crate) fn end_to_end_of(
    kind: &dyn crate::JointKind,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    on_edge: bool,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let width = if on_edge {
        plus(Axis::Z)
    } else {
        plus(Axis::Y)
    };
    let along_x = lying(width, plus(Axis::X)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Left",
            stocks[0],
            inches_64(lengths[0]),
            along_x,
            Point3::default(),
        ),
        part_at(
            2,
            "Right",
            stocks[1],
            inches_64(lengths[1]),
            along_x,
            Point3::new(inches_64(lengths[0]), Length::ZERO, Length::ZERO),
        ),
    ];
    let stock = if stocks[0].id == stocks[1].id {
        vec![stocks[0].clone()]
    } else {
        vec![stocks[0].clone(), stocks[1].clone()]
    };
    made_up::joined(kind, stock, parts, settings)
}

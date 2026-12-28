// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two parts that meet face to face, for the joints that bring their own
//! pieces: the dowel, the biscuit, the pocket screw and the loose tenon.
//!
//! The part that meets (the first) stands with an end or an edge on a
//! face of the other, or the two lie edge to edge. Nothing grows: each
//! part has holes, slots or pockets cut into it from the faces that meet,
//! and the pieces the joint brings sit in them
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`).
//!
//! # How it is laid out
//!
//! In the first part's frame its face at the joint looks along `n`; the
//! joint's plane is that face. Across the joint run two axes:
//!
//! - `u`, across the first part's thickness at the joint, along which its
//!   two broad faces look: its own Y for an end or for an edge along X,
//!   its own X for an edge along Y (which only a square part meets with,
//!   since an edge along Y of a board is a broad face);
//! - `t`, along the joint: its own X for an end, its own Z for an edge.
//!
//! The pieces stand in a row along `t`, within the rectangle the two faces
//! share, and are centred across `u` on it unless a kind sets them
//! elsewhere. Across `u` the odd half nanometre of a size goes to the
//! high side, which a mirror carries to the high side of the copy
//! (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! # A row along a part's grain, in a mirror
//!
//! A row is spread evenly: the first and the last piece the same way in
//! from the two ends of the joint, and the rest evenly between, as whole
//! nanometres allow the same read from either end. An odd count of pieces
//! over a length that is an odd number of nanometres cannot be: one
//! nanometre is left over, and it goes to one end. Along the first part's
//! X or Y it goes to the high end, which is the image of itself in a
//! mirrored copy. Along its own Z, which a mirror turns over, only a name
//! says which end is which, so it is a setting ([`TIE`]) that
//! [`mirrored`] turns over: the copy puts it at the image of the end the
//! original did. The setting is shown only where it changes anything.
//!
//! # Wood that moves, held by glue and fasteners
//!
//! Solid wood swells and shrinks across its grain and hardly at all along
//! it. A rail fastened across the grain of a wide solid board's face, a
//! batten under a top or an apron screwed to a solid top, holds the board
//! at a size it will not keep: "fastening a batten board going cross grain
//! will only help to destroy the integrity of your joinery after a period
//! of time. In other words, they will not prevent the wood from
//! separating, they will cause it." (Tim Inman, in "How Should I Reinforce
//! a Long Table Top Panel?", Rockler, read for Kerf on 28 December 2026 at
//! <https://www.rockler.com/learn/reinforce-long-table-top-panel>). That
//! page gives no width. WOODWEB's furniture makers, asked how wide a glued
//! tenon may be across the grain of the part it is glued into, answer "3"
//! should be safe, 4" is the most we ever do, and that would only be
//! joining two very thick pieces." and "Three to four inches seems to be
//! the accepted limit." ("Width Limit of a Glued Tenon", WOODWEB, 12 March
//! 2006, read for Kerf on 28 December 2026 at
//! <https://woodweb.com/knowledge_base/Width_Limit_of_a_Glued_Tenon.html>).
//!
//! So [`across_grain`]: where the part met on its face is solid wood whose
//! grain runs across the joint, so that it moves along the joint, and the
//! part that meets does not (its grain runs along the joint, or it is a
//! panel), a joint longer than 4 in, WOODWEB's most, is warned about, and
//! the warning names what is used instead: buttons, figure-8 fasteners, or
//! screws in slotted holes. Taking a glued tenon's width over to dowels,
//! biscuits, pocket screws and loose tenons is Kerf's own reading. Where
//! both parts move along the joint (a solid shelf's end into a solid
//! side) they move together, and nothing is said.

use kerf_core::{Axis, Direction, Grain, Joint, Length, Meeting, Setting, SpeciesKind, Value};

use crate::boxes::{beyond, face, size};
use crate::made_up::inches_64;
use crate::{Finding, Level, Param, ParamKind, Says, Site, says};

use super::case_corner::even_shares;

/// Two parts meeting face to face, laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Faces {
    /// The way the first part's face at the joint looks.
    pub n: Direction,
    /// The axis across the first part's thickness at the joint.
    pub u: Axis,
    /// The axis along the joint.
    pub t: Axis,
    /// The joint's plane, along `n`.
    pub plane: Length,
    /// How far the first part runs back from the plane.
    pub behind: Length,
    /// How far the other part runs on past the plane.
    pub beyond: Length,
    /// Where the faces meet, along `t` and along `u`.
    pub along: [Length; 2],
    pub across: [Length; 2],
}

impl Faces {
    /// How long the joint is along `t`.
    pub(crate) const fn length(&self) -> Length {
        Length::from_nm(self.along[1].nm() - self.along[0].nm())
    }

    /// How thick the joint is across `u`.
    pub(crate) const fn thickness(&self) -> Length {
        Length::from_nm(self.across[1].nm() - self.across[0].nm())
    }

    /// The middle across `u`, the odd half nanometre to the high side.
    pub(crate) const fn middle(&self) -> Length {
        Length::from_nm((self.across[0].nm() + self.across[1].nm() + 1).div_euclid(2))
    }

    /// The point on the joint's plane, or `by` past it along `n` (back
    /// into the first part for less than nothing), at `along` on `t` and
    /// `across` on `u`.
    pub(crate) fn point(&self, by: i64, along: i64, across: i64) -> kerf_core::Point3 {
        let past = if self.n.positive {
            self.plane.nm() + by
        } else {
            self.plane.nm() - by
        };
        kerf_core::Point3::default()
            .with(self.n.axis, Length::from_nm(past))
            .with(self.t, Length::from_nm(along))
            .with(self.u, Length::from_nm(across))
    }

    /// The two coordinates of a point in the outline of a prism pushed
    /// along `axis` (`kerf_geom::Prism::new`).
    pub(crate) fn outline(axis: Axis, point: kerf_core::Point3) -> [Length; 2] {
        [point.along(axis.next()), point.along(axis.next().next())]
    }

    /// Where `by` past the plane along `n` lies on its axis.
    pub(crate) fn at(&self, by: i64) -> Length {
        self.point(by, 0, 0).along(self.n.axis)
    }

    /// A round of `radius` square to the joint's plane, centred at
    /// `along` on `t` and `across` on `u`, from `from` to `to` past the
    /// plane along `n` (less than nothing is back into the first part), in
    /// the first part's frame (`kerf_geom::round`).
    pub(crate) fn round(
        &self,
        along: i64,
        across: i64,
        radius: Length,
        from: i64,
        to: i64,
    ) -> Result<kerf_geom::Solid, kerf_geom::SolidError> {
        let axis = self.n.axis;
        let (one, other) = (self.at(from), self.at(to));
        kerf_geom::round(
            axis,
            Self::outline(axis, self.point(0, along, across)),
            radius,
            one.min(other),
            one.max(other),
        )
    }
}

/// How the parts of `site` meet face to face for a joint called `word`
/// ("dowel joint"), or why they do not. With `ends_only`, an edge is
/// refused as well: the joint joins an end to a face.
pub(crate) fn faces(site: &Site, word: &str, ends_only: bool) -> Result<Faces, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let joins = if ends_only {
        format!("A {word} joins the end of one part to the side of another.")
    } else {
        format!(
            "A {word} joins an end or an edge of one part to a face of another, or two edges \
             side by side."
        )
    };
    let face_met = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets.face,
        Meeting::EdgeToEdge { one: first, .. } if !ends_only => first.face,
        Meeting::EdgeToEdge { .. } => {
            return Err(says![one, " and ", other, " lie side by side. ", joins]);
        }
        Meeting::Splice { .. } => {
            return Err(says![one, " and ", other, " meet end to end. ", joins]);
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
    let n = face_met.outward();
    let mine = site.own_box(0);
    let (u, t) = match n.axis {
        Axis::Z => (Axis::Y, Axis::X),
        Axis::X => (Axis::Y, Axis::Z),
        Axis::Y => (Axis::X, Axis::Z),
    };
    if n.axis != Axis::Z {
        if ends_only {
            return Err(says![
                one,
                " meets ",
                other,
                " with its side, not its end. ",
                joins
            ]);
        }
        // A side is an edge only where the part is no thinner that way
        // than across it.
        if size(mine, n.axis) < size(mine, u) {
            return Err(says![
                one,
                " meets ",
                other,
                " with its broad face. ",
                joins
            ]);
        }
    }
    let theirs = site.box_in(1, 0);
    let plane = face(mine, n);
    let shared = site.shared(0);
    Ok(Faces {
        n,
        u,
        t,
        plane,
        behind: size(mine, n.axis),
        beyond: beyond(face(theirs, n), plane, n),
        along: [shared.min.along(t), shared.max.along(t)],
        across: [shared.min.along(u), shared.max.along(u)],
    })
}

/// The centres of `count` pieces in a row along `along`: one in the
/// middle, or the first and the last `margin` in from its ends and the
/// rest evenly between, the same read from either end as whole nanometres
/// allow. A nanometre that cannot be shared so goes to the high end's
/// margin, or the low end's with `low`. `None` for no pieces, or for a
/// margin that leaves less than nothing between.
pub(crate) fn row(along: [Length; 2], count: u32, margin: Length, low: bool) -> Option<Vec<i64>> {
    let (start, length) = (along[0].nm(), along[1].nm() - along[0].nm());
    let pieces = usize::try_from(count).ok()?;
    match pieces {
        0 => None,
        1 => Some(vec![
            start + length.div_euclid(2) + i64::from(low && length % 2 == 1),
        ]),
        _ => {
            let between = length - 2 * margin.nm();
            if between < 0 {
                return None;
            }
            let (gaps, first) = match even_shares(between, pieces - 1) {
                Some(gaps) => (gaps, start + margin.nm()),
                None => (
                    even_shares(between - 1, pieces - 1)?,
                    start + margin.nm() + i64::from(low),
                ),
            };
            let mut found = vec![first];
            for gap in gaps {
                found.push(found[found.len() - 1] + gap);
            }
            Some(found)
        }
    }
}

/// Whether a row of `count` along `along` with `margin` leaves a
/// nanometre over that only a name can place: an odd count over an odd
/// length between the margins.
pub(crate) fn tied(along: [Length; 2], count: u32, margin: Length) -> bool {
    let length = along[1].nm() - along[0].nm();
    match count {
        0 => false,
        1 => length % 2 == 1,
        _ => count % 2 == 1 && (length - 2 * margin.nm()).rem_euclid(2) == 1,
    }
}

/// The key of the setting that puts the odd nanometre of a row along a
/// part's grain at its low end. It never changes once a released Kerf has
/// written it.
pub(crate) const TIE: &str = "row-from-other-end";

/// The parameter [`TIE`], shown only where it applies.
pub(crate) const TIE_PARAM: Param = Param {
    key: TIE,
    label: "Spread from the other end",
    help: "Which end of the joint the row is measured from. It moves the row by far less than \
           anyone can cut, and is here for a mirrored copy: Kerf sets it the opposite way to \
           the original's so that the copy's row is the exact mirror image of the original's. \
           \"Work out\" here would undo that.",
    group: "",
    kind: ParamKind::Toggle,
    // It moves a row by a nanometre, in a rare stand: a greyed row in
    // every panel would be clutter.
    only_where_it_applies: true,
};

/// Whether the odd nanometre of a row goes to the low end: set so, on a
/// row along the first part's grain.
pub(crate) fn low(faces: &Faces, joint_low: Option<bool>) -> bool {
    faces.t == Axis::Z && joint_low == Some(true)
}

/// The settings of the joint between mirrored copies: [`TIE`] turned
/// over, every other setting kept. It is turned over whether or not it
/// applies, so that the copy stays the image when the parts are moved or
/// a count is set later.
pub(crate) fn mirrored(joint: &Joint) -> Vec<Setting> {
    let mut settings = joint.settings.clone();
    match settings.iter_mut().find(|setting| setting.key == TIE) {
        Some(setting) => {
            if let Value::Toggle(on) = setting.value {
                setting.value = Value::Toggle(!on);
            }
        }
        None => settings.push(Setting::new(TIE, Value::Toggle(true))),
    }
    settings
}

/// 4 in, the longest joint Kerf lets hold a part across the grain of a
/// solid board without a warning (WOODWEB, in this module's notes).
pub(crate) const ACROSS_GRAIN_MOST: Length = inches_64(256);

/// Whether the part at `place` swells and shrinks along the first part's
/// axis `t`: it is solid wood, and its grain runs across `t`.
fn moves_along(site: &Site, place: usize, t: Axis) -> bool {
    let seen = site.parts[place];
    seen.wood != SpeciesKind::Panel
        && seen.grain == Grain::AlongLength
        && site.grain_in(place, 0) != t
}

/// The warning for a joint that holds the first part across the grain of
/// a solid board met on its face, further than [`ACROSS_GRAIN_MOST`], or
/// nothing (this module's notes).
pub(crate) fn across_grain(site: &Site, faces: &Faces) -> Option<Finding> {
    let long = faces.length();
    let fights = !site.parts[1].face.is_end()
        && moves_along(site, 1, faces.t)
        && !moves_along(site, 0, faces.t);
    (fights && long > ACROSS_GRAIN_MOST).then(|| Finding {
        level: Level::Warning,
        says: says![
            site.parts[1].part,
            " is solid wood, which swells and shrinks across its grain, and this joint holds ",
            site.parts[0].part,
            " across that grain for ",
            long,
            ": past 4\", the most WOODWEB's furniture makers glue across the grain, the wood \
             cracks or the joint breaks as it moves. Fasten it with buttons, figure-8 \
             fasteners or screws in slotted holes instead."
        ],
        about: super::WHOLE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nm(value: i64) -> Length {
        Length::from_nm(value)
    }

    /// 100 nm with three pieces 10 in from each end: 80 between, two gaps
    /// of 40, at 10, 50, 90. 101 nm: 81 between, which two gaps cannot
    /// share evenly, so 40 and 40 and the nanometre left at the high end
    /// (10, 50, 90, with 11 after) or the low (11, 51, 91). Four pieces in
    /// 101: 81 by three, 27 each, at 10, 37, 64, 91, with nothing left.
    /// One piece in 101: 50 below it and 51 above, or the other way.
    #[test]
    fn a_row_is_spread_evenly_and_the_odd_nanometre_goes_to_an_end() {
        let along = |length| [nm(0), nm(length)];
        assert_eq!(row(along(100), 3, nm(10), false), Some(vec![10, 50, 90]));
        assert_eq!(row(along(101), 3, nm(10), false), Some(vec![10, 50, 90]));
        assert_eq!(row(along(101), 3, nm(10), true), Some(vec![11, 51, 91]));
        assert!(tied(along(101), 3, nm(10)));
        assert!(!tied(along(100), 3, nm(10)));
        assert_eq!(
            row(along(101), 4, nm(10), false),
            Some(vec![10, 37, 64, 91])
        );
        assert!(!tied(along(101), 4, nm(10)));
        assert_eq!(row(along(101), 1, nm(10), false), Some(vec![50]));
        assert_eq!(row(along(101), 1, nm(10), true), Some(vec![51]));
        assert_eq!(row(along(101), 0, nm(10), false), None);
        assert_eq!(row(along(10), 2, nm(6), false), None);
        assert_eq!(
            row([nm(-50), nm(50)], 2, nm(10), false),
            Some(vec![-40, 40])
        );
    }
}

/// Scenes for the cases of the kinds that use this layout.
pub(crate) mod scenes {
    use kerf_core::{
        Axis, Colour, Document, Length, Point3, Setting, Species, SpeciesId, SpeciesKind, Stock,
    };

    use crate::JointKind;
    use crate::made_up::{self, inches_64, lying, minus, part, plus, rail_and_post};

    /// The stock of two parts, once where they share it.
    fn both(one: &Stock, other: &Stock) -> Vec<Stock> {
        if one.id == other.id {
            vec![one.clone()]
        } else {
            vec![one.clone(), other.clone()]
        }
    }

    /// A rail on edge into the side of a post, as
    /// `made_up::rail_and_post` stands them, lengths and the rail's upper
    /// edge in sixty-fourths of an inch.
    pub(crate) fn rail_into_post(
        kind: &dyn JointKind,
        [rail, post]: [&Stock; 2],
        [rail_length, post_length]: [i64; 2],
        top: i64,
        flat: bool,
        settings: Vec<Setting>,
    ) -> Result<Document, String> {
        made_up::joined(
            kind,
            both(rail, post),
            rail_and_post(
                rail,
                post,
                inches_64(rail_length),
                inches_64(post_length),
                inches_64(top),
                flat,
            ),
            settings,
        )
    }

    /// Two boards of `stock` lying flat side by side, `length`
    /// sixty-fourths long, their grain along the world's Y and their edges
    /// touching. The left board is part 1.
    pub(crate) fn edge_to_edge(
        kind: &dyn JointKind,
        stock: &Stock,
        length: i64,
        settings: Vec<Setting>,
    ) -> Result<Document, String> {
        let facing = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
        let width = stock.width.starting();
        let parts = vec![
            made_up::part_at(
                1,
                "Left board",
                stock,
                inches_64(length),
                facing,
                Point3::default(),
            ),
            made_up::part_at(
                2,
                "Right board",
                stock,
                inches_64(length),
                facing,
                Point3::new(width, Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, vec![stock.clone()], parts, settings)
    }

    /// The boards of [`edge_to_edge`] turned together half a turn about
    /// the upright: each part's width runs along the world's -X and its
    /// grain along -Y, and the left board lies at the larger X. Nothing in
    /// a part's own frame changes; the view's camera, at +X and +Y, now
    /// looks at the other board's joined edge.
    pub(crate) fn edge_to_edge_turned(
        kind: &dyn JointKind,
        stock: &Stock,
        length: i64,
        settings: Vec<Setting>,
    ) -> Result<Document, String> {
        let facing = lying(minus(Axis::X), minus(Axis::Y)).ok_or("no facing")?;
        let width = stock.width.starting();
        let parts = vec![
            made_up::part_at(
                1,
                "Left board",
                stock,
                inches_64(length),
                facing,
                Point3::new(width, Length::ZERO, Length::ZERO),
            ),
            made_up::part_at(
                2,
                "Right board",
                stock,
                inches_64(length),
                facing,
                Point3::default(),
            ),
        ];
        made_up::joined(kind, vec![stock.clone()], parts, settings)
    }

    /// A board of `upright` standing on its edge on the broad face of a
    /// board of `flat` that lies flat, both `length` sixty-fourths long
    /// with their grain along the world's Y, the upright one across the
    /// middle of the flat one. The upright board is part 1.
    pub(crate) fn edge_on_face(
        kind: &dyn JointKind,
        [upright, flat]: [&Stock; 2],
        length: i64,
        settings: Vec<Setting>,
    ) -> Result<Document, String> {
        let lying_flat = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
        let on_edge = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
        let flat_width = flat.width.starting().nm();
        let thick = flat.thickness.starting();
        let parts = vec![
            made_up::part_at(
                1,
                "Divider",
                upright,
                inches_64(length),
                on_edge,
                Point3::new(
                    Length::from_nm(flat_width / 2 - upright.thickness.starting().nm() / 2),
                    Length::ZERO,
                    thick,
                ),
            ),
            made_up::part_at(
                2,
                "Bottom",
                flat,
                inches_64(length),
                lying_flat,
                Point3::default(),
            ),
        ];
        made_up::joined(kind, both(upright, flat), parts, settings)
    }

    /// A batten of `batten` standing on its edge across the broad face of
    /// a top of `top` that lies flat: the top `length` sixty-fourths long
    /// with its grain along the world's Y, the batten as long as the top is
    /// wide with its grain along the world's X, across the middle of the
    /// top's length. The batten is part 1.
    pub(crate) fn batten_across(
        kind: &dyn JointKind,
        [batten, top]: [&Stock; 2],
        length: i64,
        settings: Vec<Setting>,
    ) -> Result<Document, String> {
        let lying_flat = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
        let on_edge = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
        let top_width = top.width.starting();
        let half = inches_64(length).nm() / 2 - batten.thickness.starting().nm() / 2;
        let parts = vec![
            made_up::part_at(
                1,
                "Batten",
                batten,
                top_width,
                on_edge,
                Point3::new(
                    Length::ZERO,
                    Length::from_nm(half),
                    top.thickness.starting(),
                ),
            ),
            made_up::part_at(
                2,
                "Top",
                top,
                inches_64(length),
                lying_flat,
                Point3::default(),
            ),
        ];
        made_up::joined(kind, both(batten, top), parts, settings)
    }

    /// The same project with the parts `ids` made of a panel, plywood.
    pub(crate) fn panel(
        document: Result<Document, String>,
        ids: &[u64],
    ) -> Result<Document, String> {
        let mut contents = document?.contents().clone();
        let plywood = SpeciesId::new("made-up-plywood");
        contents.species.push(Species {
            id: plywood.clone(),
            name: "Made-up plywood".to_owned(),
            kind: SpeciesKind::Panel,
            colour: Colour::new(214, 190, 140),
        });
        for part in &mut contents.parts {
            if ids.contains(&part.id.get()) {
                part.species = plywood.clone();
            }
        }
        Document::new(contents).map_err(|error| error.to_string())
    }

    /// Two parts end to end along the world's X, for a refusal.
    pub(crate) fn end_to_end(kind: &dyn JointKind, stock: &Stock) -> Result<Document, String> {
        let facing = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
        let length = inches_64(640);
        let parts = vec![
            part(1, "Left rail", stock, length, facing, Point3::default()),
            part(
                2,
                "Right rail",
                stock,
                length,
                facing,
                Point3::new(length, Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, vec![stock.clone()], parts, Vec::new())
    }
}

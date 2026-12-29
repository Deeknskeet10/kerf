// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where two timbers cross: which of them is notched, and the notches
//! narrowed to leave shoulders. The cross-lap housing, the shouldered
//! cross lap and the cog are the half lap's cross with these settings.
//!
//! # The layout
//!
//! Everything is in the first part's frame. The first is cut from its face
//! that looks along `u`, the second from its face that looks the other
//! way; the two overlap along `u` over a band, from the second's face
//! there to the first's. Seen along `u`, the two cross in a rectangle:
//! along the first's length (its own Z, here `p`) as wide as the second,
//! across it (`q`) as wide as the first.
//!
//! Each part's notch, its mouth, spans the other part unless shoulders
//! are set. With shoulders, the first's mouth is narrower along `p` than
//! the second is wide, centred on the second; the second's mouth is
//! narrower along `q` than the first is wide, centred on the first. The
//! two mouths cross in a smaller rectangle. Inside it the two parts share
//! the band as a lap does: the first keeps the wood on the second's side of
//! the depth plane, the second the rest. Between the two rectangles the
//! wood is divided by the four diagonals from each corner of the mouths'
//! rectangle to the corner of the crossing beyond it: the wood beyond a
//! mouth along `p` is the first's over the whole band (its shoulders), and
//! is cut from the second, which is cut back there to pass between them;
//! the wood beyond a mouth along `q` is the second's, cut from the first.
//! A shoulder and its cut-back so lie on the same plane, a prism pushed
//! along `u` with a convex outline whose corners are the two rectangles'
//! corners (`docs/adr/0022-round-and-slanted-cuts.md`: it slants one way,
//! across `u`). Where a mouth spans its part, the diagonals run along that
//! part's sides and cut nothing.
//!
//! A part that is not notched keeps its whole share of the band: the depth
//! plane lies at the face of the band it is cut from, and the other part is
//! notched over the whole band. That is a housing; with shoulders on the
//! notched part, a cog.
//!
//! This is Kumiki's cross lap with narrowed mouths and its diagonal relief
//! (`kumiki/joints/workshop/cross/cross_lap_joint.py`, MPL-2.0, at commit
//! `48d8048`: `cut_cross_lap_joint`, its `_cut_diagonal_lap`, and the cog
//! and the housing as that function with `cut_ratio` 1), worked again on
//! the nanometre grid. No code is ported.
//!
//! # The cog, and its sizes
//!
//! A cog is a crossing with one part notched and shoulders: the notched
//! part's mouth is narrower than the other part is wide, and the other is
//! cut back at its sides to the mouth's width over the band, the cog. Henry
//! Fidler describes it with the cog on the lower timber: "the notch on the
//! lower beam is only partly cut out, leaving a piece or "cog" (like that
//! of a cogged wheel) uncut", and "The upper beam contains a small notch
//! only wide enough to receive the cog" (Henry Fidler, *Notes on Building
//! Construction*, "Cogging, Corking or Caulking", read on 29 December 2026
//! at
//! <https://chestofbooks.com/architecture/Building-Construction-3-1/Cogging-Corking-or-Caulking.html>).
//! JAANUS describes watari ago the same way: "shallow notches are cut on
//! each side of the lower beam running parallel to the beam length,
//! leaving an uncut section in the center of the beam", and the upper beam
//! "has only one dadoed cut at right angles to its length" ("watariago",
//! Japanese Architecture and Art Net Users System, 2001, read on 29
//! December 2026 at <https://aisf.or.jp/~jaanus/deta/w/watariago.htm>).
//! That is the layout here with the upper beam the notched part. Kumiki's
//! own example has the lower notched and the upper cut back; the setting
//! "Notch cut in" takes either. How deep the two overlap is where they
//! stand, as for every cross: Kerf moves no part.
//!
//! Each shoulder is an eighth of the width it spans, rounded down to a
//! whole 1/16 in and never less than 1/16 in. Kumiki's examples of the
//! shouldered cross lap and the cog both cut a mouth 3 in wide in 4 in
//! timbers (`patterns/cross/plain_cross_lap_joint_patterns.py`), a shoulder
//! of 1/2 in, an eighth; for small notches Fidler cuts them "only about an
//! inch or so in depth" and "inwards about the same distance from the sides
//! of the beam", which is an eighth of an 8 in beam. Taking an eighth of
//! any width is Kerf's own reading of the two; no source read gives a rule.
//!
//! # Mirrors and turns
//!
//! The first's mouth is centred across the second in the second's own
//! frame, across its section (its own X or Y), and the second's across the
//! first's section in the first's: each is a part's section, which a
//! mirrored copy keeps (`docs/adr/0017-a-mirrored-copy.md`), and the odd
//! nanometre goes to the high side of that part's own axis both times.
//! Every corner is a corner of a box on the grid or of the mouths, the
//! extensions past a face are whole multiples of a side, and a solid is
//! carried into the second's frame by a square turn: exact.

use kerf_core::{Axis, Direction, Joint, Length, PartId, Point3, Value};
use kerf_geom::{Extent, Prism, Solid};

use crate::boxes::{face, reach_out, shared, size, solid, step, with_face};
use crate::{JointResult, Limits, PartCut, Piece, Resolved, Says, Site, Step, Values, says};

use super::super::{SIXTEENTH, down_to_sixteenth, set_length, set_toggle};
use super::{BOTH, FIRST, Layout, MOUTH_FIRST, MOUTH_SECOND, NOTCHED, SECOND, SHOULDERS, Way};

/// Which of the two crossing parts is notched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Notched {
    /// Both, each by part of the band: a cross lap.
    Both,
    /// The first alone: the second is let into it whole.
    First,
    /// The second alone.
    Second,
}

impl Notched {
    fn of(key: Option<&str>) -> Self {
        match key {
            Some(FIRST) => Self::First,
            Some(SECOND) => Self::Second,
            _ => Self::Both,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Both => BOTH,
            Self::First => FIRST,
            Self::Second => SECOND,
        }
    }

    /// Whether the part at `place` is notched.
    const fn cuts(self, place: usize) -> bool {
        match self {
            Self::Both => true,
            Self::First => place == 0,
            Self::Second => place == 1,
        }
    }
}

/// The crossing's settings as they stand.
#[derive(Debug, Clone, Copy)]
pub(super) struct Crossing {
    pub(super) notched: Notched,
    shoulders: bool,
    /// The width of each part's mouth: the first's along `p`, the second's
    /// along `q`. Read only with shoulders.
    mouths: [Length; 2],
}

/// The width a part `wide` spans, less a shoulder on each side: an eighth
/// of `wide`, rounded down to a whole 1/16 in, and never less than 1/16
/// in.
fn narrowed(wide: Length) -> Length {
    let shoulder = down_to_sixteenth(Length::from_nm(wide.nm() / 8)).max(SIXTEENTH);
    Length::from_nm(wide.nm() - 2 * shoulder.nm())
}

/// The axes of the crossing in the first part's frame: `u`'s, then `p`
/// (the first's grain), then `q`.
fn axes(layout: &Layout) -> (Axis, Axis, Axis) {
    let a = layout.k.axis;
    let q = Axis::ALL
        .into_iter()
        .find(|axis| *axis != a && *axis != Axis::Z)
        .unwrap_or(Axis::X);
    (a, Axis::Z, q)
}

/// How wide each part's mouth is with nothing set: the width it spans,
/// the second's along `p` for the first, the first's along `q` for the
/// second.
fn spans(layout: &Layout) -> [Length; 2] {
    let (_, p, q) = axes(layout);
    [size(layout.other, p), size(layout.one, q)]
}

impl Crossing {
    /// The crossing's settings for `joint`, worked out where not set.
    pub(super) fn of(layout: &Layout, joint: &Joint) -> Self {
        let notched = Notched::of(match joint.setting(NOTCHED) {
            Some(Value::Choice(key)) => Some(key.as_str()),
            _ => None,
        });
        let shoulders = set_toggle(joint, SHOULDERS).unwrap_or(false);
        let spans = if layout.way == Way::Cross {
            spans(layout)
        } else {
            [Length::ZERO; 2]
        };
        let keys = [MOUTH_FIRST, MOUTH_SECOND];
        let mouths = [0, 1].map(|at| set_length(joint, keys[at]).unwrap_or(narrowed(spans[at])));
        Self {
            notched,
            shoulders,
            mouths,
        }
    }

    /// The crossing's settings in `values`.
    pub(super) fn read(values: &Values) -> Self {
        Self {
            notched: Notched::of(values.choice(NOTCHED)),
            shoulders: values.toggle(SHOULDERS).unwrap_or(false),
            mouths: [MOUTH_FIRST, MOUTH_SECOND].map(|key| values.length(key).unwrap_or_default()),
        }
    }

    /// Whether this is the plain cross lap of milestone 2.
    pub(super) fn plain(self) -> bool {
        self.notched == Notched::Both && !self.shoulders
    }

    /// The crossing's values, after the lap's own, into `values`.
    pub(super) fn resolve(self, layout: &Layout, joint: &Joint, values: &mut Values) {
        let cross = layout.way == Way::Cross;
        let spans = if cross {
            spans(layout)
        } else {
            [Length::ZERO; 2]
        };
        values.0.push(Resolved {
            key: NOTCHED,
            value: Value::Choice(self.notched.key().to_owned()),
            set: joint.setting(NOTCHED).is_some(),
            limits: Limits::None,
            applies: cross,
        });
        values.0.push(Resolved {
            key: SHOULDERS,
            value: Value::Toggle(self.shoulders),
            set: set_toggle(joint, SHOULDERS).is_some(),
            limits: Limits::None,
            applies: cross,
        });
        for (at, key) in [MOUTH_FIRST, MOUTH_SECOND].into_iter().enumerate() {
            values.0.push(Resolved {
                key,
                value: Value::Length(self.mouths[at]),
                set: set_length(joint, key).is_some(),
                limits: Limits::Length {
                    least: Length::SIXTY_FOURTH_INCH,
                    most: spans[at].max(Length::SIXTY_FOURTH_INCH),
                },
                applies: cross && self.shoulders && self.notched.cuts(at),
            });
        }
    }

    /// What is wrong with the crossing as set, and the key it is about.
    pub(super) fn wrong(self, layout: &Layout, parts: [PartId; 2]) -> Option<(&'static str, Says)> {
        let u = layout.k;
        let [one, other] = parts;
        if self.notched == Notched::First
            && face(layout.other, u.reversed()) == face(layout.one, u.reversed())
        {
            return Some((NOTCHED, through(other, one)));
        }
        if self.notched == Notched::Second && face(layout.one, u) == face(layout.other, u) {
            return Some((NOTCHED, through(one, other)));
        }
        if !self.shoulders {
            return None;
        }
        let spans = spans(layout);
        let keys = [MOUTH_FIRST, MOUTH_SECOND];
        for at in [0, 1] {
            if !self.notched.cuts(at) {
                continue;
            }
            let (mine, across) = (parts[at], parts[1 - at]);
            let mouth = self.mouths[at];
            if !mouth.is_positive() {
                return Some((
                    keys[at],
                    says!["The notch in ", mine, " must be more than nothing wide."],
                ));
            }
            if mouth > spans[at] {
                return Some((
                    keys[at],
                    says![
                        "The notch in ",
                        mine,
                        " is ",
                        Length::from_nm(mouth.nm() - spans[at].nm()),
                        " wider than ",
                        across,
                        ": make it no wider than ",
                        across,
                        " is."
                    ],
                ));
            }
        }
        None
    }

    /// The two mouths, each as the low and high ends of its range in the
    /// first part's frame: the first's along `p`, the second's along `q`.
    /// A part not notched, or a crossing without shoulders, spans.
    fn ranges(self, site: &Site, layout: &Layout) -> [(i64, i64); 2] {
        let (_, p, q) = axes(layout);
        let both = shared(layout.one, layout.other).unwrap_or(layout.one);
        let whole = |axis: Axis| (both.min.along(axis).nm(), both.max.along(axis).nm());
        let narrowed = |at: usize| self.shoulders && self.notched.cuts(at);
        let first = if narrowed(0) {
            // Centred across the second, in the second's own frame.
            let along = site.direction_in(0, Direction::plus(p), 1).axis;
            let own = site.own_box(1);
            let (lo, hi) = (own.min.along(along).nm(), own.max.along(along).nm());
            let from = lo + (hi - lo - self.mouths[0].nm()).div_euclid(2);
            let mouth = Extent {
                min: own.min.with(along, Length::from_nm(from)),
                max: own
                    .max
                    .with(along, Length::from_nm(from + self.mouths[0].nm())),
            };
            let seen = site.carry(mouth, 1, 0);
            (seen.min.along(p).nm(), seen.max.along(p).nm())
        } else {
            whole(p)
        };
        let second = if narrowed(1) {
            let own = layout.one;
            let (lo, hi) = (own.min.along(q).nm(), own.max.along(q).nm());
            let from = lo + (hi - lo - self.mouths[1].nm()).div_euclid(2);
            (from, from + self.mouths[1].nm())
        } else {
            whole(q)
        };
        [first, second]
    }

    /// What the crossing does to each part.
    pub(super) fn cut(
        self,
        site: &Site,
        layout: &Layout,
        depth: Length,
    ) -> Result<JointResult, Says> {
        let fault = || says!["Kerf could not build the shape of the lap. Please report it."];
        let (a, p, q) = axes(layout);
        let u = layout.k;
        let (one, other) = (layout.one, layout.other);
        let both = shared(one, other).ok_or_else(|| {
            says!["Kerf could not find the wood these parts share. Please report it."]
        })?;
        // The band: from the second's face the first is cut towards, to the
        // first's own cut face.
        let low = face(other, u.reversed());
        let high = face(one, u);
        let plane = match self.notched {
            Notched::Both => step(low, depth, u),
            Notched::First => low,
            Notched::Second => high,
        };
        let [(p0, p1), (q0, q1)] = self.ranges(site, layout);
        let (rp0, rp1) = (both.min.along(p).nm(), both.max.along(p).nm());
        let (rq0, rq1) = (both.min.along(q).nm(), both.max.along(q).nm());
        let span = |from: i64, to: i64| (Length::from_nm(from), Length::from_nm(to));
        let mut lost: [Vec<Solid>; 2] = [Vec::new(), Vec::new()];

        // In the mouths: the first loses what lies from the plane to its cut
        // face, the second the rest. Each runs across the whole of the
        // other's notch, over which it is cut back as well, so that the two
        // cuts overlap there and meet in no face.
        if plane != high {
            let mine = with_face(with_face(both, u.reversed(), plane), u, high);
            let (from, to) = span(p0, p1);
            let mine = with_range(mine, p, from, to);
            lost[0].push(solid(reach_out(mine, one)).map_err(|_| fault())?);
        }
        if plane != low {
            let theirs = with_face(with_face(both, u, plane), u.reversed(), low);
            let (from, to) = span(q0, q1);
            let theirs = with_range(theirs, q, from, to);
            lost[1].push(solid(reach_out(theirs, other)).map_err(|_| fault())?);
        }

        // Beyond the mouths, over the whole band: each prism is pushed along
        // `u` over the band, reaching past whichever face of the part it is
        // cut from the band ends in.
        let band = with_face(with_face(both, u.reversed(), low), u, high);
        let along = |part: Extent| {
            let reached = reach_out(band, part);
            (reached.min.along(a), reached.max.along(a))
        };
        let prism = |corners: [(i64, i64); 4], (from, to): (Length, Length)| {
            let outline = corners
                .iter()
                .map(|(at_p, at_q)| {
                    let point = Point3::default()
                        .with(p, Length::from_nm(*at_p))
                        .with(q, Length::from_nm(*at_q));
                    [point.along(a.next()), point.along(a.next().next())]
                })
                .collect();
            Prism::new(a, outline, from, to)
                .map(Solid::from)
                .map_err(|_| fault())
        };
        // A corner `near` of the mouths and the corner `far` of the crossing
        // beyond it: the far end carried on as far again past the crossing.
        let past = |near: (i64, i64), far: (i64, i64)| (2 * far.0 - near.0, 2 * far.1 - near.1);
        // Beyond the first's mouth along `p`: the first's shoulders, cut
        // from the second.
        if p0 > rp0 || p1 < rp1 {
            for (edge, crossing) in [(p1, rp1), (p0, rp0)] {
                if edge == crossing {
                    continue;
                }
                let near = [(edge, q1), (edge, q0)];
                let far = [
                    past(near[0], (crossing, rq1)),
                    past(near[1], (crossing, rq0)),
                ];
                lost[1].push(prism([near[0], far[0], far[1], near[1]], along(other))?);
            }
        }
        // Beyond the second's mouth along `q`: the second's shoulders, cut
        // from the first.
        if q0 > rq0 || q1 < rq1 {
            for (edge, crossing) in [(q1, rq1), (q0, rq0)] {
                if edge == crossing {
                    continue;
                }
                let near = [(p0, edge), (p1, edge)];
                let far = [
                    past(near[0], (rp0, crossing)),
                    past(near[1], (rp1, crossing)),
                ];
                lost[0].push(prism([near[0], far[0], far[1], near[1]], along(one))?);
            }
        }

        let [first, second] = lost;
        let mut cuts = [PartCut::default(), PartCut::default()];
        for solid in first {
            cuts[0].removes.push(Piece {
                label: "lap",
                solid,
            });
        }
        for solid in second {
            cuts[1].removes.push(Piece {
                label: "lap",
                solid: site.stance(0).solid(&solid).map_err(|_| fault())?,
            });
        }
        Ok(JointResult {
            cuts,
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: u.reversed(),
                travel: layout.span,
            }],
        })
    }
}

/// `extent` running from `from` to `to` along `axis`.
fn with_range(extent: Extent, axis: Axis, from: Length, to: Length) -> Extent {
    Extent {
        min: extent.min.with(axis, from),
        max: extent.max.with(axis, to),
    }
}

/// Why a part cannot be let whole into `notched`: `whole` passes right
/// through it.
fn through(whole: PartId, notched: PartId) -> Says {
    says![
        whole,
        " passes right through ",
        notched,
        ", so a notch to take it whole would cut ",
        notched,
        " in two: notch both, or move ",
        whole,
        " so that it overlaps ",
        notched,
        " by part of its depth."
    ]
}

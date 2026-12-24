// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The three corpora: a box of stock and eight cuts, many times over.
//!
//! **Corpus 1** is boxes only, on the 1/64 in grid, drawn from the eleven
//! kinds of the plan. All but one kind are equally likely. "Remove
//! everything" is a third as likely as each of the others, because every cut
//! after it works on nothing. A kind that needs an earlier cut is not drawn
//! for the first cut.
//!
//! **Corpus 2** draws each cut as a box of corpus 1 or, as often, as a prism
//! with a slanted face and whole-number corners.
//!
//! **Corpus 3** is boxes only, on a lattice of 5 x 5 x 5 cells drawn inside
//! the stock. It was added by the plan's amendment of 2026-12-24, because
//! corpus 1 held one closed hollow in all and no contact at a corner only.
//! Each sequence is built round one arrangement that leaves such a contact
//! ([`BUILT`]), with boxes of the lattice drawn anywhere for the other cuts.
//! Its generator was settled on the census of the exact reference alone
//! (`tests/kernel_spike.rs`), before any kernel was run on it.
//!
//! **Two forms.** Each cut is kept twice. In the flush form, a cutter that
//! comes out of the stock stops exactly in the face it comes out of. In the
//! other form it reaches 1 mm past that face. For a slanted cutter, the
//! slanted face is carried on along its own slope to the first whole
//! nanometre at or past 1 mm, so both forms cut the same plane.

use kerf_core::{Axis, Length, Point3};
use kerf_geom::{Cuboid, Prism, Solid};

use super::dice::{Dice, Hash};
use super::grid::GBox;
use super::{GRID_NM, PAST_NM, SEED};

/// The plan: "8 box cuts (the SPEC's count)".
pub const CUTS: usize = 8;

/// What a cut is meant to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    ThroughSlot,
    BlindPocket,
    EndNotch,
    CornerNotch,
    FlushWithFace,
    FlushWithCut,
    EdgeOrCorner,
    Repeat,
    Miss,
    RemoveEverything,
    Split,
    Miter,
    Slope,
    Dovetail,
    AngledSlot,
    /// Corpus 3: a box of what the sequence is built round.
    Built,
    /// Corpus 3: a box of the lattice drawn anywhere.
    Filler,
}

impl Kind {
    /// The plan's eleven kinds of box cut, in the plan's order.
    pub const BOXES: [Self; 11] = [
        Self::ThroughSlot,
        Self::BlindPocket,
        Self::EndNotch,
        Self::CornerNotch,
        Self::FlushWithFace,
        Self::FlushWithCut,
        Self::EdgeOrCorner,
        Self::Repeat,
        Self::Miss,
        Self::RemoveEverything,
        Self::Split,
    ];

    /// The slanted cuts of corpus 2.
    pub const PRISMS: [Self; 4] = [Self::Miter, Self::Slope, Self::Dovetail, Self::AngledSlot];

    /// The two kinds of corpus 3.
    pub const CORPUS_3: [Self; 2] = [Self::Built, Self::Filler];

    pub const fn name(self) -> &'static str {
        match self {
            Self::ThroughSlot => "through slot",
            Self::BlindPocket => "blind pocket",
            Self::EndNotch => "end notch",
            Self::CornerNotch => "corner notch",
            Self::FlushWithFace => "flush with a face of the stock",
            Self::FlushWithCut => "flush with an earlier cut",
            Self::EdgeOrCorner => "sharing only an edge or a corner",
            Self::Repeat => "repeat of an earlier cut",
            Self::Miss => "miss",
            Self::RemoveEverything => "remove everything",
            Self::Split => "split the stock",
            Self::Miter => "miter (prism)",
            Self::Slope => "slope (prism)",
            Self::Dovetail => "dovetail socket (prism)",
            Self::AngledSlot => "angled slot (prism)",
            Self::Built => "built to leave a contact",
            Self::Filler => "a box of the lattice",
        }
    }

    /// How often the kind is drawn, against the others.
    const fn weight(self) -> u64 {
        match self {
            Self::RemoveEverything => 1,
            _ => 3,
        }
    }

    const fn needs_an_earlier_cut(self) -> bool {
        matches!(self, Self::FlushWithCut | Self::Repeat)
    }
}

/// Which of the two forms of a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The cutter stops exactly in each face it comes out of.
    Flush,
    /// The cutter reaches 1 mm past each such face.
    Past,
}

impl Form {
    pub const BOTH: [Self; 2] = [Self::Flush, Self::Past];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Flush => "flush",
            Self::Past => "past",
        }
    }
}

/// A cutter, in whole nanometres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Box(GBox),
    Prism {
        axis: usize,
        outline: Vec<[i64; 2]>,
        from: i64,
        to: i64,
    },
}

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

impl Shape {
    /// The cutter as an exact solid.
    pub fn solid(&self) -> Solid {
        match self {
            Self::Box(one) => cuboid(one).into(),
            Self::Prism {
                axis,
                outline,
                from,
                to,
            } => Prism::new(
                AXES[*axis],
                outline
                    .iter()
                    .map(|corner| corner.map(Length::from_nm))
                    .collect(),
                Length::from_nm(*from),
                Length::from_nm(*to),
            )
            .expect("the corpus draws only convex outlines with a length")
            .into(),
        }
    }

    fn hash_into(&self, hash: &mut Hash) {
        match self {
            Self::Box(one) => {
                hash.bytes(b"b");
                one.min.iter().chain(&one.max).for_each(|n| hash.whole(*n));
            }
            Self::Prism {
                axis,
                outline,
                from,
                to,
            } => {
                hash.bytes(b"p");
                hash.whole(*axis as i64);
                hash.whole(outline.len() as i64);
                outline.iter().flatten().for_each(|n| hash.whole(*n));
                hash.whole(*from);
                hash.whole(*to);
            }
        }
    }
}

/// A box in nanometres as an exact solid.
pub fn cuboid(one: &GBox) -> Cuboid {
    let corner = |at: [i64; 3]| Point3::from_nm(at[0], at[1], at[2]);
    Cuboid::new(corner(one.min), corner(one.max))
        .expect("the harness builds only boxes with a size")
}

/// A box in grid steps as the same box in nanometres.
pub fn in_nm(steps: &GBox) -> GBox {
    GBox::new(
        steps.min.map(|n| n * GRID_NM),
        steps.max.map(|n| n * GRID_NM),
    )
}

/// A cutter in grid steps as nanometres, reaching 1 mm past every face of
/// `stock` that it stops exactly in. A face counts if the cutter's low face
/// is in the stock's low face along an axis, or high in high.
pub fn past(cutter: &GBox, stock: &GBox) -> GBox {
    let mut reaching = in_nm(cutter);
    for axis in 0..3 {
        if cutter.min[axis] == stock.min[axis] {
            reaching.min[axis] -= PAST_NM;
        }
        if cutter.max[axis] == stock.max[axis] {
            reaching.max[axis] += PAST_NM;
        }
    }
    reaching
}

/// One cut of a sequence.
pub struct Cut {
    pub kind: Kind,
    /// Which way of making the kind this is.
    pub variant: &'static str,
    /// A box cut in grid steps, as drawn. A prism has none.
    pub grid: Option<GBox>,
    pub flush: Shape,
    pub past: Shape,
}

impl Cut {
    pub const fn shape(&self, form: Form) -> &Shape {
        match form {
            Form::Flush => &self.flush,
            Form::Past => &self.past,
        }
    }

    /// True if the cutter stops in an open face of the stock, so that its
    /// two forms differ.
    pub fn is_flush_with_the_stock(&self) -> bool {
        self.flush != self.past
    }
}

/// A box of stock and its cuts.
pub struct Sequence {
    pub corpus: u64,
    pub index: u64,
    /// The stock in grid steps.
    pub stock: GBox,
    pub cuts: Vec<Cut>,
}

/// `low < a < b < high`. Needs three steps of room.
fn inside(dice: &mut Dice, low: i64, high: i64) -> (i64, i64) {
    let a = dice.between(low + 1, high - 2);
    (a, dice.between(a + 1, high - 1))
}

/// From one face of a span to somewhere strictly inside it.
fn from_face(dice: &mut Dice, low: i64, high: i64, from_high: bool) -> (i64, i64) {
    let stop = dice.between(low + 1, high - 1);
    if from_high { (stop, high) } else { (low, stop) }
}

/// A span that shares some length with `low..high`: that span itself, half
/// the time, and otherwise one shifted by up to four steps at each end.
fn across(dice: &mut Dice, low: i64, high: i64) -> (i64, i64) {
    if dice.chance(1, 2) {
        return (low, high);
    }
    let a = dice.between(low - 4, high - 1);
    (a, dice.between((a + 1).max(low + 1), high + 4))
}

/// A span that starts exactly where `low..high` ends, on the side asked for.
/// `room` is how far the stock goes on beyond that end, if it does: half the
/// time the span then runs all the way to the face of the stock.
fn beside(dice: &mut Dice, low: i64, high: i64, on_high: bool, room: i64) -> (i64, i64) {
    let size = if room > 0 && dice.chance(1, 2) {
        room
    } else if room > 0 {
        dice.between(1, room.min(16))
    } else {
        dice.between(1, 16)
    };
    if on_high {
        (high, high + size)
    } else {
        (low - size, low)
    }
}

fn span(one: &GBox, axis: usize) -> (i64, i64) {
    (one.min[axis], one.max[axis])
}

fn from_spans(spans: [(i64, i64); 3]) -> GBox {
    GBox::new(spans.map(|span| span.0), spans.map(|span| span.1))
}

/// How far the stock goes on past a face of `cut`.
fn room_beyond(cut: &GBox, stock: &GBox, axis: usize, on_high: bool) -> i64 {
    if on_high {
        stock.max[axis] - cut.max[axis]
    } else {
        cut.min[axis] - stock.min[axis]
    }
}

fn draw_kind(dice: &mut Dice, any_earlier: bool) -> Kind {
    let open = |kind: &Kind| any_earlier || !kind.needs_an_earlier_cut();
    let total: u64 = Kind::BOXES
        .iter()
        .filter(|k| open(k))
        .map(|k| k.weight())
        .sum();
    let mut drawn = dice.below(total);
    for kind in Kind::BOXES.into_iter().filter(|k| open(k)) {
        if drawn < kind.weight() {
            return kind;
        }
        drawn -= kind.weight();
    }
    unreachable!("the draw is below the sum of the weights")
}

/// One box cut: its kind, which way of making it, and the box in grid steps.
fn draw_box(dice: &mut Dice, stock: &GBox, earlier: &[GBox]) -> (Kind, &'static str, GBox) {
    let kind = draw_kind(dice, !earlier.is_empty());
    let full = |axis: usize| span(stock, axis);
    // The three axes in a drawn order.
    let mut order = [0, 1, 2];
    dice.shuffle(&mut order);
    let [p, q, r] = order;
    let mut spans = [(0, 0); 3];
    let coin = |dice: &mut Dice| dice.chance(1, 2);
    let an_earlier = |dice: &mut Dice| earlier[dice.below(earlier.len() as u64) as usize];

    let variant = match kind {
        Kind::ThroughSlot => {
            spans[p] = full(p);
            spans[r] = inside(dice, full(r).0, full(r).1);
            if coin(dice) {
                spans[q] = inside(dice, full(q).0, full(q).1);
                "hole"
            } else {
                let high = coin(dice);
                spans[q] = from_face(dice, full(q).0, full(q).1, high);
                "groove"
            }
        }
        Kind::BlindPocket => {
            let high = coin(dice);
            spans[p] = from_face(dice, full(p).0, full(p).1, high);
            spans[q] = inside(dice, full(q).0, full(q).1);
            spans[r] = inside(dice, full(r).0, full(r).1);
            "pocket"
        }
        Kind::EndNotch => {
            // The ends are the faces across Z, the grain.
            let (a, b) = if coin(dice) { (0, 1) } else { (1, 0) };
            let high = coin(dice);
            spans[2] = from_face(dice, full(2).0, full(2).1, high);
            if coin(dice) {
                spans[a] = inside(dice, full(a).0, full(a).1);
                spans[b] = full(b);
                "open slot"
            } else {
                let high = coin(dice);
                spans[a] = full(a);
                spans[b] = from_face(dice, full(b).0, full(b).1, high);
                "lap"
            }
        }
        Kind::CornerNotch => {
            for (axis, span) in spans.iter_mut().enumerate() {
                let high = coin(dice);
                *span = from_face(dice, full(axis).0, full(axis).1, high);
            }
            "corner"
        }
        Kind::FlushWithFace => {
            let high = coin(dice);
            if coin(dice) {
                spans[p] = from_face(dice, full(p).0, full(p).1, high);
                spans[q] = full(q);
                spans[r] = full(r);
                "layer off a face"
            } else {
                spans[p] = beside(dice, full(p).0, full(p).1, high, 0);
                spans[q] = across(dice, full(q).0, full(q).1);
                spans[r] = across(dice, full(r).0, full(r).1);
                "outside, against a face"
            }
        }
        Kind::FlushWithCut => {
            let cut = an_earlier(dice);
            let high = coin(dice);
            let room = room_beyond(&cut, stock, p, high);
            spans[q] = across(dice, cut.min[q], cut.max[q]);
            spans[r] = across(dice, cut.min[r], cut.max[r]);
            if room > 0 && coin(dice) {
                spans[p] = beside(dice, cut.min[p], cut.max[p], high, room);
                "against a face of the cut"
            } else {
                let size = dice.between(1, 16);
                spans[p] = if high {
                    (cut.max[p] - size, cut.max[p])
                } else {
                    (cut.min[p], cut.min[p] + size)
                };
                "level with a face of the cut"
            }
        }
        Kind::EdgeOrCorner => {
            // Of a cut if there is one, half the time; otherwise of the
            // stock, from outside.
            let of_cut = !earlier.is_empty() && coin(dice);
            let corner = coin(dice);
            // The earlier cuts that go right through the stock, each with an
            // axis it goes through along.
            let through: Vec<(GBox, usize)> = earlier
                .iter()
                .filter(|cut| !cut.holds(stock))
                .flat_map(|cut| {
                    (0..3)
                        .filter(|axis| {
                            cut.min[*axis] <= stock.min[*axis] && cut.max[*axis] >= stock.max[*axis]
                        })
                        .map(|axis| (*cut, axis))
                })
                .collect();
            if of_cut && !corner && !through.is_empty() && coin(dice) {
                // Along an edge of a cut that goes right through, going
                // right through as well, and away from that cut to where
                // the stock goes on. This is what leaves two pieces of
                // wood that touch only along an edge.
                let (cut, edge) = through[dice.below(through.len() as u64) as usize];
                for (axis, new) in spans.iter_mut().enumerate() {
                    if axis == edge {
                        *new = span(&cut, axis);
                        continue;
                    }
                    let open: Vec<bool> = [false, true]
                        .into_iter()
                        .filter(|high| room_beyond(&cut, stock, axis, *high) > 0)
                        .collect();
                    let on_high = if open.is_empty() {
                        coin(dice)
                    } else {
                        dice.pick(&open)
                    };
                    let room = room_beyond(&cut, stock, axis, on_high);
                    *new = beside(dice, cut.min[axis], cut.max[axis], on_high, room);
                }
                "an edge of a cut that goes through"
            } else {
                let touched = if of_cut { an_earlier(dice) } else { *stock };
                for axis in [p, q, r] {
                    let (low, high) = span(&touched, axis);
                    if axis == r && !corner {
                        spans[axis] = across(dice, low, high);
                    } else {
                        let on_high = coin(dice);
                        let room = if of_cut {
                            room_beyond(&touched, stock, axis, on_high)
                        } else {
                            0
                        };
                        spans[axis] = beside(dice, low, high, on_high, room);
                    }
                }
                match (of_cut, corner) {
                    (true, false) => "an edge of a cut",
                    (true, true) => "a corner of a cut",
                    (false, false) => "an edge of the stock",
                    (false, true) => "a corner of the stock",
                }
            }
        }
        Kind::Repeat => {
            let cut = an_earlier(dice);
            spans = [span(&cut, 0), span(&cut, 1), span(&cut, 2)];
            "the same box again"
        }
        Kind::Miss => {
            let roomy: Vec<GBox> = earlier
                .iter()
                .filter(|cut| (0..3).all(|axis| cut.size(axis) >= 3))
                .copied()
                .collect();
            if !roomy.is_empty() && coin(dice) {
                let cut = roomy[dice.below(roomy.len() as u64) as usize];
                for (axis, span) in spans.iter_mut().enumerate() {
                    *span = inside(dice, cut.min[axis], cut.max[axis]);
                }
                "inside an earlier cut"
            } else {
                let high = coin(dice);
                let gap = dice.between(1, 8);
                let size = dice.between(1, 16);
                spans[p] = if high {
                    (full(p).1 + gap, full(p).1 + gap + size)
                } else {
                    (full(p).0 - gap - size, full(p).0 - gap)
                };
                spans[q] = across(dice, full(q).0, full(q).1);
                spans[r] = across(dice, full(r).0, full(r).1);
                "outside, with a gap"
            }
        }
        Kind::RemoveEverything => {
            if coin(dice) {
                spans = [full(0), full(1), full(2)];
                "exactly the stock"
            } else {
                for (axis, span) in spans.iter_mut().enumerate() {
                    *span = (
                        full(axis).0 - dice.between(1, 8),
                        full(axis).1 + dice.between(1, 8),
                    );
                }
                "larger than the stock"
            }
        }
        Kind::Split => {
            spans[p] = inside(dice, full(p).0, full(p).1);
            spans[q] = full(q);
            spans[r] = full(r);
            "kerf"
        }
        Kind::Miter
        | Kind::Slope
        | Kind::Dovetail
        | Kind::AngledSlot
        | Kind::Built
        | Kind::Filler => {
            unreachable!("only the eleven kinds of box cut are drawn here")
        }
    };
    (kind, variant, from_spans(spans))
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// The smallest whole number of nanometre steps of a slope that carries a
/// point at least 1 mm along the axis the slope rises `rise` on per step.
fn steps_past(rise: i64) -> i64 {
    (PAST_NM + rise - 1) / rise
}

/// A slanted cut: its kind, which way of making it, and its two forms.
fn draw_prism(dice: &mut Dice, stock: &GBox) -> (Kind, &'static str, Shape, Shape) {
    let kind = dice.pick(&Kind::PRISMS);
    // The outline lies across `w`, and its two coordinates are `u` and `v`
    // (`kerf_geom::outline_point`).
    let w = dice.below(3) as usize;
    let (u, v) = ((w + 1) % 3, (w + 2) % 3);
    let (u_low, u_high) = span(stock, u);
    let (v_low, v_high) = span(stock, v);
    let (u_size, v_size) = (u_high - u_low, v_high - v_low);
    let grid = |corner: [i64; 2]| corner.map(|n| n * GRID_NM);

    // Along the axis: through the stock, or from one face to a stop inside.
    let through = dice.chance(1, 2);
    let (from, to) = if through {
        span(stock, w)
    } else {
        let high = dice.chance(1, 2);
        from_face(dice, stock.min[w], stock.max[w], high)
    };
    let from_past = from * GRID_NM - if from == stock.min[w] { PAST_NM } else { 0 };
    let to_past = to * GRID_NM + if to == stock.max[w] { PAST_NM } else { 0 };
    let both = |flush: Vec<[i64; 2]>, reaching: Vec<[i64; 2]>| {
        (
            Shape::Prism {
                axis: w,
                outline: flush,
                from: from * GRID_NM,
                to: to * GRID_NM,
            },
            Shape::Prism {
                axis: w,
                outline: reaching,
                from: from_past,
                to: to_past,
            },
        )
    };

    // A face of the stock across `v`, and the way into the stock from it.
    let v_from_high = dice.chance(1, 2);
    let (v_face, v_in) = if v_from_high {
        (v_high, -1)
    } else {
        (v_low, 1)
    };

    if kind == Kind::Dovetail {
        // A socket open in a face across `v`, its two sides sloped.
        const SLOPES: [(i64, i64); 5] = [(1, 6), (1, 8), (1, 4), (1, 2), (1, 1)];
        let (run, rise) = dice.pick(&SLOPES);
        let scale = dice.between(1, ((v_size - 1) / rise).max(1));
        let (spread, depth) = (run * scale, (rise * scale).min(v_size - 1));
        // The slope as made, in lowest terms: the depth may have been cut
        // short to stay inside the stock.
        let shared = gcd(spread, depth);
        let (run, rise) = (spread / shared, depth / shared);
        let (low, high) = inside(dice, u_low, u_high);
        let steps = steps_past(rise);
        let lean = steps * run;
        let wider_fits = low - spread > u_low
            && high + spread < u_high
            && (high - low) * GRID_NM - 2 * lean >= GRID_NM;
        let narrower_fits = high - low - 2 * spread >= 1;
        let wider = if wider_fits && narrower_fits {
            dice.chance(1, 2)
        } else {
            wider_fits
        };
        if wider || narrower_fits {
            let out = if wider { spread } else { -spread };
            let floor = v_face + v_in * depth;
            let mouth_v = v_face * GRID_NM - v_in * steps * rise;
            // Carried on outward, the sides of a socket that is wider inside
            // lean together, and the other kind lean apart.
            let lean = if wider { lean } else { -lean };
            let (flush, reaching) = both(
                vec![
                    grid([low, v_face]),
                    grid([high, v_face]),
                    grid([high + out, floor]),
                    grid([low - out, floor]),
                ],
                vec![
                    [low * GRID_NM + lean, mouth_v],
                    [high * GRID_NM - lean, mouth_v],
                    grid([high + out, floor]),
                    grid([low - out, floor]),
                ],
            );
            let variant = match (wider, through) {
                (true, true) => "wider inside, through",
                (true, false) => "wider inside, stopped",
                (false, true) => "narrower inside, through",
                (false, false) => "narrower inside, stopped",
            };
            return (kind, variant, flush, reaching);
        }
    }

    if kind == Kind::AngledSlot && u_size >= 5 {
        // A slot from one face across `v` to the other, leaning along `u`.
        let width = dice.between(1, ((u_size - 2) / 3).max(1));
        let most = u_size - 2 - width;
        if most >= 1 {
            let lean = dice.between(1, most) * if dice.chance(1, 2) { 1 } else { -1 };
            let start = dice.between(u_low + 1 - lean.min(0), u_high - 1 - width - lean.max(0));
            let shared = gcd(lean, v_size);
            let (run, rise) = (lean / shared, v_size / shared);
            let steps = steps_past(rise);
            let (du, dv) = (steps * run, steps * rise);
            let low = [[start, v_low], [start + width, v_low]].map(grid);
            let high = [[start + width + lean, v_high], [start + lean, v_high]].map(grid);
            let (flush, reaching) = both(
                vec![low[0], low[1], high[0], high[1]],
                vec![
                    [low[0][0] - du, low[0][1] - dv],
                    [low[1][0] - du, low[1][1] - dv],
                    [high[0][0] + du, high[0][1] + dv],
                    [high[1][0] + du, high[1][1] + dv],
                ],
            );
            let variant = if through {
                "through: it splits"
            } else {
                "stopped"
            };
            return (kind, variant, flush, reaching);
        }
    }

    // A corner of the outline cut off: a miter at 45 degrees, or another
    // slope. Anything that did not fit above ends here as well.
    let u_from_high = dice.chance(1, 2);
    let (u_face, u_in) = if u_from_high {
        (u_high, -1)
    } else {
        (u_low, 1)
    };
    const SLOPES: [(i64, i64); 12] = [
        (1, 2),
        (2, 1),
        (1, 3),
        (3, 1),
        (1, 6),
        (6, 1),
        (1, 8),
        (8, 1),
        (3, 4),
        (4, 3),
        (2, 3),
        (3, 2),
    ];
    let (run, rise) = if kind == Kind::Slope {
        dice.pick(&SLOPES)
    } else {
        (1, 1)
    };
    let (kind, run, rise) = if (u_size / run).min(v_size / rise) >= 1 && kind == Kind::Slope {
        (Kind::Slope, run, rise)
    } else {
        (Kind::Miter, 1, 1)
    };
    let most = (u_size / run).min(v_size / rise);
    let scale = if dice.chance(1, 4) {
        most
    } else {
        dice.between(1, most)
    };
    let (leg_u, leg_v) = (run * scale, rise * scale);
    // The slanted face runs from `a`, on the face across `v`, to `b`, on the
    // face across `u`. Carried on past `a` it leaves the stock across `v`,
    // and past `b` across `u`.
    let a = grid([u_face + u_in * leg_u, v_face]);
    let b = grid([u_face, v_face + v_in * leg_v]);
    let (past_a, past_b) = (steps_past(rise), steps_past(run));
    let a_on = [a[0] + past_a * u_in * run, a[1] - past_a * v_in * rise];
    let b_on = [b[0] - past_b * u_in * run, b[1] + past_b * v_in * rise];
    let (flush, reaching) = both(
        vec![a, b, grid([u_face, v_face])],
        vec![a_on, b_on, [b_on[0], a_on[1]]],
    );
    let variant = match (scale == most, through) {
        (true, true) => "corner to corner, through",
        (true, false) => "corner to corner, stopped",
        (false, true) => "through",
        (false, false) => "stopped",
    };
    (kind, variant, flush, reaching)
}

/// How many cells the lattice of corpus 3 has along each axis. Plane 0 and
/// plane 5 are faces of the stock, so a box between planes 1 and 4 is
/// closed in on every side.
const LATTICE: i64 = 5;

/// What each sequence of corpus 3 is built round, by its number: sequence
/// `i` takes entry `i % 20`. Contacts that need more cuts come more often,
/// because fewer of a sequence's eight states hold them.
pub const BUILT: [&str; 20] = [
    "a closed hollow",
    "a hollow and a pocket on one edge",
    "a hollow and a pocket at one corner",
    "two hollows on one edge",
    "two hollows at one corner",
    "two pieces on one edge",
    "two pieces at one corner",
    "a cup and a lid",
    "a hollow and a pocket on one edge",
    "a hollow and a pocket at one corner",
    "two hollows on one edge",
    "two hollows at one corner",
    "two pieces on one edge",
    "two pieces at one corner",
    "a cup and a lid",
    "nothing: eight boxes of the lattice",
    "two pieces at one corner",
    "a cup and a lid",
    "nothing: eight boxes of the lattice",
    "a cup and a lid",
];

/// A span of the lattice strictly inside the stock: `1 <= a < b <= 4`.
fn closed_in(dice: &mut Dice) -> (i64, i64) {
    let a = dice.between(1, LATTICE - 2);
    (a, dice.between(a + 1, LATTICE - 1))
}

/// A span strictly inside the stock that leaves a cell of room above it:
/// `1 <= a < b <= 3`.
fn closed_in_with_room(dice: &mut Dice) -> (i64, i64) {
    let b = dice.between(2, LATTICE - 2);
    (dice.between(1, b - 1), b)
}

/// The boxes of what a sequence is built round, in planes of the lattice.
/// Each is drawn in one position; the caller turns and mirrors them all.
fn built(dice: &mut Dice, what: &str) -> Vec<GBox> {
    let whole = (0, LATTICE);
    match what {
        "a closed hollow" => vec![from_spans([
            closed_in(dice),
            closed_in(dice),
            closed_in(dice),
        ])],
        "two pieces on one edge" => {
            // Two quarters of the stock, right through it. The two quarters
            // left stand corner to corner along the line x = a, y = b.
            let (a, b) = (dice.between(1, LATTICE - 1), dice.between(1, LATTICE - 1));
            vec![
                from_spans([(0, a), (b, LATTICE), whole]),
                from_spans([(a, LATTICE), (0, b), whole]),
            ]
        }
        "two pieces at one corner" => {
            // Six of the eight parts into which the planes x = a, y = b and
            // z = c cut the stock, as four boxes. The two parts left meet
            // only at the point (a, b, c).
            let [a, b, c] = [0; 3].map(|_| dice.between(1, LATTICE - 1));
            vec![
                from_spans([(a, LATTICE), whole, (0, c)]),
                from_spans([(0, a), whole, (c, LATTICE)]),
                from_spans([(0, a), (b, LATTICE), (0, c)]),
                from_spans([(a, LATTICE), (0, b), (c, LATTICE)]),
            ]
        }
        "a cup and a lid" => {
            // A closed hollow, and everything above its top except the
            // block that stands exactly on it. The block is the lid: it
            // touches the cup along the four edges of the hollow's top and
            // nowhere else, and round each of those edges lie the lid, the
            // open air, the cup and the hollow.
            let (x, y, z) = (closed_in(dice), closed_in(dice), closed_in(dice));
            let above = (z.1, LATTICE);
            vec![
                from_spans([x, y, z]),
                from_spans([whole, (0, y.0), above]),
                from_spans([whole, (y.1, LATTICE), above]),
                from_spans([(0, x.0), y, above]),
                from_spans([(x.1, LATTICE), y, above]),
            ]
        }
        "nothing: eight boxes of the lattice" => Vec::new(),
        _ => {
            // A closed hollow, and a second box that starts where the
            // hollow ends along X and along Y. Along Z it has the hollow's
            // own span, and shares an edge with it, or starts where the
            // hollow ends, and shares one corner. A pocket runs on to the
            // face of the stock across X; a second hollow stops short.
            let (x, y, z) = (
                closed_in_with_room(dice),
                closed_in_with_room(dice),
                closed_in_with_room(dice),
            );
            let pocket = what.starts_with("a hollow and a pocket");
            let on_an_edge = what.ends_with("on one edge");
            let limit = if pocket { LATTICE } else { LATTICE - 1 };
            let second = [
                if pocket {
                    (x.1, LATTICE)
                } else {
                    (x.1, dice.between(x.1 + 1, LATTICE - 1))
                },
                (y.1, dice.between(y.1 + 1, limit)),
                if on_an_edge {
                    z
                } else {
                    (z.1, dice.between(z.1 + 1, limit))
                },
            ];
            vec![from_spans([x, y, z]), from_spans(second)]
        }
    }
}

/// One more box of the lattice, anywhere: along each axis one cell, half the
/// time, or a run from a face, the whole axis, or two cells inside. A box
/// of more than 15 of the 125 cells is drawn again.
fn filler(dice: &mut Dice) -> (&'static str, GBox) {
    loop {
        let mut whole_axes = 0;
        let mut cells = 1;
        let spans = [0; 3].map(|_| {
            let span = match dice.below(8) {
                0..=3 => {
                    let at = dice.between(0, LATTICE - 1);
                    (at, at + 1)
                }
                4 => (0, dice.between(1, LATTICE - 1)),
                5 => (dice.between(1, LATTICE - 1), LATTICE),
                6 => (0, LATTICE),
                _ => {
                    let at = dice.between(1, LATTICE - 3);
                    (at, at + 2)
                }
            };
            whole_axes += usize::from(span == (0, LATTICE));
            cells *= span.1 - span.0;
            span
        });
        if cells > 15 {
            continue;
        }
        let closed = spans.iter().all(|span| span.0 > 0 && span.1 < LATTICE);
        let variant = match (whole_axes, closed) {
            (0, true) => "closed in",
            (0, false) => "open in a face",
            _ => "right through",
        };
        return (variant, from_spans(spans));
    }
}

impl Sequence {
    /// Sequence `index` of corpus 3: one box and eight box cuts on a lattice
    /// of 5 x 5 x 5 cells, built to leave closed hollows, and pieces and
    /// hollows that touch something along an edge only or at a corner only.
    ///
    /// The stock is drawn as in corpus 1. Four planes are drawn inside it
    /// across each axis, on the 1/64 in grid, and every cut is a box
    /// between planes of that lattice. What the sequence is built round is
    /// [`BUILT`]`[index % 20]`: one to five boxes, turned and mirrored as
    /// drawn. The other cuts are boxes of the lattice drawn anywhere. The
    /// built boxes come in a drawn order, the last of them at a drawn place
    /// among the eight cuts, and the others anywhere before it.
    ///
    /// Where the sequence is built round two hollows, or a hollow and a
    /// pocket, a box drawn anywhere is drawn again if it shares volume or
    /// some area of a face with one of the two built boxes: it would open a
    /// hollow or join the two. It may touch them along an edge or at a
    /// corner. The first census, taken from the reference alone before any
    /// kernel was run on the corpus, had two hollows on one edge in 13
    /// states and at one corner in 24, because most boxes drawn anywhere
    /// did one or the other.
    fn draw_built(index: u64) -> Self {
        let mut dice = Dice::for_sequence(SEED, 3, index);
        let half_width = dice.between(8, 112);
        let half_thickness = dice.between(4, 48);
        let length = dice.between(32, 768);
        let stock = GBox::new(
            [-half_width, -half_thickness, 0],
            [half_width, half_thickness, length],
        );
        let planes: [Vec<i64>; 3] = [0, 1, 2].map(|axis| {
            let (low, high) = span(&stock, axis);
            let mut planes = vec![low, high];
            while planes.len() < LATTICE as usize + 1 {
                let plane = dice.between(low + 1, high - 1);
                if !planes.contains(&plane) {
                    planes.push(plane);
                }
            }
            planes.sort_unstable();
            planes
        });

        let what = BUILT[(index % 20) as usize];
        let mut boxes = built(&mut dice, what);
        // Turned: axis `n` of the drawing becomes axis `turn[n]`. Mirrored:
        // plane `p` across an axis becomes plane `5 - p`.
        let mut turn = [0, 1, 2];
        dice.shuffle(&mut turn);
        let mirror = [0; 3].map(|_| dice.chance(1, 2));
        for one in &mut boxes {
            let (mut min, mut max) = ([0; 3], [0; 3]);
            for (drawn, axis) in turn.into_iter().enumerate() {
                (min[axis], max[axis]) = if mirror[axis] {
                    (LATTICE - one.max[drawn], LATTICE - one.min[drawn])
                } else {
                    (one.min[drawn], one.max[drawn])
                };
            }
            *one = GBox::new(min, max);
        }
        dice.shuffle(&mut boxes);

        // Where the built boxes go among the eight cuts.
        let mut places: Vec<usize> = Vec::new();
        if !boxes.is_empty() {
            let last = dice.between(boxes.len() as i64, CUTS as i64) as usize - 1;
            let mut earlier: Vec<usize> = (0..last).collect();
            dice.shuffle(&mut earlier);
            places.extend(&earlier[..boxes.len() - 1]);
            places.sort_unstable();
            places.push(last);
        }

        let keeps_clear =
            what.starts_with("two hollows") || what.starts_with("a hollow and a pocket");
        let all_built = boxes.clone();
        let mut built_boxes = boxes.into_iter();
        let cuts = (0..CUTS)
            .map(|number| {
                let (kind, variant, lattice) = if places.contains(&number) {
                    let one = built_boxes
                        .next()
                        .expect("a built box for each of its places");
                    (Kind::Built, what, one)
                } else {
                    let (variant, one) = loop {
                        let (variant, one) = filler(&mut dice);
                        let clear = all_built
                            .iter()
                            .all(|built| !matches!(one.meets(built), Some(2 | 3)));
                        if clear || !keeps_clear {
                            break (variant, one);
                        }
                    };
                    (Kind::Filler, variant, one)
                };
                let grid = GBox::new(
                    [0, 1, 2].map(|axis| planes[axis][lattice.min[axis] as usize]),
                    [0, 1, 2].map(|axis| planes[axis][lattice.max[axis] as usize]),
                );
                Cut {
                    kind,
                    variant,
                    grid: Some(grid),
                    flush: Shape::Box(in_nm(&grid)),
                    past: Shape::Box(past(&grid, &stock)),
                }
            })
            .collect();
        Self {
            corpus: 3,
            index,
            stock,
            cuts,
        }
    }
}

impl Sequence {
    /// Sequence `index` of corpus 1, 2 or 3.
    pub fn draw(corpus: u64, index: u64) -> Self {
        if corpus == 3 {
            return Self::draw_built(index);
        }
        let mut dice = Dice::for_sequence(SEED, corpus, index);
        // In a part's own frame, to the nearest step: centred across the
        // width and the thickness, standing on its bottom end. From 1/4 in
        // to 3 1/2 in wide, 1/8 in to 1 1/2 in thick, 1/2 in to 12 in long.
        let half_width = dice.between(8, 112);
        let half_thickness = dice.between(4, 48);
        let length = dice.between(32, 768);
        let stock = GBox::new(
            [-half_width, -half_thickness, 0],
            [half_width, half_thickness, length],
        );
        let mut cuts: Vec<Cut> = Vec::with_capacity(CUTS);
        let mut boxes = Vec::new();
        for number in 0..CUTS {
            let slanted = cuts.iter().any(|cut| cut.grid.is_none());
            let prism = corpus == 2 && (dice.chance(1, 2) || (number == CUTS - 1 && !slanted));
            if prism {
                let (kind, variant, flush, past) = draw_prism(&mut dice, &stock);
                cuts.push(Cut {
                    kind,
                    variant,
                    grid: None,
                    flush,
                    past,
                });
            } else {
                let (kind, variant, grid) = draw_box(&mut dice, &stock, &boxes);
                boxes.push(grid);
                cuts.push(Cut {
                    kind,
                    variant,
                    grid: Some(grid),
                    flush: Shape::Box(in_nm(&grid)),
                    past: Shape::Box(past(&grid, &stock)),
                });
            }
        }
        Self {
            corpus,
            index,
            stock,
            cuts,
        }
    }

    /// The stock with the first `cuts` cuts removed, as one difference.
    pub fn tree(&self, form: Form, cuts: usize) -> Solid {
        Solid::Difference(
            Box::new(cuboid(&in_nm(&self.stock)).into()),
            self.cuts[..cuts]
                .iter()
                .map(|cut| cut.shape(form).solid())
                .collect(),
        )
    }

    /// With `whole` unset, the hash is the one the first run of the spike
    /// pinned. It left out the way each kind was made, which the table
    /// counts, and the box in grid steps, which the reference reads.
    fn hash_into(&self, hash: &mut Hash, whole: bool) {
        hash.whole(self.index as i64);
        let stock = self.stock;
        stock
            .min
            .iter()
            .chain(&stock.max)
            .for_each(|n| hash.whole(*n));
        for cut in &self.cuts {
            hash.bytes(cut.kind.name().as_bytes());
            if whole {
                hash.bytes(b"|");
                hash.bytes(cut.variant.as_bytes());
                match &cut.grid {
                    Some(grid) => {
                        hash.bytes(b"|g");
                        grid.min
                            .iter()
                            .chain(&grid.max)
                            .for_each(|n| hash.whole(*n));
                    }
                    None => hash.bytes(b"|-"),
                }
            }
            cut.flush.hash_into(hash);
            cut.past.hash_into(hash);
        }
    }
}

/// The hash that names the first `count` sequences of a corpus: the stock,
/// and for each cut its kind, the way the kind was made, the box in grid
/// steps that the reference reads, and every corner of the cutter in both
/// forms.
pub fn corpus_hash(corpus: u64, count: u64) -> u64 {
    let mut hash = Hash::new();
    for index in 0..count {
        Sequence::draw(corpus, index).hash_into(&mut hash, true);
    }
    hash.finish()
}

/// The hash as the first run of the spike took it: the stock, each cut's
/// kind and every corner of the cutter in both forms. Kept so that the
/// numbers pinned then still show that corpus 1 and corpus 2 are what they
/// were.
pub fn corpus_hash_of_the_first_run(corpus: u64, count: u64) -> u64 {
    let mut hash = Hash::new();
    for index in 0..count {
        Sequence::draw(corpus, index).hash_into(&mut hash, false);
    }
    hash.finish()
}

/// The hash of one sequence, with everything in it or with the coverage of
/// the first run: for the test of what the two cover.
pub fn sequence_hash(sequence: &Sequence, whole: bool) -> u64 {
    let mut hash = Hash::new();
    sequence.hash_into(&mut hash, whole);
    hash.finish()
}

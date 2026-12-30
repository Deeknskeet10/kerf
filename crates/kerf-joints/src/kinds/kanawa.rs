// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The keyed scarf, kanawa tsugi: two timbers of one size joined end to
//! end on a long slope with a hook at its middle, a tongue at each tip
//! seated under a lip on the other timber, and a key driven through the
//! hole between the hooks.
//!
//! # How it is cut, and what holds it
//!
//! JAANUS ("kanawatsugi", read on 30 December 2026 at
//! <https://www.aisf.or.jp/~jaanus/deta/k/kanawatsugi.htm>) calls it an
//! oblique, housed, rabbeted, half-blind tenoned scarf: "Therefore, the end
//! with the inverted T-tenon on the corresponding piece must be inserted in
//! a lengthwise direction", and a draw pin, komisen, "is driven through the
//! opening provided in the center to lock the joints".
//!
//! The joint is drawn on one plane, the timbers' length and the axis
//! *across the scarf*, and pushed square along the third axis, the *key
//! axis*, the way the key is driven (ADR 0022: nothing slants two ways).
//! On that plane, measured from the middle of the joint (on the joint line,
//! half way across):
//!
//! - Two parallel scarf faces run along the slope, the key's width apart
//!   across it. The part picked first lies on one side of them, the other
//!   on the other.
//! - At the middle each timber has a hook, a face square to the slope; the
//!   two hooks stand the key's length apart along the slope, and the square
//!   hole they leave between the faces is the key's.
//! - At each timber's tip a tongue, as long as the `tongue` setting, seats
//!   under a lip of the other timber. Its top is level, as high from the
//!   middle as the faces are apart across the timbers.
//! - Stub tenons, one at each end, stand down from each tongue through the
//!   other timber's lip, so that the timbers cannot slide apart along the
//!   key axis. Kumiki's default has them
//!   (`kumiki/joints/workshop/splice/rebated_oblique_and_dadoed_scarf_joint.py`,
//!   MPL-2.0, commit `48d8048`, whose layout this follows; no code is
//!   ported).
//!
//! The slope is such that its sine is the key's width over the scarf's
//! length, tip to tip, so that each face crosses the middle of the timbers
//! at a tip (Kumiki's layout). Kerf makes it a whole step of nanometres,
//! (run, rise), the nearest with a run of at most [`MOST_RUN`], and lays
//! every corner of the faces, the hooks and the key at whole steps of it
//! from the middle: the faces each timber shares with the other or with the
//! key are then one plane exactly. The key's sides are whole steps too,
//! the nearest to its settings; the lists give them rounded up to a whole
//! nanometre. The tips and the tongues' ends are square cuts on the 1/64 in
//! grid.
//!
//! How it comes apart, the key out first along the key axis: the part
//! picked first is drawn back along its own length by the tongue's length.
//! The scarf faces open as it goes, the tongues slide off the lips, and the
//! hooks close on the empty hole, by the tongue's length times the cosine
//! of the slope; so the key must be at least that long along the slope,
//! and is refused otherwise. Then it lifts away from the other's scarf
//! face, across the scarf, by the timbers' size that way. With the key in,
//! the first move runs into it: the key locks the joint.
//!
//! # Its sizes
//!
//! The Hokkaido Forest Products Research Institute's tensile tests (Toda
//! Masahiko, 林産試験場報 No. 541, 2012, read on 30 December 2026 at
//! <https://www.hro.or.jp/upload/10827/21202031016.pdf>) cut kanawa joints
//! in sugi 120 mm across the scarf and h deep along the key. Its Table 1
//! gives five: h 150, 180, 180, 240 and 300 mm, joint lengths L 300, 360,
//! 480, 480 and 600 mm, so L is twice h in four; and of KN-1836 and
//! KN-1848, one depth and two lengths, "継手長さが長くなっても耐力は向上
//! していなかった" (the longer joint was no stronger). Its section 4.2, on
//! the kanawa joint, works the key's crushing out as "栓圧縮：P=b'×h×F'c90"
//! with "b'：栓の幅（15mm）" (b', the key's width, 15 mm): b' x h is the
//! face each hook bears on, so 15 mm is both the key's size across the
//! slope and the hook's depth. It goes on: "材せいが180mm以上の場合の破壊
//! 形態は栓の横圧縮" (where the depth is 180 mm or more the joint fails by
//! the key crushing across its grain), and the tensile strength "継手長さ
//! にはよらず，栓の長さ，すなわち材せいで決定する" (is set not by the
//! joint's length but by the key's length, that is, the depth). Its keys
//! are oak: "栓および込栓はカシである". Its Fig. 2 draws the key (栓)
//! standing through the depth, 15 mm one way and 24 mm at its head
//! narrowing to 18 mm at its foot the other, and marks 15 at the ends of
//! the timbers. (The "e" and "f" of 15 mm in its section 4.3 are of the
//! other joint it tested, the okkake daisen tsugi, where the same 15 at
//! the ends is the mechigai's size across the timber.)
//!
//! So Kerf's defaults, W being the timbers' size across the scarf and h
//! their size along the key:
//!
//! - The scarf is 2 h long, the length the report's tests used (it is not
//!   a rule: a longer joint tested no stronger), but never shorter than
//!   2 W, Kerf's own floor, so that a scarf across a wide, thin board
//!   still has room for its hooks and tongues.
//! - The key is W/8 wide across the slope, the report's b', 15 of 120, and
//!   3 W/20 long along it, the report's 18 of 120 at the key's foot. A real
//!   key is tapered a little so that it draws the joint tight; Kerf draws
//!   it and its hole straight, at its foot's size, and lists its blank at
//!   its head's, W/5, the report's 24 of 120, to be tapered to the hole.
//! - The tongues are W/8 long: the 15 the report's Fig. 2 marks at the
//!   ends, read as the tongue's length. That is a reading, not a figure
//!   the report states.
//! - A key narrower than 1/4 in, or a tongue shorter, is warned of: Kerf's
//!   own figure, for a hook or a tongue too small to cut true. The
//!   report's joints are in timbers 120 mm across.
//! - The stub tenons are W/5 wide, Kumiki's, but no wider than a third of
//!   h, Kerf's own cap after the third Kumiki gives a stub tenon splice's
//!   stub: the report's 15 of 120 is measured across the scarf and does not
//!   say how wide its stubs are along the key.
//! - Each is rounded to the nearest 1/16 in, a half going down, and is at
//!   least 1/16 in.
//!
//! The report's profile is drawn in plan across the timbers' 120 mm width
//! with the key standing through their depth, so the default runs the
//! scarf across the thickness and drives the key along the width; but
//! where that would leave the default key under 1/4 in, across the width
//! (Kerf's own rule, in [`runs_across_thickness`]).
//!
//! The key is made, and listed as the blank to cut: as wide across the
//! slope as its hole, as long along it as its head (or its hole, if that
//! is longer), and 1 in longer than the timbers are deep along it, to be
//! driven home and sawn off flush, as the wedges of the nuki and the wedged
//! half dovetail are (Kerf's own allowance).

use kerf_core::{Axis, Direction, Face, Joint, Length, Value};
use kerf_geom::{Extent, Solid};

use crate::boxes::{REACH, size, solid, step};
use crate::made_up::{inches_64, stock};
use crate::{
    Accessory, Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param,
    ParamKind, PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, says,
};

use super::splice::{Ends, Plane, end_to_end, end_to_end_of, ends, fault};
use super::{SIXTEENTH, WHOLE, case, nearest_sixteenth, refusal, set_length, set_toggle};

/// The keyed oblique scarf.
#[derive(Debug, Clone, Copy, Default)]
pub struct Kanawa;

/// The most the run of the slope's step may be, in nanometres.
const MOST_RUN: i64 = 1024;

/// 1 in, how much longer than the timbers are deep along it the key is
/// cut, to be driven home and sawn off flush: Kerf's own, as for a wedge.
const KEY_ALLOWANCE: Length = Length::from_nm(Length::NM_PER_INCH);

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const LENGTH: &str = "length";
const KEY: &str = "key";
const KEY_LONG: &str = "key-length";
const TONGUE: &str = "tongue";
const STUBS: &str = "stubs";
const STUB: &str = "stub";
const ACROSS: &str = "across";
const FLIP: &str = "other-face";

const THICKNESS: &str = "thickness";
const WIDTH: &str = "width";

const JOINS: &str = "A keyed scarf joins two timbers of one size end to end.";

/// 1/4 in, the smallest key or tongue Kerf does not warn of: Kerf's own,
/// for a hook or a tongue too small to cut true.
const SMALLEST: Length = Length::from_nm(Length::NM_PER_INCH / 4);

const ACROSS_CHOICES: &[Choice] = &[
    Choice {
        key: THICKNESS,
        label: "Across the thickness, the key driven through the width",
    },
    Choice {
        key: WIDTH,
        label: "Across the width, the key driven through the thickness",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: LENGTH,
        label: "Scarf length",
        help: "From the tip of one timber's scarf to the tip of the other's. Each timber is cut \
               half of it longer than it is drawn. Twice the timbers' size along the key, the \
               length the tests in Hokkaido used; a longer joint tested no stronger, its \
               strength set by the key's length. Never less than twice their size across the \
               scarf, Kerf's own floor.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: KEY,
        label: "Key width",
        help: "How wide the key is across the slope, which is how deep each hook is. From tests \
               in Hokkaido: an eighth of the timbers' size across the scarf. Under 1/4 in is \
               warned of.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: KEY_LONG,
        label: "Key length",
        help: "How long the key's hole is along the slope, between the hooks. It must be at \
               least as long as the tongues, or the timbers cannot be drawn apart. From tests \
               in Hokkaido, whose key is 18 mm at its foot and 24 mm at its head on a 120 mm \
               timber: three twentieths of the timbers' size across the scarf at the foot, a \
               fifth at the head. Kerf draws the key straight at the foot's size and lists its \
               blank at the head's: taper it from the one to the other, so that it draws the \
               joint tight.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TONGUE,
        label: "Tongue length",
        help: "How far each timber's tip reaches under the lip of the other. An eighth of the \
               timbers' size across the scarf: the 15 mm the drawing of the tests in Hokkaido \
               marks at the ends of a 120 mm timber, read as the tongue's length. Under 1/4 in \
               is warned of.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: STUBS,
        label: "Stub tenons",
        help: "A stub tenon down from each tongue through the other timber's lip, so that the \
               timbers cannot slide apart along the key. Without them, nothing holds them that \
               way.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: STUB,
        label: "Stub tenon width",
        help: "How wide each stub tenon is along the key. Kumiki's rule: a fifth of the timbers' \
               size across the scarf, but no more than a third of their size along the key.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: ACROSS,
        label: "Scarf runs",
        help: "Which way across the timbers the scarf runs, the key driven square to it. As in \
               the tests in Hokkaido, across the thickness with the key through the deeper \
               width, where the stock is large enough; where that would leave the key under 1/4 \
               in wide, across the width.",
        group: "",
        kind: ParamKind::Choice(ACROSS_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: FLIP,
        label: "Turn the scarf over",
        help: "Turns the slope over, so that the part picked first lies on the other side of it.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
];

/// The sizes a joint is cut to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sizes {
    /// From the tip of one timber's scarf to the tip of the other's.
    pub length: Length,
    /// The key's width across the slope, as set.
    pub key: Length,
    /// The key's length along the slope, as set.
    pub key_long: Length,
    /// How long each tongue is along the timbers.
    pub tongue: Length,
    /// How wide the stub tenons are, if there are any.
    pub stub: Option<Length>,
}

/// The slope of the scarf faces as a step of whole nanometres, (run,
/// rise), for a key `key` wide in a scarf `length` from tip to tip: its
/// sine is the key over the length. The last convergent of the tangent's
/// continued fraction whose run is at most [`MOST_RUN`]. Nothing if the
/// key is not narrower than the scarf is long, or the slope is flatter
/// than one in [`MOST_RUN`].
pub(crate) fn slope(key: Length, length: Length) -> Option<(i64, i64)> {
    let (s, l) = (i128::from(key.nm()), i128::from(length.nm()));
    if s <= 0 || l <= s {
        return None;
    }
    let (mut p, mut q) = (s, isqrt(l * l - s * s));
    if q == 0 {
        return None;
    }
    let (mut h0, mut h1, mut k0, mut k1) = (0_i128, 1_i128, 1_i128, 0_i128);
    let mut best = None;
    while q != 0 {
        let a = p / q;
        let (h2, k2) = (a * h1 + h0, a * k1 + k0);
        if k2 > i128::from(MOST_RUN) {
            break;
        }
        if h2 > 0 {
            best = Some((k2, h2));
        }
        (h0, h1, k0, k1) = (h1, h2, k1, k2);
        (p, q) = (q, p - a * q);
    }
    let (run, rise) = best?;
    Some((i64::try_from(run).ok()?, i64::try_from(rise).ok()?))
}

/// The whole square root, rounded down.
fn isqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    // Newton's method from above.
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// `run² + rise²`.
fn norm((run, rise): (i64, i64)) -> i128 {
    i128::from(run) * i128::from(run) + i128::from(rise) * i128::from(rise)
}

/// Half a size in steps of the slope: the `j` for which `2 j` steps come
/// nearest `size`, at least 1.
pub(crate) fn half_steps(size: Length, e: (i64, i64)) -> i64 {
    let n = norm(e);
    let s = i128::from(size.nm());
    let target = s * s;
    let low = isqrt(target / (4 * n));
    let off = |j: i128| (4 * j * j * n - target).abs();
    let j = [low, low + 1]
        .into_iter()
        .filter(|j| *j >= 1)
        .min_by_key(|j| off(*j))
        .unwrap_or(1);
    i64::try_from(j).unwrap_or(1)
}

/// `2 j` steps of the slope, rounded up to a whole nanometre.
pub(crate) fn steps_long(j: i64, e: (i64, i64)) -> Length {
    let square = 4 * i128::from(j) * i128::from(j) * norm(e);
    let root = isqrt(square);
    let up = if root * root == square {
        root
    } else {
        root + 1
    };
    Length::from_nm(i64::try_from(up).unwrap_or(i64::MAX))
}

/// Why a layout does not fit, found before any solid is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Misfit {
    /// The key is not narrower than the scarf is long.
    Long,
    /// The slope would be flatter than one in [`MOST_RUN`].
    Flat,
    /// The hooks and the tongues do not fit in the scarf.
    Room,
    /// The tongues are as high as half the timbers: no lip below them.
    Lip,
    /// With the key out, the hooks close before the tongues are free.
    Draw,
}

/// The whole-step layout of a joint.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steps {
    /// The slope's step, (run, rise).
    pub e: (i64, i64),
    /// Half the key's length along the slope, in steps.
    pub along: i64,
    /// Half its width across it, in steps.
    pub across: i64,
    /// How high the tongues stand from the middle, across the timbers.
    pub height: i64,
}

/// The layout of a joint in timbers `deep` across the scarf, or why it
/// does not fit.
pub(crate) fn layout(sizes: &Sizes, deep: Length) -> Result<Steps, Misfit> {
    if sizes.key >= sizes.length {
        return Err(Misfit::Long);
    }
    let e = slope(sizes.key, sizes.length).ok_or(Misfit::Flat)?;
    let (run, rise) = e;
    let n = norm(e);
    let along = half_steps(sizes.key_long, e);
    let across = half_steps(sizes.key, e);
    // The hooks' corners reach `along run + across rise` either side of the
    // middle, along the timbers.
    let reach = i128::from(along) * i128::from(run) + i128::from(across) * i128::from(rise);
    let shortest = i128::from(sizes.length.nm() / 2);
    if reach + i128::from(sizes.tongue.nm()) >= shortest {
        return Err(Misfit::Room);
    }
    // The faces are `2 across n / run` apart, measured across the timbers.
    let height = 2 * i128::from(across) * n / i128::from(run);
    let mid = i128::from(deep.nm() / 2);
    if height >= mid.min(i128::from(deep.nm()) - mid) {
        return Err(Misfit::Lip);
    }
    // Drawn apart by the tongue's length, the hooks close by that times
    // run / sqrt(n); the key leaves 2 along sqrt(n) between them.
    if i128::from(sizes.tongue.nm()) * i128::from(run) > 2 * i128::from(along) * n {
        return Err(Misfit::Draw);
    }
    Ok(Steps {
        e,
        along,
        across,
        height: i64::try_from(height).map_err(|_| Misfit::Lip)?,
    })
}

/// The joint laid out on its plane.
#[derive(Debug, Clone)]
pub(crate) struct Shapes {
    /// The wood of the part picked first, from its tip to past the other's.
    pub first: Vec<Solid>,
    /// The other's, from its tip to past the first's.
    pub second: Vec<Solid>,
    /// The key, through the timbers, flush with both faces.
    pub key: Solid,
    /// How far each part grows: the first, then the second.
    pub grows: [Length; 2],
    /// The whole-step layout.
    pub steps: Steps,
}

/// The pieces of the joint between `ends`, the cut axis looking along `up`
/// from the part picked first's side of the scarf to the other's.
pub(crate) fn shapes(ends: &Ends, up: Direction, sizes: &Sizes) -> Result<Shapes, Says> {
    let deep = size(ends.one, up.axis);
    let found = layout(sizes, deep).map_err(|_| fault())?;
    let Steps {
        e: (run, rise),
        along: ja,
        across: jb,
        height: d,
    } = found;
    let plane = Plane::of(ends, up);
    let w = plane.w;
    let (w_lo, w_hi) = (ends.one.min.along(w), ends.one.max.along(w));
    let mid = deep.nm() / 2;
    let (v_lo, v_hi) = (-mid, deep.nm() - mid);
    let r = REACH.nm();
    let u1 = sizes.length.nm() / 2;
    let u2 = sizes.length.nm() - u1;
    let dd = sizes.tongue.nm();
    // A point given as u, into the first part from the joint line, and v,
    // up the cut axis from the middle.
    let at = |u: i64, v: i64| (-u, mid + v);
    // A box given the same way, and its span along the key axis.
    let region = |u: (i64, i64), v: (i64, i64), across: (Length, Length)| -> Extent {
        let mut found = ends.span(Length::from_nm(-u.1), Length::from_nm(-u.0));
        let (a, b) = (
            step(plane.base, Length::from_nm(mid + v.0), up),
            step(plane.base, Length::from_nm(mid + v.1), up),
        );
        found.min = found.min.with(up.axis, a.min(b)).with(w, across.0);
        found.max = found.max.with(up.axis, a.max(b)).with(w, across.1);
        found
    };
    let full = (
        Length::from_nm(w_lo.nm() - r),
        Length::from_nm(w_hi.nm() + r),
    );
    let stub_w = sizes.stub.map(|stub| {
        let lo = w_lo.nm() + (w_hi.nm() - w_lo.nm() - stub.nm()).div_euclid(2);
        (Length::from_nm(lo), Length::from_nm(lo + stub.nm()))
    });
    // The key's corners, `ja` steps along the slope and `jb` across it
    // either way from the middle: low on the first's hook, low on the
    // second's, high on the second's, high on the first's.
    let a = (rise * jb - run * ja, -rise * ja - run * jb);
    let b = (run * ja + rise * jb, rise * ja - run * jb);
    let c = (run * ja - rise * jb, rise * ja + run * jb);
    let dk = (-run * ja - rise * jb, run * jb - rise * ja);
    let p = |q: (i64, i64)| at(q.0, q.1);
    let below = at(0, v_lo - 8 * r);
    let above = at(0, v_hi + 8 * r);
    let left = at(-u1 - 8 * r, 0);
    let right = at(u2 + 8 * r, 0);
    let box_of = |extent: Extent| solid(extent).map_err(|_| fault());
    let cover = |from, to, inside, bounds| plane.cover(p(from), p(to), inside, bounds);
    let tall = (v_lo - r, v_hi + r);

    // The first part: below the lower face; between the faces as far as
    // its hook; its tongue at its tip; its lip over the other's tongue; its
    // stub through the other's lip.
    let mut first = vec![
        cover(a, b, below, region((-u1 + dd, u2), tall, full))?,
        Solid::Intersection(vec![
            cover(dk, c, below, region((-u1 + dd, u2), tall, full))?,
            cover(dk, a, left, region((-u1 + dd, u2), tall, full))?,
        ]),
        cover(dk, c, below, region((-u1, -u1 + dd), (-d, v_hi + r), full))?,
    ];
    let lip = box_of(region((u2 - dd, u2), (d, v_hi + r), full))?;
    let second_stub = stub_w.map(|across| region((u2 - dd, u2), (d, v_hi + 2 * r), across));
    first.push(match second_stub {
        Some(stub) => Solid::Difference(Box::new(lip), vec![box_of(stub)?]),
        None => lip,
    });
    let first_stub = stub_w.map(|across| region((-u1, -u1 + dd), (v_lo - 2 * r, -d), across));
    if let Some(stub) = first_stub {
        first.push(box_of(stub)?);
    }

    // The other part, the same turned half round.
    let mut second = vec![
        cover(dk, c, above, region((-u1, u2 - dd), tall, full))?,
        Solid::Intersection(vec![
            cover(a, b, above, region((-u1, u2 - dd), tall, full))?,
            cover(b, c, right, region((-u1, u2 - dd), tall, full))?,
        ]),
        cover(a, b, above, region((u2 - dd, u2), (v_lo - r, d), full))?,
    ];
    let lip = box_of(region((-u1, -u1 + dd), (v_lo - r, -d), full))?;
    second.push(match first_stub {
        Some(stub) => Solid::Difference(Box::new(lip), vec![box_of(stub)?]),
        None => lip,
    });
    if let Some(stub) = second_stub {
        second.push(box_of(stub)?);
    }

    let key = plane.prism(&[p(a), p(b), p(c), p(dk)], w_lo, w_hi)?;
    Ok(Shapes {
        first,
        second,
        key,
        grows: [Length::from_nm(u1), Length::from_nm(u2)],
        steps: found,
    })
}

/// The joint laid out in the part picked first's frame.
#[derive(Debug, Clone, Copy)]
struct Frame {
    ends: Ends,
    /// From the first part's side of the scarf to the other's.
    up: Direction,
    /// The key axis.
    key_axis: Axis,
    /// The timbers' size across the scarf, then along the key.
    across: Length,
    along_key: Length,
}

/// Kerf's own rule for which way the scarf runs when it is not set: across
/// the thickness, the key through the width, as in the Hokkaido tests,
/// unless the default key, an eighth of the thickness, would then be under
/// [`SMALLEST`].
fn runs_across_thickness(ends: &Ends) -> bool {
    share(size(ends.one, Axis::Y), 1, 8) >= SMALLEST
}

fn frame(site: &Site, thickness: bool, flip: bool) -> Result<Frame, Says> {
    let ends = ends(site, JOINS)?;
    let (cut, key_axis) = if thickness {
        (Axis::Y, Axis::X)
    } else {
        (Axis::X, Axis::Y)
    };
    Ok(Frame {
        ends,
        up: if flip {
            Direction::plus(cut)
        } else {
            Direction::minus(cut)
        },
        key_axis,
        across: size(ends.one, cut),
        along_key: size(ends.one, key_axis),
    })
}

fn frame_of(site: &Site, values: &Values) -> Result<Frame, Says> {
    frame(
        site,
        values.choice(ACROSS) != Some(WIDTH),
        values.toggle(FLIP).unwrap_or(false),
    )
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        length: length(LENGTH),
        key: length(KEY),
        key_long: length(KEY_LONG),
        tongue: length(TONGUE),
        stub: values.toggle(STUBS).unwrap_or(true).then(|| length(STUB)),
    }
}

/// `top` over `bottom` of `of`, to the nearest 1/16 in, and at least 1/16
/// in.
fn share(of: Length, top: i64, bottom: i64) -> Length {
    nearest_sixteenth(Length::from_nm(of.nm() * top / bottom)).max(SIXTEENTH)
}

impl JointKind for Kanawa {
    fn key(&self) -> &'static str {
        "kanawa"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Keyed scarf"
    }

    fn about(&self) -> &'static str {
        "The kanawa tsugi: two timbers of one size joined end to end on a long slope with a \
         hook at its middle. Each timber's tip is a tongue that seats under a lip on the other, stub tenons keep \
         them from sliding sideways, and a key driven through the hole between the hooks locks \
         the joint against pulling apart. One timber is set on the other and slid home along \
         its length, then the key is driven. A real key is tapered a little so that it draws \
         the joint tight; Kerf draws it straight and lists the blank to taper it from. Cut the \
         key from a hard wood. Each timber is cut half the scarf longer than it is drawn."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        ends(site, JOINS).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(ends) = ends(site, JOINS) else {
            return Values::default();
        };
        let across = match joint.setting(ACROSS) {
            Some(Value::Choice(choice)) if choice == WIDTH => WIDTH,
            Some(Value::Choice(choice)) if choice == THICKNESS => THICKNESS,
            _ if runs_across_thickness(&ends) => THICKNESS,
            _ => WIDTH,
        };
        let flip = set_toggle(joint, FLIP);
        let stubs = set_toggle(joint, STUBS);
        let Ok(frame) = frame(site, across == THICKNESS, flip.unwrap_or(false)) else {
            return Values::default();
        };
        let (wide, deep) = (frame.across, frame.along_key);
        let least = Length::SIXTY_FOURTH_INCH;
        let below = |most: Length| Limits::Length {
            least,
            most: Length::from_nm(most.nm() - least.nm()).max(least),
        };
        let [first_long, second_long] = frame.ends.lengths();
        let longest = Length::from_nm(2 * first_long.min(second_long).nm());
        let length_of = |key: &'static str, worked: Length, limits: Limits, applies: bool| {
            let set = set_length(joint, key);
            Resolved {
                key,
                value: Value::Length(set.unwrap_or(worked)),
                set: set.is_some(),
                limits,
                applies,
            }
        };
        let toggle_of = |key: &'static str, set: Option<bool>, worked: bool| Resolved {
            key,
            value: Value::Toggle(set.unwrap_or(worked)),
            set: set.is_some(),
            limits: Limits::None,
            applies: true,
        };
        let length = nearest_sixteenth(Length::from_nm(2 * deep.nm().max(wide.nm())));
        let with_stubs = stubs.unwrap_or(true);
        Values(vec![
            length_of(LENGTH, length, below(longest), true),
            length_of(KEY, share(wide, 1, 8), below(wide), true),
            length_of(KEY_LONG, share(wide, 3, 20), below(longest), true),
            length_of(TONGUE, share(wide, 1, 8), below(longest), true),
            toggle_of(STUBS, stubs, true),
            length_of(
                STUB,
                share(wide, 1, 5).min(share(deep, 1, 3)),
                below(deep),
                with_stubs,
            ),
            Resolved {
                key: ACROSS,
                value: Value::Choice(across.to_owned()),
                set: joint.setting(ACROSS).is_some(),
                limits: Limits::None,
                applies: true,
            },
            toggle_of(FLIP, flip, false),
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(frame) = frame_of(site, values) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let sizes = sizes(values);
        let wrong = |about, says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        let positive = [
            (
                LENGTH,
                sizes.length,
                "The scarf's length must be more than nothing.",
            ),
            (KEY, sizes.key, "The key must be more than nothing wide."),
            (
                KEY_LONG,
                sizes.key_long,
                "The key must be more than nothing long.",
            ),
            (
                TONGUE,
                sizes.tongue,
                "The tongues must be more than nothing long.",
            ),
            (
                STUB,
                sizes.stub.unwrap_or(SIXTEENTH),
                "The stub tenons must be more than nothing wide.",
            ),
        ];
        for (key, value, text) in positive {
            if !value.is_positive() {
                return wrong(key, says![text]);
            }
        }
        if let Some(stub) = sizes.stub
            && stub >= frame.along_key
        {
            return wrong(
                STUB,
                says![
                    "The stub tenons are ",
                    stub,
                    " wide, and the timbers only ",
                    frame.along_key,
                    " along the key: they would leave no wood beside their slots."
                ],
            );
        }
        let [first_long, second_long] = frame.ends.lengths();
        let halves = [
            sizes.length.nm() / 2,
            sizes.length.nm() - sizes.length.nm() / 2,
        ];
        for (half, part, long) in [
            (halves[0], one, first_long),
            (halves[1], other, second_long),
        ] {
            if half >= long.nm() {
                return wrong(
                    LENGTH,
                    says![
                        "Half the scarf, ",
                        Length::from_nm(half),
                        ", reaches as far as the other end of ",
                        part,
                        ", which is ",
                        long,
                        " long: make the scarf shorter than twice that."
                    ],
                );
            }
        }
        match layout(&sizes, frame.across) {
            Err(Misfit::Long) => {
                return wrong(
                    KEY,
                    says![
                        "The key is ",
                        sizes.key,
                        " wide, and the scarf only ",
                        sizes.length,
                        " long: make the scarf longer than the key is wide."
                    ],
                );
            }
            Err(Misfit::Flat) => {
                return wrong(
                    KEY,
                    says![
                        "The key is ",
                        sizes.key,
                        " wide, too narrow for a scarf ",
                        sizes.length,
                        " long: its hooks would be less than a thousandth of the scarf's length \
                         deep. Make the key wider or the scarf shorter."
                    ],
                );
            }
            Err(Misfit::Room) => {
                return wrong(
                    LENGTH,
                    says![
                        "The key and the tongues leave no room for the hooks in a scarf ",
                        sizes.length,
                        " long: make the scarf longer, or the key or the tongues smaller."
                    ],
                );
            }
            Err(Misfit::Lip) => {
                return wrong(
                    KEY,
                    says![
                        "The key is ",
                        sizes.key,
                        " wide, too wide for timbers ",
                        frame.across,
                        " across the scarf: the tongues at the ends would take half the \
                         timbers, and leave no lip under them. Make the key narrower."
                    ],
                );
            }
            Err(Misfit::Draw) => {
                return wrong(
                    KEY_LONG,
                    says![
                        "The tongues are ",
                        sizes.tongue,
                        " long, and the key only ",
                        sizes.key_long,
                        ": with the key out, the timbers could not be drawn apart far enough to \
                         free the tongues. Make the key longer or the tongues shorter."
                    ],
                );
            }
            Ok(_) => {}
        }
        let mut found = Vec::new();
        if sizes.key < SMALLEST {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The key is ",
                    sizes.key,
                    " wide, and the hooks as deep: under ",
                    SMALLEST,
                    " they are too small to cut true and crush easily. Use larger stock, or \
                     make the key wider."
                ],
                about: KEY,
            });
        }
        if sizes.tongue < SMALLEST {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The tongues are ",
                    sizes.tongue,
                    " long: under ",
                    SMALLEST,
                    " they are too small to cut true. Use larger stock, or make the tongues \
                     longer."
                ],
                about: TONGUE,
            });
        }
        if sizes.stub.is_none() {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "Without stub tenons nothing holds the timbers from sliding apart sideways, \
                     along the key: fasten the joint, or keep the stubs."
                ],
                about: STUBS,
            });
        }
        found.push(Finding {
            level: Level::Note,
            says: says![
                "The key locks the joint: drive it last, and draw it first to take the joint \
                 apart. Cut it from a hard wood: the Hokkaido tests used oak keys, and in their \
                 deeper joints it was the key that gave, crushed across its grain."
            ],
            about: WHOLE,
        });
        found
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let frame = frame_of(site, values)?;
        let sizes = sizes(values);
        let ends = frame.ends;
        let shapes = shapes(&ends, frame.up, &sizes)?;
        let [u1, u2] = [shapes.grows[0].nm(), shapes.grows[1].nm()];
        let r = REACH.nm();
        let carry = |solid: &Solid| site.stance(0).solid(solid).map_err(|_| fault());
        let clip = |pieces: &[Solid], extent: Extent| -> Result<Solid, Says> {
            Ok(Solid::Intersection(vec![
                Solid::Union(pieces.to_vec()),
                solid(extent).map_err(|_| fault())?,
            ]))
        };
        let reach_section = |mut extent: Extent| {
            for axis in [frame.up.axis, frame.key_axis] {
                extent.min = extent
                    .min
                    .with(axis, Length::from_nm(extent.min.along(axis).nm() - r));
                extent.max = extent
                    .max
                    .with(axis, Length::from_nm(extent.max.along(axis).nm() + r));
            }
            extent
        };
        let with_key = |pieces: &[Solid]| {
            let mut all = pieces.to_vec();
            all.push(shapes.key.clone());
            all
        };
        // The first grows past its end by its half; it loses, from its own
        // end, what the other keeps there and the key's room.
        let first_grows = ends.span(Length::ZERO, Length::from_nm(u1));
        let first_loses = reach_section(ends.span(Length::from_nm(-u2), Length::from_nm(r)));
        let second_grows = ends.span(Length::from_nm(-u2), Length::ZERO);
        let second_loses = reach_section(ends.span(Length::from_nm(-r), Length::from_nm(u1)));
        let key_out = site.direction_in(0, Direction::plus(frame.key_axis), 1);
        let key_size = [
            steps_long(shapes.steps.along, shapes.steps.e),
            steps_long(shapes.steps.across, shapes.steps.e),
        ];
        // The blank along the slope is the head's size, a fifth of the
        // timbers across the scarf, the report's 24 of 120; or the hole's,
        // if that is longer.
        let head = share(frame.across, 1, 5).max(key_size[0]);
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(ends.n),
                        by: shapes.grows[0],
                        keeps: vec![Piece {
                            label: "scarf",
                            solid: clip(&shapes.first, first_grows)?,
                        }],
                    }],
                    removes: vec![Piece {
                        label: "scarf",
                        solid: clip(&with_key(&shapes.second), first_loses)?,
                    }],
                },
                PartCut {
                    grows: vec![Growth {
                        face: site.parts[1].face,
                        by: shapes.grows[1],
                        keeps: vec![Piece {
                            label: "scarf",
                            solid: carry(&clip(&shapes.second, second_grows)?)?,
                        }],
                    }],
                    removes: vec![Piece {
                        label: "scarf",
                        solid: carry(&clip(&with_key(&shapes.first), second_loses)?)?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: vec![Accessory {
                label: "key",
                source: Source::Made,
                size: Size::Flat {
                    width: head.max(key_size[1]),
                    thickness: head.min(key_size[1]),
                    length: Length::from_nm(frame.along_key.nm() + KEY_ALLOWANCE.nm()),
                },
                trimmed: true,
                within: 1,
                solid: Some(carry(&shapes.key)?),
                out: key_out,
                travel: frame.along_key,
                locks: true,
            }],
            steps: vec![
                // Drawn back along its own length, off the lips: a leg.
                Step {
                    moves: 0,
                    along: ends.n.reversed(),
                    travel: sizes.tongue,
                },
                Step {
                    moves: 0,
                    along: frame.up.reversed(),
                    travel: frame.across,
                },
            ],
        })
    }

    fn cases(&self) -> Vec<Case> {
        let beam = stock("beam", inches_64(384), inches_64(256));
        let odd = stock("odd", inches_64(383), inches_64(255));
        let heavy = stock("heavy", inches_64(768), inches_64(512));
        let small = stock("small", inches_64(224), inches_64(96));
        let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
        let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
        vec![
            case(
                "two 4x6 timbers lying flat, the profile toward you",
                end_to_end(self, &beam, [640, 640], false, Vec::new()),
            ),
            case(
                "two 4x6 timbers on edge",
                end_to_end(self, &beam, [1152, 1152], true, Vec::new()),
            ),
            case(
                "without stub tenons",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(STUBS, Value::Toggle(false))],
                ),
            ),
            case(
                "across the width, the key through the thickness",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(ACROSS, Value::Choice(WIDTH.to_owned()))],
                ),
            ),
            case(
                "turned over",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(FLIP, Value::Toggle(true))],
                ),
            ),
            case(
                "odd sizes, a scarf an odd 64th long",
                end_to_end(
                    self,
                    &odd,
                    [1151, 1153],
                    true,
                    vec![set(LENGTH, length(767))],
                ),
            ),
            case(
                "heavy timbers",
                end_to_end_of(self, [&heavy, &heavy], [4000, 3000], true, Vec::new()),
            ),
            case(
                "small timbers lying flat",
                end_to_end(self, &small, [1152, 1152], false, Vec::new()),
            ),
            case(
                "the longest scarf, 1/64 in short of both ends",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(LENGTH, length(2302))],
                ),
            ),
            case(
                "the widest stub tenons, 1/64 in short of the width",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(STUB, length(383))],
                ),
            ),
            case(
                "tongues as long as the key",
                end_to_end(
                    self,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(TONGUE, length(40)), set(KEY_LONG, length(40))],
                ),
            ),
        ]
    }

    fn refusals(&self) -> Vec<Refusal> {
        let beam = stock("beam", inches_64(384), inches_64(256));
        let narrow = stock("narrow", inches_64(384), inches_64(192));
        let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
        let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
        let on = |settings| end_to_end(self, &beam, [1152, 1152], true, settings);
        vec![
            refusal(
                "timbers of two sizes",
                end_to_end_of(self, [&beam, &narrow], [1152, 1152], true, Vec::new()),
                "Left and Right are not the same size across, lined up: their sides are 1\" \
                 apart. A keyed scarf joins two timbers of one size end to end.",
            ),
            refusal(
                "a key of no width",
                on(vec![set(KEY, length(0))]),
                "The key must be more than nothing wide.",
            ),
            refusal(
                "a key as wide as the scarf is long",
                on(vec![set(LENGTH, length(256)), set(KEY, length(256))]),
                "The key is 4\" wide, and the scarf only 4\" long: make the scarf longer than \
                 the key is wide.",
            ),
            refusal(
                "a key too narrow for its scarf",
                on(vec![set(LENGTH, length(2302)), set(KEY, length(1))]),
                "The key is 1/64\" wide, too narrow for a scarf 35 31/32\" long: its hooks would \
                 be less than a thousandth of the scarf's length deep. Make the key wider or the \
                 scarf shorter.",
            ),
            refusal(
                "no room for the hooks",
                on(vec![
                    set(LENGTH, length(192)),
                    set(TONGUE, length(80)),
                    set(KEY_LONG, length(80)),
                ]),
                "The key and the tongues leave no room for the hooks in a scarf 3\" long: make \
                 the scarf longer, or the key or the tongues smaller.",
            ),
            refusal(
                "a key too wide for the timbers",
                on(vec![set(KEY, length(128))]),
                "The key is 2\" wide, too wide for timbers 4\" across the scarf: the tongues at \
                 the ends would take half the timbers, and leave no lip under them. Make the \
                 key narrower.",
            ),
            refusal(
                "tongues longer than the key",
                on(vec![set(TONGUE, length(48))]),
                "The tongues are 3/4\" long, and the key only 5/8\": with the key out, the \
                 timbers could not be drawn apart far enough to free the tongues. Make the key \
                 longer or the tongues shorter.",
            ),
            refusal(
                "half the scarf as long as a timber",
                on(vec![set(LENGTH, length(2304))]),
                "Half the scarf, 18\", reaches as far as the other end of Left, which is 18\" \
                 long: make the scarf shorter than twice that.",
            ),
            refusal(
                "stub tenons as wide as the timbers",
                on(vec![set(STUB, length(384))]),
                "The stub tenons are 6\" wide, and the timbers only 6\" along the key: they \
                 would leave no wood beside their slots.",
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use kerf_core::{Point3, Square};
    use kerf_geom::{Volume, measure};

    use super::*;

    fn volume(solid: &Solid) -> Volume {
        measure(solid).unwrap().volume
    }

    fn share(one: &[Solid], other: &[Solid]) -> Volume {
        volume(&Solid::Intersection(vec![
            Solid::Union(one.to_vec()),
            Solid::Union(other.to_vec()),
        ]))
    }

    fn shifted(solids: &[Solid], way: Direction, by: i64) -> Vec<Solid> {
        let offset = Point3::default().with(
            way.axis,
            Length::from_nm(if way.positive { by } else { -by }),
        );
        solids
            .iter()
            .map(|solid| solid.moved(Square::IDENTITY, offset).unwrap())
            .collect()
    }

    fn places(travel: i64) -> Vec<i64> {
        let mut found: Vec<i64> = (0..=8).map(|eighth| travel * eighth / 8).collect();
        found.extend([
            Length::SIXTY_FOURTH_INCH.nm(),
            travel - Length::SIXTY_FOURTH_INCH.nm(),
        ]);
        found
    }

    /// Two 4x6 timbers on edge, 18 in each: in the first's frame its width
    /// is X (from -3 to 3 in), its thickness Y (-2 to 2 in), its length Z
    /// (0 to 18 in), its end at the joint the top. The scarf runs across
    /// the 4 in thickness and the key stands through the 6 in width: a 12
    /// in scarf, a key 1/2 in wide and 5/8 in long, tongues 1/2 in and
    /// stubs 13/16 in. Then Kumiki's square key, tongues as long as it.
    fn proof_cases() -> Vec<(Ends, Direction, Sizes)> {
        let one = Extent {
            min: Point3::new(inches_64(-192), inches_64(-128), Length::ZERO),
            max: Point3::new(inches_64(192), inches_64(128), inches_64(1152)),
        };
        let other = Extent {
            min: one.min.with(Axis::Z, inches_64(1152)),
            max: one.max.with(Axis::Z, inches_64(2304)),
        };
        let ends = Ends {
            one,
            other,
            n: Direction::plus(Axis::Z),
        };
        let report = Sizes {
            length: inches_64(768),
            key: inches_64(32),
            key_long: inches_64(40),
            tongue: inches_64(32),
            stub: Some(inches_64(52)),
        };
        let kumiki = Sizes {
            length: inches_64(1024),
            key: inches_64(51),
            key_long: inches_64(51),
            tongue: inches_64(51),
            stub: Some(inches_64(77)),
        };
        let mut found = Vec::new();
        for sizes in [report, kumiki] {
            for stub in [true, false] {
                let sizes = Sizes {
                    stub: if stub { sizes.stub } else { None },
                    ..sizes
                };
                found.push((ends, Direction::minus(Axis::Y), sizes));
            }
        }
        found
    }

    /// The proof asked for before the kind was written: the two cut
    /// timbers and the key share nothing and fill the joint; with the key
    /// in, the first leg runs into it; with it out, the first leg (the part
    /// picked first drawn back along its own length by the tongue's length)
    /// and the second (away from the other's scarf face across the scarf,
    /// by the timbers' size that way, and 10 mm on) clash with nothing at
    /// the contract's places; the key leaves along its axis; the stubs, and
    /// only they, hold the timbers along the key.
    #[test]
    fn the_timbers_and_the_key_come_apart_along_axes() {
        for (ends, up, sizes) in proof_cases() {
            let stub = sizes.stub.is_some();
            let shapes = shapes(&ends, up, &sizes).unwrap();
            let [u1, u2] = [shapes.grows[0].nm(), shapes.grows[1].nm()];
            let zone = |from: i64, to: i64| Extent {
                min: ends.one.min.with(Axis::Z, Length::from_nm(from)),
                max: ends.one.max.with(Axis::Z, Length::from_nm(to)),
            };
            let line = ends.line().nm();
            let body = 256 * Length::SIXTY_FOURTH_INCH.nm();
            let clip = |pieces: &[Solid], extent: Extent| {
                Solid::Intersection(vec![Solid::Union(pieces.to_vec()), solid(extent).unwrap()])
            };
            let joint = zone(line - u2, line + u1);
            let first = vec![
                clip(&shapes.first, joint),
                solid(zone(line - u2 - body, line - u2)).unwrap(),
            ];
            let second = vec![
                clip(&shapes.second, joint),
                solid(zone(line + u1, line + u1 + body)).unwrap(),
            ];
            let key = vec![shapes.key.clone()];
            let nothing = |found: Volume, what: &str| {
                assert!(found.is_nothing(), "{sizes:?}: {what}: {found:?}");
            };
            nothing(share(&first, &second), "the timbers share wood");
            nothing(share(&first, &key), "the first shares the key's room");
            nothing(share(&second, &key), "the second shares the key's room");
            let whole = volume(&solid(joint).unwrap());
            let filled = volume(&Solid::Union(vec![
                clip(&shapes.first, joint),
                clip(&shapes.second, joint),
                shapes.key.clone(),
            ]));
            assert!(filled.equals(whole), "{sizes:?}: {filled:?} of {whole:?}");

            let back = ends.n.reversed();
            let tongue = sizes.tongue.nm();
            for by in places(tongue).into_iter().filter(|by| *by > 0) {
                assert!(
                    share(&shifted(&first, back, by), &key).is_something(),
                    "{sizes:?}: leg one at {by} nm does not run into the key"
                );
            }
            for by in places(tongue) {
                nothing(
                    share(&shifted(&first, back, by), &second),
                    &format!("leg one at {by} nm"),
                );
            }
            let drawn = shifted(&first, back, tongue);
            let down = up.reversed();
            let deep = size(ends.one, up.axis).nm();
            let mut leg_two = places(deep);
            leg_two.push(deep + 10 * Length::NM_PER_MM);
            for by in leg_two {
                nothing(
                    share(&shifted(&drawn, down, by), &second),
                    &format!("leg two at {by} nm"),
                );
            }
            let w = Plane::of(&ends, up).w;
            let both = [first.clone(), second.clone()].concat();
            for by in places(size(ends.one, w).nm()) {
                nothing(
                    share(&shifted(&key, Direction::plus(w), by), &both),
                    &format!("the key at {by} nm"),
                );
            }
            let mm = Length::NM_PER_MM;
            let sideways = share(&shifted(&first, Direction::plus(w), mm), &second);
            assert_eq!(
                sideways.is_something(),
                stub,
                "{sizes:?}: sideways {sideways:?}"
            );
            for way in [up, down] {
                assert!(
                    share(&shifted(&first, way, mm), &second).is_something(),
                    "{sizes:?}: free along {way:?}"
                );
            }
        }
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The nuki: a rail (the nuki) passing through a mortise in a post, held
//! by a tapered wedge (a kusabi) driven in over it.
//!
//! Two parts cross with their grain square, one passing right through the
//! other: the post is the part the other passes through, found by where
//! they stand and not by the order the meeting names them. The mortise is
//! the nuki's section, as wide as the nuki and taller by the room for the
//! wedge, through the post along the nuki. Its top slopes down at the
//! wedge's taper towards the face the wedge is driven to, and the wedge
//! fills the room between it and the nuki, a made accessory in the post
//! that locks the joint, knocked back out the way it widens.
//!
//! Kumiki's nuki (`kumiki/joints/workshop/cross/nuki_joint.py`, MPL-2.0;
//! nothing ported) offers four wedge styles; its default, two opposing
//! wedges each the post's whole width, lying one on the other, cannot be
//! checked by ADR 0014's check 5 as it stands: the upper wedge lies on the
//! lower and not on the nuki, so no step of the nuki runs into it. Kerf
//! cuts Kumiki's single wedge, "driven from the side of the post facing
//! that end of the nuki", where "the mortise's far wall slopes to match
//! it". A wedge on a flat nuki holds it by friction only, which the check
//! cannot see; Kumiki's notch, when it is set, makes the hold one of
//! shape: "the notch in the nuki's bottom ... seats over a ridge left in
//! the floor of the mortise", here the post's whole width, so the notch's
//! shoulders catch the post's faces. Kumiki's own default notch is
//! nothing (`notch_depth: Numeric = scalar(0)`); Kerf always cuts one.
//! Taken apart: the wedge out, the nuki up off the ridge by the notch (a
//! leg of the move), then out along itself.
//!
//! The form, a nuki seated on the post by a cog and locked by a wedge over
//! it, is the one Jon of Bigsand Woodworking builds into his shelves'
//! posts ("Heavy Duty Shelves – Completion", 8 January 2023, read on 29
//! December 2026 at
//! <https://bigsandwoodworking.com/heavy-duty-shelves-completion>): "the
//! cogged watari-ago joinery, which is locked in place with an oak wedge
//! above", "just a horizontal nuki mated to the post with a simple cogged
//! joint, and a wedge locking it all together", with "watari ago nuki
//! mortises with slope for wedge". Of his kata-sage-ari wedges on the same
//! page: "I made the wedges long, tapped them from the inside to the
//! outside of the joint, and then cut the excess off flush". Neither that
//! page nor his sage-kama desk's ("Sage-Kama Desk – Build 1", 4 March
//! 2023) gives a proportion, nor does the Wikipedia article "Nuki
//! (joinery)" (read on 29 December 2026), so every number here is Kerf's
//! own:
//!
//! - **Taper**: 1 in 12, as the tusk's, the Timber Frame Engineering
//!   Council's rule for a wedge ("Key Taper should be 1:12 or shallower",
//!   Bulletin 2018-08A, quoted in the mortise and tenon). Kumiki draws its
//!   wedge at 10 degrees, about 1 in 5.67, steeper than that.
//! - **Notch**: an eighth of the nuki's height, to the nearest 1/16 in.
//! - **Room**: over the nuki at the wedge's thin end, 1/16 in more than
//!   the notch, which Kumiki requires to be at least the notch "for the
//!   nuki to pass over the ridge".
//! - **Wedge**: Kerf draws it flush with the post's faces; a real one is
//!   cut long, driven and trimmed, so the lists give the blank to cut, 1
//!   in longer than the post is wide (a trimmed accessory, ADR 0020), with
//!   a note that says so.
//!
//! The wedge goes over the nuki, towards the post's top, and is driven
//! along the nuki's own length towards its top end; settings put it below
//! or drive it the other way. A mirror swaps top and bottom and turns the
//! nuki's own length over (ADR 0017), so both are turned over in a copy.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Setting, Value};
use kerf_geom::{Extent, Prism, Solid, SolidError};

use crate::boxes::{face, size};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Accessory, Case, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut,
    Piece, REACH, Refusal, Resolved, Says, Site, Size, Source, Step, Values, says,
};

use super::{SIXTEENTH, case, nearest_sixteenth, refusal, set_length, set_toggle};

/// The nuki.
#[derive(Debug, Clone, Copy, Default)]
pub struct Nuki;

const NOTCH: &str = "notch";
const ROOM: &str = "wedge-room";
const TAPER: &str = "wedge-taper";
const BELOW: &str = "wedge-below";
const OTHER_WAY: &str = "wedge-other-way";

/// 1 in, how much longer than the post is wide the wedge is cut, to be
/// driven home and sawn off flush: Kerf's own figure, after Bigsand
/// Woodworking, who "made the wedges long" and cut "the excess off flush".
const WEDGE_ALLOWANCE: Length = Length::from_nm(Length::NM_PER_INCH);

/// 1 in 12, the wedge's taper: the TFEC's "Key Taper should be 1:12 or
/// shallower", as for the tusk.
const TAPER_USUAL: (u32, u32) = (1, 12);

static PARAMS: &[Param] = &[
    Param {
        key: NOTCH,
        label: "Notch",
        help: "How deep the notch is in the nuki's underside where it passes through the post, \
               which the post's wood fills, so that the nuki cannot slide. Kerf makes it an \
               eighth of the nuki's height, a figure of its own.",
        group: "Nuki",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: ROOM,
        label: "Wedge at its thin end",
        help: "How thick the wedge is where its thin end leaves the post: the room over the \
               nuki there. At least the notch, so that the nuki can lift over the ridge.",
        group: "Wedge",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TAPER,
        label: "Wedge taper",
        help: "How fast the wedge thickens along the nuki, a rise over a run. Kerf makes it 1 \
               in 12, the steepest taper a timber framer's key may have.",
        group: "Wedge",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: BELOW,
        label: "Wedge below",
        help: "Put the wedge under the nuki, towards the post's bottom, and the notch on top. \
               Off, the wedge is over it.",
        group: "Wedge",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: OTHER_WAY,
        label: "Wedge driven the other way",
        help: "Drive the wedge in from the post's other side.",
        group: "Wedge",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
];

/// How the nuki passes through the post, in the nuki's own frame.
struct Layout {
    /// The nuki's place, 0 or 1; the post is the other.
    nuki: usize,
    /// The nuki's box.
    own: Extent,
    /// The post's box.
    post: Extent,
    /// Along the nuki: its own Z.
    along: Axis,
    /// The way to the wedge's side, along the post's grain.
    up: Direction,
    /// The third axis, across the nuki's thickness.
    across: Axis,
    /// The way the wedge is driven, along the nuki: to its thin end.
    driven: Direction,
}

impl Layout {
    fn post(&self) -> usize {
        1 - self.nuki
    }

    /// The nuki's height, along `up`.
    fn height(&self) -> Length {
        size(self.own, self.up.axis)
    }

    /// The post's width the nuki passes through.
    fn width(&self) -> Length {
        size(self.post, self.along)
    }

    /// A rail-frame coordinate pair on the plane of `along` and `up`: `at`
    /// along the nuki in its own frame, `rise` past the nuki's side
    /// towards the wedge.
    fn corner(&self, at: i64, rise: i64) -> [Length; 2] {
        let side = face(self.own, self.up).nm();
        let height = if self.up.positive {
            side + rise
        } else {
            side - rise
        };
        let point = kerf_core::Point3::default()
            .with(self.along, Length::from_nm(at))
            .with(self.up.axis, Length::from_nm(height));
        [
            point.along(self.across.next()),
            point.along(self.across.next().next()),
        ]
    }

    fn prism(&self, corners: &[(i64, i64)], (low, high): (i64, i64)) -> Result<Solid, SolidError> {
        let outline = corners
            .iter()
            .map(|(at, rise)| self.corner(*at, *rise))
            .collect();
        Ok(Prism::new(
            self.across,
            outline,
            Length::from_nm(low),
            Length::from_nm(high),
        )?
        .into())
    }

    /// The post's faces along the nuki: the one the wedge is driven in at
    /// (its thick end) and the one it is driven to (its thin end).
    fn faces(&self) -> (i64, i64) {
        let (low, high) = (
            self.post.min.along(self.along).nm(),
            self.post.max.along(self.along).nm(),
        );
        if self.driven.positive {
            (low, high)
        } else {
            (high, low)
        }
    }
}

/// Whether `inner` lies inside `outer` along `axis`, by more than nothing
/// on both sides.
fn inside(inner: Extent, outer: Extent, axis: Axis) -> bool {
    inner.min.along(axis) > outer.min.along(axis) && inner.max.along(axis) < outer.max.along(axis)
}

/// How the parts cross, or why a nuki cannot join them.
fn layout(site: &Site, below: bool, other_way: bool) -> Result<Layout, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    if !matches!(site.meeting, Meeting::Cross { .. }) {
        return Err(says![
            one,
            " and ",
            other,
            " do not pass through each other. A nuki passes one part right through a mortise \
             in the other."
        ]);
    }
    // The nuki is the part that runs right through the other: in its own
    // frame the post lies inside it along its length, and it lies inside
    // the post across.
    let found = [0, 1].into_iter().find(|nuki| {
        let own = site.own_box(*nuki);
        let post = site.box_in(1 - nuki, *nuki);
        let grain = site.grain_in(1 - nuki, *nuki);
        inside(post, own, Axis::Z)
            && Axis::ALL
                .into_iter()
                .filter(|axis| *axis != Axis::Z)
                .all(|axis| inside(own, post, axis) || axis == grain)
    });
    let Some(nuki) = found else {
        return Err(says![
            "Neither ",
            one,
            " nor ",
            other,
            " passes right through the other, inside its sides: a nuki goes through a mortise \
             in the middle of the part it crosses."
        ]);
    };
    let top = site.face_in(1 - nuki, Face::Top, nuki);
    let up = if below { top.reversed() } else { top };
    let across = Axis::ALL
        .into_iter()
        .find(|axis| *axis != Axis::Z && *axis != up.axis)
        .unwrap_or(Axis::X);
    Ok(Layout {
        nuki,
        own: site.own_box(nuki),
        post: site.box_in(1 - nuki, nuki),
        along: Axis::Z,
        up,
        across,
        driven: Direction {
            axis: Axis::Z,
            positive: !other_way,
        },
    })
}

fn layout_of(site: &Site, values: &Values) -> Result<Layout, Says> {
    layout(
        site,
        values.toggle(BELOW) == Some(true),
        values.toggle(OTHER_WAY) == Some(true),
    )
}

/// What the values say.
struct Sizes {
    notch: Length,
    room: Length,
    taper: (u32, u32),
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        notch: length(NOTCH),
        room: length(ROOM),
        taper: values.slope(TAPER).unwrap_or(TAPER_USUAL),
    }
}

/// How much the wedge thickens across the post's `width` at `taper`, to
/// the nearest nanometre, a half going up, a run of nothing taken as one.
/// `None` past the reach of a length.
fn rise(width: Length, (rise, run): (u32, u32)) -> Option<i64> {
    super::along_slope(width, (rise, run.max(1)), super::Rounding::Nearest).map(Length::nm)
}

impl JointKind for Nuki {
    fn key(&self) -> &'static str {
        "nuki"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Nuki"
    }

    fn about(&self) -> &'static str {
        "A rail passed right through a mortise in a post and held there by a tapered wedge \
         driven in over it, a notch in the rail seated on the post: the Japanese nuki and \
         kusabi, cogged to the post as in watari-ago. No glue; it knocks apart."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site, false, false).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let below = set_toggle(joint, BELOW);
        let other_way = set_toggle(joint, OTHER_WAY);
        let Ok(layout) = layout(site, below.unwrap_or(false), other_way.unwrap_or(false)) else {
            return Values::default();
        };
        let height = layout.height();
        let notch = set_length(joint, NOTCH)
            .unwrap_or_else(|| nearest_sixteenth(Length::from_nm(height.nm() / 8)).max(SIXTEENTH));
        let room =
            set_length(joint, ROOM).unwrap_or_else(|| Length::from_nm(notch.nm() + SIXTEENTH.nm()));
        let taper = match joint.setting(TAPER) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => TAPER_USUAL,
        };
        let length = |key, value: Length, most: Length| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: Limits::Length {
                least: SIXTEENTH,
                most: most.max(SIXTEENTH),
            },
            applies: true,
        };
        let toggle = |key, set: Option<bool>| Resolved {
            key,
            value: Value::Toggle(set.unwrap_or(false)),
            set: set.is_some(),
            limits: Limits::None,
            applies: true,
        };
        Values(vec![
            length(NOTCH, notch, Length::from_nm(height.nm() / 2)),
            length(ROOM, room, height),
            Resolved {
                key: TAPER,
                value: Value::Slope {
                    rise: taper.0,
                    run: taper.1,
                },
                set: joint.setting(TAPER).is_some(),
                limits: Limits::None,
                applies: true,
            },
            toggle(BELOW, below),
            toggle(OTHER_WAY, other_way),
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout_of(site, values) else {
            return Vec::new();
        };
        let sizes = sizes(values);
        let (nuki, post) = (site.parts[layout.nuki].part, site.parts[layout.post()].part);
        let wrong = |about: &'static str, says: Says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        let (rise_by, run) = sizes.taper;
        if rise_by == 0 || run == 0 || rise_by >= run {
            return wrong(
                TAPER,
                says![format!(
                    "A taper of {rise_by} in {run} is not one a wedge can have: make it a gentle \
                     slope, less than one in one and more than none."
                )],
            );
        }
        if !sizes.notch.is_positive() || sizes.notch.nm() * 2 > layout.height().nm() {
            return wrong(
                NOTCH,
                says![
                    "The notch must be more than nothing and no more than half of ",
                    nuki,
                    "'s ",
                    layout.height(),
                    " height."
                ],
            );
        }
        if sizes.room < sizes.notch {
            return wrong(
                ROOM,
                says![
                    "The wedge is ",
                    sizes.room,
                    " thick at its thin end, less than the ",
                    sizes.notch,
                    " notch: with the wedge out, ",
                    nuki,
                    " could not lift over the wood in its notch to come out."
                ],
            );
        }
        // A taper gentler than one in one, as checked above, thickens the
        // wedge by less than the post's width: `None` is not reached, and
        // would be refused as too steep.
        let height = layout.height().nm();
        // The mortise's top carried one post's width past its thin end
        // must stay over its floor, so that its outline is convex.
        let Some(thick) = rise(layout.width(), sizes.taper)
            .filter(|thick| sizes.room.nm() - thick + height > sizes.notch.nm())
        else {
            return wrong(
                TAPER,
                says![
                    "A taper of ",
                    format!("{rise_by} in {run}"),
                    " is too steep for a wedge across ",
                    post,
                    "'s ",
                    layout.width(),
                    ": make it gentler."
                ],
            );
        };
        let side = face(layout.own, layout.up).nm();
        let top = side + if layout.up.positive { 1 } else { -1 } * (sizes.room.nm() + thick);
        let end = face(layout.post, layout.up).nm();
        let within = if layout.up.positive {
            top < end
        } else {
            top > end
        };
        if !within {
            return wrong(
                ROOM,
                says![
                    "The room for the wedge over ",
                    nuki,
                    " would break out of the end of ",
                    post,
                    ": move ",
                    nuki,
                    " further from that end, or put the wedge on its other side."
                ],
            );
        }
        vec![Finding {
            level: Level::Note,
            says: says![
                "The wedge is listed as a blank to cut, ",
                WEDGE_ALLOWANCE,
                " longer than ",
                post,
                " is wide: drive it home over ",
                nuki,
                " and saw its ends off flush with the faces of ",
                post,
                "."
            ],
            about: TAPER,
        }]
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout_of(site, values)?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the nuki's shape. Please report it."];
        let (thick_face, thin_face) = layout.faces();
        let width = layout.width().nm();
        let thick = rise(layout.width(), sizes.taper)
            .ok_or_else(|| says!["Kerf could not build the nuki's shape. Please report it."])?;
        let (room, notch, height) = (sizes.room.nm(), sizes.notch.nm(), layout.height().nm());
        let back = if layout.driven.positive {
            -width
        } else {
            width
        };
        let cheeks = (
            layout.own.min.along(layout.across).nm(),
            layout.own.max.along(layout.across).nm(),
        );
        // The mortise: the nuki's section from the top of its notch, and
        // the room over it whose top slopes from the thick face to the
        // thin; carried on, on the same line, one width past each face.
        let mortise = layout
            .prism(
                &[
                    (thick_face + back, room + 2 * thick),
                    (thin_face - back, room - thick),
                    (thin_face - back, notch - height),
                    (thick_face + back, notch - height),
                ],
                cheeks,
            )
            .map_err(fault)?;
        // The notch: the post's width, from past the nuki's underside to the
        // notch's depth, past its cheeks.
        let (low, high) = (thick_face.min(thin_face), thick_face.max(thin_face));
        let reach = REACH.nm();
        let notch_box = layout
            .prism(
                &[
                    (low, -height - reach),
                    (high, -height - reach),
                    (high, notch - height),
                    (low, notch - height),
                ],
                (cheeks.0 - reach, cheeks.1 + reach),
            )
            .map_err(fault)?;
        let wedge = layout
            .prism(
                &[
                    (thick_face, 0),
                    (thin_face, 0),
                    (thin_face, room),
                    (thick_face, room + thick),
                ],
                cheeks,
            )
            .map_err(fault)?;
        let carry = |solid: &Solid| site.stance(layout.nuki).solid(solid).map_err(fault);
        let nuki_cut = PartCut {
            grows: Vec::new(),
            removes: vec![Piece {
                label: "notch",
                solid: notch_box,
            }],
        };
        let post_cut = PartCut {
            grows: Vec::new(),
            removes: vec![Piece {
                label: "mortise",
                solid: carry(&mortise)?,
            }],
        };
        let cuts = if layout.nuki == 0 {
            [nuki_cut, post_cut]
        } else {
            [post_cut, nuki_cut]
        };
        // Out along the nuki towards the thick face, until its far end is
        // past it.
        let out = layout.driven.reversed();
        let far = face(layout.own, layout.driven).nm();
        let travel = Length::from_nm((far - thick_face).abs());
        let wedge_long = Length::from_nm(width);
        let thickest = Length::from_nm(room + thick);
        let nuki_thick = Length::from_nm(cheeks.1 - cheeks.0);
        Ok(JointResult {
            cuts,
            voids: Vec::new(),
            accessories: vec![Accessory {
                label: "wedge",
                source: Source::Made,
                size: Size::Flat {
                    width: nuki_thick.max(thickest),
                    thickness: nuki_thick.min(thickest),
                    length: Length::from_nm(wedge_long.nm() + WEDGE_ALLOWANCE.nm()),
                },
                trimmed: true,
                within: layout.post(),
                solid: Some(carry(&wedge)?),
                out: site.direction_in(layout.nuki, out, layout.post()),
                travel: wedge_long,
                locks: true,
            }],
            steps: vec![
                // Up off the wood in its notch: a leg of the move.
                Step {
                    moves: layout.nuki,
                    along: layout.up,
                    travel: sizes.notch,
                },
                Step {
                    moves: layout.nuki,
                    along: out,
                    travel,
                },
            ],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    /// The wedge is over or under the nuki by the post's top and bottom,
    /// and driven along the nuki's own length; a mirror swaps top and
    /// bottom and turns the copies' own lengths over (ADR 0017). Both
    /// settings are turned over in the copy, so that its wedge lies and is
    /// driven as the image of the original's; one not set is set on. A
    /// value that is not yes or no is kept as it is.
    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        let mut settings = joint.settings.clone();
        for key in [BELOW, OTHER_WAY] {
            match settings.iter_mut().find(|setting| setting.key == key) {
                Some(setting) => {
                    if let Value::Toggle(on) = setting.value {
                        setting.value = Value::Toggle(!on);
                    }
                }
                None => settings.push(Setting::new(key, Value::Toggle(true))),
            }
        }
        settings
    }
}

/// A post `post` standing on the floor with its low corner at x = y = -half
/// its width, `post_len` tall, and a nuki `nuki` through it along X, 24 in
/// long and centred on it, on edge or flat, its underside `z` up.
fn through(
    kind: &Nuki,
    nuki: &kerf_core::Stock,
    post: &kerf_core::Stock,
    (post_len, z): (i64, i64),
    on_edge: bool,
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    through_of(kind, nuki, post, (1536, post_len, z), on_edge, settings)
}

/// As [`through`], with the nuki `nuki_len` long, centred on the post.
fn through_of(
    kind: &Nuki,
    nuki: &kerf_core::Stock,
    post: &kerf_core::Stock,
    (nuki_len, post_len, z): (i64, i64, i64),
    on_edge: bool,
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    let upright = lying(plus(Axis::X), plus(Axis::Z)).ok_or("no facing")?;
    let facing = if on_edge {
        lying(plus(Axis::Z), plus(Axis::X))
    } else {
        lying(plus(Axis::Y), plus(Axis::X))
    }
    .ok_or("no facing")?;
    let across = if on_edge {
        nuki.thickness.starting()
    } else {
        nuki.width.starting()
    };
    let half = |length: Length| Length::from_nm(-(length.nm().div_euclid(2)));
    let parts = vec![
        part_at(
            1,
            "Nuki",
            nuki,
            inches_64(nuki_len),
            facing,
            kerf_core::Point3::new(inches_64(-nuki_len / 2), half(across), inches_64(z)),
        ),
        part_at(
            2,
            "Post",
            post,
            inches_64(post_len),
            upright,
            kerf_core::Point3::new(
                half(post.width.starting()),
                half(post.thickness.starting()),
                Length::ZERO,
            ),
        ),
    ];
    made_up::joined(kind, vec![nuki.clone(), post.clone()], parts, settings)
}

/// The made-up joints of this kind.
fn cases(kind: &Nuki) -> Vec<Case> {
    let nuki = stock("nuki", inches_64(192), inches_64(48));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd_nuki = stock("odd-nuki", inches_64(191), inches_64(47));
    let odd_post = stock("odd-post", inches_64(225), inches_64(229));
    let timber_nuki = stock("timber-nuki", inches_64(384), inches_64(96));
    let timber = stock("timber", inches_64(512), inches_64(512));
    let set = |key: &str, value: Value| Setting::new(key, value);
    vec![
        // The kind's picture: short parts, so that the post and the joint
        // fill the frame.
        case(
            "a short nuki through a short post",
            through_of(kind, &nuki, &post, (640, 576, 192), true, Vec::new()),
        ),
        case(
            "a nuki through a post",
            through(kind, &nuki, &post, (1920, 768), true, Vec::new()),
        ),
        case(
            "odd sizes, the wedge below and driven the other way",
            through(
                kind,
                &odd_nuki,
                &odd_post,
                (1921, 769),
                true,
                vec![
                    set(BELOW, Value::Toggle(true)),
                    set(OTHER_WAY, Value::Toggle(true)),
                ],
            ),
        ),
        case(
            "a heavy timber, a gentle taper and a deep notch",
            through(
                kind,
                &timber_nuki,
                &timber,
                (6000, 3000),
                true,
                vec![
                    set(TAPER, Value::Slope { rise: 1, run: 12 }),
                    set(NOTCH, Value::Length(inches_64(33))),
                    set(ROOM, Value::Length(inches_64(40))),
                ],
            ),
        ),
    ]
}

/// The refusals of this kind, each with a case that reaches it.
fn refusals(kind: &Nuki) -> Vec<Refusal> {
    let nuki = stock("nuki", inches_64(192), inches_64(48));
    let post = stock("post", inches_64(224), inches_64(224));
    let set = |key: &str, value: Value| Setting::new(key, value);
    let at =
        |z: i64, settings: Vec<Setting>| through(kind, &nuki, &post, (1920, z), true, settings);
    vec![
        refusal(
            "a wedge thinner than the notch",
            at(768, vec![set(ROOM, Value::Length(inches_64(8)))]),
            "The wedge is 1/8\" thick at its thin end, less than the 3/8\" notch: with the \
             wedge out, Nuki could not lift over the wood in its notch to come out.",
        ),
        refusal(
            "a notch more than half the nuki",
            at(768, vec![set(NOTCH, Value::Length(inches_64(112)))]),
            "The notch must be more than nothing and no more than half of Nuki's 3\" height.",
        ),
        refusal(
            "a taper as steep as one in one",
            at(768, vec![set(TAPER, Value::Slope { rise: 1, run: 1 })]),
            "A taper of 1 in 1 is not one a wedge can have: make it a gentle slope, less than \
             one in one and more than none.",
        ),
        refusal(
            "a taper too steep for the post",
            at(768, vec![set(TAPER, Value::Slope { rise: 9, run: 10 })]),
            "A taper of 9 in 10 is too steep for a wedge across Post's 3 1/2\": make it \
             gentler.",
        ),
        refusal(
            "the wedge's room through the top of the post",
            at(1728, Vec::new()),
            "The room for the wedge over Nuki would break out of the end of Post: move Nuki \
             further from that end, or put the wedge on its other side.",
        ),
    ]
}

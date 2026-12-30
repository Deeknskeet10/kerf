// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wedged half dovetail (kata-sage-ari, sage-kama): a rail's tenon,
//! undercut on its lower edge so that it is deeper at its tip than at the
//! shoulder, dropped into a mortise whose floor slopes to match it, and
//! held down there by a tapered wedge driven in over it.
//!
//! The rail meets a post with its end, the post's grain running across the
//! rail and along one of its sides, which is the tenon's height. The tenon
//! is the rail's full height at its tip, its upper edge flush with the
//! rail's upper side, and is undercut by the drop at the shoulder; across
//! the rail it is as thick as a mortise and tenon's, centred. It goes half
//! way into the post and stops there: the through form, which Bigsand's
//! desk below cuts, is not offered. The mortise is the tenon dropped into
//! place, and above it the room for the wedge: at least the drop high
//! everywhere, so that the lifted tenon passes under it, and taller towards
//! the mouth by the wedge's taper, its top sloping from the mouth down to
//! the bottom of the mortise. The tenon goes in raised by the drop, over
//! the slope, and drops onto it, where its dovetailed underside keeps it
//! from pulling out. The wedge, a made accessory in the post, is the
//! tapered prism that fills the room, its thin end inward; it locks the
//! joint and is knocked back out the way it widens, through the face the
//! rail enters. With the wedge out, the rail comes out in two legs of one
//! move (ADR 0014's check 5): up by the drop, and back out along itself.
//! Every slope lies on the one plane of the rail's length and the post's
//! grain, so nothing slants two ways (ADR 0022).
//!
//! Kumiki's version (`kumiki/joints/workshop/butt/wedged_half_dovetail_joint.py`,
//! MPL-2.0; nothing ported) cuts the same shape, "the nuki keeps its full
//! section at its tip and is undercut by `dovetail_depth` at the shoulder,
//! on the side opposite" the wedge, and takes the rail out in one slanted
//! move along the undercut. Kerf's steps run along the axes, so the two
//! legs take it out the way a woodworker lifts it. Kumiki's wedge tapers
//! at 10 degrees and is driven from either side; Kerf's is driven in from
//! the face the rail enters, at the source's slope below.
//!
//! Proportions, from "Katasage Ari (half Dovetailed Joint)" by WOmadeOD
//! (Instructables, undated, read on 29 December 2026 through the site's
//! own JSON, `https://www.instructables.com/json-api/showInstructableModel?urlString=Katasage-Ari-half-Dovetailed-Joint`,
//! since the page's body comes back empty to a plain fetch; the page is
//! <https://www.instructables.com/Katasage-Ari-half-Dovetailed-Joint/>),
//! for "the roughly 2½" square post, and 2½" beam":
//!
//! - **Length**: the mortise "to a depth of about half the post
//!   thickness". Kerf takes half the post's depth, rounded down to 1/16 in.
//! - **Drop**: "an undercut of about ¾"" on the 2 1/2 in beam, three tenths
//!   of its height. Kerf takes three tenths of the rail's height, to the
//!   nearest 1/16 in: its own reading of one example.
//! - **Wedge taper**: the mortise is chopped leaving its wedge end about
//!   1/4 in short, and "The top/wedge end is sloped from the layout line to
//!   the base of the mortise", "so that it flares by the ¼" we left
//!   initially"; then "Take the angle for the wedge from the slope at the
//!   top of the mortise". A flare of 1/4 in over a mortise half the 2 1/2
//!   in post deep, 1 1/4 in, is a slope of 1 in 5: the setting's default,
//!   kept as a ratio, never an angle.
//! - **Thickness**: as the mortise and tenon's, a third of the thinner of
//!   the rail and the post across it (Schwarz), rounded down to 1/16 in.
//!
//! The name: Jon of Bigsand Woodworking, "Sage-Kama Desk – Build 1" (4
//! March 2023, read on 29 December 2026 at
//! <https://www.bigsandwoodworking.com/sage-kama-desk-build-1/>): "The
//! technical name for these joints are kata-sage-ari (片下げ蟻), but a more
//! colloquial name is sage-kama (下げ鎌)", the kama a sickle, "a reference
//! to this joints half-dovetail". His desk's mortises are through ("Since
//! these are through mortises"). Of the wedges in his shelves' kata-sage-ari
//! ("Heavy Duty Shelves – Completion", 8 January 2023, read on 29 December
//! 2026 at <https://bigsandwoodworking.com/heavy-duty-shelves-completion>):
//! "I made the wedges long, tapped them from the inside to the outside of
//! the joint, and then cut the excess off flush". So the lists give the
//! blank to cut (a trimmed accessory, ADR 0020): tapered as its room is, 1
//! in longer than the room, Kerf's own allowance, with a note that says so.
//!
//! The wedge is above the tenon, towards the post's top, so that the rail
//! hangs on the slope. Set to drop the other way, it is below, towards the
//! post's bottom; a mirror swaps top and bottom (ADR 0017), so that setting
//! is turned over in a mirrored copy.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Setting, Value};
use kerf_geom::{Extent, Prism, Solid, SolidError};

use crate::boxes::{face, size};
use crate::made_up::{self, inches_64, rail_and_post, stock};
use crate::{
    Accessory, Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, says,
};

use super::{
    SIXTEENTH, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length, set_toggle,
};

/// The wedged half dovetail.
#[derive(Debug, Clone, Copy, Default)]
pub struct WedgedHalfDovetail;

const LENGTH: &str = "length";
const DROP: &str = "drop";
const THICKNESS: &str = "thickness";
const BELOW: &str = "wedge-below";
const TAPER: &str = "wedge-taper";

/// 1 in 5, the wedge's taper worked out: WOmadeOD's flare of 1/4 in over
/// a mortise 1 1/4 in deep.
const TAPER_USUAL: (u32, u32) = (1, 5);

/// 1 in, how much longer than its room the wedge is cut, to be driven home
/// and sawn off flush: Kerf's own figure. WOmadeOD saws the wedge "with a
/// point to begin with" and shortens it to fit, and Bigsand Woodworking
/// "made the wedges long" and cut "the excess off flush".
const WEDGE_ALLOWANCE: Length = Length::from_nm(Length::NM_PER_INCH);

static PARAMS: &[Param] = &[
    Param {
        key: LENGTH,
        label: "Length",
        help: "How far the tenon goes into {second}. Kerf makes it half the way through.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: DROP,
        label: "Drop",
        help: "How much shallower the tenon is at the shoulder than at its tip: how far it \
               drops onto the sloped floor of the mortise, and how tall the wedge is that \
               holds it there.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: THICKNESS,
        label: "Thickness",
        help: "Across the tenon. Kerf makes it a third of the thinner part.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: BELOW,
        label: "Wedge below",
        help: "Put the wedge below the tenon, towards the bottom of {second}, so that the \
               tenon drops upwards onto its slope. Off, the wedge is above it.",
        group: "Wedge",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: TAPER,
        label: "Wedge taper",
        help: "How fast the room for the wedge, and the wedge, narrow from the mouth of the \
               mortise to its bottom, a rise over a run. Kerf makes it 1 in 5, a flare of 1/4 in \
               over a mortise 1 1/4 in deep.",
        group: "Wedge",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
];

/// How the rail meets the post.
struct Layout {
    /// The way the rail's end at the joint looks.
    n: Direction,
    /// Where the shoulder is along `n`'s axis.
    shoulder: Length,
    /// The rail's box, in its own frame.
    rail: Extent,
    /// The post's box, in the rail's frame.
    post: Extent,
    /// The way to the wedge's side, along the post's grain: the post's top,
    /// or its bottom where the wedge is set below.
    up: Direction,
    /// The axis across the tenon's thickness.
    across: Axis,
}

impl Layout {
    fn depth(&self) -> Length {
        size(self.post, self.n.axis)
    }

    fn height(&self) -> Length {
        size(self.rail, self.up.axis)
    }

    /// The low and high sides across the tenon, centred on the rail by
    /// its own sides, the half nanometre of an odd difference going high.
    fn cheeks(&self, thickness: Length) -> (i64, i64) {
        let low = self.rail.min.along(self.across).nm()
            + (size(self.rail, self.across).nm() - thickness.nm()).div_euclid(2);
        (low, low + thickness.nm())
    }

    /// The rail-frame point `by` past the shoulder and `rise` past the
    /// rail's side towards the wedge, as its two coordinates on the plane
    /// of `n` and `up`, in the order a prism pushed along `across` wants.
    fn corner(&self, by: i64, rise: i64) -> [Length; 2] {
        let along = |start: Length, by: i64, way: Direction| {
            Length::from_nm(if way.positive {
                start.nm() + by
            } else {
                start.nm() - by
            })
        };
        let past = along(self.shoulder, by, self.n);
        let side = along(face(self.rail, self.up), rise, self.up);
        let mut point = kerf_core::Point3::default();
        point = point.with(self.n.axis, past).with(self.up.axis, side);
        [
            point.along(self.across.next()),
            point.along(self.across.next().next()),
        ]
    }

    /// A prism on the plane of `n` and `up` through `corners`, each so far
    /// past the shoulder and so far past the rail's side, across the tenon.
    fn prism(&self, corners: &[(i64, i64)], cheeks: (i64, i64)) -> Result<Solid, SolidError> {
        let outline = corners
            .iter()
            .map(|(by, rise)| self.corner(*by, *rise))
            .collect();
        Ok(Prism::new(
            self.across,
            outline,
            Length::from_nm(cheeks.0),
            Length::from_nm(cheeks.1),
        )?
        .into())
    }
}

/// How the rail meets the post, or why a wedged half dovetail cannot join
/// them. `below` puts the wedge towards the post's bottom.
fn layout(site: &Site, below: bool) -> Result<Layout, Says> {
    let (rail, post) = (site.parts[0], site.parts[1]);
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        _ => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " do not meet end to side. A wedged half dovetail joins the end of one part to \
                 the side of another."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            rail.part,
            " meets ",
            post.part,
            " with its side, not its end. A tenon is cut on the end of a part."
        ]);
    }
    if rail.category == kerf_core::Category::Sheet {
        return Err(says![
            rail.part,
            " is cut from a sheet, which has no end grain to cut a tenon on."
        ]);
    }
    let n = meets.face.outward();
    let top = site.face_in(1, Face::Top, 0);
    if top.axis == n.axis {
        return Err(says![
            "The grain of ",
            post.part,
            " runs along ",
            rail.part,
            ": a wedged half dovetail drops the tenon along the grain of the part it goes into, \
             across the rail."
        ]);
    }
    let up = if below { top.reversed() } else { top };
    let across = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != up.axis)
        .unwrap_or(Axis::Y);
    let rail_box = site.own_box(0);
    Ok(Layout {
        n,
        shoulder: face(rail_box, n),
        rail: rail_box,
        post: site.box_in(1, 0),
        up,
        across,
    })
}

/// What the values say.
struct Sizes {
    length: Length,
    drop: Length,
    thickness: Length,
    /// The wedge's taper, a rise over a run along the mortise.
    taper: (u32, u32),
}

impl Sizes {
    /// How much taller the wedge's room is at the mouth than at the bottom
    /// of the mortise: the tenon's length along the taper, to the nearest
    /// nanometre, if a length can say it.
    fn flare(&self) -> Option<Length> {
        super::mortise_and_tenon::slope_across(self.length, self.taper)
    }
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        length: length(LENGTH),
        drop: length(DROP),
        thickness: length(THICKNESS),
        taper: values.slope(TAPER).unwrap_or(TAPER_USUAL),
    }
}

fn below(values: &Values) -> bool {
    values.toggle(BELOW) == Some(true)
}

impl JointKind for WedgedHalfDovetail {
    fn key(&self) -> &'static str {
        "wedged-half-dovetail"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Wedged half dovetail"
    }

    fn about(&self) -> &'static str {
        "A tenon undercut on one edge to a half dovetail, dropped into a mortise whose floor \
         slopes to match, and held there by a tapered wedge driven in over it: the Japanese \
         kata-sage-ari, in everyday words sage-kama. It goes half way into the other part; the \
         through form is not offered. It holds without glue, and knocks apart."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site, false).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let below_set = set_toggle(joint, BELOW);
        let Ok(layout) = layout(site, below_set.unwrap_or(false)) else {
            return Values::default();
        };
        let depth = layout.depth();
        let height = layout.height();
        let length = set_length(joint, LENGTH)
            .unwrap_or_else(|| down_to_sixteenth(Length::from_nm(depth.nm() / 2)).max(SIXTEENTH));
        // A height is at most 2^41 nm, so three times it fits in 64 bits.
        let drop = set_length(joint, DROP).unwrap_or_else(|| {
            nearest_sixteenth(Length::from_nm(height.nm() * 3 / 10)).max(SIXTEENTH)
        });
        let rail_thick = size(layout.rail, layout.across);
        let post_thick = size(layout.post, layout.across);
        let thickness = set_length(joint, THICKNESS).unwrap_or_else(|| {
            down_to_sixteenth(Length::from_nm(rail_thick.nm().min(post_thick.nm()) / 3))
                .max(SIXTEENTH)
        });
        let resolved = |key, value: Length, most: Length| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: Limits::Length {
                least: SIXTEENTH,
                most: most.max(SIXTEENTH),
            },
            applies: true,
        };
        let taper = match joint.setting(TAPER) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => TAPER_USUAL,
        };
        let below_one =
            |length: Length| Length::from_nm(length.nm() - Length::SIXTY_FOURTH_INCH.nm());
        Values(vec![
            resolved(LENGTH, length, below_one(depth)),
            resolved(DROP, drop, below_one(height)),
            resolved(THICKNESS, thickness, rail_thick.min(post_thick)),
            Resolved {
                key: BELOW,
                value: Value::Toggle(below_set.unwrap_or(false)),
                set: below_set.is_some(),
                limits: Limits::None,
                applies: true,
            },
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
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site, below(values)) else {
            return Vec::new();
        };
        let sizes = sizes(values);
        let (rail, post) = (site.parts[0].part, site.parts[1].part);
        let wrong = |about: &'static str, says: Says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if !sizes.length.is_positive() {
            return wrong(
                LENGTH,
                says!["The tenon's length must be more than nothing."],
            );
        }
        if !sizes.thickness.is_positive() {
            return wrong(
                THICKNESS,
                says!["The tenon's thickness must be more than nothing."],
            );
        }
        let (rise, run) = sizes.taper;
        if rise == 0 || run == 0 || rise >= run {
            return wrong(
                TAPER,
                says![format!(
                    "A taper of {rise} in {run} is not one a wedge can have: make it a gentle \
                     slope, less than one in one and more than none."
                )],
            );
        }
        if !sizes.drop.is_positive() || sizes.drop >= layout.height() {
            return wrong(
                DROP,
                says![
                    "The drop must be more than nothing and less than ",
                    rail,
                    "'s ",
                    layout.height(),
                    " height, or there is no dovetail to hold it."
                ],
            );
        }
        if sizes.length >= layout.depth() {
            return wrong(
                LENGTH,
                says![
                    "A tenon ",
                    sizes.length,
                    " long would reach through ",
                    post,
                    ", which is ",
                    layout.depth(),
                    " deep: make it shorter."
                ],
            );
        }
        let (low, high) = layout.cheeks(sizes.thickness);
        if low < layout.post.min.along(layout.across).nm()
            || high > layout.post.max.along(layout.across).nm()
            || sizes.thickness > size(layout.rail, layout.across)
        {
            return wrong(
                THICKNESS,
                says![
                    "A tenon ",
                    sizes.thickness,
                    " thick is thicker than ",
                    rail,
                    " or than ",
                    post,
                    " can take: make it thinner."
                ],
            );
        }
        // The room for the wedge, the drop and the taper past the rail's
        // side at the mouth, must stay inside the post.
        // Not `None`: a taper gentler than one in one, as checked above,
        // over a tenon no longer than a length. Refused in the taper's
        // words if it were.
        let Some(flare) = sizes.flare() else {
            return wrong(
                TAPER,
                says![format!(
                    "A taper of {rise} in {run} is not one a wedge can have: make it a gentle \
                     slope, less than one in one and more than none."
                )],
            );
        };
        let tallest = Length::from_nm(sizes.drop.nm() + flare.nm());
        let side = face(layout.rail, layout.up).nm();
        let room = if layout.up.positive {
            side + tallest.nm()
        } else {
            side - tallest.nm()
        };
        let end = face(layout.post, layout.up).nm();
        let inside = if layout.up.positive {
            room < end
        } else {
            room > end
        };
        if !inside {
            return wrong(
                DROP,
                says![
                    "The room for the wedge, ",
                    super::up_to_sixty_fourth(tallest),
                    " past the side of ",
                    rail,
                    " at the mouth of the mortise, would break out of the end of ",
                    post,
                    ": move ",
                    rail,
                    " further from that end, or put the wedge on its other side."
                ],
            );
        }
        vec![Finding {
            level: Level::Note,
            says: says![
                "The wedge is listed as a blank to cut, tapered as its room is, ",
                format!("{rise} in {run}"),
                ", and ",
                WEDGE_ALLOWANCE,
                " longer than the room: drive it home over the tenon, thin end first, and saw off \
                 what stands out of ",
                post,
                " flush with its face."
            ],
            about: TAPER,
        }]
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site, below(values))?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the tenon's shape. Please report it."];
        let (long, drop, height) = (sizes.length.nm(), sizes.drop.nm(), layout.height().nm());
        let cheeks = layout.cheeks(sizes.thickness);
        // The tenon: flush with the rail's side at the top, the rail's
        // full height at its tip, the drop less at the shoulder.
        let tenon = layout
            .prism(
                &[(0, 0), (long, 0), (long, -height), (0, -height + drop)],
                cheeks,
            )
            .map_err(fault)?;
        // The room over the tenon is the drop high at the bottom of the
        // mortise and taller by the taper towards the mouth.
        let flare = sizes
            .flare()
            .ok_or_else(|| says!["Kerf could not build the tenon's shape. Please report it."])?
            .nm();
        // The mortise: the tenon's slope carried back one length past the
        // face it enters, where it stands a drop higher, and the room's top
        // carried back on its own line, where it stands two flares higher:
        // all on whole nanometres.
        let mortise = layout
            .prism(
                &[
                    (-long, drop + 2 * flare),
                    (long, drop),
                    (long, -height),
                    (-long, -height + 2 * drop),
                ],
                cheeks,
            )
            .map_err(fault)?;
        let wedge = layout
            .prism(
                &[(0, drop + flare), (long, drop), (long, 0), (0, 0)],
                cheeks,
            )
            .map_err(fault)?;
        let carry = |solid: &Solid| site.stance(0).solid(solid).map_err(fault);
        // The wedge at its head, the mouth of the mortise.
        let head = Length::from_nm(drop + flare);
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(layout.n),
                        by: sizes.length,
                        keeps: vec![Piece {
                            label: "dovetailed tenon",
                            solid: tenon,
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "mortise",
                        solid: carry(&mortise)?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: vec![Accessory {
                label: "wedge",
                source: Source::Made,
                size: Size::Flat {
                    width: sizes.thickness.max(head),
                    thickness: sizes.thickness.min(head),
                    length: Length::from_nm(sizes.length.nm() + WEDGE_ALLOWANCE.nm()),
                },
                trimmed: true,
                within: 1,
                solid: Some(carry(&wedge)?),
                out: site.direction_in(0, layout.n.reversed(), 1),
                travel: sizes.length,
                locks: true,
            }],
            steps: vec![
                // Up off the slope into the wedge's room: a leg of the move.
                Step {
                    moves: 0,
                    along: layout.up,
                    travel: sizes.drop,
                },
                Step {
                    moves: 0,
                    along: layout.n.reversed(),
                    travel: sizes.length,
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

    /// The wedge is above or below the tenon by the post's top and bottom,
    /// and a mirror swaps their names (ADR 0017): the copy's setting is
    /// turned over, so that its wedge is on the image of the original's
    /// side. A joint that set nothing has its wedge above, so its copy is
    /// set below. A value that is not yes or no is kept as it is.
    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        let mut settings = joint.settings.clone();
        match settings.iter_mut().find(|setting| setting.key == BELOW) {
            Some(setting) => {
                if let Value::Toggle(on) = setting.value {
                    setting.value = Value::Toggle(!on);
                }
            }
            None => settings.push(Setting::new(BELOW, Value::Toggle(true))),
        }
        settings
    }
}

/// The made-up joints of this kind.
fn cases(kind: &WedgedHalfDovetail) -> Vec<Case> {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let beam = stock("beam", inches_64(160), inches_64(160));
    let square_post = stock("square-post", inches_64(160), inches_64(160));
    let odd_rail = stock("odd-rail", inches_64(223), inches_64(97));
    let odd_post = stock("odd-post", inches_64(225), inches_64(227));
    let timber = stock("timber", inches_64(459), inches_64(305));
    let big_post = stock("big-post", inches_64(617), inches_64(617));
    let set = |key: &str, value: Value| Setting::new(key, value);
    let joined = |rail: &kerf_core::Stock,
                  post: &kerf_core::Stock,
                  (rail_len, post_len, top): (i64, i64, i64),
                  flat: bool,
                  settings: Vec<Setting>| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                rail,
                post,
                inches_64(rail_len),
                inches_64(post_len),
                inches_64(top),
                flat,
            ),
            settings,
        )
    };
    vec![
        // The kind's picture: short parts, so that the tenon's undercut and
        // the tapered wedge fill the frame.
        case(
            "a short rail into a short post",
            joined(&rail, &post, (256, 576, 384), false, Vec::new()),
        ),
        case(
            "a rail on edge into a post",
            joined(&rail, &post, (640, 1280, 1024), false, Vec::new()),
        ),
        case(
            "a square beam into a square post, as the example's",
            joined(&beam, &square_post, (1024, 1280, 640), false, Vec::new()),
        ),
        case(
            "odd sizes, laid flat, the wedge below",
            joined(
                &odd_rail,
                &odd_post,
                (1279, 1921, 1601),
                true,
                vec![set(BELOW, Value::Toggle(true))],
            ),
        ),
        case(
            "a heavy timber, a deep drop set by hand",
            joined(
                &timber,
                &big_post,
                (5000, 6000, 5500),
                false,
                vec![
                    set(DROP, Value::Length(inches_64(97))),
                    set(LENGTH, Value::Length(inches_64(301))),
                ],
            ),
        ),
        case(
            "a gentle taper set by hand, 1 in 10",
            joined(
                &rail,
                &post,
                (640, 1280, 1024),
                false,
                vec![set(TAPER, Value::Slope { rise: 1, run: 10 })],
            ),
        ),
    ]
}

/// The refusals of this kind, each with a case that reaches it.
fn refusals(kind: &WedgedHalfDovetail) -> Vec<Refusal> {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let set = |key: &str, value: Value| Setting::new(key, value);
    let at = |top: i64, settings: Vec<Setting>| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                &rail,
                &post,
                inches_64(640),
                inches_64(1280),
                inches_64(top),
                false,
            ),
            settings,
        )
    };
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        refusal(
            "a drop as deep as the rail",
            at(1024, vec![set(DROP, length(224))]),
            "The drop must be more than nothing and less than Rail's 3 1/2\" height, or there \
             is no dovetail to hold it.",
        ),
        refusal(
            "a wedge taper as steep as one in one",
            at(1024, vec![set(TAPER, Value::Slope { rise: 1, run: 1 })]),
            "A taper of 1 in 1 is not one a wedge can have: make it a gentle slope, less than \
             one in one and more than none.",
        ),
        refusal(
            "a tenon that reaches through the post",
            at(1024, vec![set(LENGTH, length(224))]),
            "A tenon 3 1/2\" long would reach through Post, which is 3 1/2\" deep: make it \
             shorter.",
        ),
        refusal(
            "a tenon as thick as the post",
            at(1024, vec![set(THICKNESS, length(225))]),
            "A tenon 3 33/64\" thick is thicker than Rail or than Post can take: make it \
             thinner.",
        ),
        refusal(
            "the wedge's room through the top of the post",
            at(1280, Vec::new()),
            "The room for the wedge, 1 27/64\" past the side of Rail at the mouth of the mortise, \
             would break out of the end of Post: move Rail further from that end, or put the \
             wedge on its other side.",
        ),
        refusal(
            "a tenon of no length",
            at(1024, vec![set(LENGTH, length(0))]),
            "The tenon's length must be more than nothing.",
        ),
    ]
}

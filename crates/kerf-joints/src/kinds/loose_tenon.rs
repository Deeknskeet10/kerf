// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose tenon: a mortise in each part, and a separate tenon glued
//! into both.
//!
//! The rail meets the other part with its end, as `super::fastened` lays
//! the two out with ends only: an end against a face. A mortise is cut
//! into the rail's end and another into the face it meets, and the tenon
//! reaches into both. It holds as a mortise and tenon does, the tenon's
//! cheeks glued to the mortises' walls, without the rail having to be
//! cut to a shoulder.
//!
//! The tenon is either made in the shop, ripped and planed from a strip
//! of wood (the default), or bought: a Festool Domino.
//!
//! # What is modelled, and what is not
//!
//! The mortises are drawn with square ends and the tenon with square
//! edges, both boxes. A mortise cut with a router or a Domino joiner has
//! round ends, and the tenon is rounded to fit: a made one "with a
//! round-over bit or file to fit the mortise" (Craig Bentzley, "Slot
//! Mortising Jig", Woodcraft, 9 April 2012, read for Kerf on 28 December
//! 2026 at <https://woodcraft.com/blog_entries/slot-mortising-jig>), and a
//! Domino comes rounded. The volumes are those of the square-ended
//! shapes; the cut list's sizes are the strip's, before it is rounded,
//! which is what is planed and ripped.
//!
//! # A made tenon
//!
//! A loose tenon stands in for the tenon of a mortise and tenon, and Kerf
//! sizes it by the same rules (`super::mortise_and_tenon`); taking them
//! over to a loose tenon is Kerf's own reading.
//!
//! - **Thickness.** "make the thickness of the tenon 1/3 the thickness of
//!   the rail you're cutting it into" (George Vondriska, "Make a Mortise
//!   and Tenon Joint", Laguna Tools, 26 May 2021, read for Kerf on 28
//!   December 2026 at <https://info.lagunatools.com/make-a-mortise-and-tenon-joint>):
//!   a third of the joint's thickness, rounded down to a whole 1/16 in.
//! - **Width.** "Make the tenon one-half the width of the rail you're
//!   cutting it on" (Christopher Schwarz, as `super::mortise_and_tenon`
//!   quotes him): half the joint's length, rounded down to a whole 1/16
//!   in, and the mortises as long as the tenon is wide: "you can make the
//!   tenon width match the mortise length" (Paul Anthony, "Joinery Class:
//!   Loose-Tenon Joinery", Woodcraft, 3 June 2016, read for Kerf on 28
//!   December 2026 at
//!   <https://www.woodcraft.com/blogs/cabinetry-furniture-making/joinery-class-loose-tenon-joinery>).
//! - **Depth.** Each mortise is as deep as a tenon of the mortise and
//!   tenon is long: five times the tenon's thickness, and never more than
//!   three quarters of the part it is cut in, so that a quarter is left
//!   behind it; rounded down to a whole 1/16 in. The same depth in both
//!   parts.
//! - **Length.** The tenon is cut "1⁄16" shorter than needed to allow room
//!   for glue." (Bentzley, as above): twice the depth less 1/16 in, and
//!   centred on the joint, so that 1/32 in is left at the bottom of each
//!   mortise. Sharing the 1/16 in between the two is Kerf's own.
//!
//! Its grain runs along its length, from the bottom of one mortise to the
//! bottom of the other, across the joint, so that it is long grain that
//! bridges the two parts: its `Size::Flat` length is that way, its width
//! along the joint, its thickness across it.
//!
//! # A bought tenon
//!
//! Festool's sizes, thickness by width by length in millimetres, from its
//! 2025 catalogue (read for Kerf on 28 December 2026 at
//! <https://online.flippingbook.com/view/1033780482/168-169>): 4x17x20,
//! 5x19x30, 6x20x40, 8x22x40, 8x22x50, 8x22x80, 8x22x100, 10x24x50,
//! 10x24x80, 10x24x100, 12x26x100, 12x26x140, 14x28x100 and 14x28x140.
//! The depth of each mortise is half the tenon's length: "The domino
//! should generally be centered within the joint; that is, the routing
//! depth should correspond to half of the domino length." (Festool,
//! "DOMINO Joining System", read for Kerf on 28 December 2026 at
//! <https://online.flippingbook.com/view/778770/19/>). The mortise is as
//! long as the tenon is wide, the joiner's tightest width setting ("13 mm
//! plus the cutter diameter" on the DF 500, the booklet's page 20), and as
//! wide as the tenon is thick, so that the tenon fills it: no room for
//! glue is drawn.
//!
//! The size is chosen by a rule of Kerf's own, the made tenon's rules
//! read onto the sizes sold: the thickest no thicker than a third of the
//! joint's thickness (the thinnest if none is), and of those no wider
//! than the joint, then the longest whose half is no more than three
//! quarters of either part's depth (the shortest if none is).
//!
//! # Where it goes
//!
//! Centred on the joint both ways, the odd half nanometre to the high
//! side, which a mirror carries to the high side of the copy
//! (`docs/adr/0017-a-mirrored-copy.md`). The end it meets with is the
//! rail's own +Z or -Z end, and the tenon is laid out from the joint's
//! plane, so a mirror that turns the rail's Z over needs no setting.

use kerf_core::{Joint, Length, Point3, Setting, Value};
use kerf_geom::Extent;

use crate::made_up::{inches_64, stock};
use crate::{
    Accessory, Case, Choice, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Variant, Void, says,
};

use super::case_corner::boxed;
use super::fastened::{Faces, faces, scenes};
use super::{SIXTEENTH, case, down_to_sixteenth, refusal, set_length};

/// The loose tenon.
#[derive(Debug, Clone, Copy, Default)]
pub struct LooseTenon;

/// What the joint is called in its refusals.
const WORD: &str = "loose tenon";

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
const TENON: &str = "tenon";
const MADE: &str = "made";
const BOUGHT: &str = "bought";
const DOMINO: &str = "domino";
const THICKNESS: &str = "tenon-thickness";
const WIDTH: &str = "tenon-width";
const DEPTH: &str = "mortise-depth";

const TENON_CHOICES: &[Choice] = &[
    Choice {
        key: MADE,
        label: "Made in the shop from a strip of wood",
    },
    Choice {
        key: BOUGHT,
        label: "Bought: a Festool Domino",
    },
];

/// The Dominos sold: thickness, width and length in millimetres, and the
/// key and the trade name.
struct Sold {
    thick: i64,
    wide: i64,
    long: i64,
    key: &'static str,
    name: &'static str,
}

const fn sold(thick: i64, wide: i64, long: i64, key: &'static str, name: &'static str) -> Sold {
    Sold {
        thick,
        wide,
        long,
        key,
        name,
    }
}

const DOMINOS: [Sold; 14] = [
    sold(4, 17, 20, "4x17x20", "Domino 4x17x20"),
    sold(5, 19, 30, "5x19x30", "Domino 5x19x30"),
    sold(6, 20, 40, "6x20x40", "Domino 6x20x40"),
    sold(8, 22, 40, "8x22x40", "Domino 8x22x40"),
    sold(8, 22, 50, "8x22x50", "Domino 8x22x50"),
    sold(8, 22, 80, "8x22x80", "Domino 8x22x80"),
    sold(8, 22, 100, "8x22x100", "Domino 8x22x100"),
    sold(10, 24, 50, "10x24x50", "Domino 10x24x50"),
    sold(10, 24, 80, "10x24x80", "Domino 10x24x80"),
    sold(10, 24, 100, "10x24x100", "Domino 10x24x100"),
    sold(12, 26, 100, "12x26x100", "Domino 12x26x100"),
    sold(12, 26, 140, "12x26x140", "Domino 12x26x140"),
    sold(14, 28, 100, "14x28x100", "Domino 14x28x100"),
    sold(14, 28, 140, "14x28x140", "Domino 14x28x140"),
];

const DOMINO_CHOICES: &[Choice] = &[
    Choice {
        key: "4x17x20",
        label: "4 x 17 x 20 mm",
    },
    Choice {
        key: "5x19x30",
        label: "5 x 19 x 30 mm",
    },
    Choice {
        key: "6x20x40",
        label: "6 x 20 x 40 mm",
    },
    Choice {
        key: "8x22x40",
        label: "8 x 22 x 40 mm",
    },
    Choice {
        key: "8x22x50",
        label: "8 x 22 x 50 mm",
    },
    Choice {
        key: "8x22x80",
        label: "8 x 22 x 80 mm",
    },
    Choice {
        key: "8x22x100",
        label: "8 x 22 x 100 mm",
    },
    Choice {
        key: "10x24x50",
        label: "10 x 24 x 50 mm",
    },
    Choice {
        key: "10x24x80",
        label: "10 x 24 x 80 mm",
    },
    Choice {
        key: "10x24x100",
        label: "10 x 24 x 100 mm",
    },
    Choice {
        key: "12x26x100",
        label: "12 x 26 x 100 mm",
    },
    Choice {
        key: "12x26x140",
        label: "12 x 26 x 140 mm",
    },
    Choice {
        key: "14x28x100",
        label: "14 x 28 x 100 mm",
    },
    Choice {
        key: "14x28x140",
        label: "14 x 28 x 140 mm",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: TENON,
        label: "Tenon",
        help: "Whether the tenon is made in the shop, planed and ripped from a strip of wood \
               and rounded to fit, or bought ready made for a Festool Domino joiner.",
        group: "",
        kind: ParamKind::Choice(TENON_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: DOMINO,
        label: "Domino size",
        help: "Thickness by width by length. Each mortise is cut half the length deep, \
               Festool's rule.",
        group: "",
        kind: ParamKind::Choice(DOMINO_CHOICES),
        only_where_it_applies: true,
    },
    Param {
        key: THICKNESS,
        label: "Tenon thickness",
        help: "How thick the strip is planed: a third of the joint's thickness is the rule.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: WIDTH,
        label: "Tenon width",
        help: "How wide the strip is ripped, and how long each mortise is cut.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: DEPTH,
        label: "Mortise depth",
        help: "How deep each mortise is cut, the same in both parts. The tenon is cut 1/16\" \
               shorter than the two together, for glue.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
];

/// 1/16 in, the room for glue; 1/32 in at each end.
const ROOM: Length = SIXTEENTH;

const MM: i64 = 1_000_000;

/// The Domino worked out for `faces`, by this module's rule.
fn domino_for(faces: &Faces) -> &'static Sold {
    let thick = faces.thickness().nm();
    let long = faces.length().nm();
    let fits_across = |sold: &&Sold| 3 * sold.thick * MM <= thick;
    let fits_along = |sold: &&Sold| sold.wide * MM <= long;
    let thickest = DOMINOS
        .iter()
        .rev()
        .find(|sold| fits_across(sold) && fits_along(sold))
        .map_or(DOMINOS[0].thick, |sold| sold.thick);
    let deep = |sold: &&Sold| {
        let half = sold.long * MM / 2;
        4 * half <= 3 * faces.beyond.nm() && 4 * half <= 3 * faces.behind.nm()
    };
    let of_that = || DOMINOS.iter().filter(move |sold| sold.thick == thickest);
    of_that()
        .rev()
        .find(deep)
        .or_else(|| of_that().next())
        .unwrap_or(&DOMINOS[0])
}

/// The Domino with `key`.
fn domino(key: &str) -> Option<&'static Sold> {
    DOMINOS.iter().find(|sold| sold.key == key)
}

/// Every value of one joint, as numbers.
struct Set {
    /// The Domino, for a bought tenon.
    bought: Option<&'static Sold>,
    thickness: Length,
    width: Length,
    depth: Length,
}

impl Set {
    fn of(values: &Values) -> Option<Self> {
        if values.choice(TENON)? == BOUGHT {
            let sold = domino(values.choice(DOMINO)?)?;
            Some(Self {
                bought: Some(sold),
                thickness: Length::from_nm(sold.thick * MM),
                width: Length::from_nm(sold.wide * MM),
                depth: Length::from_nm(sold.long * MM / 2),
            })
        } else {
            Some(Self {
                bought: None,
                thickness: values.length(THICKNESS)?,
                width: values.length(WIDTH)?,
                depth: values.length(DEPTH)?,
            })
        }
    }

    /// How long the tenon is.
    fn length(&self) -> Length {
        if self.bought.is_some() {
            Length::from_nm(2 * self.depth.nm())
        } else {
            Length::from_nm(2 * self.depth.nm() - ROOM.nm())
        }
    }

    /// The room left at the bottom of each mortise.
    fn room(&self) -> i64 {
        self.depth.nm() - self.length().nm() / 2
    }
}

/// The box from `by` past the joint's plane along `n` (less than nothing
/// back into the rail), `width` along `t` and `thickness` across `u`,
/// centred on the joint, in the rail's frame.
fn slab(faces: &Faces, [from, to]: [i64; 2], width: Length, thickness: Length) -> Extent {
    let centre = |[low, high]: [Length; 2], size: Length| {
        let middle = (low.nm() + high.nm() + 1).div_euclid(2);
        let start = middle - size.nm() / 2;
        [start, start + size.nm()]
    };
    let [t0, t1] = centre(faces.along, width);
    let [u0, u1] = centre(faces.across, thickness);
    let (one, other) = (faces.point(from, t0, u0), faces.point(to, t1, u1));
    let pick = |pick_low: bool| {
        let mut point = Point3::default();
        for axis in [kerf_core::Axis::X, kerf_core::Axis::Y, kerf_core::Axis::Z] {
            let (a, b) = (one.along(axis), other.along(axis));
            point = point.with(axis, if pick_low { a.min(b) } else { a.max(b) });
        }
        point
    };
    Extent {
        min: pick(true),
        max: pick(false),
    }
}

impl JointKind for LooseTenon {
    fn key(&self) -> &'static str {
        "loose-tenon"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Loose tenon"
    }

    fn about(&self) -> &'static str {
        "A mortise in the end of one part and another in the face it meets, and a separate \
         tenon glued into both: as strong as a mortise and tenon without cutting a tenon on \
         the rail. The tenon is made from a strip of wood, or bought for a Domino joiner. Kerf \
         draws the mortises with square ends; rout them, and round the tenon to fit."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        faces(site, WORD, true).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(faces) = faces(site, WORD, true) else {
            return Values::default();
        };
        let set_tenon = match joint.setting(TENON) {
            Some(Value::Choice(key)) if key == MADE || key == BOUGHT => Some(key.clone()),
            _ => None,
        };
        let bought = set_tenon.as_deref() == Some(BOUGHT);
        let set_domino = match joint.setting(DOMINO) {
            Some(Value::Choice(key)) if domino(key).is_some() => Some(key.clone()),
            _ => None,
        };
        let worked_domino = domino_for(&faces).key;
        let thickness = set_length(joint, THICKNESS)
            .unwrap_or_else(|| down_to_sixteenth(Length::from_nm(faces.thickness().nm() / 3)));
        let width = set_length(joint, WIDTH)
            .unwrap_or_else(|| down_to_sixteenth(Length::from_nm(faces.length().nm() / 2)));
        let depth = set_length(joint, DEPTH).unwrap_or_else(|| {
            let deepest = faces.beyond.nm().min(faces.behind.nm()) * 3 / 4;
            down_to_sixteenth(Length::from_nm((5 * thickness.nm()).min(deepest)))
        });
        let length = |key, value: Length, least: Length, most: Length| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: Limits::Length { least, most },
            applies: !bought,
        };
        Values(vec![
            Resolved {
                key: TENON,
                value: Value::Choice(set_tenon.clone().unwrap_or_else(|| MADE.to_owned())),
                set: set_tenon.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: DOMINO,
                value: Value::Choice(
                    set_domino
                        .clone()
                        .unwrap_or_else(|| worked_domino.to_owned()),
                ),
                set: set_domino.is_some(),
                limits: Limits::None,
                applies: bought,
            },
            length(THICKNESS, thickness, SIXTEENTH, faces.thickness()),
            length(WIDTH, width, SIXTEENTH, faces.length()),
            length(DEPTH, depth, SIXTEENTH, faces.beyond.min(faces.behind)),
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(faces) = faces(site, WORD, true) else {
            return Vec::new();
        };
        let Some(set) = Set::of(values) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let wrong = |says, about| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if !set.thickness.is_positive() {
            return wrong(says!["The tenon must be thicker than nothing."], THICKNESS);
        }
        if !set.width.is_positive() {
            return wrong(says!["The tenon must be wider than nothing."], WIDTH);
        }
        if set.depth.nm() <= ROOM.nm() / 2 {
            return wrong(
                says!["The mortises must be deeper than the 1/32\" left at their bottoms."],
                DEPTH,
            );
        }
        if let Some(sold) = set.bought {
            if set.width > faces.length() {
                return wrong(
                    says![
                        format!("A {} is {} mm wide, wider than the ", sold.name, sold.wide),
                        faces.length(),
                        " of the joint: choose a smaller one."
                    ],
                    DOMINO,
                );
            }
            if set.thickness >= faces.thickness() {
                return wrong(
                    says![
                        format!(
                            "A {} is {} mm thick, as thick as the ",
                            sold.name, sold.thick
                        ),
                        faces.thickness(),
                        " of the joint or more: choose a thinner one."
                    ],
                    DOMINO,
                );
            }
        } else {
            if set.width > faces.length() {
                return wrong(
                    says![
                        "A tenon ",
                        set.width,
                        " wide does not fit in the ",
                        faces.length(),
                        " of the joint."
                    ],
                    WIDTH,
                );
            }
            if set.thickness >= faces.thickness() {
                return wrong(
                    says![
                        "A tenon ",
                        set.thickness,
                        " thick leaves no wall beside it in the ",
                        faces.thickness(),
                        " of the joint."
                    ],
                    THICKNESS,
                );
            }
        }
        for (part, room) in [(other, faces.beyond), (one, faces.behind)] {
            if set.depth >= room {
                return wrong(
                    says![
                        "Mortises ",
                        set.depth,
                        " deep go through ",
                        part,
                        ", which is ",
                        room,
                        " deep there: make them shallower."
                    ],
                    if set.bought.is_some() { DOMINO } else { DEPTH },
                );
            }
        }
        let mut findings = Vec::new();
        let reach = Length::from_nm(set.length().nm() / 2);
        if reach.nm() < 2 * set.thickness.nm() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The tenon reaches only ",
                    reach,
                    " into each part: Laguna Tools' rule is a tenon \"twice as long as it is \
                     thick\", ",
                    Length::from_nm(2 * set.thickness.nm()),
                    " here."
                ],
                about: if set.bought.is_some() { DOMINO } else { DEPTH },
            });
        }
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let faces = faces(site, WORD, true)?;
        let fault = || says!["Kerf could not build the loose tenon. Please report it."];
        let set = Set::of(values).ok_or_else(fault)?;
        let (depth, reach, room) = (set.depth.nm(), crate::REACH.nm(), set.room());
        let carry = |solid: kerf_geom::Solid| site.stance(0).solid(&solid);
        let slab = |range| slab(&faces, range, set.width, set.thickness);
        let to_solid = |extent| crate::boxes::solid(extent);
        let size = match set.bought {
            Some(sold) => Size::Named(sold.name),
            None => Size::Flat {
                width: set.width,
                thickness: set.thickness,
                length: set.length(),
            },
        };
        let build = || -> Result<JointResult, kerf_geom::SolidError> {
            let mut result = JointResult {
                cuts: [PartCut::default(), PartCut::default()],
                voids: Vec::new(),
                accessories: Vec::new(),
                steps: vec![Step {
                    moves: 0,
                    along: faces.n.reversed(),
                    travel: set.length(),
                }],
            };
            result.cuts[0].removes.push(Piece {
                label: "mortise",
                solid: to_solid(slab([-depth, reach]))?,
            });
            result.cuts[1].removes.push(Piece {
                label: "mortise",
                solid: carry(to_solid(slab([-reach, depth]))?)?,
            });
            if room > 0 {
                result.voids.push(Void {
                    within: 0,
                    solid: to_solid(slab([-depth, -depth + room]))?,
                });
                result.voids.push(Void {
                    within: 1,
                    solid: carry(to_solid(slab([depth - room, depth]))?)?,
                });
            }
            let half = set.length().nm() / 2;
            result.accessories.push(Accessory {
                label: "loose tenon",
                source: if set.bought.is_some() {
                    Source::Bought
                } else {
                    Source::Made
                },
                size,
                within: 0,
                solid: Some(to_solid(slab([-half, set.length().nm() - half]))?),
                out: faces.n,
                travel: Length::from_nm(half),
                locks: false,
            });
            Ok(result)
        };
        build().map_err(|_| fault())
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Loose tenon, bought",
            about: "A loose tenon bought ready made for a Festool Domino joiner, with both \
                    mortises cut half its length deep.",
            settings: vec![Setting::new(TENON, Value::Choice(BOUGHT.to_owned()))],
            case: 1,
        }]
    }
}

/// The made-up joints of this kind. The first is its picture, and the
/// second the bought entry's.
fn cases(kind: &LooseTenon) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid; the odd ones are an odd number
    // of nanometres.
    let apron = stock("apron", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let rail = stock("frame-rail", inches_64(160), inches_64(48));
    let stile = stock("frame-stile", inches_64(128), inches_64(48));
    let half = stock("half-board", inches_64(256), inches_64(32));
    let heavy = stock("heavy", inches_64(352), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd = stock("odd", inches_64(255), inches_64(47));
    let bought = || vec![Setting::new(TENON, Value::Choice(BOUGHT.to_owned()))];
    let with = |more: Setting| {
        let mut settings = bought();
        settings.push(more);
        settings
    };
    vec![
        case(
            "an apron into a leg, made, defaults",
            scenes::rail_into_post(kind, [&apron, &leg], [512, 768], 704, false, Vec::new()),
        ),
        case(
            "an apron into a leg, bought",
            scenes::rail_into_post(kind, [&apron, &leg], [512, 768], 704, false, bought()),
        ),
        case(
            "a frame rail into a stile",
            scenes::rail_into_post(kind, [&rail, &stile], [384, 768], 640, false, Vec::new()),
        ),
        case(
            "a frame rail into a stile, bought",
            scenes::rail_into_post(kind, [&rail, &stile], [384, 768], 640, false, bought()),
        ),
        case(
            "a box corner of 1/2 in boards, bought",
            boxed(kind, [&half, &half], [512, 384], bought()),
        ),
        case(
            "a heavy rail into a post",
            scenes::rail_into_post(kind, [&heavy, &post], [960, 1920], 1600, false, Vec::new()),
        ),
        case(
            "a heavy rail into a post, bought",
            scenes::rail_into_post(kind, [&heavy, &post], [960, 1920], 1600, false, bought()),
        ),
        case(
            "odd stock",
            scenes::rail_into_post(kind, [&odd, &odd], [767, 1279], 1023, false, Vec::new()),
        ),
        case(
            "an apron laid flat into a leg",
            scenes::rail_into_post(kind, [&apron, &leg], [512, 768], 704, true, Vec::new()),
        ),
        case(
            "a short Domino set by hand",
            scenes::rail_into_post(
                kind,
                [&apron, &leg],
                [512, 768],
                704,
                false,
                with(Setting::new(DOMINO, Value::Choice("8x22x40".to_owned()))),
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &LooseTenon) -> Vec<Refusal> {
    let apron = stock("apron", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let stick = stock("stick", inches_64(64), inches_64(48));
    let board = stock("board", inches_64(256), inches_64(48));
    let bought = |key: &str| {
        vec![
            Setting::new(TENON, Value::Choice(BOUGHT.to_owned())),
            Setting::new(DOMINO, Value::Choice(key.to_owned())),
        ]
    };
    vec![
        refusal(
            "two boards edge to edge",
            scenes::edge_to_edge(kind, &board, 768, Vec::new()),
            "Left board and Right board lie side by side. A loose tenon joins the end of one part \
             to the side of another.",
        ),
        refusal(
            "a Domino wider than the rail",
            scenes::rail_into_post(
                kind,
                [&stick, &leg],
                [512, 768],
                704,
                false,
                bought("14x28x140"),
            ),
            "A Domino 14x28x140 is 28 mm wide, wider than the 1\" of the joint: choose a \
             smaller one.",
        ),
        refusal(
            "mortises through the leg",
            scenes::rail_into_post(
                kind,
                [&apron, &leg],
                [512, 768],
                704,
                false,
                vec![Setting::new(DEPTH, Value::Length(inches_64(112)))],
            ),
            "Mortises 1 3/4\" deep go through Post, which is 1 3/4\" deep there: make them \
             shallower.",
        ),
    ]
}

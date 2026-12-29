// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tongue and groove: two boards edge to edge, a tongue along the edge
//! of one let into a groove along the edge of the other, the whole way the
//! edges meet.
//!
//! # How it is laid out
//!
//! Everything is worked out in the frame of the board that carries the
//! tongue (`docs/adr/0001-frames-and-the-grid.md`). Its edge at the joint
//! looks along `n`; the boards' thickness runs along `t`, the third axis
//! after `n` and the grain. The tongue board grows past its edge by the
//! tongue's length and keeps the tongue there, so the cut list has it
//! wider by the tongue (`docs/adr/0013-what-a-joint-does-to-a-part.md`),
//! and its stock must give that width. The other board loses the groove:
//! the tongue's own box carried into its frame and run on past its
//! bottom by the groove's extra depth, which is left empty, a void. The
//! groove runs out through the face it is cut in and through both ends of
//! the stretch where the edges meet, past each by [`crate::REACH`].
//! Where one board is longer than the other the tongue and groove run
//! where both are; the rest of the longer edge is left as it is.
//!
//! The boards must lie with their faces level: a tongue and groove is for
//! boards in one plane, a back or a top. The joint comes apart the one way
//! the tongue is straight, back out of the groove.
//!
//! # Its sizes
//!
//! - The tongue's thickness: "Making the tongue about one-third the
//!   thickness of the stock ensures that all parts of the profile are as
//!   stout as possible" (Andy Rae, "Tongue-and-Groove", Woodcraft, 3
//!   October 2016, read on 28 December 2026 at
//!   <https://www.woodcraft.com/blogs/cabinetry-furniture-making/tongue-and-groove>),
//!   and "usually the width of the groove is 1/3 the thickness of the
//!   mating part. So, on 3/4-in. stock, make your groove 1/4-in.-wide"
//!   ("How to Make a Tongue-and-Groove Joint", Rockler, 23 March 2020,
//!   read on 28 December 2026 at
//!   <https://rockler.com/learn/how-to-make-a-tongue-and-groove-joint>).
//!   Worked out as a third of the boards' thickness rounded down to a
//!   whole 1/16 in, a cutter's size, and never more than 3/4 in, the widest
//!   whole sixteenth under the widest dado set's 13/16 in (`super::box_joint`
//!   quotes Ken Burton for it).
//! - Where it is across the thickness: centred, as both sources draw it.
//!   It is set as the shoulder on the boards' back face, the face at the
//!   low end of the tongue board's own axis across the thickness; the
//!   other shoulder takes the rest.
//! - The tongue's length: Rockler gives "1/4- to 1/2-in.-deep grooves are
//!   typical". Kerf works it out as a third of the thickness, as the
//!   tongue's thickness is, rounded down to 1/16 in, and never less than
//!   1/4 in, the shallow end of Rockler's range, where the grooved board
//!   is wider than that tongue's groove is deep: 1/4 in in 3/4 in stock,
//!   and 1/4 in, not 1/8 in, in 3/8 in back boards. The length runs across
//!   the boards' width, which their thickness does not limit, and in a back
//!   the tongue is what hides the gap when the boards shrink. Both readings
//!   are Kerf's own.
//! - The groove's extra depth: "You may even want to cut your tongues about
//!   1/32-in. shorter than necessary. That way, there will be a little
//!   clear space in the bottom of the groove for excess glue to escape"
//!   (Rockler, as above), and, glued or not, "To ensure tight shoulders,
//!   look for a hairline gap between the end of the tongue and the bottom
//!   of the groove" (Andy Rae, as above). Worked out as 1/32 in, off the
//!   1/16 in grid because that is what the source gives.
//!
//! # Glued or not
//!
//! "The shorter tongue is a good choice for registering parts, such as
//! when fitting wood panels or boards for cabinet backs and flooring, in
//! which case the joint is typically assembled without glue" (Andy Rae, as
//! above). So the kind's words say both: glued where the boards are to be
//! one piece, a top or a panel glued up edge to edge; dry in a back or a
//! floor, each board fixed on its own and free to move, a small gap left
//! between boards that the tongue hides (the gap is the maker's, and is
//! not modelled). Rockler (as above) writes of the joint's "lots of surface
//! area for glue".
//!
//! # The grain
//!
//! An edge-to-edge meeting holds that the two boards' grain runs the same
//! way: `crate::Site` refuses one whose boards' grain has been turned apart,
//! and `crate::detect` names two touching sides with their grain crossed a
//! butt, never edge to edge. A board's end on the edge of another with the
//! grain crossed, as a breadboard end lies across a top, is a butt or a
//! corner, and this kind refuses it in those words: Kerf does not make a
//! breadboard end yet.
//!
//! Which board carries the tongue is a setting: the first of the two the
//! joint was made between, by default, or the other; its choices name the
//! boards, "On {first}" and "On {second}" (`crate::naming`). The joint keeps the
//! two in the order it was made with, and so does its mirrored copy
//! (`docs/adr/0017-a-mirrored-copy.md`), so the copy's tongue is on the
//! image of the original's board with nothing turned over; the shoulder's
//! face is along the board's own X or Y, which the copy keeps.
//!
//! Kerf's own rule: a wall left beside the groove thinner than a third of
//! the boards' thickness is warned about, as for a groove in an edge
//! (`super::housing`): a centred tongue a third thick leaves walls of
//! exactly a third. Glue is the maker's choice and is not modelled:
//! boards glued edge to edge run their grain the same way, so nothing is
//! said about wood moving.
//!
//! Kumiki's `cut_tongue_and_groove_joint`
//! (`kumiki/joints/workshop/board/board_joints.py`, MPL-2.0) takes the
//! same four sizes, with the tongue's board named by the caller and the
//! edge it is cut on found from where the other board lies; no code is
//! ported.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Setting, Value};
use kerf_geom::Extent;

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{self, inches_64, lying, part, plus, put_at, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, Void, says,
};

use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, refusal, set_length};

/// The tongue and groove.
#[derive(Debug, Clone, Copy, Default)]
pub struct TongueAndGroove;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const TONGUE_ON: &str = "tongue-on";
const THICKNESS: &str = "tongue-thickness";
const LENGTH: &str = "tongue-length";
const SHOULDER: &str = "shoulder";
const EXTRA: &str = "groove-deeper";
const FIRST: &str = "first";
const SECOND: &str = "second";

/// 3/4 in, the most the tongue is worked out at.
const MOST: Length = Length::from_nm(12 * SIXTEENTH.nm());

/// 1/4 in, the shortest tongue worked out where the grooved board can take
/// it: the bottom of Rockler's range.
const QUARTER: Length = Length::from_nm(4 * SIXTEENTH.nm());

/// 1/32 in, the room left past the tongue (Rockler).
const THIRTY_SECOND: Length = Length::from_nm(2 * Length::SIXTY_FOURTH_INCH.nm());

const TONGUE_ON_CHOICES: &[Choice] = &[
    Choice {
        key: FIRST,
        label: "On {first}",
    },
    Choice {
        key: SECOND,
        label: "On {second}",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: TONGUE_ON,
        label: "Tongue on",
        help: "Which board carries the tongue, {first} or {second}. The other is grooved. The \
               board with the tongue is cut wider by the tongue's length.",
        group: "",
        kind: ParamKind::Choice(TONGUE_ON_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: THICKNESS,
        label: "Tongue thickness",
        help: "Across the boards' thickness. A third of it is usual, cut with a cutter of that \
               size: 1/4 in in 3/4 in stock.",
        group: "Tongue",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Tongue length",
        help: "How far the tongue stands out of its board's edge. Grooves 1/4 in to 1/2 in deep \
               are typical. Kerf makes it a third of the boards' thickness, and never less than \
               1/4 in where the other board is wide enough: in a back, the tongue is what hides \
               the gap when the boards shrink.",
        group: "Tongue",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SHOULDER,
        label: "Shoulder on the back face",
        help: "How far the tongue stands in from the boards' back face; the other shoulder takes \
               the rest. Centred by default.",
        group: "Tongue",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: EXTRA,
        label: "Groove deeper by",
        help: "Room left in the bottom of the groove past the tongue: 1/32 in is usual. Glued, it \
               lets the glue escape; glued or dry, it keeps the tongue's end off the bottom so \
               that the shoulders close tight, the hairline gap to look for.",
        group: "Groove",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// The joint laid out in the frame of the board with the tongue.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// Which part carries the tongue: 0 or 1.
    on: usize,
    /// The way its edge at the joint looks.
    n: Direction,
    /// The axis across the boards' thickness.
    t: Axis,
    /// Where the two edges meet, with no size along `n`.
    mouth: Extent,
    /// The tongue board's box.
    mine: Extent,
    /// The grooved board's box, in the tongue board's frame.
    theirs: Extent,
}

impl Layout {
    /// The boards' thickness.
    fn thickness(&self) -> Length {
        size(self.mine, self.t)
    }

    /// How wide the grooved board is along `n`: how deep a groove can go.
    fn depth(&self) -> Length {
        size(self.theirs, self.n.axis)
    }
}

/// Which part carries the tongue, by the setting.
fn tongue_on(choice: Option<&str>) -> usize {
    usize::from(choice == Some(SECOND))
}

/// How the parts of `site` meet for a tongue and groove with the tongue on
/// `on`, or why they cannot.
fn layout(site: &Site, on: usize) -> Result<Layout, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let joins = "A tongue and groove joins two boards edge to edge, their grain the same way.";
    match site.meeting {
        Meeting::EdgeToEdge { .. } => {}
        Meeting::Butt { .. } | Meeting::Corner { .. }
            if site.parts[0].face.is_end() && site.parts[1].face.axis() == Axis::X =>
        {
            return Err(says![
                "The end of ",
                one,
                " meets the edge of ",
                other,
                ", their grain crossed. A board across the ends of others is a breadboard end, \
                 which Kerf does not make yet. ",
                joins
            ]);
        }
        Meeting::Butt { .. } | Meeting::Corner { .. } => {
            return Err(says![
                one,
                " meets ",
                other,
                " with an end or an edge against a face. ",
                joins,
                " For a part let into a face, choose a groove or a dado."
            ]);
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
                joins
            ]);
        }
    }
    let off = Site::other(on);
    let n = site.parts[on].face.outward();
    let mine = site.own_box(on);
    let theirs = site.box_in(off, on);
    let t = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != Axis::Z)
        .unwrap_or(Axis::Y);
    for outward in [Direction::plus(t), Direction::minus(t)] {
        let proud = beyond(face(theirs, outward), face(mine, outward), outward);
        if proud != Length::ZERO {
            return Err(says![
                "The faces of ",
                one,
                " and ",
                other,
                " are ",
                Length::from_nm(proud.nm().abs()),
                " out of level. A tongue and groove joins boards with their faces level: move \
                 them level."
            ]);
        }
    }
    Ok(Layout {
        on,
        n,
        t,
        mouth: site.shared(on),
        mine,
        theirs,
    })
}

/// The tongue's sizes, read back from `values`.
struct Sizes {
    thickness: Length,
    length: Length,
    shoulder: Length,
    extra: Length,
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        thickness: length(THICKNESS),
        length: length(LENGTH),
        shoulder: length(SHOULDER),
        extra: length(EXTRA),
    }
}

/// The tongue's footprint on its board's edge, with no size along `n`.
fn footprint(layout: &Layout, sizes: &Sizes) -> Extent {
    let low = Direction::minus(layout.t);
    let from = step(face(layout.mine, low), sizes.shoulder, low.reversed());
    let to = step(from, sizes.thickness, low.reversed());
    with_face(with_face(layout.mouth, low, from), low.reversed(), to)
}

/// The box from `from` to `to` past the tongue board's edge, over `foot`.
fn along(layout: &Layout, foot: Extent, from: Length, to: Length) -> Extent {
    let edge = face(layout.mine, layout.n);
    let (one, other) = (step(edge, from, layout.n), step(edge, to, layout.n));
    let mut found = foot;
    found.min = found.min.with(layout.n.axis, one.min(other));
    found.max = found.max.with(layout.n.axis, one.max(other));
    found
}

impl JointKind for TongueAndGroove {
    fn key(&self) -> &'static str {
        "tongue-and-groove"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Tongue and groove"
    }

    fn about(&self) -> &'static str {
        "Two boards edge to edge, a tongue along one let into a groove along the other, which \
         keeps them flush where they meet. Glued where the boards are to be one piece, a top or \
         a panel glued up; left dry in a back or a floor, each board free to move and fixed on \
         its own, with a small gap left between them that the tongue hides. The board with the \
         tongue is cut wider by it. Laid out for a router bit or a dado set, the tongue a third \
         of the boards' thickness and at least 1/4 in long."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site, 0).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let choice = match joint.setting(TONGUE_ON) {
            Some(Value::Choice(choice)) => choice.clone(),
            _ => FIRST.to_owned(),
        };
        let Ok(layout) = layout(site, tongue_on(Some(&choice))) else {
            return Values::default();
        };
        let thick = layout.thickness();
        let third = down_to_sixteenth(Length::from_nm(thick.nm() / 3))
            .max(SIXTEENTH)
            .min(MOST);
        let thickness = set_length(joint, THICKNESS).unwrap_or(third);
        let extra = set_length(joint, EXTRA).unwrap_or(THIRTY_SECOND);
        // A third, and at least 1/4 in where the grooved board is wider
        // than that tongue's groove would be deep.
        let fits_quarter = QUARTER.nm() + extra.max(Length::ZERO).nm() < layout.depth().nm();
        let length_default = if fits_quarter {
            third.max(QUARTER)
        } else {
            third
        };
        let length = set_length(joint, LENGTH).unwrap_or(length_default);
        // Centred: the odd nanometre goes to the shoulder on the far face.
        let shoulder_default = Length::from_nm((thick.nm() - thickness.nm()).div_euclid(2).max(0));
        let shoulder = set_length(joint, SHOULDER).unwrap_or(shoulder_default);
        let below = |length: Length| Length::from_nm(length.nm() - Length::SIXTY_FOURTH_INCH.nm());
        let limits = |least: Length, most: Length| Limits::Length {
            least,
            most: most.max(least),
        };
        let resolved = |key, value: Length, limits_of| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: limits_of,
            applies: true,
        };
        Values(vec![
            Resolved {
                key: TONGUE_ON,
                value: Value::Choice(choice),
                set: joint.setting(TONGUE_ON).is_some(),
                limits: Limits::None,
                applies: true,
            },
            resolved(THICKNESS, thickness, limits(SIXTEENTH, below(thick))),
            resolved(LENGTH, length, limits(SIXTEENTH, below(layout.depth()))),
            resolved(
                SHOULDER,
                shoulder,
                limits(
                    Length::SIXTY_FOURTH_INCH,
                    Length::from_nm(thick.nm() - thickness.nm()),
                ),
            ),
            resolved(EXTRA, extra, limits(Length::ZERO, layout.depth())),
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site, tongue_on(values.choice(TONGUE_ON))) else {
            return Vec::new();
        };
        check(site, &layout, &sizes(values))
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site, tongue_on(values.choice(TONGUE_ON)))?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the tongue and groove. Please report it."];
        let foot = footprint(&layout, &sizes);
        let tongue = along(&layout, foot, Length::ZERO, sizes.length);
        let bottom = Length::from_nm(sizes.length.nm() + sizes.extra.nm());
        // The groove opens through the grooved board's edge, so it starts
        // `REACH` back from it; it runs out through both ends of the
        // stretch where that reaches an end of the board.
        let back = Length::from_nm(-crate::REACH.nm());
        let groove = reach_out(along(&layout, foot, back, bottom), layout.theirs);
        let (on, off) = (layout.on, Site::other(layout.on));
        let mut voids = Vec::new();
        if sizes.extra.is_positive() {
            voids.push(Void {
                within: off,
                solid: solid(site.carry(along(&layout, foot, sizes.length, bottom), on, off))
                    .map_err(fault)?,
            });
        }
        let mut cuts = [PartCut::default(), PartCut::default()];
        cuts[on] = PartCut {
            grows: vec![Growth {
                face: Face::looking(layout.n),
                by: sizes.length,
                keeps: vec![Piece {
                    label: "tongue",
                    solid: solid(tongue).map_err(fault)?,
                }],
            }],
            removes: Vec::new(),
        };
        cuts[off] = PartCut {
            grows: Vec::new(),
            removes: vec![Piece {
                label: "groove",
                solid: solid(site.carry(groove, on, off)).map_err(fault)?,
            }],
        };
        Ok(JointResult {
            cuts,
            voids,
            accessories: Vec::new(),
            steps: vec![Step {
                moves: on,
                along: layout.n.reversed(),
                travel: sizes.length,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }
}

/// What is wrong with the sizes, and what is worth a warning.
fn check(site: &Site, layout: &Layout, sizes: &Sizes) -> Vec<Finding> {
    let grooved = site.parts[Site::other(layout.on)].part;
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    for (key, label, value) in [
        (THICKNESS, "tongue's thickness", sizes.thickness),
        (LENGTH, "tongue's length", sizes.length),
    ] {
        if !value.is_positive() {
            return wrong(
                key,
                says!["The ", label.to_owned(), " must be more than nothing."],
            );
        }
    }
    if sizes.extra < Length::ZERO {
        return wrong(
            EXTRA,
            says!["The groove's extra depth cannot be less than nothing."],
        );
    }
    let thick = layout.thickness();
    let far = Length::from_nm(thick.nm() - sizes.shoulder.nm() - sizes.thickness.nm());
    if !sizes.shoulder.is_positive() || !far.is_positive() {
        return wrong(
            SHOULDER,
            says![
                "The tongue, ",
                sizes.thickness,
                " thick and ",
                sizes.shoulder,
                " in from the back face, leaves no shoulder on one face of the boards, which are ",
                thick,
                " thick: the groove would break out. Make it thinner, or centre it."
            ],
        );
    }
    let deep = Length::from_nm(sizes.length.nm() + sizes.extra.nm());
    if deep >= layout.depth() {
        return wrong(
            LENGTH,
            says![
                "The groove would be ",
                deep,
                " deep, and ",
                grooved,
                " is only ",
                layout.depth(),
                " wide: make the tongue shorter."
            ],
        );
    }
    let wall = sizes.shoulder.min(far);
    if wall.nm().saturating_mul(3) < thick.nm() {
        return vec![Finding {
            level: Level::Warning,
            says: says![
                "The groove leaves only ",
                wall,
                " of wood beside it in ",
                grooved,
                ", less than a third of the boards' ",
                thick,
                ". A wall that thin breaks away: make the tongue thinner, or centre it."
            ],
            about: WHOLE,
        }];
    }
    Vec::new()
}

/// Two boards of `stock` lying flat side by side with their grain along
/// the world's Y, `length` sixty-fourths long, edges touching: the left
/// board (part 1) from the origin, `widths[0]` wide, and the right board
/// beside it, `widths[1]` wide, each narrower than its stock so that a
/// tongue can grow it. The camera, at +X and +Y and above, sees their far
/// ends, where the tongue and the groove show in section.
fn boards(
    kind: &TongueAndGroove,
    stock: &kerf_core::Stock,
    widths: [i64; 2],
    length: i64,
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    let facing = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let board = |id, name, width: i64, x: i64| {
        let mut found = part(
            id,
            name,
            stock,
            inches_64(length),
            facing,
            kerf_core::Point3::default(),
        );
        found.width = kerf_core::Sizing::Own(inches_64(width));
        put_at(
            found,
            stock,
            kerf_core::Point3::new(inches_64(x), Length::ZERO, Length::ZERO),
        )
    };
    let parts = vec![
        board(1, "Left board", widths[0], 0),
        board(2, "Right board", widths[1], widths[0]),
    ];
    made_up::joined(kind, vec![stock.clone()], parts, settings)
}

fn set(key: &str, value: Value) -> Setting {
    Setting::new(key, value)
}

/// The made-up joints of this kind. The first is its picture: two short
/// boards, so that the joint is a good share of it.
fn cases(kind: &TongueAndGroove) -> Vec<Case> {
    let board = stock("board", inches_64(384), inches_64(48));
    let odd = stock("odd-board", inches_64(383), inches_64(47));
    let thin = stock("thin-board", inches_64(256), inches_64(24));
    let plank = stock("plank", inches_64(768), inches_64(128));
    let length = |value| Value::Length(inches_64(value));
    vec![
        case(
            "two 3/4 in boards, defaults",
            boards(kind, &board, [320, 320], 384, Vec::new()),
        ),
        case(
            "the tongue on the second board",
            boards(
                kind,
                &board,
                [320, 320],
                384,
                vec![set(TONGUE_ON, Value::Choice(SECOND.to_owned()))],
            ),
        ),
        case("odd sizes", boards(kind, &odd, [321, 319], 767, Vec::new())),
        case(
            "thin boards, a back",
            boards(kind, &thin, [224, 224], 1536, Vec::new()),
        ),
        case(
            "heavy planks, a floor",
            boards(kind, &plank, [704, 704], 3072, Vec::new()),
        ),
        case(
            "the tongue set off centre, towards the back face",
            boards(
                kind,
                &board,
                [320, 320],
                384,
                vec![set(SHOULDER, length(12))],
            ),
        ),
        case(
            "no room past the tongue",
            boards(kind, &board, [320, 320], 384, vec![set(EXTRA, length(0))]),
        ),
        case(
            "the longest tongue, 1/2 in, in a groove 1/32 in deeper",
            boards(kind, &board, [320, 320], 384, vec![set(LENGTH, length(32))]),
        ),
        case(
            "narrow strips, the tongue a third",
            boards(
                kind,
                &stock("narrow-strip", inches_64(64), inches_64(12)),
                [18, 18],
                384,
                Vec::new(),
            ),
        ),
        case(
            "the thinnest tongue, 1/16 in",
            boards(
                kind,
                &board,
                [320, 320],
                384,
                vec![set(THICKNESS, length(4))],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &TongueAndGroove) -> Vec<Refusal> {
    let board = stock("board", inches_64(384), inches_64(48));
    let length = |value| Value::Length(inches_64(value));
    let with = |settings| boards(kind, &board, [320, 320], 384, settings);
    let proud = {
        let facing = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
        let at = |id, name, x: i64, z: i64| {
            let mut found = part(
                id,
                name,
                &board,
                inches_64(384),
                facing,
                kerf_core::Point3::default(),
            );
            found.width = kerf_core::Sizing::Own(inches_64(320));
            put_at(
                found,
                &board,
                kerf_core::Point3::new(inches_64(x), Length::ZERO, inches_64(z)),
            )
        };
        made_up::joined(
            kind,
            vec![board.clone()],
            vec![at(1, "Left board", 0, 0), at(2, "Right board", 320, 8)],
            Vec::new(),
        )
    };
    let breadboard = {
        let along_y = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
        let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap_or_default();
        let mut field = part(
            1,
            "Board",
            &board,
            inches_64(384),
            along_y,
            kerf_core::Point3::default(),
        );
        field.width = kerf_core::Sizing::Own(inches_64(320));
        let mut end = part(
            2,
            "Breadboard end",
            &board,
            inches_64(320),
            along_x,
            kerf_core::Point3::default(),
        );
        end.width = kerf_core::Sizing::Own(inches_64(128));
        made_up::joined(
            kind,
            vec![board.clone()],
            vec![
                put_at(field, &board, kerf_core::Point3::default()),
                put_at(
                    end,
                    &board,
                    kerf_core::Point3::new(Length::ZERO, inches_64(384), Length::ZERO),
                ),
            ],
            Vec::new(),
        )
    };
    vec![
        refusal(
            "a board across the end of another, a breadboard end",
            breadboard,
            "The end of Board meets the edge of Breadboard end, their grain crossed. A board \
             across the ends of others is a breadboard end, which Kerf does not make yet. A \
             tongue and groove joins two boards edge to edge, their grain the same way.",
        ),
        refusal(
            "a board standing proud of the other",
            proud,
            "The faces of Left board and Right board are 1/8\" out of level. A tongue and \
             groove joins boards with their faces level: move them level.",
        ),
        refusal(
            "a shelf on a side",
            super::housing::shelf(
                kind,
                &board,
                &board,
                [inches_64(2304), inches_64(1280)],
                inches_64(1536),
                Vec::new(),
            ),
            "Shelf meets Side with an end or an edge against a face. A tongue and groove joins \
             two boards edge to edge, their grain the same way. For a part let into a face, \
             choose a groove or a dado.",
        ),
        refusal(
            "a tongue as thick as the boards",
            with(vec![set(THICKNESS, length(48))]),
            "The tongue, 3/4\" thick and 0\" in from the back face, leaves no shoulder on one \
             face of the boards, which are 3/4\" thick: the groove would break out. Make it \
             thinner, or centre it.",
        ),
        refusal(
            "a tongue as long as the board is wide",
            with(vec![set(LENGTH, length(318))]),
            "The groove would be 5\" deep, and Right board is only 5\" wide: make the tongue \
             shorter.",
        ),
        refusal(
            "a tongue of no length",
            with(vec![set(LENGTH, length(0))]),
            "The tongue's length must be more than nothing.",
        ),
    ]
}

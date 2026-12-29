// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bridle: an open mortise and tenon. The end of one part is slotted
//! into a fork, two cheeks, and they straddle a tongue on the other part,
//! cut through the whole of its width.
//!
//! # How it is laid out
//!
//! The part whose end meets the other carries the fork. It is worked out
//! in that part's frame (`docs/adr/0001-frames-and-the-grid.md`): its end
//! looks along `n`, its thickness runs along `t` (its own Y) and its
//! width along `w` (its own X). The fork part grows past its end by the
//! other part's width along `n` and keeps the two cheeks there, so the
//! cut list has it longer by that much
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`). The other part loses
//! the wood the cheeks stand in, a notch in each face, and what is left
//! between them is the tongue. Each notch is cut past every face of that
//! part it is open at: its faces, the face the fork comes from and the far
//! one, and its end where the joint is at a corner.
//!
//! One layout makes both the corner and the tee. At a corner the other
//! part ends at the joint and its tongue is open at its end; as a tee it
//! runs past, and its tongue is a band across it with a shoulder on each
//! side. The fork is the part with its end at the joint either way, as
//! Kumiki's `cut_tongue_and_fork_butt_joint_on_face_aligned_timbers` has
//! the butting timber take the fork
//! (`kumiki/joints/workshop/butt/tongue_and_fork_butt_joint.py`, MPL-2.0;
//! its corner joint, `tongue_and_fork_corner_joint.py`, is the same with
//! the tongue at the end). No code is ported. Because the cuts are the
//! same, the tee is a named entry with the tee's picture, not a kind of
//! its own.
//!
//! The parts must be as thick as each other with their faces level: a
//! bridle is a frame's joint, its parts in one plane. It comes apart one
//! way, the fork drawn back off the tongue.
//!
//! # Its sizes
//!
//! "Typically, you divide the stock into thirds to determine the width of
//! the mortise and the thickness of the tenon" (Andy Rae, "The Time-Tested
//! Bridle Joint", Woodcraft, 8 August 2008, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/cabinetry-furniture-making/the-time-tested-bridle-joint>);
//! "The pins and sockets are normally one third the thickness of the
//! timber" ("Bridle Joint", D&T Online, last changed 4 June 2016, read on
//! 28 December 2026 at <https://wiki.dtonline.org/index.php/Bridle_Joint>).
//! The tongue is worked out as a third of the parts' thickness rounded
//! down to a whole 1/16 in, a cutter's size, and centred: the cheek on the
//! back face is set as a length, the face at the low end of the fork
//! part's own Y, which a mirrored copy keeps
//! (`docs/adr/0017-a-mirrored-copy.md`). Kerf's own rule, as for a groove
//! in an edge: a cheek thinner than a third of the parts is warned about.
//!
//! The cheeks are glued to the tongue with their grain across it. Where
//! either part is solid wood held across its grain for more than 4 in,
//! the most WOODWEB's makers glue across the grain (`super::fastened`
//! quotes it), the joint warns, as a glued joint across the grain does.

use kerf_core::{Axis, Direction, Face, Grain, Joint, Length, Meeting, SpeciesKind, Value};
use kerf_geom::Extent;

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{self, inches_64, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, Variant, says,
};

use super::fastened::ACROSS_GRAIN_MOST;
use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, refusal, set_length};

/// The bridle.
#[derive(Debug, Clone, Copy, Default)]
pub struct Bridle;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const TONGUE: &str = "tongue-thickness";
const CHEEK: &str = "back-cheek";

/// The index of the tee's case, its entry's picture.
const TEE_CASE: usize = 1;

const PARAMS: &[Param] = &[
    Param {
        key: TONGUE,
        label: "Tongue thickness",
        help: "How thick the tongue is, and so how wide the slot between the cheeks. A third of \
               the parts' thickness is usual: 1/4 in in 3/4 in stock.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: CHEEK,
        label: "Cheek on the back face",
        help: "How thick the fork's cheek on the back face is; the other cheek takes the rest. \
               Even by default, so that the tongue is centred.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// The joint laid out in the fork part's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The way the fork part's end looks.
    n: Direction,
    /// Where the two parts touch, with no size along `n`.
    mouth: Extent,
    /// The fork part's box.
    mine: Extent,
    /// The tongue part's box, in the fork part's frame.
    theirs: Extent,
}

impl Layout {
    fn thickness(&self) -> Length {
        size(self.mine, Axis::Y)
    }

    /// How far the cheeks reach: the tongue part's size along `n`.
    fn depth(&self) -> Length {
        size(self.theirs, self.n.axis)
    }
}

fn layout(site: &Site) -> Result<Layout, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let joins = "A bridle joins the end of one part to another part of the same thickness, \
                 their faces level: at a corner or as a tee.";
    match site.meeting {
        Meeting::Butt { .. } | Meeting::Corner { .. } => {}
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
                joins
            ]);
        }
    }
    if !site.parts[0].face.is_end() {
        return Err(says![
            one,
            " meets ",
            other,
            " with an edge, not an end. ",
            joins
        ]);
    }
    let n = site.parts[0].face.outward();
    let mine = site.own_box(0);
    let theirs = site.box_in(1, 0);
    let (mine_thick, theirs_thick) = (size(mine, Axis::Y), size(theirs, Axis::Y));
    if mine_thick != theirs_thick {
        return Err(says![
            one,
            " is ",
            mine_thick,
            " thick, and ",
            other,
            " is ",
            theirs_thick,
            " the same way across the joint. ",
            joins
        ]);
    }
    let off = beyond(
        face(mine, Direction::plus(Axis::Y)),
        face(theirs, Direction::plus(Axis::Y)),
        Direction::plus(Axis::Y),
    );
    if off != Length::ZERO {
        return Err(says![
            "The faces of ",
            one,
            " and ",
            other,
            " are ",
            Length::from_nm(off.nm().abs()),
            " out of level. A bridle joins parts with their faces level: move them level."
        ]);
    }
    // The fork's width must lie on the other part.
    for outward in [Direction::plus(Axis::X), Direction::minus(Axis::X)] {
        let past = beyond(face(mine, outward), face(theirs, outward), outward);
        if past.is_positive() {
            return Err(says![
                one,
                " stands ",
                past,
                " past the end of ",
                other,
                ". A bridle's cheeks hold the whole width of ",
                one,
                ": make it level with the end of ",
                other,
                "."
            ]);
        }
    }
    Ok(Layout {
        n,
        mouth: site.shared(0),
        mine,
        theirs,
    })
}

struct Sizes {
    tongue: Length,
    cheek: Length,
}

fn sizes(values: &Values) -> Sizes {
    Sizes {
        tongue: values.length(TONGUE).unwrap_or(Length::ZERO),
        cheek: values.length(CHEEK).unwrap_or(Length::ZERO),
    }
}

/// The two cheeks' bands across the thickness, back and front, as
/// footprints on the fork part's end.
fn cheeks(layout: &Layout, sizes: &Sizes) -> [Extent; 2] {
    let low = Direction::minus(Axis::Y);
    let high = low.reversed();
    let back = face(layout.mine, low);
    let slot = step(back, sizes.cheek, high);
    let slot_end = step(slot, sizes.tongue, high);
    [
        with_face(layout.mouth, high, slot),
        with_face(layout.mouth, low, slot_end),
    ]
}

/// `foot` carried from the fork part's end to `to` past it.
fn past_end(layout: &Layout, foot: Extent, to: Length) -> Extent {
    let end = face(layout.mine, layout.n);
    with_face(foot, layout.n, step(end, to, layout.n))
}

impl JointKind for Bridle {
    fn key(&self) -> &'static str {
        "bridle"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Bridle"
    }

    fn about(&self) -> &'static str {
        "The end of one part slotted into a fork whose two cheeks straddle a tongue cut across \
         the other: an open mortise and tenon for frames, at a corner or as a tee. The part \
         with the fork is cut longer by the other's width. Laid out for a tablesaw or a \
         bandsaw, the tongue a third of the parts' thickness."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(layout) = layout(site) else {
            return Values::default();
        };
        let thick = layout.thickness();
        let third = down_to_sixteenth(Length::from_nm(thick.nm() / 3)).max(SIXTEENTH);
        let tongue = set_length(joint, TONGUE).unwrap_or(third);
        let cheek_default = Length::from_nm((thick.nm() - tongue.nm()).div_euclid(2).max(0));
        let cheek = set_length(joint, CHEEK).unwrap_or(cheek_default);
        let most = |length: Length| {
            Length::from_nm(length.nm() - Length::SIXTY_FOURTH_INCH.nm()).max(SIXTEENTH)
        };
        Values(vec![
            Resolved {
                key: TONGUE,
                value: Value::Length(tongue),
                set: set_length(joint, TONGUE).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH,
                    most: most(thick),
                },
                applies: true,
            },
            Resolved {
                key: CHEEK,
                value: Value::Length(cheek),
                set: set_length(joint, CHEEK).is_some(),
                limits: Limits::Length {
                    least: Length::SIXTY_FOURTH_INCH,
                    most: most(Length::from_nm(thick.nm() - tongue.nm())),
                },
                applies: true,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site) else {
            return Vec::new();
        };
        check(site, &layout, &sizes(values))
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the bridle. Please report it."];
        let depth = layout.depth();
        let mut kept = Vec::new();
        let mut lost = Vec::new();
        for (foot, label) in cheeks(&layout, &sizes)
            .into_iter()
            .zip(["back cheek", "front cheek"])
        {
            let cheek = past_end(&layout, foot, depth);
            kept.push(Piece {
                label,
                solid: solid(cheek).map_err(fault)?,
            });
            let notch = reach_out(site.carry(cheek, 0, 1), site.own_box(1));
            lost.push(Piece {
                label: "notch for a cheek",
                solid: solid(notch).map_err(fault)?,
            });
        }
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(layout.n),
                        by: depth,
                        keeps: kept,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: lost,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: layout.n.reversed(),
                travel: depth,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Tee bridle",
            about: "The end of a rail slotted over a tongue cut across a post away from its \
                    ends, a shoulder each side: a frame's middle rail, or a leg into a rail.",
            settings: Vec::new(),
            case: TEE_CASE,
        }]
    }
}

/// Whether the part at `place` is solid wood that moves along `axis` of
/// the fork part's frame.
fn moves_along(site: &Site, place: usize, axis: Axis) -> bool {
    let seen = site.parts[place];
    seen.wood != SpeciesKind::Panel
        && seen.grain == Grain::AlongLength
        && site.grain_in(place, 0) != axis
}

fn check(site: &Site, layout: &Layout, sizes: &Sizes) -> Vec<Finding> {
    let one = site.parts[0].part;
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    if !sizes.tongue.is_positive() {
        return wrong(
            TONGUE,
            says!["The tongue's thickness must be more than nothing."],
        );
    }
    let thick = layout.thickness();
    let front = Length::from_nm(thick.nm() - sizes.cheek.nm() - sizes.tongue.nm());
    if !sizes.cheek.is_positive() || !front.is_positive() {
        return wrong(
            CHEEK,
            says![
                "The tongue, ",
                sizes.tongue,
                " thick with a cheek of ",
                sizes.cheek,
                " on the back face, leaves ",
                one,
                " no cheek on one face: the parts are ",
                thick,
                " thick. Make the tongue thinner, or centre it."
            ],
        );
    }
    let mut findings = Vec::new();
    let thinnest = sizes.cheek.min(front);
    if thinnest.nm().saturating_mul(3) < thick.nm() {
        findings.push(Finding {
            level: Level::Warning,
            says: says![
                "A cheek of ",
                one,
                " is only ",
                thinnest,
                " thick, less than a third of the parts' ",
                thick,
                ". A cheek that thin splits off: make the tongue thinner, or centre it."
            ],
            about: CHEEK,
        });
    }
    // Held across the grain: the tongue part moves along `n` where the
    // fork's grain runs; the fork part moves along its width where the
    // tongue part's grain runs.
    let n = layout.n.axis;
    for (moves, held, along, long) in [
        (1, 0, n, layout.depth()),
        (0, 1, Axis::X, size(layout.mouth, Axis::X)),
    ] {
        if moves_along(site, moves, along)
            && !moves_along(site, held, along)
            && long > ACROSS_GRAIN_MOST
        {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    site.parts[moves].part,
                    " is solid wood, which swells and shrinks across its grain, and the bridle \
                     glues it to ",
                    site.parts[held].part,
                    " across that grain for ",
                    long,
                    ": past 4\", the most WOODWEB's furniture makers glue across the grain, the \
                     wood cracks or the joint breaks as it moves. Make the parts narrower, or \
                     choose a mortise and tenon."
                ],
                about: WHOLE,
            });
        }
    }
    findings
}

/// A rail on edge against the right edge of a post that stands from the
/// origin, their faces level,
/// lengths and the rail's upper edge in sixty-fourths of an inch.
fn frame(
    kind: &Bridle,
    [rail, post]: [&kerf_core::Stock; 2],
    [rail_length, post_length]: [i64; 2],
    top: i64,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let stocks = if rail.id == post.id {
        vec![rail.clone()]
    } else {
        vec![rail.clone(), post.clone()]
    };
    // Placed by their low corners, so that their faces are level to the
    // nanometre whatever their thickness.
    let on_edge =
        made_up::lying(made_up::plus(Axis::Z), made_up::plus(Axis::X)).ok_or("no facing")?;
    let parts = vec![
        made_up::part_at(
            1,
            "Rail",
            rail,
            inches_64(rail_length),
            on_edge,
            kerf_core::Point3::new(
                post.width.starting(),
                Length::ZERO,
                Length::from_nm(inches_64(top).nm() - rail.width.starting().nm()),
            ),
        ),
        made_up::part_at(
            2,
            "Post",
            post,
            inches_64(post_length),
            made_up::STANDING,
            kerf_core::Point3::default(),
        ),
    ];
    made_up::joined(kind, stocks, parts, settings)
}

/// The made-up joints of this kind. The first is its picture, a corner of
/// a frame of short parts; the second the tee's.
fn cases(kind: &Bridle) -> Vec<Case> {
    let frame_stock = stock("frame", inches_64(160), inches_64(48));
    let odd = stock("odd-frame", inches_64(159), inches_64(47));
    let heavy = stock("heavy", inches_64(224), inches_64(112));
    let wide = stock("wide", inches_64(320), inches_64(48));
    let length = |value| Value::Length(inches_64(value));
    let set = |key: &str, value| vec![kerf_core::Setting::new(key, value)];
    vec![
        case(
            "a frame's corner",
            frame(
                kind,
                [&frame_stock, &frame_stock],
                [384, 384],
                384,
                Vec::new(),
            ),
        ),
        case(
            "a tee, a rail into the middle of a post",
            frame(
                kind,
                [&frame_stock, &frame_stock],
                [384, 640],
                400,
                Vec::new(),
            ),
        ),
        case(
            "odd sizes at a corner",
            frame(kind, [&odd, &odd], [383, 385], 385, Vec::new()),
        ),
        case(
            "heavy stock, a bench's corner",
            frame(kind, [&heavy, &heavy], [768, 1536], 1536, Vec::new()),
        ),
        case(
            "the tongue set off centre",
            frame(
                kind,
                [&frame_stock, &frame_stock],
                [384, 384],
                384,
                set(CHEEK, length(12)),
            ),
        ),
        case(
            "a rail narrower than the post",
            frame(
                kind,
                [
                    &stock("narrow-rail", inches_64(128), inches_64(48)),
                    &frame_stock,
                ],
                [384, 640],
                400,
                Vec::new(),
            ),
        ),
        case(
            "wide parts, held across the grain past 4 in",
            frame(kind, [&wide, &wide], [640, 640], 640, Vec::new()),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Bridle) -> Vec<Refusal> {
    let frame_stock = stock("frame", inches_64(160), inches_64(48));
    let thin = stock("thin-rail", inches_64(160), inches_64(32));
    let length = |value| Value::Length(inches_64(value));
    let set = |key: &str, value| vec![kerf_core::Setting::new(key, value)];
    vec![
        refusal(
            "a rail thinner than the post",
            frame(kind, [&thin, &frame_stock], [384, 640], 400, Vec::new()),
            "Rail is 1/2\" thick, and Post is 3/4\" the same way across the joint. A bridle joins the end of \
             one part to another part of the same thickness, their faces level: at a corner \
             or as a tee.",
        ),
        refusal(
            "a rail standing past the post's end",
            frame(
                kind,
                [&frame_stock, &frame_stock],
                [384, 384],
                416,
                Vec::new(),
            ),
            "Rail stands 1/2\" past the end of Post. A bridle's cheeks hold the whole width of \
             Rail: make it level with the end of Post.",
        ),
        refusal(
            "a tongue as thick as the parts",
            frame(
                kind,
                [&frame_stock, &frame_stock],
                [384, 384],
                384,
                set(TONGUE, length(48)),
            ),
            "The tongue, 3/4\" thick with a cheek of 0\" on the back face, leaves Rail no cheek \
             on one face: the parts are 3/4\" thick. Make the tongue thinner, or centre it.",
        ),
        refusal(
            "a shelf on a side",
            super::housing::shelf(
                kind,
                &frame_stock,
                &frame_stock,
                [inches_64(768), inches_64(512)],
                inches_64(512),
                Vec::new(),
            ),
            "Shelf is 3/4\" thick, and Side is 12\" the same way across the joint. A bridle \
             joins the end of one part to another part of the same thickness, their faces level: at a corner \
             or as a tee.",
        ),
    ]
}

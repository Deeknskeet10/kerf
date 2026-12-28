// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The housing that the rabbet, the dado and the groove share.
//!
//! One part (the part that meets) stands with its end or its edge on a
//! face of the other (the part that receives). The receiving part has a
//! square-bottomed trench cut in that face, exactly the size of the end or
//! edge that stands on it, as deep as the joint's depth; the part that
//! meets grows into the trench by that depth less the room left at its
//! bottom, and keeps all of it, so its stored face stays where it is and
//! is the shoulder (`docs/adr/0013-what-a-joint-does-to-a-part.md`). The
//! room is a void.
//!
//! # How it is laid out
//!
//! Everything is worked out in the frame of the part that meets
//! (`docs/adr/0001-frames-and-the-grid.md`). Its face at the joint looks
//! along `n`. The rectangle where the two parts touch is the trench's
//! mouth. The receiving part's grain runs along one axis of that
//! rectangle; the other axis runs across its grain. Where the mouth
//! reaches a face of the receiving part, the trench runs out through that
//! face and the cut reaches [`crate::REACH`] past it; where it stops short,
//! the trench has a wall there.
//!
//! The three kinds differ only in which of those faces the trench runs out
//! through:
//!
//! - a **dado** runs across the grain, out through both sides, away from
//!   the ends;
//! - a **groove** runs along the grain, out through both ends, away from
//!   the sides;
//! - a **rabbet** is open along an end or a side as well: across the
//!   grain and out at one end, or along the grain and out at one side.
//!
//! Every other mouth is a housing that stops short of a side or an end, a
//! stopped dado or a stopped groove, and those are not in milestone 2:
//! each kind refuses it, says so, and offers what can be done now, the
//! part made to reach the side or a butt. A trench that would take the whole
//! face is refused too.
//!
//! Stock with no grain, such as MDF, is taken to run along its length, as
//! its parts are drawn.
//!
//! # What it needs
//!
//! The end or edge that meets must lie wholly on the face it meets: a
//! housing holds the whole of it. And nothing grows across a part's
//! thickness (ADR 0013), so a part that meets with a face across its
//! thickness is refused. A housed edge grows the part wider, which its
//! stock must be able to give; `crate::derive` refuses the joint where it
//! cannot.
//!
//! # In a broad face and in an edge
//!
//! A trench is cut in a narrow face of the receiving part, an edge, where
//! that part is deeper along the trench's depth than it is thick across
//! the trench: a panel's edge in the edge of a stile. There the depth by
//! default is half the part's thickness across the trench: "The grooves
//! need to be 1/4" wide and 3/8" deep." in a 3/4 in stile (Woodcraft,
//! "Building Paneled Doors", read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/building-paneled-doors>);
//! taking that half as a share of any edge is Kerf's own reading. Two
//! rules there are Kerf's own and have no source: a warning when the
//! trench is deeper than the edge is thick, and one when a wall left
//! beside the trench is thinner than a third of the edge's thickness (a
//! 1/4 in groove centred in a 3/4 in edge leaves walls of exactly a
//! third). In a broad face each kind's own rule for the depth holds.
//!
//! # Room for the wood to move
//!
//! A solid panel swells and shrinks across its grain, so it is not housed
//! tight: "leave at least 1/8" between each edge and its adjacent stile
//! groove bottom" (Paul Anthony, "Frame-and-Panel Finesse", Woodcraft,
//! read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/cabinetry-furniture-making/frame-and-panel-finesse-looks-and-longevity-are-in-the-details>),
//! who says a plywood panel, which barely moves, "can be glued into the
//! frame grooves". Room is not fit clearance (ADR 0013): it is a parameter,
//! worked out as 1/8 in where the housed side is a long-grain edge of a
//! part that is not a sheet, and nothing for an end or a sheet. So a
//! panel's length to cut stops short of the bottom of its groove. Two
//! choices are Kerf's own: the room is never more than half the depth,
//! rounded down to 1/16 in, so that a shallow groove still takes its panel;
//! and a solid edge with no room, set or worked out, is a warning. Room as
//! much as the depth, or more, is wrong.

use kerf_core::{Axis, Category, Direction, Face, Grain, Length, Meeting};
use kerf_geom::Extent;

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::{
    Finding, Growth, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece, Resolved, Says,
    Site, Step, Values, Void, says,
};

use super::{SIXTEENTH, WHOLE, down_to_sixteenth, set_length};

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
pub(crate) const DEPTH: &str = "depth";
pub(crate) const ROOM: &str = "room";

/// The room left for a solid panel to move, 1/8 in (Paul Anthony).
const EIGHTH: Length = Length::from_nm(2 * SIXTEENTH.nm());

/// The room parameter, the same for the three kinds.
pub(crate) const ROOM_PARAM: Param = Param {
    key: ROOM,
    label: "Room to move",
    help: "Space left between the housed edge and the bottom of the trench, so that a solid \
           panel can swell across its grain. A solid panel is not glued in: it floats. 1/8 in \
           is usual; plywood, and an end, need none.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
};

/// Where on the receiving part a housing lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lies {
    /// Across the grain and away from the ends.
    Dado,
    /// Along the grain and away from the sides.
    Groove,
    /// Open at an end (`at_end`) or along a side.
    Rabbet {
        /// Whether it is open at an end rather than along a side.
        at_end: bool,
    },
}

impl Lies {
    /// What the housing is called.
    const fn word(self) -> &'static str {
        match self {
            Self::Dado => "dado",
            Self::Groove => "groove",
            Self::Rabbet { .. } => "rabbet",
        }
    }
}

/// The housing laid out in the frame of the part that meets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Housing {
    /// The way the face of the part that meets looks.
    n: Direction,
    /// The mouth: where the parts touch, with no size along `n`.
    mouth: Extent,
    /// The receiving part's box.
    receiver: Extent,
    /// How deep the receiving part is along `n`.
    deep: Length,
    /// The axis across the trench, in the face it is cut in.
    wide: Axis,
    /// How thick the receiving part is across the trench.
    thick: Length,
    /// Whether the trench is cut in a narrow face of the receiving part,
    /// an edge: the part is deeper along `n` than it is thick across the
    /// trench.
    edge: bool,
    /// Whether the housed side is a long-grain edge of solid wood, which
    /// moves across its grain and wants room at the bottom of the trench.
    moves: bool,
}

/// How a housing of the kind `wanted` joins the parts of `site`, or why
/// it cannot.
pub(crate) fn layout(site: &Site, wanted: Lies) -> Result<Housing, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let word = wanted.word();
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        Meeting::Splice { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " meet end to end. A ",
                word,
                " houses the end or the edge of one part in the face of another."
            ]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " lie side by side. A ",
                word,
                " houses the end or the edge of one part in the face of another."
            ]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " pass through each other. A ",
                word,
                " needs the end or the edge of one part against the face of the other: move \
                 them apart so that they touch."
            ]);
        }
    };
    if meets.face.axis() == Axis::Y {
        return Err(says![
            one,
            " meets ",
            other,
            " with a face across its thickness, and a part never grows thicker. A ",
            word,
            " houses the end or the edge of a part."
        ]);
    }
    let n = meets.face.outward();
    let mine = site.own_box(0);
    let receiver = site.box_in(1, 0);
    let grain = site.grain_in(1, 0);
    let mouth = site.shared(0);

    // The end or edge must lie wholly on the face it meets.
    for axis in Axis::ALL.into_iter().filter(|axis| *axis != n.axis) {
        for outward in [Direction::plus(axis), Direction::minus(axis)] {
            let past = beyond(face(mine, outward), face(receiver, outward), outward);
            if past.is_positive() {
                let what = if axis == grain {
                    "the end of "
                } else {
                    "the side of "
                };
                return Err(says![
                    one,
                    " stands ",
                    past,
                    " past ",
                    what,
                    other,
                    ". A ",
                    word,
                    " holds the whole end or edge of a part: make ",
                    one,
                    " no larger than the face it meets."
                ]);
            }
        }
    }

    // Which faces of the receiving part the mouth reaches.
    let across = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != grain)
        .unwrap_or(Axis::X);
    let reaches = |outward: Direction| face(mouth, outward) == face(receiver, outward);
    let count = |axis: Axis| {
        usize::from(reaches(Direction::plus(axis))) + usize::from(reaches(Direction::minus(axis)))
    };
    let (sides, ends) = (count(across), count(grain));
    let lies = match (sides, ends) {
        (2, 2) => {
            return Err(says![
                one,
                " covers the whole face of ",
                other,
                ": a housing would take a slice off all of it. Glue them face to face, or \
                 make ",
                one,
                " smaller."
            ]);
        }
        (2, 0) => Lies::Dado,
        (2, 1) => Lies::Rabbet { at_end: true },
        (0, 2) => Lies::Groove,
        (1, 2) => Lies::Rabbet { at_end: false },
        _ => {
            // The trench would stop short of a side: say by how much, the
            // nearer side first.
            let short = [Direction::plus(across), Direction::minus(across)]
                .into_iter()
                .filter(|outward| !reaches(*outward))
                .map(|outward| beyond(face(receiver, outward), face(mouth, outward), outward))
                .min()
                .unwrap_or(Length::ZERO);
            return Err(says![
                one,
                " stops ",
                short,
                " short of the side of ",
                other,
                ", so the ",
                word,
                " would stop inside ",
                other,
                ". Stopped housings are not in Kerf yet: make ",
                one,
                " reach the side, or choose a butt."
            ]);
        }
    };
    // How far the mouth stops short of the nearer face of the receiving
    // part along `axis`: what is off where a rabbet was wanted.
    let short_of = |axis: Axis| {
        [Direction::plus(axis), Direction::minus(axis)]
            .into_iter()
            .map(|outward| beyond(face(receiver, outward), face(mouth, outward), outward))
            .min()
            .unwrap_or(Length::ZERO)
    };
    if let (Lies::Dado | Lies::Groove, Lies::Rabbet { .. }) = (lies, wanted) {
        let (short, what, instead) = if lies == Lies::Dado {
            (short_of(grain), "the end of ", "a dado")
        } else {
            (short_of(across), "the side of ", "a groove")
        };
        return Err(says![
            one,
            " stops ",
            short,
            " short of ",
            what,
            other,
            ", so this housing is ",
            instead,
            ". A rabbet is open at an end or a side: make ",
            one,
            " level with it."
        ]);
    }
    if lies != wanted && !matches!((lies, wanted), (Lies::Rabbet { .. }, Lies::Rabbet { .. })) {
        return Err(match lies {
            Lies::Dado => says![
                "This housing runs across the grain of ",
                other,
                ", away from its ends: that is a dado."
            ],
            Lies::Groove => says![
                "This housing runs along the grain of ",
                other,
                ", away from its sides: that is a groove."
            ],
            Lies::Rabbet { at_end: true } => says![
                "This housing is open at the end of ",
                other,
                ": that is a rabbet."
            ],
            Lies::Rabbet { at_end: false } => says![
                "This housing is open along the side of ",
                other,
                ": that is a rabbet."
            ],
        });
    }
    // Across the trench: along the receiving part's grain for a trench
    // that runs across it, across its grain for one that runs along it.
    let wide = if matches!(lies, Lies::Dado | Lies::Rabbet { at_end: true }) {
        grain
    } else {
        across
    };
    let deep = size(receiver, n.axis);
    let thick = size(receiver, wide);
    let seen = site.parts[0];
    Ok(Housing {
        n,
        mouth,
        receiver,
        deep,
        wide,
        thick,
        edge: deep > thick,
        moves: !seen.face.is_end()
            && seen.category != Category::Sheet
            && seen.grain == Grain::AlongLength,
    })
}

/// Every value of the joint as it stands.
///
/// The depth as the kind's rule works it out: in a broad face, `share` of
/// the receiving part's depth, as a numerator and a denominator; in an
/// edge, half the part's thickness across the trench. Either is rounded
/// down to a whole sixteenth so that it stays inside the share, and is
/// never less than a sixteenth.
///
/// The room as it is worked out: 1/8 in where the housed side is a
/// long-grain edge of solid wood, never more than half the depth rounded
/// down to a whole sixteenth, and nothing otherwise.
pub(crate) fn resolve(housing: &Housing, joint: &kerf_core::Joint, share: (i64, i64)) -> Values {
    let deep = housing.deep.nm();
    // A depth is at most 2^41 nm, so twice it fits in 64 bits.
    let default = if housing.edge {
        down_to_sixteenth(Length::from_nm(housing.thick.nm() / 2))
    } else {
        down_to_sixteenth(Length::from_nm(deep * share.0 / share.1))
    }
    .max(SIXTEENTH);
    let depth = set_length(joint, DEPTH).unwrap_or(default);
    let most = Length::from_nm(deep - Length::SIXTY_FOURTH_INCH.nm());
    let room_default = if housing.moves {
        EIGHTH
            .min(down_to_sixteenth(Length::from_nm(depth.nm().div_euclid(2))))
            .max(Length::ZERO)
    } else {
        Length::ZERO
    };
    let room = set_length(joint, ROOM).unwrap_or(room_default);
    let room_most = Length::from_nm(depth.nm() - Length::SIXTY_FOURTH_INCH.nm()).max(Length::ZERO);
    Values(vec![
        Resolved {
            key: DEPTH,
            value: kerf_core::Value::Length(depth),
            set: set_length(joint, DEPTH).is_some(),
            limits: Limits::Length {
                least: SIXTEENTH.min(most),
                most: most.max(SIXTEENTH.min(most)),
            },
            applies: true,
        },
        Resolved {
            key: ROOM,
            value: kerf_core::Value::Length(room),
            set: set_length(joint, ROOM).is_some(),
            limits: Limits::Length {
                least: Length::ZERO,
                most: room_most,
            },
            applies: true,
        },
    ])
}

/// What is wrong with the depth and the room, and what is worth a
/// warning: in a broad face, a depth past `most` of the receiving part's
/// depth (a numerator and a denominator), with `why` saying what the
/// source says about it; in an edge, a depth past the edge's thickness,
/// and a wall beside the trench thinner than a third of it; and a solid
/// panel with no room to move.
pub(crate) fn check(
    site: &Site,
    housing: &Housing,
    values: &Values,
    word: &str,
    most: (i64, i64),
    why: &str,
) -> Vec<Finding> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
    let room = values.length(ROOM).unwrap_or(Length::ZERO);
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    if !depth.is_positive() {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                "'s depth must be more than nothing."
            ],
        );
    }
    let deep = housing.deep;
    if depth > deep {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is ",
                Length::from_nm(depth.nm() - deep.nm()),
                " deeper than ",
                other,
                " is thick there."
            ],
        );
    }
    if depth == deep {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is as deep as ",
                other,
                " is thick there, and would leave no wood behind it."
            ],
        );
    }
    if room < Length::ZERO {
        return wrong(
            ROOM,
            says![
                "The room at the bottom of the ",
                word.to_owned(),
                " cannot be less than nothing."
            ],
        );
    }
    if room >= depth {
        return wrong(
            ROOM,
            says![
                "The room left at the bottom of the ",
                word.to_owned(),
                ", ",
                room,
                ", is as much as the ",
                word.to_owned(),
                " is deep: ",
                one,
                " would not reach into it. Leave less room, or cut the ",
                word.to_owned(),
                " deeper."
            ],
        );
    }

    let mut findings = Vec::new();
    let mut warn = |about, says| {
        findings.push(Finding {
            level: Level::Warning,
            says,
            about,
        });
    };
    let thick = housing.thick;
    if housing.edge {
        if depth > thick {
            warn(
                DEPTH,
                says![
                    "The ",
                    word.to_owned(),
                    " is ",
                    depth,
                    " deep in the edge of ",
                    other,
                    ", deeper than that edge is thick (",
                    thick,
                    "). Its walls would be weak: make it shallower. Half the edge's thickness \
                     is usual."
                ],
            );
        }
        // The thinner wall left beside the trench, across it; a side the
        // trench is open at, as a rabbet's, leaves none.
        let thinnest = [
            Direction::plus(housing.wide),
            Direction::minus(housing.wide),
        ]
        .into_iter()
        .filter(|outward| face(housing.mouth, *outward) != face(housing.receiver, *outward))
        .map(|outward| {
            beyond(
                face(housing.receiver, outward),
                face(housing.mouth, outward),
                outward,
            )
        })
        .min();
        if let Some(wall) = thinnest
            && wall.nm().saturating_mul(3) < thick.nm()
        {
            warn(
                WHOLE,
                says![
                    "The ",
                    word.to_owned(),
                    " leaves only ",
                    wall,
                    " of wood beside it in the edge of ",
                    other,
                    ", less than a third of the edge's ",
                    thick,
                    ". A wall that thin breaks away: use a thinner ",
                    one,
                    ", or a thicker ",
                    other,
                    "."
                ],
            );
        }
    } else if depth.nm().saturating_mul(most.1) > deep.nm().saturating_mul(most.0) {
        warn(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is ",
                depth,
                " deep in ",
                other,
                ", which is ",
                deep,
                " thick there. ",
                why.to_owned()
            ],
        );
    }
    if housing.moves && room == Length::ZERO {
        warn(
            ROOM,
            says![
                one,
                " is solid wood, and it swells and shrinks across its grain. Housed tight to the \
                 bottom of the ",
                word.to_owned(),
                " it will burst the frame or crack: leave room there (",
                EIGHTH,
                " is usual), and do not glue it in."
            ],
        );
    }
    findings
}

/// What the housing does to each part: the part that meets grows by the
/// depth less the room, and keeps all of it, the end or edge it houses;
/// the receiving part loses the trench, the full depth, which reaches past
/// every face it runs out through; the room between the housed end or edge
/// and the bottom of the trench is left empty, a void. The part that meets
/// comes out the way it went in, by as far as it went in.
pub(crate) fn cut(
    site: &Site,
    housing: &Housing,
    values: &Values,
    word: &'static str,
) -> Result<JointResult, Says> {
    let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
    let room = values.length(ROOM).unwrap_or(Length::ZERO);
    let enters = Length::from_nm(depth.nm() - room.nm());
    let n = housing.n;
    let shoulder = face(housing.mouth, n);
    let bottom = step(shoulder, depth, n);
    let tip = step(shoulder, enters, n);
    // The mouth has no size along `n`: its face that looks along `n` is
    // taken to where the housed end or edge stops, and to the bottom of
    // the trench.
    let housed = with_face(housing.mouth, n, tip);
    let full = with_face(housing.mouth, n, bottom);
    let trench = reach_out(full, housing.receiver);
    let fault = |_| {
        says![
            "Kerf could not build the shape of the ",
            word,
            ". Please report it."
        ]
    };
    let label = if site.parts[0].face.is_end() {
        "housed end"
    } else {
        "housed edge"
    };
    let mut voids = Vec::new();
    if room.is_positive() {
        voids.push(Void {
            within: 1,
            solid: solid(site.carry(with_face(full, n.reversed(), tip), 0, 1)).map_err(fault)?,
        });
    }
    Ok(JointResult {
        cuts: [
            PartCut {
                grows: vec![Growth {
                    face: Face::looking(n),
                    by: enters,
                    keeps: vec![Piece {
                        label,
                        solid: solid(housed).map_err(fault)?,
                    }],
                }],
                removes: Vec::new(),
            },
            PartCut {
                grows: Vec::new(),
                removes: vec![Piece {
                    label: word,
                    solid: solid(site.carry(trench, 0, 1)).map_err(fault)?,
                }],
            },
        ],
        voids,
        accessories: Vec::new(),
        steps: vec![Step {
            moves: 0,
            along: n.reversed(),
            travel: enters,
        }],
    })
}

/// A shelf with its end on the front face of a side that stands up: the
/// side's box from the world's origin, `side_length` tall; the shelf as
/// wide as its stock, running along the world's +Y from the side's front
/// face, `shelf_length` long, lying flat with its upper face at `top`.
/// Where the two stocks are as wide, their edges are level both sides;
/// where `top` is the side's length, the shelf is level with its top.
pub(crate) fn shelf(
    kind: &dyn crate::JointKind,
    side: &kerf_core::Stock,
    shelf: &kerf_core::Stock,
    lengths: [Length; 2],
    top: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part_at, plus};
    use kerf_core::Point3;
    let [side_length, shelf_length] = lengths;
    let flat = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let thickness = shelf.thickness.starting();
    let parts = vec![
        part_at(
            1,
            "Shelf",
            shelf,
            shelf_length,
            flat,
            Point3::new(
                Length::ZERO,
                side.thickness.starting(),
                Length::from_nm(top.nm() - thickness.nm()),
            ),
        ),
        part_at(2, "Side", side, side_length, STANDING, Point3::default()),
    ];
    joined(kind, both(shelf, side), parts, settings)
}

/// A panel with its edge on the front face of a rail that stands up: the
/// rail's box from the world's origin, `length` tall; the panel as long,
/// standing with its width along the world's +Y from the rail's front
/// face and `panel_width` wide (narrower than its stock, so that the edge
/// can grow), its thickness across the world's X from `at`.
pub(crate) fn panel(
    kind: &dyn crate::JointKind,
    rail: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part, part_at, plus, put_at};
    use kerf_core::Point3;
    let [panel_width, length] = sizes;
    let upright = lying(plus(Axis::Y), plus(Axis::Z)).ok_or("no facing")?;
    let mut board = part(1, "Panel", panel, length, upright, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(at, rail.thickness.starting(), Length::ZERO),
        ),
        part_at(2, "Rail", rail, length, STANDING, Point3::default()),
    ];
    joined(kind, both(panel, rail), parts, settings)
}

/// A panel with its edge on the edge of a stile: the stile standing with
/// its box from the world's origin, `length` tall; the panel as long,
/// standing beside it with its grain the same way, its width along the
/// world's +X from the stile's right edge, `panel_width` wide, its
/// thickness across the world's Y from `at`.
pub(crate) fn in_edge(
    kind: &dyn crate::JointKind,
    stile: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, part, part_at, put_at};
    use kerf_core::Point3;
    let [panel_width, length] = sizes;
    let mut board = part(1, "Panel", panel, length, STANDING, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(stile.width.starting(), at, Length::ZERO),
        ),
        part_at(2, "Stile", stile, length, STANDING, Point3::default()),
    ];
    joined(kind, both(panel, stile), parts, settings)
}

/// A panel with its end on the upper edge of a rail: the rail lying on
/// edge along the world's +X with its box from the origin, `rail_length`
/// long; the panel standing on it with its grain upright, `panel_length`
/// tall, as wide as the rail is long, its thickness across the world's Y
/// from `at`.
pub(crate) fn end_in_edge(
    kind: &dyn crate::JointKind,
    rail: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    lengths: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part, part_at, plus, put_at};
    use kerf_core::Point3;
    let [rail_length, panel_length] = lengths;
    let on_edge = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let mut board = part(1, "Panel", panel, panel_length, STANDING, Point3::default());
    board.width = kerf_core::Sizing::Own(rail_length);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(Length::ZERO, at, rail.width.starting()),
        ),
        part_at(2, "Rail", rail, rail_length, on_edge, Point3::default()),
    ];
    joined(kind, both(panel, rail), parts, settings)
}

/// The stock of two parts, once where they share it.
fn both(one: &kerf_core::Stock, other: &kerf_core::Stock) -> Vec<kerf_core::Stock> {
    if one.id == other.id {
        vec![one.clone()]
    } else {
        vec![one.clone(), other.clone()]
    }
}

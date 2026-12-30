// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The housed joint: the whole end of a beam let a short way into the side
//! of a post or another beam, in a housing its full section. In Japanese
//! work, oire.
//!
//! # How it is cut and what holds it
//!
//! The beam's end stands on a side of the timber that receives it. That
//! timber has a shallow pocket cut in its side, exactly the beam's
//! section, as deep as the joint's depth; the beam grows into it by that
//! depth and keeps all of it, so its stored end stays where it is and is
//! the shoulder (`docs/adr/0013-what-a-joint-does-to-a-part.md`). Where
//! the beam's section reaches a face of the receiving timber, a top that
//! is level or a side that is flush, the pocket runs out through that
//! face and its cut reaches [`crate::REACH`] past it; where it stops
//! short, the pocket has a wall there. A beam narrower than the post and
//! below its top is so housed in a pocket closed on all four sides.
//!
//! What it is for: "Housing refers to the deliberate removal of material
//! from the receiving timber (typically a post) to create a bearing surface
//! that accepts the full cross-section of the incoming member", and "it
//! increases the effective bearing area, helps resist twisting and checking
//! of the housed member, conceals gaps that may develop as timbers season"
//! ("Fully Housed Mortise and Tenon Joints", Timber Frame HQ, updated 8
//! January 2026, read on 29 December 2026 at
//! <https://timberframehq.com/fully-house-mortise-and-tenon-joint/>).
//! Nothing in its shape holds it against pulling out: "Nothing stops it
//! pulling out, so it is fastened or held by the frame" (Kumiki's sheet
//! for the housed joint, `joints/dropin-housed-butt-joint.md`, commit
//! `48d8048`). That is true of every such joint, so it is a note, not a
//! warning.
//!
//! # Why it is a kind of its own and not the dado
//!
//! The dado of milestone 2 houses a board's end in a trench that runs out
//! through both edges of the board it is cut in, or stops along the way the
//! trench runs (`super::housing`). A beam narrower than the post it meets,
//! and below the post's top, is housed in a pocket closed on all four
//! sides, which the dado refuses: its section deeper than wide runs along
//! the post's grain, which the dado calls a groove, and a square section
//! the dado sends to the mortise and tenon. And the dado's depth is a
//! board's third, which in a 6 in post would be a 2 in trench. The cut here
//! is the same housing (the end's whole section, the full depth, cut out
//! through every face it reaches); what differs is where it may lie and
//! how deep it is. A beam as wide as the post's face and running out
//! through both its sides is offered both ways, as a dado and as a housed
//! joint, and each cuts the same trench to its own depth.
//!
//! # Its depth
//!
//! "As a general guideline, housing depths of 3/4" to 1" are standard for
//! most residential applications, while heavier commercial loads may
//! require deeper housings approaching 1-1/2" or more" (Timber Frame HQ, as
//! above), and its list by load gives "Light residential loads: 3/4" to
//! 1"". That page is about a housing with a mortise and tenon in it, "with
//! the tenon mortise cutting through the housing floor": its figures are
//! for a seat that shares the load with a tenon. With no tenon, as here,
//! the seat carries all of it. Kerf works out 3/4 in, that page's
//! light-load figure, which a heavier frame raises. A timber's housing is
//! not a share of the post as a board's dado is: the source gives a figure
//! for a bearing, whatever the post. So that a housed rail in small stock
//! is not let in past a good share of what it is let into, the depth
//! worked out is never more than a quarter of the receiving part's depth
//! along the beam, rounded down to a whole 1/16 in and never less than
//! 1/16 in; that cap is Kerf's own. The source does not say how deep is
//! too deep, so Kerf warns of nothing; a housing as deep as the receiving
//! part is wrong.
//!
//! # Near the end of a post
//!
//! A housing closed at the end of the post nearer it, its wall there less
//! than 3/8 in thick, leaves a lip of short grain that can split off: the
//! mortise and tenon's rule for a mortise near the end of its part
//! (`super::END_WOOD`, with its source), used here as Kerf's own for a
//! housing. It is warned of with the wood left. A housing that runs out
//! through the end, the beam level with it, leaves no lip and is not
//! warned of.
//!
//! # What is not modelled
//!
//! The housing is drawn square, as a chisel leaves it. A diminished
//! housing (one stepped or sloped to keep more of the post), the tongue
//! Kumiki's drop-in housing cuts on the beam's end below the housing
//! (`kumiki/joints/workshop/butt/dropin_housed_butt_joint.py`), and the
//! pegs or bolts that hold the joint are not. A housing with a mortise and
//! tenon in it is not this kind.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Value};

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{self, inches_64, rail_and_post, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::{
    END_WOOD, SIXTEENTH, WHOLE, case, down_to_sixteenth, down_to_sixty_fourth, refusal, set_length,
};

/// The housed joint.
#[derive(Debug, Clone, Copy, Default)]
pub struct Housed;

/// The key of the depth. It never changes once a released Kerf has
/// written it.
const DEPTH: &str = "depth";

/// 3/4 in, the depth worked out: the low end of Timber Frame HQ's figure
/// for light residential loads, given for a housing with a tenon in it.
const STANDARD: Length = Length::from_nm(12 * SIXTEENTH.nm());

const PARAMS: &[Param] = &[Param {
    key: DEPTH,
    label: "Depth",
    help: "How far the beam's whole end is let into the side of the timber it meets. Timber \
           Frame HQ gives 3/4 in to 1 in for light residential loads, up to 1 1/2 in for heavy \
           ones, for a housing with a mortise and tenon in it; with no tenon, as here, the seat \
           carries all the load. Kerf works out 3/4 in, and never more than a quarter of the \
           timber it is let into.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
}];

/// The joint laid out in the beam's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The way the beam's end looks.
    n: Direction,
    /// Where the parts touch, with no size along `n`: the housing's mouth.
    mouth: kerf_geom::Extent,
    /// The receiving part's box.
    receiver: kerf_geom::Extent,
    /// How deep the receiving part is along `n`.
    deep: Length,
}

/// How a housed joint joins the parts of `site`, or why it cannot.
fn layout(site: &Site) -> Result<Layout, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        Meeting::Splice { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " meet end to end. A housed joint lets the end of one timber into the side of \
                 another."
            ]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " lie side by side. A housed joint lets the end of one timber into the side of \
                 another."
            ]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " pass through each other. A housed joint needs the end of one against the side \
                 of the other. For two timbers that cross, one let whole into a notch in the \
                 other, choose the half lap's Cross-lap housing."
            ]);
        }
    };
    if !meets.face.is_end() {
        // A part met with its side is a crossing, as a joist resting
        // across a beam, where each stands past the other along its own
        // length: the dado and the groove refuse it too, so the advice is
        // the half lap's notch. Only the lengths count: a wide board that
        // stands past a post across its width, its length on the post, does
        // not cross it.
        let past_along_length = |place: usize| {
            let (mine, theirs) = (site.own_box(place), site.box_in(1 - place, place));
            [Direction::plus(Axis::Z), Direction::minus(Axis::Z)]
                .into_iter()
                .map(|outward| beyond(face(mine, outward), face(theirs, outward), outward))
                .max()
                .unwrap_or(Length::ZERO)
        };
        let most_past = past_along_length(0);
        if most_past.is_positive() && past_along_length(1).is_positive() {
            return Err(says![
                one,
                " meets ",
                other,
                " with its side, not its end, and stands ",
                most_past,
                " past it. A housed joint lets the whole end of a timber into the side of \
                 another. To let one timber into another it crosses, move the two to overlap by \
                 the depth of the notch and choose the half lap's Cross-lap housing."
            ]);
        }
        return Err(says![
            one,
            " meets ",
            other,
            " with its side, not its end. A housed joint lets the whole end of a timber into \
             the side of another: for a side or an edge that fits on the face it meets, choose \
             a dado or a groove."
        ]);
    }
    // An end against an end is a splice, so the face the end meets is a
    // side of the other part.
    let n = meets.face.outward();
    let mine = site.own_box(0);
    let receiver = site.box_in(1, 0);
    for axis in Axis::ALL.into_iter().filter(|axis| *axis != n.axis) {
        for outward in [Direction::plus(axis), Direction::minus(axis)] {
            let past = beyond(face(mine, outward), face(receiver, outward), outward);
            if past.is_positive() {
                return Err(says![
                    one,
                    " stands ",
                    past,
                    " past ",
                    other,
                    ". A housed joint lets the whole end of ",
                    one,
                    " into ",
                    other,
                    ": make ",
                    one,
                    " no larger than the side it meets."
                ]);
            }
        }
    }
    let mouth = site.shared(0);
    let covers = Axis::ALL
        .into_iter()
        .filter(|axis| *axis != n.axis)
        .all(|axis| size(mouth, axis) == size(receiver, axis));
    if covers {
        return Err(says![
            one,
            " covers the whole side of ",
            other,
            ": a housing would take a slice off all of it. Make ",
            one,
            " smaller, or ",
            other,
            " longer."
        ]);
    }
    Ok(Layout {
        n,
        mouth,
        receiver,
        deep: size(receiver, n.axis),
    })
}

/// The depth worked out for a receiving part `deep` along the beam: 3/4
/// in, never more than a quarter of `deep` rounded down to a whole 1/16
/// in, and never less than 1/16 in.
fn default_depth(deep: Length) -> Length {
    STANDARD
        .min(down_to_sixteenth(Length::from_nm(deep.nm() / 4)))
        .max(SIXTEENTH)
}

impl JointKind for Housed {
    fn key(&self) -> &'static str {
        "housed"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Housed joint"
    }

    fn about(&self) -> &'static str {
        "The whole end of a beam let a short way into the side of a post or another beam, in a \
         housing its full section, so that it sits on the pocket's lower wall, its seat, and \
         does not twist. The housing is drawn square, open wherever the beam is level with a \
         face of the post. Nothing in its shape holds it from pulling out: bolt it, screw or \
         spike it, or let the frame hold it, which Kerf does not draw; for a pegged joint, \
         choose a mortise and tenon. The usual frame joint, a housing with a mortise and tenon \
         in it, is not drawn yet. It is not a glued furniture joint, end grain to side grain: \
         for a rail into a leg, choose a mortise and tenon. In Japanese work, oire."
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
        let set = set_length(joint, DEPTH);
        let most = Length::from_nm(layout.deep.nm() - Length::SIXTY_FOURTH_INCH.nm());
        Values(vec![Resolved {
            key: DEPTH,
            value: Value::Length(set.unwrap_or_else(|| default_depth(layout.deep))),
            set: set.is_some(),
            limits: Limits::Length {
                least: Length::SIXTY_FOURTH_INCH,
                most: most.max(Length::SIXTY_FOURTH_INCH),
            },
            applies: true,
        }])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
        let wrong = |says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about: DEPTH,
            }]
        };
        if !depth.is_positive() {
            return wrong(says!["The housing's depth must be more than nothing."]);
        }
        if depth > layout.deep {
            return wrong(says![
                "The housing is ",
                Length::from_nm(depth.nm() - layout.deep.nm()),
                " deeper than ",
                other,
                " is thick there."
            ]);
        }
        if depth == layout.deep {
            return wrong(says![
                "The housing is as deep as ",
                other,
                " is thick there, and would leave no wood behind it."
            ]);
        }
        let mut found = Vec::new();
        // A lip of short grain between a closed housing and the post's end,
        // along the post's grain (the module's notes).
        let grain = site.grain_in(1, 0);
        let lips = [
            layout.mouth.min.along(grain).nm() - layout.receiver.min.along(grain).nm(),
            layout.receiver.max.along(grain).nm() - layout.mouth.max.along(grain).nm(),
        ];
        if let Some(lip) = lips
            .into_iter()
            .filter(|lip| *lip > 0 && *lip < END_WOOD.nm())
            .min()
        {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The housing leaves only ",
                    down_to_sixty_fourth(Length::from_nm(lip)),
                    " of ",
                    other,
                    " at its end, short grain that can split out: leave at least ",
                    END_WOOD,
                    ". Move ",
                    one,
                    " further from the end of ",
                    other,
                    ", or bring it level with the end so that the housing runs out through it."
                ],
                about: DEPTH,
            });
        }
        found.push(Finding {
            level: Level::Note,
            says: says![
                "A housed joint does not hold against pulling out: bolt it, screw or spike it, \
                 or let the frame hold it; for a pegged joint, choose a mortise and tenon."
            ],
            about: WHOLE,
        });
        found
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?;
        let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
        let n = layout.n;
        let bottom = step(face(layout.mouth, n), depth, n);
        let housed = with_face(layout.mouth, n, bottom);
        let fault = |_| says!["Kerf could not build the shape of the housing. Please report it."];
        let housing = site.carry(reach_out(housed, layout.receiver), 0, 1);
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(n),
                        by: depth,
                        keeps: vec![Piece {
                            label: "housed end",
                            solid: solid(housed).map_err(fault)?,
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "housing",
                        solid: solid(housing).map_err(fault)?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: n.reversed(),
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
}

/// A beam on edge along the world's +X with its end on the right face of a
/// post standing at the origin, its upper edge `top` sixty-fourths up, as
/// `made_up::rail_and_post` stands them, with `settings`.
fn beam_in_post(
    kind: &Housed,
    beam: &kerf_core::Stock,
    post: &kerf_core::Stock,
    lengths: [i64; 2],
    top: i64,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let stocks = if beam.id == post.id {
        vec![beam.clone()]
    } else {
        vec![beam.clone(), post.clone()]
    };
    made_up::joined(
        kind,
        stocks,
        rail_and_post(
            beam,
            post,
            inches_64(lengths[0]),
            inches_64(lengths[1]),
            inches_64(top),
            false,
        ),
        settings,
    )
}

/// The made-up joints of this kind. The first is its picture: a 4 by 6 in
/// beam 12 in long into a 6 in post 2 ft tall, its pocket closed on all
/// four sides, in the post's face that looks along the world's +X, where
/// the camera sees it.
fn cases(kind: &Housed) -> Vec<Case> {
    let post = stock("post", inches_64(384), inches_64(384));
    let beam = stock("beam", inches_64(384), inches_64(256));
    let odd_post = stock("odd-post", inches_64(383), inches_64(381));
    let odd_beam = stock("odd-beam", inches_64(381), inches_64(255));
    let rail = stock("rail", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let heavy = stock("heavy-post", inches_64(640), inches_64(640));
    let heavy_beam = stock("heavy-beam", inches_64(768), inches_64(448));
    let set = |sixty_fourths| {
        vec![kerf_core::Setting::new(
            DEPTH,
            Value::Length(inches_64(sixty_fourths)),
        )]
    };
    vec![
        case(
            "a 4x6 beam into a 6x6 post, closed on four sides",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, Vec::new()),
        ),
        case(
            "a beam level with the top of the post",
            beam_in_post(kind, &beam, &post, [768, 1536], 1536, Vec::new()),
        ),
        case(
            "a beam as wide as the post, housed through both sides",
            beam_in_post(kind, &post, &post, [768, 1536], 1152, Vec::new()),
        ),
        case(
            "odd sizes, off centre by half a nanometre",
            beam_in_post(kind, &odd_beam, &odd_post, [767, 1535], 1151, Vec::new()),
        ),
        case(
            "a rail into a leg: the depth held to a quarter of the leg",
            beam_in_post(kind, &rail, &leg, [1024, 1792], 1600, Vec::new()),
        ),
        case(
            "heavy timbers, a deep housing",
            beam_in_post(kind, &heavy_beam, &heavy, [1536, 3072], 2304, set(96)),
        ),
        case(
            "the shallowest housing, 1/64 in",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, set(1)),
        ),
        case(
            "the deepest housing, 1/64 in short of through",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, set(383)),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Housed) -> Vec<Refusal> {
    use kerf_core::Point3;
    use made_up::{lying, part_at, plus};
    let post = stock("post", inches_64(384), inches_64(384));
    let beam = stock("beam", inches_64(384), inches_64(256));
    let wide = stock("wide-beam", inches_64(448), inches_64(448));
    let block = stock("block", inches_64(384), inches_64(384));
    let set = |value: Length| vec![kerf_core::Setting::new(DEPTH, Value::Length(value))];
    // Two timbers end to end along the world's X.
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap_or_default();
    let spliced = made_up::joined(
        kind,
        vec![beam.clone()],
        vec![
            part_at(1, "Beam", &beam, inches_64(768), along_x, Point3::default()),
            part_at(
                2,
                "Other",
                &beam,
                inches_64(768),
                along_x,
                Point3::new(inches_64(768), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    );
    // A short beam lying along the world's Y, on edge, with its side on
    // the post's right face and lying wholly on it: 4 in long from 1 in to
    // 5 in, on a post 6 in deep.
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap_or_default();
    let side_on = made_up::joined(
        kind,
        vec![beam.clone(), post.clone()],
        vec![
            part_at(
                1,
                "Beam",
                &beam,
                inches_64(256),
                along_y,
                Point3::new(inches_64(384), inches_64(64), inches_64(512)),
            ),
            part_at(
                2,
                "Post",
                &post,
                inches_64(1536),
                made_up::STANDING,
                Point3::default(),
            ),
        ],
        Vec::new(),
    );
    // A shelf 12 in wide and 3/4 in thick, 4 in long, its grain up the
    // world's Z, lying with its broad face on the post's right face: x
    // from 6 to 6 3/4 in, y from -3 to 9 in, z from 8 to 12 in. It stands 3
    // in past the 6 in post each way across its width, but not along its
    // length: the two do not cross, and the post, which meets the shelf with
    // its side, gets the side refusal.
    let shelf = stock("shelf", inches_64(768), inches_64(48));
    let shelf_on = made_up::joined(
        kind,
        vec![shelf.clone(), post.clone()],
        vec![
            part_at(
                1,
                "Shelf",
                &shelf,
                inches_64(256),
                lying(plus(Axis::Y), plus(Axis::Z)).unwrap_or_default(),
                Point3::new(inches_64(384), inches_64(-192), inches_64(512)),
            ),
            part_at(
                2,
                "Post",
                &post,
                inches_64(1536),
                made_up::STANDING,
                Point3::default(),
            ),
        ],
        Vec::new(),
    );
    // A 2 by 8 in joist on edge along the world's Y, 28 in long, resting
    // across a 4 by 6 in beam on edge along X: the beam from y = 0 to 4 in
    // and z = 0 to 6 in, the joist from y = -12 to 16 in on its top. The
    // joist's lower edge, 2 in wide, is narrower than the beam's upper, 4
    // in, so the joist meets; it stands 12 in past the beam each way.
    let joist = stock("joist", inches_64(512), inches_64(128));
    let across = made_up::joined(
        kind,
        vec![joist.clone(), beam.clone()],
        vec![
            part_at(
                1,
                "Joist",
                &joist,
                inches_64(1792),
                along_y,
                Point3::new(inches_64(1472), inches_64(-768), inches_64(384)),
            ),
            part_at(
                2,
                "Beam",
                &beam,
                inches_64(3072),
                along_x,
                Point3::default(),
            ),
        ],
        Vec::new(),
    );
    // A beam on edge along the world's X passing right through the post,
    // from 6 in before it to 6 in past it.
    let along_x_on_edge = lying(plus(Axis::Z), plus(Axis::X)).unwrap_or_default();
    let crossed = made_up::joined(
        kind,
        vec![beam.clone(), post.clone()],
        vec![
            part_at(
                1,
                "Beam",
                &beam,
                inches_64(1152),
                along_x_on_edge,
                Point3::new(inches_64(-384), inches_64(64), inches_64(512)),
            ),
            part_at(
                2,
                "Post",
                &post,
                inches_64(1536),
                made_up::STANDING,
                Point3::default(),
            ),
        ],
        Vec::new(),
    );
    // Two posts standing side by side.
    let side_by_side = made_up::joined(
        kind,
        vec![post.clone()],
        vec![
            part_at(
                1,
                "Left",
                &post,
                inches_64(1536),
                made_up::STANDING,
                Point3::default(),
            ),
            part_at(
                2,
                "Right",
                &post,
                inches_64(1536),
                made_up::STANDING,
                Point3::new(inches_64(384), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    );
    vec![
        refusal(
            "a beam passing through the post",
            crossed,
            "Beam and Post pass through each other. A housed joint needs the end of one against \
             the side of the other. For two timbers that cross, one let whole into a notch in \
             the other, choose the half lap's Cross-lap housing.",
        ),
        refusal(
            "two posts side by side",
            side_by_side,
            "Left and Right lie side by side. A housed joint lets the end of one timber into the \
             side of another.",
        ),
        refusal(
            "two timbers end to end",
            spliced,
            "Beam and Other meet end to end. A housed joint lets the end of one timber into \
             the side of another.",
        ),
        refusal(
            "a beam's side against a post",
            side_on,
            "Beam meets Post with its side, not its end. A housed joint lets the whole end of a \
             timber into the side of another: for a side or an edge that fits on the face it \
             meets, choose a dado or a groove.",
        ),
        refusal(
            "a wide shelf against a narrower post, not crossing it",
            shelf_on,
            "Post meets Shelf with its side, not its end. A housed joint lets the whole end of \
             a timber into the side of another: for a side or an edge that fits on the face it \
             meets, choose a dado or a groove.",
        ),
        refusal(
            "a joist resting across a beam",
            across,
            "Joist meets Beam with its side, not its end, and stands 12\" past it. A housed \
             joint lets the whole end of a timber into the side of another. To let one timber \
             into another it crosses, move the two to overlap by the depth of the notch and \
             choose the half lap's Cross-lap housing.",
        ),
        refusal(
            "a beam thicker than the post",
            beam_in_post(kind, &wide, &post, [768, 1536], 1152, Vec::new()),
            "Rail stands 1/2\" past Post. A housed joint lets the whole end of Rail into Post: \
             make Rail no larger than the side it meets.",
        ),
        refusal(
            "a beam that covers the whole side of a block",
            beam_in_post(kind, &post, &block, [768, 384], 384, Vec::new()),
            "Rail covers the whole side of Post: a housing would take a slice off all of it. \
             Make Rail smaller, or Post longer.",
        ),
        refusal(
            "a housing as deep as the post",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, set(inches_64(384))),
            "The housing is as deep as Post is thick there, and would leave no wood behind it.",
        ),
        refusal(
            "a housing deeper than the post",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, set(inches_64(392))),
            "The housing is 1/8\" deeper than Post is thick there.",
        ),
        refusal(
            "a housing of nothing",
            beam_in_post(kind, &beam, &post, [768, 1536], 1152, set(Length::ZERO)),
            "The housing's depth must be more than nothing.",
        ),
    ]
}

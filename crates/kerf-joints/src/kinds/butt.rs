// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The butt joint: one part against another, nothing cut.
//!
//! It is how two parts meet before any joinery: an end or an edge against
//! a face, end to end, or edge to edge. It cuts nothing and holds nothing
//! by its shape, so glue, screws or dowels hold it, and it comes apart in
//! one step of no travel (`docs/adr/0014-the-joint-contract.md`, check 5).
//! Kumiki's plain butt (`kumiki/joints/workshop/butt/plain_butt_joint.py`)
//! trims the butting part to the receiving face; here the parts already
//! stand against each other, so there is nothing to trim. What it adds is
//! what a woodworker would say: end grain does not hold glue. That is true
//! of every butt of an end, so it is a note, not a warning
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! Where the end of one part meets more than 3 in of another part's solid
//! wood across its grain, the note says to fix it at the middle only, so
//! that the wide part can move. Of joints of end grain to side grain the
//! Wood Handbook says "Because wood swells so much more across the grain
//! than along the grain, moisture changes in these joints produce large
//! internal stresses." (FPL-GTR-282, chapter 10, pp. 10-16 and 10-17, at
//! <https://research.fs.usda.gov/download/treesearch/62250.pdf>). The 3 in
//! is American Woodworker's width past which a tenon is better cut as
//! several, for the same movement ("Q & A: Mortise and Tenon Dimensions",
//! at <https://popularwoodworking.com/projects/q-a-mortise-and-tenon-dimensions>);
//! taking it for a butt is Kerf's own. A sheet does not move so, and is
//! not told.

use kerf_core::{Axis, Category, Grain, Joint, Length, Meeting, Point3, Stock};

use crate::boxes::size;
use crate::made_up::{self, inches_64, lying, part, plus, rail_and_post, stock};
use crate::{
    Case, Finding, JointKind, JointResult, Level, Param, PartCut, Refusal, Says, Site, Step,
    Values, says,
};

use super::{WHOLE, case, refusal};

/// The butt joint.
#[derive(Debug, Clone, Copy, Default)]
pub struct Butt;

/// How much solid wood across its grain an end may meet before the wood
/// is told to be fixed at the middle only: 3 in.
const MOVES: Length = Length::from_nm(3 * 25_400_000);

impl JointKind for Butt {
    fn key(&self) -> &'static str {
        "butt"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Butt"
    }

    fn about(&self) -> &'static str {
        "One part set against another with nothing cut. Quick, and as strong as the glue, \
         screws or dowels that hold it."
    }

    fn params(&self) -> &'static [Param] {
        &[]
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        match site.meeting {
            Meeting::Cross { .. } => Err(says![
                site.parts[0].part,
                " and ",
                site.parts[1].part,
                " pass through each other. A butt joint needs parts that touch: move them \
                 apart so that they meet face to face."
            ]),
            Meeting::Butt { .. }
            | Meeting::Corner { .. }
            | Meeting::Splice { .. }
            | Meeting::EdgeToEdge { .. } => Ok(()),
        }
    }

    fn resolve(&self, _site: &Site, _joint: &Joint) -> Values {
        Values::default()
    }

    fn check(&self, site: &Site, _values: &Values) -> Vec<Finding> {
        let [one, other] = [site.parts[0], site.parts[1]];
        let end_grain = |seen: &crate::Seen| seen.face.is_end() && seen.grain == Grain::AlongLength;
        // True of every such butt: notes, not warnings.
        let note = |says| Finding {
            level: Level::Note,
            says,
            about: WHOLE,
        };
        match site.meeting {
            Meeting::Splice { .. } if end_grain(&one) && end_grain(&other) => vec![note(says![
                one.part,
                " and ",
                other.part,
                " meet end to end. Glue will not hold end grain to end grain: join them with a \
                 half-lap splice, or fix a plate across the joint."
            ])],
            Meeting::Butt { .. } | Meeting::Corner { .. } if end_grain(&one) => {
                let mut bits = says![
                    "The end of ",
                    one.part,
                    " is glued to the side of ",
                    other.part,
                    ". End grain holds glue poorly: add screws or dowels, or choose a stronger \
                     joint."
                ]
                .bits()
                .to_vec();
                // How far the end runs across the other part's grain, in
                // the face it meets.
                let across = [Axis::X, Axis::Y]
                    .into_iter()
                    .find(|axis| *axis != other.face.axis())
                    .map_or(Length::ZERO, |axis| size(site.shared(1), axis));
                if other.category != Category::Sheet
                    && other.grain == Grain::AlongLength
                    && across > MOVES
                {
                    bits.extend(
                        says![
                            " ",
                            other.part,
                            " is solid wood, and the end meets ",
                            across,
                            " of it across its grain, which swells and shrinks: fix it at the \
                             middle only, so that ",
                            other.part,
                            " can move."
                        ]
                        .bits()
                        .iter()
                        .cloned(),
                    );
                }
                vec![note(Says::of(bits))]
            }
            _ => Vec::new(),
        }
    }

    fn cut(&self, site: &Site, _values: &Values) -> Result<JointResult, Says> {
        // Nothing holds the joint, so the first part comes away straight
        // off the face it meets with, at once.
        Ok(JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: site.parts[0].face.outward().reversed(),
                travel: Length::ZERO,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        let rail = stock("rail", inches_64(223), inches_64(97));
        let post = stock("post", inches_64(225), inches_64(225));
        let board = stock("board", inches_64(317), inches_64(45));
        let thin = stock("thin", inches_64(131), inches_64(13));
        let beam = stock("beam", inches_64(605), inches_64(459));
        let timber = stock("timber", inches_64(617), inches_64(617));
        vec![
            case(
                "rail end against the side of a post",
                made_up::joined(
                    self,
                    vec![rail.clone(), post.clone()],
                    rail_and_post(
                        &rail,
                        &post,
                        inches_64(1280),
                        inches_64(1920),
                        inches_64(1600),
                        false,
                    ),
                    Vec::new(),
                ),
            ),
            case(
                "rail level with the top of a post, a corner",
                made_up::joined(
                    self,
                    vec![rail.clone(), post.clone()],
                    rail_and_post(
                        &rail,
                        &post,
                        inches_64(1280),
                        inches_64(1920),
                        inches_64(1920),
                        false,
                    ),
                    Vec::new(),
                ),
            ),
            case(
                "a post exactly as long as the rail is wide, a corner at both ends",
                made_up::joined(
                    self,
                    vec![rail.clone(), post.clone()],
                    rail_and_post(
                        &rail,
                        &post,
                        inches_64(1280),
                        inches_64(223),
                        inches_64(223),
                        false,
                    ),
                    Vec::new(),
                ),
            ),
            case(
                "two rails end to end",
                made_up::joined(self, vec![rail.clone()], end_to_end(&rail), Vec::new()),
            ),
            case(
                "two boards edge to edge",
                made_up::joined(self, vec![board.clone()], edge_to_edge(&board), Vec::new()),
            ),
            case(
                "thin boards edge to edge",
                made_up::joined(self, vec![thin.clone()], edge_to_edge(&thin), Vec::new()),
            ),
            case(
                "a board on edge on a flat board, grain the same way",
                made_up::joined(self, vec![board.clone()], edge_on_face(&board), Vec::new()),
            ),
            case(
                "a rail laid across a board",
                made_up::joined(
                    self,
                    vec![rail.clone(), board.clone()],
                    across(&rail, &board),
                    Vec::new(),
                ),
            ),
            case(
                "beam into a heavy post, laid flat",
                made_up::joined(
                    self,
                    vec![beam.clone(), timber.clone()],
                    rail_and_post(
                        &beam,
                        &timber,
                        inches_64(3840),
                        inches_64(5760),
                        inches_64(4800),
                        true,
                    ),
                    Vec::new(),
                ),
            ),
        ]
    }

    fn refusals(&self) -> Vec<Refusal> {
        let rail = stock("rail", inches_64(223), inches_64(97));
        let post = stock("post", inches_64(225), inches_64(225));
        let mut crossing = rail_and_post(
            &rail,
            &post,
            inches_64(1280),
            inches_64(1920),
            inches_64(1600),
            false,
        );
        // The rail pushed 1/2 in into the post along its grain: they cross.
        crossing[0].placement.origin.x =
            Length::from_nm(crossing[0].placement.origin.x.nm() - inches_64(32).nm());
        let crossing_doc =
            made_up::joined(self, vec![rail.clone(), post.clone()], crossing, Vec::new());
        let short = made_up::joined(
            self,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(1920),
                inches_64(1600),
                false,
            ),
            Vec::new(),
        )
        .map(|joined| {
            moved(
                &joined,
                0,
                Point3::new(inches_64(16), Length::ZERO, Length::ZERO),
            )
        });
        vec![
            refusal(
                "a rail pushed into the post",
                crossing_doc,
                "Rail and Post pass through each other. A butt joint needs parts that touch: \
                 move them apart so that they meet face to face.",
            ),
            refusal(
                "a rail moved away from the post",
                short.and_then(|result| result),
                "Rail stops 1/4\" short of Post.",
            ),
        ]
    }
}

/// The project `document` with its part at `place` moved by `by`, the
/// joint left as it was.
pub(crate) fn moved(
    document: &kerf_core::Document,
    place: usize,
    by: Point3,
) -> Result<kerf_core::Document, String> {
    let mut contents = document.contents().clone();
    let part = contents
        .parts
        .get_mut(place)
        .ok_or_else(|| "no such part".to_owned())?;
    part.placement.origin = part
        .placement
        .origin
        .checked_add(by)
        .ok_or_else(|| "too far".to_owned())?;
    kerf_core::Document::new(contents).map_err(|error| error.to_string())
}

/// Two parts of `stock` end to end along the world's X, each 30 in long.
fn end_to_end(stock: &Stock) -> Vec<kerf_core::Part> {
    let facing = lying(plus(Axis::Z), plus(Axis::X)).unwrap_or_default();
    let length = inches_64(1920);
    vec![
        part(1, "Left rail", stock, length, facing, Point3::default()),
        part(
            2,
            "Right rail",
            stock,
            length,
            facing,
            Point3::new(length, Length::ZERO, Length::ZERO),
        ),
    ]
}

/// Two parts of `stock` lying flat side by side, their grain along the
/// world's Y and their edges touching.
fn edge_to_edge(stock: &Stock) -> Vec<kerf_core::Part> {
    let facing = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
    let width = stock.width.starting();
    let length = inches_64(2304);
    vec![
        part(1, "Left board", stock, length, facing, Point3::default()),
        part(
            2,
            "Right board",
            stock,
            length,
            facing,
            Point3::new(width, Length::ZERO, Length::ZERO),
        ),
    ]
}

/// A part of `stock` standing on its edge on the broad face of another
/// that lies flat, their grain both along the world's Y.
fn edge_on_face(stock: &Stock) -> Vec<kerf_core::Part> {
    let flat = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
    let upright = lying(plus(Axis::Z), plus(Axis::Y)).unwrap_or_default();
    let (width, thickness) = (stock.width.starting().nm(), stock.thickness.starting().nm());
    // The flat board's thickness runs down the world's Z, so its upper face
    // is at `thickness div 2`. The upright one's width runs up Z from
    // `-(width div 2)` about its origin.
    let lift = thickness.div_euclid(2) + width.div_euclid(2);
    let length = inches_64(2304);
    vec![
        part(
            1,
            "Upright",
            stock,
            length,
            upright,
            Point3::from_nm(0, 0, lift),
        ),
        part(2, "Bottom", stock, length, flat, Point3::default()),
    ]
}

/// A rail laid flat across a board that lies flat, the rail's grain along
/// the world's X and the board's along Y.
fn across(rail: &Stock, board: &Stock) -> Vec<kerf_core::Part> {
    let flat = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
    let batten = lying(plus(Axis::Y), plus(Axis::X)).unwrap_or_default();
    let (thickness, board_thickness) = (
        rail.thickness.starting().nm(),
        board.thickness.starting().nm(),
    );
    // The board's upper face is at `board_thickness div 2`, and the rail's
    // thickness runs up Z from `-(thickness div 2)` about its origin.
    let lift = board_thickness.div_euclid(2) + thickness.div_euclid(2);
    let start = Length::from_nm(-inches_64(640).nm());
    vec![
        part(
            1,
            "Batten",
            rail,
            inches_64(1280),
            batten,
            Point3::new(start, Length::ZERO, Length::from_nm(lift)),
        ),
        part(
            2,
            "Board",
            board,
            inches_64(1920),
            flat,
            Point3::new(
                Length::ZERO,
                Length::from_nm(-inches_64(320).nm()),
                Length::ZERO,
            ),
        ),
    ]
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The groove: a housing along the grain, away from the sides.
//!
//! A panel's edge, or a part's end, stands on a face of the other part,
//! which has a trench cut along its grain, out through both its ends, as
//! wide as the part it houses is thick. The housing is the one the rabbet
//! and the dado use (`super::housing`): the part that meets grows into the
//! trench by its depth and keeps all of it, and the other part loses the
//! trench, which reaches past both ends it runs out through and past the
//! face the part enters. A panel whose edge is housed grows wider, so its
//! stock must give the width: a panel sized to the opening is told
//! nothing, one sized to its stock's full width is told how much to take
//! off (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! Kumiki's grooved frame is a practice joint with no sizes
//! (`kumiki/joints/workshop/board/board_joints.py`, as noted in Kerf's
//! research notes `kumiki/03-milestone2-joints.md`, section 2.4), so this
//! kind is designed from woodworking sources.
//!
//! # Its depth
//!
//! "The only difference between a groove and dado is grain orientation"
//! (Craig Bentzley, "Joinery Made Simple: Rabbets, Dadoes, and Grooves",
//! Woodcraft, 8 April 2008, read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/joinery-made-simple-rabbets-dadoes-and-grooves>).
//! That article gives no depth for a groove, so in a broad face the
//! groove takes the dado's rules (`super::dado`): a third of the part it
//! is cut in by default, rounded down to a whole 1/16 in and never less
//! than 1/16 in, whatever the project's units, and a warning past a half.
//! Carrying the dado's rules over to the groove is Kerf's own. In an edge,
//! the panel's edge in a stile's, it is half the edge's thickness, after
//! Woodcraft's "Building Paneled Doors", with the two warnings that are
//! Kerf's own (`super::housing`).
//!
//! # Room for the panel
//!
//! A solid panel housed by its long-grain edge is left room at the bottom
//! of the groove, after Paul Anthony, and grows by the depth less that
//! room; a solid panel's end is housed to the bottom (`super::housing`).
//! The room is 1/8 in at each edge for each foot of the panel's width,
//! never less than 1/8 in, Paul Anthony's figure for a panel built in
//! winter (in summer he leaves 1/16 in); and a panel of plywood or MDF is
//! left 1/8 in at every edge and end, so that it goes in: the groove's
//! second rules, from milestone 4. A groove saved with the first rules keeps 1/8 in
//! whatever the panel's width, and reads a panel's wood by its stock
//! alone, as it did, so that an old project works out as it was.
//!
//! A panel in a frame is a groove with each member of the frame
//! (`docs/adr/0021-the-library-and-joining-several.md`): the named entry
//! "Panel in a groove" is this kind with nothing set, its picture a
//! panel's edge in a stile.
//!
//! # Stopped
//!
//! A groove may stop short of either end of the part it is cut in, a
//! stopped groove: a panel between a door's rails, in a stile that runs
//! past them, is grooved as long as the panel is and on past each of its
//! ends by the groove's own depth, or out through the stile's end where
//! that is nearer, worked out from the parts (`super::housing`, which says
//! why). There the stile's groove meets the rail's, and the panel's corner,
//! grown into both, sits in it behind the rail's end. The stopped end is
//! drawn square. A stile grooved from end to end, its ends filled by the
//! rails' haunches, is the other way a shop works: set both stops to
//! nothing, and give the rails' tenons a haunch.

use kerf_core::{Joint, Length, Value};

use crate::made_up::{inches_64, stock};
use crate::{
    Case, Finding, JointKind, JointResult, Param, ParamKind, Refusal, Says, Site, Values, Variant,
};

use super::case_corner::of_wood;
use super::housing::{self, DEPTH, Lies, Stops};
use super::{case, refusal};

/// How deep a groove in a broad face is worked out, as a share of the
/// part: a third, as for a dado.
const SHARE: (i64, i64) = (1, 3);

/// The depth a groove is worked out at, with nothing set, in a part `deep`
/// along the groove's depth and `thick` across it: half the thickness in
/// an edge, a third of the part in a broad face, rounded down to 1/16 in.
/// A haunch is sized from it (`super::mortise_and_tenon`).
pub(crate) fn default_depth(deep: Length, thick: Length) -> Length {
    housing::default_depth(deep, thick, SHARE)
}

/// The groove.
#[derive(Debug, Clone, Copy, Default)]
pub struct Groove;

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How deep the groove is cut into the part it is in. In a broad face a third of \
               that part is usual, and past a half weakens it; in an edge, half the edge's \
               thickness.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    housing::GROOVE_ROOM_PARAM,
    housing::GROOVE_STOP_PARAMS[0],
    housing::GROOVE_STOP_PARAMS[1],
];

impl JointKind for Groove {
    fn key(&self) -> &'static str {
        "groove"
    }

    fn rules(&self) -> u32 {
        2
    }

    fn name(&self) -> &'static str {
        "Groove"
    }

    fn about(&self) -> &'static str {
        "An edge let into a trench cut along the grain of the other part. For panels in \
         frames and drawer bottoms. Where the part stops short of an end the groove runs on \
         past it by its own depth, into the member across the corner, and stops with a \
         square end; a solid panel is left room to move by its width."
    }

    fn mirrored(&self, joint: &Joint) -> Vec<kerf_core::Setting> {
        housing::mirrored_along_grain(joint)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![
            Variant {
                name: "Stopped groove",
                about: "A groove that stops short of the ends of the part it is cut in, as in \
                        a door's stile that runs past its rails: drawn with the panel \
                        between the rails, it runs on past each end of the panel by its own \
                        depth, to meet the rail's groove behind the rail's end. The stopped \
                        ends are drawn square, as a chisel leaves them.",
                settings: Vec::new(),
                case: STOPPED_CASE,
            },
            Variant {
                name: "Panel in a groove",
                about: "A panel's edge in a groove in each member of its frame, one joint for \
                        each. A solid panel is not glued: it floats, with room at each edge to \
                        swell, 1/8 in for each foot of its width, as for a panel built in \
                        winter. Plywood or MDF is left 1/8 in at every edge and end, to go \
                        in, and may be glued.",
                settings: Vec::new(),
                case: PANEL_CASE,
            },
        ]
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        housing::layout(site, Lies::Groove).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        housing::layout(site, Lies::Groove).map_or_else(
            |_| Values::default(),
            |layout| housing::resolve(&layout, joint, SHARE, Stops::RunOn, joint.rules >= 2),
        )
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        housing::layout(site, Lies::Groove).map_or_else(
            |_| Vec::new(),
            |layout| {
                housing::check(
                    site,
                    &layout,
                    values,
                    "groove",
                    (1, 2),
                    "A groove deeper than half the part it is cut in weakens that part.",
                )
            },
        )
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = housing::layout(site, Lies::Groove)?;
        housing::cut(site, &layout, values, "groove")
    }

    fn cases(&self) -> Vec<Case> {
        let rail = stock("rail", inches_64(224), inches_64(96));
        let panel = stock("panel", inches_64(768), inches_64(32));
        let odd_rail = stock("odd-rail", inches_64(223), inches_64(97));
        let odd_panel = stock("odd-panel", inches_64(767), inches_64(33));
        let thin_rail = stock("thin-rail", inches_64(96), inches_64(32));
        let thin_panel = stock("thin-panel", inches_64(384), inches_64(8));
        let beam = stock("beam", inches_64(768), inches_64(384));
        let plank = stock("plank", inches_64(768), inches_64(128));
        let stile = stock("stile", inches_64(160), inches_64(48));
        let odd_stile = stock("odd-stile", inches_64(161), inches_64(47));
        let quarter = stock("quarter-panel", inches_64(768), inches_64(16));
        let odd_quarter = stock("odd-quarter-panel", inches_64(767), inches_64(15));
        let thick_panel = stock("thick-panel", inches_64(768), inches_64(40));
        let wide_panel = stock("wide-panel", inches_64(1536), inches_64(16));
        let set = |value: Length| vec![kerf_core::Setting::new(DEPTH, Value::Length(value))];
        let in_rail = |rail: &kerf_core::Stock,
                       panel: &kerf_core::Stock,
                       width: i64,
                       length: i64,
                       at: i64,
                       settings| {
            housing::panel(
                self,
                rail,
                panel,
                [inches_64(width), inches_64(length)],
                inches_64(at),
                settings,
            )
        };
        let mut found = vec![
            case(
                "a panel in a groove along a rail, centred",
                in_rail(&rail, &panel, 736, 1536, 96, Vec::new()),
            ),
            case(
                "odd sizes, a panel in a groove",
                in_rail(&odd_rail, &odd_panel, 700, 1535, 95, Vec::new()),
            ),
            case(
                "a thin drawer bottom in a groove",
                in_rail(&thin_rail, &thin_panel, 376, 900, 44, Vec::new()),
            ),
            case(
                "a heavy plank in a groove along a beam",
                in_rail(&beam, &plank, 640, 4000, 320, Vec::new()),
            ),
            case(
                "a panel 1/64 in from the side of the rail",
                in_rail(&rail, &panel, 736, 1536, 191, Vec::new()),
            ),
            case(
                "the shallowest groove, 1/16 in",
                in_rail(&rail, &panel, 736, 1536, 96, set(inches_64(4))),
            ),
            case(
                "the deepest groove, 1/64 in short of through",
                in_rail(&rail, &panel, 672, 1536, 96, set(inches_64(95))),
            ),
            case(
                "a panel's edge in the edge of a stile",
                housing::in_edge(
                    self,
                    &stile,
                    &quarter,
                    [inches_64(704), inches_64(1536)],
                    inches_64(16),
                    Vec::new(),
                ),
            ),
            case(
                "odd sizes, a panel's edge in the edge of a stile",
                housing::in_edge(
                    self,
                    &odd_stile,
                    &odd_quarter,
                    [inches_64(701), inches_64(1535)],
                    inches_64(15),
                    Vec::new(),
                ),
            ),
            case(
                "a thick panel in the edge of a stile, thin walls",
                housing::in_edge(
                    self,
                    &stile,
                    &thick_panel,
                    [inches_64(704), inches_64(1536)],
                    inches_64(4),
                    Vec::new(),
                ),
            ),
            case(
                "a solid panel in the edge of a stile with no room",
                housing::in_edge(
                    self,
                    &stile,
                    &quarter,
                    [inches_64(704), inches_64(1536)],
                    inches_64(16),
                    vec![kerf_core::Setting::new(
                        housing::ROOM,
                        Value::Length(Length::ZERO),
                    )],
                ),
            ),
            case(
                "a panel's end in the edge of a rail",
                housing::end_in_edge(
                    self,
                    &stile,
                    &wide_panel,
                    [inches_64(1280), inches_64(768)],
                    inches_64(16),
                    Vec::new(),
                ),
            ),
        ];
        found.extend(stopped_and_panels(self));
        found
    }

    fn refusals(&self) -> Vec<Refusal> {
        let side = stock("side", inches_64(720), inches_64(48));
        let rail = stock("rail", inches_64(224), inches_64(96));
        let panel = stock("panel", inches_64(768), inches_64(32));
        let shelf = |top: i64| {
            housing::shelf(
                self,
                &side,
                &side,
                [inches_64(2304), inches_64(1280)],
                inches_64(top),
                Vec::new(),
            )
        };
        vec![
            refusal(
                "a shelf across a side",
                shelf(1536),
                "This housing runs across the grain of Side, away from its ends: that is a dado.",
            ),
            refusal(
                "a panel along the side of a rail",
                housing::panel(
                    self,
                    &rail,
                    &panel,
                    [inches_64(736), inches_64(1536)],
                    inches_64(192),
                    Vec::new(),
                ),
                "This housing is open along the side of Rail: that is a rabbet.",
            ),
            refusal(
                "a panel cut to its stock's full width",
                housing::panel(
                    self,
                    &rail,
                    &panel,
                    [inches_64(768), inches_64(1536)],
                    inches_64(96),
                    Vec::new(),
                ),
                // A third of the rail's 1 1/2 in is 1/2 in, less 1/8 in of
                // room: 3/8 in past the 12 in the panel already is.
                "Panel would have to be 3/8\" wider than its stock gives to take this joint. \
                 Make Panel smaller by that much, or the joint shallower.",
            ),
            refusal(
                "room as deep as the groove",
                housing::panel(
                    self,
                    &rail,
                    &panel,
                    [inches_64(736), inches_64(1536)],
                    inches_64(96),
                    vec![kerf_core::Setting::new(
                        housing::ROOM,
                        Value::Length(inches_64(32)),
                    )],
                ),
                "The room left at the bottom of the groove, 1/2\", is as much as the groove is \
                 deep: Panel would not reach into it. Leave less room, or cut the groove deeper.",
            ),
        ]
    }
}

/// The case that is the stopped groove's picture, counted from nothing.
const STOPPED_CASE: usize = 25;

/// The case that is the panel in a groove's picture.
const PANEL_CASE: usize = 26;

/// The stopped grooves and the panels among the kind's cases, after the
/// first twelve: a panel's edge in the edge of a stile, the stile 12 in
/// tall unless it says otherwise, short so that the joint is a good share
/// of the picture.
fn stopped_and_panels(kind: &Groove) -> Vec<Case> {
    let stile = stock("stile", inches_64(160), inches_64(48));
    let thick_stile = stock("thick-stile", inches_64(160), inches_64(64));
    let odd_stile = stock("odd-stile", inches_64(161), inches_64(47));
    let quarter = stock("quarter-panel", inches_64(768), inches_64(16));
    let odd_quarter = stock("odd-quarter-panel", inches_64(767), inches_64(15));
    let wide = stock("wide-panel", inches_64(1536), inches_64(16));
    let panel = |stile: &kerf_core::Stock,
                 panel: &kerf_core::Stock,
                 sizes: [i64; 3],
                 at: [i64; 2],
                 settings| {
        housing::in_stile(
            kind,
            stile,
            panel,
            sizes.map(inches_64),
            at.map(inches_64),
            settings,
        )
    };
    let lying =
        |stile: &kerf_core::Stock, panel: &kerf_core::Stock, sizes: [i64; 3], at: [i64; 2]| {
            housing::in_stile_lying(
                kind,
                stile,
                panel,
                sizes.map(inches_64),
                at.map(inches_64),
                Vec::new(),
            )
        };
    let first_rules = |document: Result<kerf_core::Document, String>| {
        let mut contents = document?.contents().clone();
        for joint in &mut contents.joints {
            joint.rules = 1;
        }
        kerf_core::Document::new(contents).map_err(|error| error.to_string())
    };
    vec![
        case(
            "a panel between a door's rails, its groove stopped at both ends of the stile",
            panel(&stile, &quarter, [448, 512, 768], [16, 128], Vec::new()),
        ),
        case(
            "a panel's edge in a groove in a stile",
            panel(&stile, &quarter, [448, 512, 512], [16, 0], Vec::new()),
        ),
        case(
            "odd sizes, a groove stopped at both ends",
            panel(
                &odd_stile,
                &odd_quarter,
                [447, 511, 767],
                [15, 127],
                Vec::new(),
            ),
        ),
        case(
            "a groove stopped at the top end only",
            panel(&stile, &quarter, [448, 640, 768], [16, 0], Vec::new()),
        ),
        case(
            "a stile grooved from end to end, the panel between the rails",
            panel(
                &stile,
                &quarter,
                [448, 512, 768],
                [16, 128],
                vec![
                    kerf_core::Setting::new(housing::STOP_LOW, Value::Length(Length::ZERO)),
                    kerf_core::Setting::new(housing::STOP_HIGH, Value::Length(Length::ZERO)),
                ],
            ),
        ),
        case(
            "a solid panel 23 in wide, 1/4 in of room",
            panel(&thick_stile, &wide, [1472, 512, 512], [24, 0], Vec::new()),
        ),
        case(
            "a solid panel 18 in wide, 3/16 in of room",
            panel(&thick_stile, &wide, [1152, 512, 512], [24, 0], Vec::new()),
        ),
        case(
            "a plywood panel in a groove, 1/8 in at its edge",
            of_wood(
                panel(&stile, &quarter, [448, 512, 512], [16, 0], Vec::new()),
                kerf_core::SpeciesKind::Panel,
            ),
        ),
        case(
            "a plywood panel's end in the edge of a rail, 1/8 in of room",
            of_wood(
                housing::end_in_edge(
                    kind,
                    &stile,
                    &wide,
                    [inches_64(1280), inches_64(768)],
                    inches_64(16),
                    Vec::new(),
                ),
                kerf_core::SpeciesKind::Panel,
            ),
        ),
        case(
            "a solid panel 23 in wide in a 3/4 in stile, its room held to 3/16 in",
            panel(&stile, &wide, [1472, 512, 512], [16, 0], Vec::new()),
        ),
        case(
            "a panel 3/8 in short of the top of the stile, the groove run out through it",
            panel(&stile, &quarter, [448, 744, 768], [16, 0], Vec::new()),
        ),
        case(
            "a panel 1/8 in short of the top of the stile, the groove run out through it",
            panel(&stile, &quarter, [448, 760, 768], [16, 0], Vec::new()),
        ),
        case(
            "a wide solid panel saved with the first rules, 1/8 in of room",
            first_rules(panel(
                &thick_stile,
                &wide,
                [1472, 512, 512],
                [24, 0],
                Vec::new(),
            )),
        ),
        // The two above that are the entries' pictures, turned as a whole so
        // that the stile lies on its edge and the camera looks down into
        // its groove.
        case(
            "a panel between a door's rails, the stile lying on its edge",
            lying(&stile, &quarter, [448, 512, 768], [16, 128]),
        ),
        case(
            "a panel's edge in a groove, the stile lying on its edge",
            lying(&stile, &quarter, [448, 512, 512], [16, 0]),
        ),
    ]
}

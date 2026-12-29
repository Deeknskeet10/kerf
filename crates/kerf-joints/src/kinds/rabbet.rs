// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rabbet: a housing open along an end or a side of the part that
//! receives it.
//!
//! The part that meets (a case top, a back panel) stands with its end or
//! its edge on a face of the other, level with that part's end or side,
//! and is let into a step cut along that end or side. The housing is the
//! one the dado and the groove use (`super::housing`): the part that meets
//! grows into the step by its depth and keeps all of it, and the receiving
//! part loses the step, which reaches past the end or side it is open
//! along, past both faces it runs out through, and past the face the part
//! enters. A rabbet open at an end runs across the grain; one open along a
//! side runs along it.
//!
//! Kumiki has no rabbet to port: its panel-in-rebate is a practice joint
//! with no sizes (`kumiki/joints/workshop/board/board_joints.py`, as noted
//! in Kerf's research notes `kumiki/03-milestone2-joints.md`, section
//! 2.3), so this kind is designed from woodworking sources.
//!
//! # Its depth
//!
//! The depth runs into the receiving part, across the face the other part
//! meets. "Generally, the tongue portion of most rabbets is one third to as
//! much as one half the thickness of the workpiece" (Woodworker's Journal
//! staff, "Making Rabbet-and-Dado Corner Joints", Woodworker's Journal, 6
//! March 2015, read on 27 December 2026 at
//! <https://www.woodworkersjournal.com/?p=9207>). The tongue is what the
//! rabbet leaves, so the depth is from a half to two thirds of the
//! receiving part: Kerf takes a half, the shallower end, rounded down to a
//! whole 1/16 in and never less than 1/16 in, whatever the project's
//! units. "As a rule of thumb, never exceed two-thirds of the stock
//! thickness when determining a rabbet's depth" (Craig Bentzley, "Joinery
//! Made Simple: Rabbets, Dadoes, and Grooves", Woodcraft, 8 April 2008,
//! read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/joinery-made-simple-rabbets-dadoes-and-grooves>):
//! Kerf warns past two thirds. That is in a broad face; in an edge, a
//! panel's edge let into the edge of a stile, the depth is half the edge's
//! thickness, with the warnings that are Kerf's own (`super::housing`).
//! A solid panel housed by its long-grain edge is left 1/8 in of room at
//! the bottom, after Paul Anthony (`super::housing`).
//!
//! Its width is the thickness of the part it houses, and is not set: the
//! part is housed whole. A rabbet that stops short of a side is not in
//! this milestone.

use kerf_core::{Joint, Length, Value};

use crate::made_up::{inches_64, stock};
use crate::{Case, Finding, JointKind, JointResult, Param, ParamKind, Refusal, Says, Site, Values};

use super::housing::{self, DEPTH, Lies, Stops};
use super::{case, refusal};

/// The rabbet.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rabbet;

const WANTED: Lies = Lies::Rabbet { at_end: true };

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How deep the rabbet is cut into the part it is in. In a broad face half of that \
               part is the usual rule, and past two thirds it is weak; in an edge, half the \
               edge's thickness.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    housing::ROOM_PARAM,
];

impl JointKind for Rabbet {
    fn key(&self) -> &'static str {
        "rabbet"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Rabbet"
    }

    fn about(&self) -> &'static str {
        "An end or edge let into a step cut along the end or the edge of the other part. For \
         case tops and bottoms, backs, and drawer corners."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        housing::layout(site, WANTED).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        housing::layout(site, WANTED).map_or_else(
            |_| Values::default(),
            |layout| housing::resolve(&layout, joint, (1, 2), Stops::None, false),
        )
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        housing::layout(site, WANTED).map_or_else(
            |_| Vec::new(),
            |layout| {
                housing::check(
                    site,
                    &layout,
                    values,
                    "rabbet",
                    (2, 3),
                    "Past two thirds a rabbet leaves a weak tongue.",
                )
            },
        )
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = housing::layout(site, WANTED)?;
        housing::cut(site, &layout, values, "rabbet")
    }

    fn cases(&self) -> Vec<Case> {
        let side = stock("side", inches_64(720), inches_64(48));
        let odd = stock("odd-side", inches_64(719), inches_64(47));
        let thin = stock("thin", inches_64(224), inches_64(16));
        let timber = stock("timber", inches_64(768), inches_64(192));
        let rail = stock("rail", inches_64(224), inches_64(96));
        let panel = stock("panel", inches_64(768), inches_64(32));
        let stile = stock("stile", inches_64(160), inches_64(48));
        let quarter = stock("quarter-panel", inches_64(768), inches_64(16));
        let set = |value: Length| vec![kerf_core::Setting::new(DEPTH, Value::Length(value))];
        let top = |stock: &kerf_core::Stock, settings| {
            housing::shelf(
                self,
                stock,
                stock,
                [inches_64(2304), inches_64(1280)],
                inches_64(2304),
                settings,
            )
        };
        let back = |settings| {
            housing::panel(
                self,
                &rail,
                &panel,
                // 11 3/8 in, so that the 3/4 - 1/8 = 5/8 in the rabbet
                // adds, its depth less the room a solid panel is left,
                // makes it its stock's 12 in exactly.
                [inches_64(728), inches_64(1536)],
                inches_64(192),
                settings,
            )
        };
        vec![
            case(
                "a case top in a rabbet at the top of a side",
                top(&side, Vec::new()),
            ),
            case("odd sizes, a top in a rabbet", top(&odd, Vec::new())),
            case("thin boards, a rabbet at the end", top(&thin, Vec::new())),
            case(
                "heavy timbers, a rabbet at the end",
                top(&timber, Vec::new()),
            ),
            case(
                "the shallowest rabbet, 1/16 in",
                top(&side, set(inches_64(4))),
            ),
            case(
                "the deepest rabbet, 1/64 in short of through",
                top(&side, set(inches_64(47))),
            ),
            case(
                "a back panel in a rabbet along a rail's side",
                back(Vec::new()),
            ),
            case(
                "a panel's edge in a rabbet in the edge of a stile",
                housing::in_edge(
                    self,
                    &stile,
                    &quarter,
                    [inches_64(704), inches_64(1536)],
                    Length::ZERO,
                    Vec::new(),
                ),
            ),
            case(
                "a panel's edge in a rabbet in the edge of a stile, at its other face",
                housing::in_edge(
                    self,
                    &stile,
                    &quarter,
                    [inches_64(704), inches_64(1536)],
                    inches_64(32),
                    Vec::new(),
                ),
            ),
        ]
    }

    fn refusals(&self) -> Vec<Refusal> {
        let side = stock("side", inches_64(720), inches_64(48));
        let narrow = stock("narrow", inches_64(704), inches_64(48));
        let rail = stock("rail", inches_64(224), inches_64(96));
        let panel = stock("panel", inches_64(768), inches_64(32));
        let shelf_at = |shelf: &kerf_core::Stock, top: i64, settings| {
            housing::shelf(
                self,
                &side,
                shelf,
                [inches_64(2304), inches_64(1280)],
                inches_64(top),
                settings,
            )
        };
        vec![
            refusal(
                "a shelf away from the ends",
                // The side is 36 in long and the shelf's top 24 in up.
                shelf_at(&side, 1536, Vec::new()),
                "Shelf stops 12\" short of the end of Side, so this housing is a dado. A rabbet \
                 is open at an end or a side: make Shelf level with it.",
            ),
            refusal(
                "a panel away from the rail's sides",
                housing::panel(
                    self,
                    &rail,
                    &panel,
                    [inches_64(736), inches_64(1536)],
                    inches_64(96),
                    Vec::new(),
                ),
                // The rail is 3 1/2 in wide and the panel 1/2 in thick,
                // 1 1/2 in from one side: 3 1/2 - 1 1/2 - 1/2 = 1 1/2 in
                // from the other.
                "Panel stops 1 1/2\" short of the side of Rail, so this housing is a groove. A \
                 rabbet is open at an end or a side: make Panel level with it.",
            ),
            refusal(
                "a top narrower than the side",
                shelf_at(&narrow, 2304, Vec::new()),
                "Shelf stops 1/4\" short of the side of Side, so the rabbet would stop inside \
                 Side. Stopped rabbets are not in Kerf yet: make Shelf reach the side, or \
                 choose a butt.",
            ),
            refusal(
                "a rabbet as deep as the side is thick",
                shelf_at(
                    &side,
                    2304,
                    vec![kerf_core::Setting::new(DEPTH, Value::Length(inches_64(48)))],
                ),
                "The rabbet is as deep as Side is thick there, and would leave no wood behind \
                 it.",
            ),
        ]
    }
}

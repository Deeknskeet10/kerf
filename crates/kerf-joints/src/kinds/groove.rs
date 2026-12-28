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
//! A solid panel housed by its long-grain edge is left 1/8 in of room at
//! the bottom of the groove, after Paul Anthony, and grows by the depth
//! less that room; a plywood panel, or a panel's end, is housed to the
//! bottom (`super::housing`).
//!
//! A groove that stops short of an end, a stopped groove, is not in this
//! milestone: it is refused and says so.

use kerf_core::{Joint, Length, Value};

use crate::made_up::{inches_64, stock};
use crate::{Case, Finding, JointKind, JointResult, Param, ParamKind, Refusal, Says, Site, Values};

use super::housing::{self, DEPTH, Lies};
use super::{case, refusal};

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
    housing::ROOM_PARAM,
];

impl JointKind for Groove {
    fn key(&self) -> &'static str {
        "groove"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Groove"
    }

    fn about(&self) -> &'static str {
        "An edge let into a trench cut along the grain of the other part. For panels in \
         frames and drawer bottoms."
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
            |layout| housing::resolve(&layout, joint, (1, 3)),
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
        vec![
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
        ]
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

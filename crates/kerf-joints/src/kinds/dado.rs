// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dado: a housing across the grain, away from the ends.
//!
//! A shelf's end stands on the face of a case side, and the side has a
//! trench cut across its grain, out through both its edges, as wide as
//! the shelf is thick. The housing is the one the rabbet and the groove
//! use (`super::housing`): the shelf grows into the trench by its depth
//! and keeps all of it, and the side loses the trench, which reaches past
//! both edges it runs out through and past the face the shelf enters. The
//! shelf bears on the bottom of the trench, so the joint carries a load
//! that glue alone, on the end grain of a butt, would not.
//!
//! Kumiki's one function named for a dado is a practice joint whose body
//! is `assert False` (`kumiki/joints/workshop/board/board_joints.py`, as
//! noted in Kerf's research notes `kumiki/03-milestone2-joints.md`,
//! section 2.4), so this kind is designed from woodworking sources.
//!
//! # Its depth
//!
//! "Normally, dadoes are made no deeper than one-half of the stock
//! thickness" (Craig Bentzley, "Joinery Made Simple: Rabbets, Dadoes, and
//! Grooves", Woodcraft, 8 April 2008, read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/joinery-made-simple-rabbets-dadoes-and-grooves>):
//! Kerf warns past a half. For the depth itself George Vondriska sets
//! "the depth of cut for every dado to 1/4 in." in 3/4 in plywood ("11
//! Tips to Help You Master Dadoes and Rabbets", Popular Woodworking, 16
//! November 2023, read on 27 December 2026 at
//! <https://popularwoodworking.com/techniques/11-tips-for-dadoes-and-rabbets>),
//! which is a third of the stock. Taking that third as a share of any
//! stock is Kerf's own reading of it. It is rounded down to a whole 1/16
//! in and never less than 1/16 in, whatever the project's units. That is
//! in a broad face; in an edge the depth is half the edge's thickness, and
//! a part housed by its long-grain edge is left room to move
//! (`super::housing`). A shelf's end needs none.
//!
//! # Stopped
//!
//! A dado may stop short of either edge of the part it is cut in, a
//! stopped dado, so that it does not show at the front of a case. The stop
//! is worked out from the parts and can be set (`super::housing`, which
//! has the sources): a shelf drawn set back from the front is housed whole
//! and the dado stops with it; a shelf drawn flush, with a stop set, is
//! notched at the corner to match. The stopped end is drawn square, as a
//! chisel leaves it. The entry "Stopped dado" sets nothing, because the
//! stop follows the parts; its words give the shop's figure, a dado
//! stopped "about an inch back" with the shelf's front corner notched to
//! pass it (The Wood Whisperer, quoted in `super::housing`).

use kerf_core::{Joint, Length, Value};

use crate::made_up::{inches_64, stock};
use crate::{
    Case, Finding, JointKind, JointResult, Param, ParamKind, Refusal, Says, Site, Values, Variant,
};

use super::housing::{self, DEPTH, Lies, Stops};
use super::{case, refusal};

/// The dado.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dado;

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How deep the dado is cut into the part it is in. In a broad face a third of that \
               part is usual, and past a half weakens it; in an edge, half the edge's \
               thickness.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    housing::ROOM_PARAM,
    housing::STOP_PARAMS[0],
    housing::STOP_PARAMS[1],
];

impl JointKind for Dado {
    fn key(&self) -> &'static str {
        "dado"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Dado"
    }

    fn about(&self) -> &'static str {
        "An end let into a trench cut across the grain of the other part. The joint for \
         shelves and dividers in a case. Where the shelf stops short of an edge the dado \
         stops with it, drawn with a square end."
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Stopped dado",
            about: "A dado that stops short of the front edge of the case side, about an inch \
                    back, so that it does not show and the front looks like a butt. Draw the \
                    shelf set back from the front and the dado stops with it; or draw it flush \
                    and set the stop, and the shelf's front corner is notched to pass the end \
                    of the dado. The stopped end is drawn square, as a chisel leaves it.",
            settings: Vec::new(),
            case: STOPPED_CASE,
        }]
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        housing::layout(site, Lies::Dado).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        housing::layout(site, Lies::Dado).map_or_else(
            |_| Values::default(),
            |layout| housing::resolve(&layout, joint, (1, 3), Stops::WithThePart, false),
        )
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        housing::layout(site, Lies::Dado).map_or_else(
            |_| Vec::new(),
            |layout| {
                housing::check(
                    site,
                    &layout,
                    values,
                    "dado",
                    (1, 2),
                    "A dado deeper than half the part it is cut in weakens that part.",
                )
            },
        )
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = housing::layout(site, Lies::Dado)?;
        housing::cut(site, &layout, values, "dado")
    }

    fn cases(&self) -> Vec<Case> {
        let side = stock("side", inches_64(720), inches_64(48));
        let odd = stock("odd-side", inches_64(719), inches_64(47));
        let thin = stock("thin", inches_64(224), inches_64(16));
        let timber = stock("timber", inches_64(768), inches_64(192));
        let thick_shelf = stock("thick-shelf", inches_64(720), inches_64(80));
        let set = |value: Length| vec![kerf_core::Setting::new(DEPTH, Value::Length(value))];
        let shelf = |side: &kerf_core::Stock, shelf: &kerf_core::Stock, top: i64, settings| {
            housing::shelf(
                self,
                side,
                shelf,
                [inches_64(2304), inches_64(1280)],
                inches_64(top),
                settings,
            )
        };
        let mut found = vec![
            case(
                "a shelf in a case side, defaults",
                shelf(&side, &side, 1536, Vec::new()),
            ),
            case(
                "odd sizes, a shelf in a side",
                shelf(&odd, &odd, 1535, Vec::new()),
            ),
            case(
                "thin boards, a divider",
                shelf(&thin, &thin, 1000, Vec::new()),
            ),
            case(
                "heavy timbers, a housed beam",
                shelf(&timber, &timber, 1600, Vec::new()),
            ),
            case(
                "a shelf thicker than the side",
                shelf(&side, &thick_shelf, 1536, Vec::new()),
            ),
            case(
                "the shallowest dado, 1/16 in",
                shelf(&side, &side, 1536, set(inches_64(4))),
            ),
            case(
                "the deepest dado, 1/64 in short of through",
                shelf(&side, &side, 1536, set(inches_64(47))),
            ),
            case(
                "a shelf one sixty-fourth below the top of the side",
                shelf(&side, &side, 2303, Vec::new()),
            ),
        ];
        found.extend(stopped(self));
        found
    }

    fn refusals(&self) -> Vec<Refusal> {
        let side = stock("side", inches_64(720), inches_64(48));
        let narrow = stock("narrow", inches_64(704), inches_64(48));
        let square = stock("square", inches_64(48), inches_64(48));
        let wide = stock("wide", inches_64(736), inches_64(48));
        let rail = stock("rail", inches_64(224), inches_64(96));
        let panel = stock("panel", inches_64(768), inches_64(32));
        let shelf = |shelf: &kerf_core::Stock, top: i64, settings| {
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
                "a panel's edge along a rail",
                housing::panel(
                    self,
                    &rail,
                    &panel,
                    [inches_64(736), inches_64(1536)],
                    inches_64(96),
                    Vec::new(),
                ),
                "This housing runs along the grain of Rail, away from its sides: that is a \
                 groove.",
            ),
            refusal(
                "a shelf level with the top of the side",
                shelf(&side, 2304, Vec::new()),
                "This housing is open at the end of Side: that is a rabbet.",
            ),
            refusal(
                "stops that leave the dado none of the shelf",
                shelf(
                    &side,
                    1536,
                    vec![
                        kerf_core::Setting::new(housing::STOP_LOW, Value::Length(inches_64(360))),
                        kerf_core::Setting::new(housing::STOP_HIGH, Value::Length(inches_64(360))),
                    ],
                ),
                "The stops leave none of the dado where Shelf meets Side: set them nearer the \
                 edges.",
            ),
            refusal(
                "a stop of less than nothing",
                shelf(
                    &narrow,
                    1536,
                    vec![kerf_core::Setting::new(
                        housing::STOP_HIGH,
                        Value::Length(Length::from_nm(-1)),
                    )],
                ),
                "A stop of the dado cannot be less than nothing.",
            ),
            refusal(
                "a square post end away from the edges",
                housing::shelf_at(
                    self,
                    &side,
                    &square,
                    [inches_64(2304), inches_64(1280)],
                    [inches_64(320), inches_64(1536)],
                    Vec::new(),
                ),
                "Shelf meets Side with an end as wide as it is thick, away from the edges of \
                 Side. A dado houses a long end or edge: for a square end choose a mortise and \
                 tenon.",
            ),
            refusal(
                "a shelf wider than the side",
                shelf(&wide, 1536, Vec::new()),
                "Shelf stands 1/4\" past the side of Side. A dado holds the whole end or edge \
                 of a part: make Shelf no larger than the face it meets.",
            ),
            refusal(
                "a dado deeper than the side",
                shelf(
                    &side,
                    1536,
                    vec![kerf_core::Setting::new(DEPTH, Value::Length(inches_64(56)))],
                ),
                "The dado is 1/8\" deeper than Side is thick there.",
            ),
            refusal(
                "a depth of nothing",
                shelf(
                    &side,
                    1536,
                    vec![kerf_core::Setting::new(DEPTH, Value::Length(Length::ZERO))],
                ),
                "The dado's depth must be more than nothing.",
            ),
        ]
    }
}

/// The case that is the stopped dado's picture, counted from nothing.
const STOPPED_CASE: usize = 8;

/// The stopped dados among the kind's cases, after the first eight: short
/// parts, so that the stop is a good share of the picture. The side is 12
/// in tall and the shelf 8 in long, its upper face 8 in up. The side's own
/// X runs along the world's, so the stop at the shelf's high edge, towards
/// the camera, is the one at the side's own right: `stop-high`.
fn stopped(kind: &Dado) -> Vec<Case> {
    let side = stock("side", inches_64(720), inches_64(48));
    let shelf = stock("set-back-shelf", inches_64(656), inches_64(48));
    let odd = stock("odd-side", inches_64(719), inches_64(47));
    let odd_shelf = stock("odd-set-back-shelf", inches_64(655), inches_64(47));
    let thin = stock("thin", inches_64(224), inches_64(16));
    let thin_shelf = stock("thin-set-back-shelf", inches_64(200), inches_64(16));
    let stop = |value: i64| {
        vec![kerf_core::Setting::new(
            housing::STOP_HIGH,
            Value::Length(inches_64(value)),
        )]
    };
    let at = |side: &kerf_core::Stock, shelf: &kerf_core::Stock, x: i64, settings| {
        housing::shelf_at(
            kind,
            side,
            shelf,
            [inches_64(768), inches_64(512)],
            [inches_64(x), inches_64(512)],
            settings,
        )
    };
    vec![
        case(
            "a shelf set back 1 in from the front, a stopped dado",
            at(&side, &shelf, 0, Vec::new()),
        ),
        case(
            "a shelf set back 1/2 in from both edges, stopped at both",
            at(&side, &shelf, 32, Vec::new()),
        ),
        case(
            "odd sizes, a shelf set back from both edges",
            at(&odd, &odd_shelf, 1, Vec::new()),
        ),
        case(
            "a flush shelf notched for a dado stopped 3/4 in short",
            at(&side, &side, 0, stop(48)),
        ),
        case(
            "a set-back shelf in a dado run out through the front",
            at(&side, &shelf, 0, stop(0)),
        ),
        case(
            "a set-back shelf, the dado run on 1/4 in past it",
            at(&side, &shelf, 0, stop(48)),
        ),
        case(
            "thin boards, a divider set back from the front",
            at(&thin, &thin_shelf, 0, Vec::new()),
        ),
    ]
}

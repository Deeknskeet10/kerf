// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stub tenon splice: a short square tongue on the end of one timber
//! in a matching slot in the end of the other, so that the two stay in
//! line and do not twist. In Japanese work, mechigai tsugi.
//!
//! # How it is cut and what holds it
//!
//! The part picked first grows a tongue past its stored end, which is its
//! shoulder (`docs/adr/0002-length-model.md`); the other part loses the
//! same space from its end, the slot. The tongue runs the whole way across
//! the timbers one way, so that it shows on two opposite faces, and is
//! centred the other way. The cross is two such tongues, one each way,
//! Kumiki's plus-shaped stub tenon; its slot leaves the other timber's four
//! corners standing. Only the part picked first grows: the stored ends
//! meet at the shoulder, and the part picked first is cut longer by the
//! tongue.
//!
//! JAANUS: "A simple blind or half-blind stub tenon joint", and "The shape
//! of the blind tenon and mortise may vary" ("mechigaitsugi", Japanese
//! Architecture and Art Net Users System, read on 30 December 2026 at
//! <https://www.aisf.or.jp/~jaanus/deta/m/mechigaitsugi.htm>). Kumiki's
//! sheet (`joints/plus-shaped-stub-mortise-and-tenon-splice-joint.md`,
//! commit `48d8048`): "Keeps two ends in line and stops them twisting;
//! nothing stops them pulling apart. For posts in compression, or with
//! another fastening." That is true of every such joint, so it is a note.
//! The joint comes apart as it goes together, pulled along its length.
//!
//! # Its sizes
//!
//! Kumiki's defaults (`cut_basic_plus_shaped_stub_mortise_and_tenon_splice_joint_on_coaxial_matched_timbers`,
//! `kumiki/joints/workshop/basic_joints.py`, MPL-2.0, commit `48d8048`):
//! "Each stub is 1/3 of the face it shows on wide, and the tenon is half
//! the smaller face's width long." No second source read gives a
//! proportion, so both are Kumiki's: the tongue is a third of the timber
//! across it, to the nearest 1/16 in, a half going down, and at least 1/16
//! in; it is half the lesser of the timber's width and thickness long,
//! rounded down to a whole 1/16 in and at least 1/16 in. Kerf warns of
//! nothing: no source says how thin or short is too little.
//!
//! What is not modelled: a tongue off the centre (Kumiki's offsets), the
//! pin sometimes driven through it, and an L-shaped stub.

use kerf_core::{Axis, Face, Joint, Length, Value};
use kerf_geom::Extent;

use crate::boxes::{reach_out, size, solid, step, with_face};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::splice::{Ends, end_to_end, end_to_end_of, ends, fault};
use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length};

/// The stub tenon splice.
#[derive(Debug, Clone, Copy, Default)]
pub struct StubTenonSplice;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const SHAPE: &str = "shape";
const LENGTH: &str = "length";
const THICK: &str = "thickness";
const WIDE: &str = "width";

/// The choices of [`SHAPE`].
const ACROSS_WIDTH: &str = "across-width";
const ACROSS_THICKNESS: &str = "across-thickness";
const CROSS: &str = "cross";

const SHAPES: &[Choice] = &[
    Choice {
        key: ACROSS_WIDTH,
        label: "One tongue, running across the width",
    },
    Choice {
        key: ACROSS_THICKNESS,
        label: "One tongue, running across the thickness",
    },
    Choice {
        key: CROSS,
        label: "A cross of two tongues",
    },
];

const JOINS: &str = "A stub tenon splice joins two timbers of one size end to end.";

const PARAMS: &[Param] = &[
    Param {
        key: SHAPE,
        label: "Tongue",
        help: "A tongue that runs the whole way across the timbers' width and shows on both \
               edges, one that runs across their thickness and shows on both broad faces, or a \
               cross of both.",
        group: "",
        kind: ParamKind::Choice(SHAPES),
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Length",
        help: "How far the tongue stands past the shoulder of the part picked first, into the \
               other. Kumiki's rule: half the lesser of the timbers' width and thickness.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: THICK,
        label: "Tongue across the thickness",
        help: "How thick the tongue that runs across the width is, measured across the \
               timbers' thickness. Kumiki's rule: a third of it.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: WIDE,
        label: "Tongue across the width",
        help: "How wide the tongue that runs across the thickness is, measured across the \
               timbers' width. Kumiki's rule: a third of it.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// The values of one joint, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    length: Length,
    /// The tongue running across the width, if there is one, by its
    /// thickness; then the one across the thickness, by its width.
    tongues: [Option<Length>; 2],
}

fn sizes(values: &Values) -> Sizes {
    let shape = values.choice(SHAPE).unwrap_or(ACROSS_WIDTH);
    let thick = values.length(THICK).unwrap_or(Length::ZERO);
    let wide = values.length(WIDE).unwrap_or(Length::ZERO);
    Sizes {
        length: values.length(LENGTH).unwrap_or(Length::ZERO),
        tongues: [
            (shape != ACROSS_THICKNESS).then_some(thick),
            (shape != ACROSS_WIDTH).then_some(wide),
        ],
    }
}

/// A third of `across`, to the nearest 1/16 in, and at least 1/16 in.
fn third(across: Length) -> Length {
    nearest_sixteenth(Length::from_nm(across.nm() / 3)).max(SIXTEENTH)
}

/// The tongue that is `thick` across `axis`, centred, running the whole
/// way across the other axis of the section, in the first part's frame:
/// from the shoulder for `length`. Its middle is rounded down to a whole
/// nanometre.
fn tongue(ends: &Ends, axis: Axis, thick: Length, length: Length) -> Extent {
    let one = ends.one;
    let (low, high) = (one.min.along(axis).nm(), one.max.along(axis).nm());
    let from = low + (high - low - thick.nm()).div_euclid(2);
    let shoulder = ends.line();
    let past = with_face(
        with_face(one, ends.n, step(shoulder, length, ends.n)),
        ends.n.reversed(),
        shoulder,
    );
    Extent {
        min: past.min.with(axis, Length::from_nm(from)),
        max: past.max.with(axis, Length::from_nm(from + thick.nm())),
    }
}

impl JointKind for StubTenonSplice {
    fn key(&self) -> &'static str {
        "stub-tenon-splice"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Stub tenon splice"
    }

    fn about(&self) -> &'static str {
        "A short square tongue on the end of one timber in a slot in the end of the other, \
         running the whole way across, or a cross of two: it keeps the two in line and stops \
         them twisting, and nothing holds them from pulling apart. For a post in compression, \
         or with another fastening, which Kerf does not draw. The tongue is a third of the \
         timber and half its lesser size long, Kumiki's figures. A pin through the tongue is \
         not drawn. In Japanese work, mechigai tsugi."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        ends(site, JOINS).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(ends) = ends(site, JOINS) else {
            return Values::default();
        };
        let shape = match joint.setting(SHAPE) {
            Some(Value::Choice(choice)) if choice == ACROSS_THICKNESS => ACROSS_THICKNESS,
            Some(Value::Choice(choice)) if choice == CROSS => CROSS,
            _ => ACROSS_WIDTH,
        };
        let (wide, thick) = (size(ends.one, Axis::X), size(ends.one, Axis::Y));
        let least = Length::SIXTY_FOURTH_INCH;
        let limit = |most: Length| Limits::Length {
            least,
            most: Length::from_nm(most.nm() - least.nm()).max(least),
        };
        let length = set_length(joint, LENGTH).unwrap_or_else(|| {
            down_to_sixteenth(Length::from_nm(wide.min(thick).nm() / 2)).max(SIXTEENTH)
        });
        Values(vec![
            Resolved {
                key: SHAPE,
                value: Value::Choice(shape.to_owned()),
                set: joint.setting(SHAPE).is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: LENGTH,
                value: Value::Length(length),
                set: set_length(joint, LENGTH).is_some(),
                limits: limit(ends.lengths()[1]),
                applies: true,
            },
            Resolved {
                key: THICK,
                value: Value::Length(set_length(joint, THICK).unwrap_or_else(|| third(thick))),
                set: set_length(joint, THICK).is_some(),
                limits: limit(thick),
                applies: shape != ACROSS_THICKNESS,
            },
            Resolved {
                key: WIDE,
                value: Value::Length(set_length(joint, WIDE).unwrap_or_else(|| third(wide))),
                set: set_length(joint, WIDE).is_some(),
                limits: limit(wide),
                applies: shape != ACROSS_WIDTH,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(ends) = ends(site, JOINS) else {
            return Vec::new();
        };
        let other = site.parts[1].part;
        let sizes = sizes(values);
        let wrong = |about, says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if !sizes.length.is_positive() {
            return wrong(
                LENGTH,
                says!["The tongue's length must be more than nothing."],
            );
        }
        let long = ends.lengths()[1];
        if sizes.length >= long {
            return wrong(
                LENGTH,
                says![
                    "The tongue is ",
                    sizes.length,
                    " long, and ",
                    other,
                    " only ",
                    long,
                    ": the slot would run out through its far end."
                ],
            );
        }
        let checks = [
            (THICK, Axis::Y, "thick", "thickness"),
            (WIDE, Axis::X, "wide", "width"),
        ];
        for (tongue, (key, axis, word, whole)) in sizes.tongues.iter().zip(checks) {
            let Some(across) = tongue else { continue };
            if !across.is_positive() {
                return wrong(
                    key,
                    says!["The tongue must be more than nothing ", word, "."],
                );
            }
            let timber = size(ends.one, axis);
            if *across >= timber {
                return wrong(
                    key,
                    says![
                        "The tongue is ",
                        *across,
                        " ",
                        word,
                        ", and the timbers' ",
                        whole,
                        " only ",
                        timber,
                        ": it would leave no wood beside the slot."
                    ],
                );
            }
        }
        vec![Finding {
            level: Level::Note,
            says: says![
                "A stub tenon splice keeps the timbers in line but does not hold them from \
                 pulling apart: use it where they are pressed together, or fasten it."
            ],
            about: WHOLE,
        }]
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let ends = ends(site, JOINS)?;
        let sizes = sizes(values);
        let mut keeps = Vec::new();
        let mut removes = Vec::new();
        for (tongue_across, axis) in sizes.tongues.iter().zip([Axis::Y, Axis::X]) {
            let Some(across) = tongue_across else {
                continue;
            };
            let kept = tongue(&ends, axis, *across, sizes.length);
            keeps.push(Piece {
                label: "tongue",
                solid: solid(kept).map_err(|_| fault())?,
            });
            removes.push(Piece {
                label: "slot",
                solid: site
                    .stance(0)
                    .solid(&solid(reach_out(kept, ends.other)).map_err(|_| fault())?)
                    .map_err(|_| fault())?,
            });
        }
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(ends.n),
                        by: sizes.length,
                        keeps,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: ends.n.reversed(),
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

/// The made-up joints of this kind. The first is its picture: two 4 by 6
/// in timbers end to end on edge, 18 in long each, the tongue across the
/// width so that it shows on the top and bottom edges.
fn cases(kind: &StubTenonSplice) -> Vec<Case> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let post = stock("post", inches_64(256), inches_64(256));
    let odd = stock("odd", inches_64(383), inches_64(255));
    let board = stock("board", inches_64(224), inches_64(48));
    let heavy = stock("heavy", inches_64(768), inches_64(640));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let shape = |key: &str| set(SHAPE, Value::Choice(key.to_owned()));
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        case(
            "two 4x6 timbers, a tongue across the width",
            end_to_end(kind, &beam, [1152, 1152], true, Vec::new()),
        ),
        case(
            "two 4x4 posts, a cross",
            end_to_end(kind, &post, [1152, 1152], true, vec![shape(CROSS)]),
        ),
        case(
            "a tongue across the thickness",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![shape(ACROSS_THICKNESS)],
            ),
        ),
        case(
            "odd sizes, a cross",
            end_to_end(kind, &odd, [1151, 1153], true, vec![shape(CROSS)]),
        ),
        case(
            "boards lying flat",
            end_to_end(kind, &board, [1152, 1152], false, Vec::new()),
        ),
        case(
            "heavy timbers",
            end_to_end_of(kind, [&heavy, &heavy], [3000, 2000], true, Vec::new()),
        ),
        case(
            "the shortest, thinnest tongue",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(LENGTH, length(1)), set(THICK, length(1))],
            ),
        ),
        case(
            "the longest, thickest tongues, 1/64 in short",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![
                    shape(CROSS),
                    set(LENGTH, length(1151)),
                    set(THICK, length(255)),
                    set(WIDE, length(383)),
                ],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &StubTenonSplice) -> Vec<Refusal> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let wide = stock("wide", inches_64(448), inches_64(256));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        refusal(
            "timbers of two sizes",
            end_to_end_of(kind, [&beam, &wide], [1152, 1152], true, Vec::new()),
            "Left and Right are not the same size across, lined up: their sides are 1\" apart. \
             A stub tenon splice joins two timbers of one size end to end.",
        ),
        refusal(
            "a tongue as long as the other timber",
            end_to_end(
                kind,
                &beam,
                [1152, 640],
                true,
                vec![set(LENGTH, length(640))],
            ),
            "The tongue is 10\" long, and Right only 10\": the slot would run out through its \
             far end.",
        ),
        refusal(
            "a tongue as thick as the timbers",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(THICK, length(256))],
            ),
            "The tongue is 4\" thick, and the timbers' thickness only 4\": it would leave no \
             wood beside the slot.",
        ),
        refusal(
            "a tongue as wide as the timbers",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![
                    set(SHAPE, Value::Choice(CROSS.to_owned())),
                    set(WIDE, length(400)),
                ],
            ),
            "The tongue is 6 1/4\" wide, and the timbers' width only 6\": it would leave no wood \
             beside the slot.",
        ),
        refusal(
            "a tongue of no length",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(LENGTH, length(0))],
            ),
            "The tongue's length must be more than nothing.",
        ),
    ]
}

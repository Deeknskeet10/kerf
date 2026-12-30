// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The scarf: two timbers of one section joined end to end on one long
//! slope, each cut away to a wedge that lies on the other's, so that the
//! joined timber is as deep as either along its whole length. With nibs,
//! each wedge ends square instead of in a feather edge, and seats against
//! a shoulder in the other: a stop-splayed scarf.
//!
//! # How it is cut and what holds it
//!
//! The slope runs from one face of the timbers to the other across the
//! *cut axis*, the timbers' width or their thickness, and is pushed square
//! across the other (`docs/adr/0022-round-and-slanted-cuts.md`). Each
//! timber is grown past its stored end by half the scarf's length and
//! keeps the wedge below the slope there; the other loses the same wedge
//! from its end (`super::splice`). So each timber is cut half the scarf
//! longer than it is stored, and the two stored lengths together are the
//! spliced timber's.
//!
//! Nothing in the shape holds a plain scarf together: the halves slide
//! apart along the slope, and lift off each other across it. It is glued,
//! or held by bolts or straps through it; Kerf draws neither, and the joint
//! is drawn to come apart as it goes together, the part picked first
//! dropped away across the slope. A square nib bears only when the joint
//! is pushed end on: it keeps the thin end of each wedge from bearing on a
//! slope, where "the angular point of one piece tends to tear or split the
//! other" (Fidler, *Notes on Building Construction*, "Scarfing. - General
//! Remarks", after Tredgold, of indents with oblique bearing surfaces under
//! compression; read on 30 December 2026 at
//! <https://chestofbooks.com/architecture/Building-Construction-3-1/Scarring-General-Remarks.html>).
//! Fidler goes on: "Any scarf containing oblique bearing surfaces is not
//! adapted to resist compression" ("Different Forms of Scarfs", the next
//! page).
//!
//! # What holds it, and which way it runs, by default
//!
//! Kerf's own rule, in [`by_the_stock`]: where either part is a sheet good,
//! or is solid wood thinner than a third of its width (a board), the scarf
//! is glued and its slope runs across the thickness; otherwise (a timber)
//! it is bolted and its slope runs across the width. A board is glued
//! because a scarf in it is cut to be glued, and a timber bolted because
//! the old rules for its length are for bolted timbers. Each of the two
//! settings the user has made is kept, and the other still follows the
//! stock.
//!
//! # Its length
//!
//! Glued, after the Wood Handbook (FPL-GTR-282, chapter 10, p. 10-16, read
//! on 30 December 2026 at
//! <https://research.fs.usda.gov/download/treesearch/62250.pdf>): "To
//! approximate the tensile strength of clear solid wood, a scarf joint or
//! finger joint ... should have a surface area at least 10 times greater
//! than the cross-sectional area of the piece, because wood is
//! approximately 10 times stronger in tension than in shear. Joints cut
//! with a slope of 1 in 12 or flatter (12 times the cross-sectional area)
//! produce the highest strength." So a glued scarf in solid wood is 10
//! times the depth across the slope (its glued face is then a little over
//! 10 times the section). For a sheet good the same page gives "In plywood
//! scarf and finger joints, a slope of 1 in 8 (8 times the cross-sectional
//! area) is typical for structural products": 8 times, glued or bolted, as
//! no rule for bolts in a sheet was found.
//!
//! Bolted: "The length of scarf should bear the following proportions to
//! the depth of the beam" (Fidler, "Tredgold's Rules", read on 30 December
//! 2026 at
//! <https://chestofbooks.com/architecture/Building-Construction-3-1/Tredgold-s-Rules.html>),
//! a table for timber framing: in hard wood (oak, ash, elm) 6 times
//! without bolts, 3 times with bolts, 2 times with bolts and indents; in
//! fir and other straight-grained woods 12, 6 and 4 times. Kerf takes the
//! bolted figure, 3 times the depth across the slope in a hardwood and 6
//! times in a softwood, nibs or not. Tredgold's indents are those of a
//! tabled scarf (his Fig. 152), which hook when the joint is pulled; a
//! square nib bears only when it is pushed end on, so it earns no shorter
//! scarf. The Colliery Engineer Co.'s treatise (*A Treatise on Architecture
//! and Building Construction*, vol. 2, Art. 102, read on 30 December 2026
//! at
//! <https://chestofbooks.com/architecture/Building-Construction-V2/Joints-Part-4.html>)
//! gives the same numbers for its keyed "scarf and lap joints": six times
//! the depth (twelve in pine and similar soft woods) "when no bolts or
//! plates are used, and the permanence of the union of the pieces depends
//! upon the keys alone", three (six) "when bolts are used", and two (four)
//! "when both means are adopted, or iron plates are interposed between the
//! bolt heads and the timber".
//!
//! Where the two timbers are of two sorts of wood, the longer figure is
//! taken. The length is rounded up to a whole 1/16 in, so that it is never
//! shorter than the figure. A scarf shorter than its figure is warned of in
//! its source's words. No source read gives a slope too steep to cut, so
//! none is refused: a short scarf is warned of, and the geometry needs only
//! a length of more than nothing and each half short of the other timber's
//! far end.
//!
//! # A beam that spans
//!
//! Under a load across it a beam's upper side is pushed and its lower side
//! pulled. The Colliery Engineer Co. (Art. 98) would then cut the upper
//! half square "and have an iron bar or plate on the bottom"; Fidler's
//! scarf "to resist cross strain and tension" places "a wrought-iron plate
//! over the joint on the lower side". JAANUS ("tsugite", read on 30
//! December 2026 at <https://www.aisf.or.jp/~jaanus/deta/t/tsugite.htm>)
//! says of a splice set beyond its support, mochidashitsugi, "This results
//! in a certain weakness in the jointed member". The `about` says so.
//!
//! # Its nibs
//!
//! "The sum of the depth of the indents should equal 1/3 the depth of the
//! beam" (Fidler, "Tredgold's Rules"). So each of the two nibs is a sixth
//! of the depth across the slope, rounded up to a whole 1/16 in. The
//! Colliery Engineer Co. (Art. 97), of the square butts at the ends of a
//! slanting scarf (its Fig. 24): "the cuts dc and ef should never be less
//! than one-sixth the depth of the timber when at right angles to de". A
//! nib shallower than that is warned of; nibs that leave no slope between
//! them are refused.
//!
//! # Its corners
//!
//! The slope runs from the end of the part picked first's wedge, past the
//! joint line, to the end of the other's. Where it crosses the joint line
//! it is at the middle of the depth, rounded down to a whole nanometre in
//! the frame of the part picked first; each half of the slope is then one
//! plane through two corners on the grid, which both timbers share. Where
//! the depth is an odd number of nanometres the two halves meet at less
//! than a millionth of a degree.
//!
//! Each timber's share is half the length, the part picked first's
//! rounded up where the length is an odd number of nanometres.
//!
//! What is not modelled: the bolts, straps or pegs, a scarf with tables or
//! keys (a "tabled" or "keyed" scarf), and a scarf whose slope runs across
//! a diagonal. Which face the part picked first's wedge lies on is a
//! setting; a mirror keeps it, since a part's section is its own.

use kerf_core::{Axis, Direction, Face, Joint, Length, SpeciesKind, Value};

use crate::boxes::{reach_out, size};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, Variant, says,
};

use super::case_corner::of_wood;
use super::splice::{Ends, Plane, end_to_end, end_to_end_of, ends, fault, shares};
use super::{SIXTEENTH, WHOLE, case, refusal, set_length, set_toggle, up_to_sixteenth};

/// The scarf.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scarf;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const LENGTH: &str = "length";
const ACROSS: &str = "across";
const HELD: &str = "held-by";
const NIBS: &str = "nibs";
const NIB: &str = "nib";
const FLIP: &str = "other-face";

/// The choices of [`ACROSS`].
const WIDTH: &str = "width";
const THICKNESS: &str = "thickness";

/// The choices of [`HELD`].
const GLUE: &str = "glue";
const BOLTS: &str = "bolts";

const ACROSS_CHOICES: &[Choice] = &[
    Choice {
        key: WIDTH,
        label: "The width, seen on the broad faces",
    },
    Choice {
        key: THICKNESS,
        label: "The thickness, seen on the edges",
    },
];

const HELD_CHOICES: &[Choice] = &[
    Choice {
        key: GLUE,
        label: "Glue",
    },
    Choice {
        key: BOLTS,
        label: "Bolts or straps",
    },
];

const JOINS: &str = "A scarf joins two timbers of one size end to end.";

const PARAMS: &[Param] = &[
    Param {
        key: LENGTH,
        label: "Length",
        help: "How long the scarf is, from the end of one wedge to the end of the other. Each \
               timber is cut half of it longer than it is drawn. Glued, after the Wood Handbook: \
               10 times the depth across the slope in solid wood, 8 times in plywood. Bolted, \
               after Tredgold: 3 times the depth across the slope in a hardwood, 6 times in a \
               softwood.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HELD,
        label: "Held by",
        help: "What holds the scarf together, since nothing in its shape does: glue, as for a \
               board or a sheet, or bolts or straps through it, as for a timber. The length \
               follows from it. Unless it is set, Kerf goes by the stock's thickness against its \
               width: glue for a sheet or for stock thinner than a third of its width, bolts \
               otherwise. So a softwood 2x6 is glued across its thickness, 15 in long, and a 2x4 \
               bolted across its width, 21 in long; set it to choose the other.",
        group: "",
        kind: ParamKind::Choice(HELD_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: ACROSS,
        label: "Slope across",
        help: "Which way across the timbers the slope runs: across their width, so that it \
               shows on the broad faces, as in a beam stood on edge; or across their thickness, \
               so that it shows on the edges, as in a board. Across the thickness of a board or \
               a sheet, and across the width of a timber, unless it is set.",
        group: "",
        kind: ParamKind::Choice(ACROSS_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: NIBS,
        label: "Nibs",
        help: "Ends each wedge square, so that it seats against a shoulder in the other timber \
               and does not run out to a feather edge: the joint then bears square when it is \
               pushed end on.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: NIB,
        label: "Nib depth",
        help: "How deep each nib is across the slope. Tredgold's rule: the two together a third \
               of the depth. Less than a sixth of the depth each is warned of.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: FLIP,
        label: "Slope the other way",
        help: "Turns the slope over, so that the wedge of the part picked first lies on its other \
               face.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
];

/// The scarf laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    ends: Ends,
    /// The plane of the slope: `up` looks from the face the part picked
    /// first keeps its wedge on to the other.
    plane: Plane,
    /// The depth across the slope.
    deep: Length,
}

fn across_width(values_or_set: Option<&str>) -> bool {
    values_or_set != Some(THICKNESS)
}

fn layout(site: &Site, width: bool, flip: bool) -> Result<Layout, Says> {
    let ends = ends(site, JOINS)?;
    let axis = if width { Axis::X } else { Axis::Y };
    let up = if flip {
        Direction::plus(axis)
    } else {
        Direction::minus(axis)
    };
    let plane = Plane::of(&ends, up);
    Ok(Layout {
        ends,
        plane,
        deep: size(ends.one, axis),
    })
}

/// Kerf's own rule for what holds a scarf and which way it runs, when
/// neither is set: where either part is a sheet good, or is solid wood
/// thinner than a third of its width (a board), glue, the slope across the
/// thickness; otherwise (a timber) bolts, the slope across the width.
/// `(across, held by)`.
fn by_the_stock(site: &Site, ends: &Ends) -> (&'static str, &'static str) {
    let sheet = site
        .parts
        .iter()
        .any(|part| part.wood == SpeciesKind::Panel);
    let board = 3 * size(ends.one, Axis::Y).nm() < size(ends.one, Axis::X).nm();
    if sheet || board {
        (THICKNESS, GLUE)
    } else {
        (WIDTH, BOLTS)
    }
}

/// Where the figure for a scarf's length comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Glued, in solid wood: the Wood Handbook's ten times.
    Glued,
    /// In a sheet good: the Wood Handbook's 1 in 8.
    Plywood,
    /// Bolted, in solid wood: Tredgold's.
    Tredgold,
}

/// How many times the depth a scarf is long, and by whose rule, for
/// timbers of `woods`, glued or bolted: the longest of the two woods'.
fn times(woods: [SpeciesKind; 2], glued: bool) -> (i64, Rule) {
    woods
        .into_iter()
        .map(|wood| match (wood, glued) {
            (SpeciesKind::Panel, _) => (8, Rule::Plywood),
            (_, true) => (10, Rule::Glued),
            (SpeciesKind::Hardwood, false) => (3, Rule::Tredgold),
            (SpeciesKind::Softwood, false) => (6, Rule::Tredgold),
        })
        .max_by_key(|(times, _)| *times)
        .unwrap_or((3, Rule::Tredgold))
}

/// The values of one joint, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    length: Length,
    nib: Length,
}

fn sizes(values: &Values) -> Sizes {
    let nibs = values.toggle(NIBS).unwrap_or(false);
    Sizes {
        length: values.length(LENGTH).unwrap_or(Length::ZERO),
        nib: if nibs {
            values.length(NIB).unwrap_or(Length::ZERO)
        } else {
            Length::ZERO
        },
    }
}

fn layout_of(site: &Site, values: &Values) -> Result<Layout, Says> {
    layout(
        site,
        across_width(values.choice(ACROSS)),
        values.toggle(FLIP).unwrap_or(false),
    )
}

/// The heights of the slope's three corners up the cut axis: at the end
/// of the second part's wedge, at the joint line, and at the end of the
/// first part's wedge.
fn heights(layout: &Layout, nib: Length) -> [i64; 3] {
    let plane = layout.plane;
    let (low, high) = (
        layout.ends.one.min.along(plane.up.axis).nm(),
        layout.ends.one.max.along(plane.up.axis).nm(),
    );
    let middle = (low + high).div_euclid(2);
    let mid = if plane.up.positive {
        middle - low
    } else {
        high - middle
    };
    [layout.deep.nm() - nib.nm(), mid, nib.nm()]
}

impl JointKind for Scarf {
    fn key(&self) -> &'static str {
        "scarf"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Scarf"
    }

    fn about(&self) -> &'static str {
        "Two timbers of one size joined end to end on one long slope, each cut to a wedge that \
         lies on the other's, so that the joined timber keeps its full depth. Nothing in its \
         shape holds it together: it is glued, or bolted or strapped through, and Kerf does not \
         draw the bolts. A board or a sheet is glued, the slope across its thickness, 10 times \
         as long as it is thick (8 times in plywood), after the Wood Handbook; a timber is \
         bolted, the slope across its width, 3 times its depth in a hardwood and 6 in a \
         softwood, after Tredgold. In a beam that spans, a splice set beyond its support is \
         weaker, and old builders' books plate the underside of a scarf with iron. Each timber \
         is cut half the scarf longer than it is drawn. A tabled scarf is not offered; for a \
         scarf locked by a key, choose the Keyed scarf (kanawa tsugi)."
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
        let (stock_across, stock_held) = by_the_stock(site, &ends);
        let across = match joint.setting(ACROSS) {
            Some(Value::Choice(choice)) if choice == THICKNESS => THICKNESS,
            Some(Value::Choice(choice)) if choice == WIDTH => WIDTH,
            _ => stock_across,
        };
        let held = match joint.setting(HELD) {
            Some(Value::Choice(choice)) if choice == GLUE => GLUE,
            Some(Value::Choice(choice)) if choice == BOLTS => BOLTS,
            _ => stock_held,
        };
        let flip = set_toggle(joint, FLIP);
        let nibs = set_toggle(joint, NIBS);
        let Ok(layout) = layout(site, across == WIDTH, flip.unwrap_or(false)) else {
            return Values::default();
        };
        let deep = layout.deep;
        let woods = [site.parts[0].wood, site.parts[1].wood];
        let (times, _) = times(woods, held == GLUE);
        let figure = Length::from_nm(deep.nm() * times);
        let length = set_length(joint, LENGTH).unwrap_or_else(|| up_to_sixteenth(figure));
        let nib = set_length(joint, NIB)
            .unwrap_or_else(|| up_to_sixteenth(Length::from_nm(deep.nm() / 6)).max(SIXTEENTH));
        let [first, second] = layout.ends.lengths();
        let most = Length::from_nm(2 * (first.nm().min(second.nm()) - 1));
        let least = Length::SIXTY_FOURTH_INCH;
        let choice = |key: &'static str, value: &str| Resolved {
            key,
            value: Value::Choice(value.to_owned()),
            set: joint.setting(key).is_some(),
            limits: Limits::None,
            applies: true,
        };
        Values(vec![
            Resolved {
                key: LENGTH,
                value: Value::Length(length),
                set: set_length(joint, LENGTH).is_some(),
                limits: Limits::Length {
                    least,
                    most: most.max(least),
                },
                applies: true,
            },
            choice(HELD, held),
            choice(ACROSS, across),
            Resolved {
                key: NIBS,
                value: Value::Toggle(nibs.unwrap_or(false)),
                set: nibs.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: NIB,
                value: Value::Length(nib),
                set: set_length(joint, NIB).is_some(),
                limits: Limits::Length {
                    least,
                    most: Length::from_nm((deep.nm() / 2).max(least.nm())),
                },
                applies: nibs.unwrap_or(false),
            },
            Resolved {
                key: FLIP,
                value: Value::Toggle(flip.unwrap_or(false)),
                set: flip.is_some(),
                limits: Limits::None,
                applies: true,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout_of(site, values) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let sizes = sizes(values);
        let nibs = values.toggle(NIBS).unwrap_or(false);
        let glued = values.choice(HELD) == Some(GLUE);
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
                says!["The scarf's length must be more than nothing."],
            );
        }
        let [into_first, into_second] = shares(sizes.length);
        let [first_long, second_long] = layout.ends.lengths();
        for (share, part, long) in [
            (into_second, other, second_long),
            (into_first, one, first_long),
        ] {
            if share >= long.nm() {
                return wrong(
                    LENGTH,
                    says![
                        "Half the scarf, ",
                        Length::from_nm(share),
                        ", reaches as far as the other end of ",
                        part,
                        ", which is ",
                        long,
                        " long: make the scarf shorter than twice that."
                    ],
                );
            }
        }
        if nibs {
            if !sizes.nib.is_positive() {
                return wrong(NIB, says!["The nibs must be more than nothing deep."]);
            }
            let [top, mid, bottom] = heights(&layout, sizes.nib);
            if top <= mid || bottom >= mid {
                return wrong(
                    NIB,
                    says![
                        "The nibs are ",
                        sizes.nib,
                        " deep each, and leave no slope between them across the ",
                        layout.deep,
                        " of the scarf: make them less than half that."
                    ],
                );
            }
        }
        let mut found = Vec::new();
        let woods = [site.parts[0].wood, site.parts[1].wood];
        let (times, rule) = times(woods, glued);
        let figure = up_to_sixteenth(Length::from_nm(layout.deep.nm() * times));
        if sizes.length < figure {
            let says = match rule {
                Rule::Plywood => says![
                    "The scarf is ",
                    sizes.length,
                    " long. The Wood Handbook gives a slope of 1 in 8 as typical for a \
                     structural scarf in plywood, ",
                    figure,
                    " here: make it longer, or glue it only where it carries little."
                ],
                Rule::Glued => says![
                    "The scarf is ",
                    sizes.length,
                    " long. To come near the strength of the wood, the Wood Handbook asks a glued \
                     scarf in solid wood for a glued face at least 10 times the timbers' section, \
                     a scarf ",
                    figure,
                    " long here: make it longer."
                ],
                Rule::Tredgold => says![
                    "The scarf is ",
                    sizes.length,
                    " long. Tredgold makes a bolted scarf 3 times the depth across the slope in a \
                     hardwood and 6 times in a softwood, ",
                    figure,
                    " here: make it longer."
                ],
            };
            found.push(Finding {
                level: Level::Warning,
                says,
                about: LENGTH,
            });
        }
        // Colliery's square butt, a sixth of the depth.
        if nibs && 6 * i128::from(sizes.nib.nm()) < i128::from(layout.deep.nm()) {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The nibs are ",
                    sizes.nib,
                    " deep, less than a sixth of the ",
                    layout.deep,
                    " the timbers are deep across the slope. The Colliery Engineer Co. says a \
                     square butt at the end of a slope \"should never be less than one-sixth the \
                     depth of the timber\": make them at least ",
                    up_to_sixteenth(Length::from_nm((layout.deep.nm() + 5).div_euclid(6))),
                    "."
                ],
                about: NIB,
            });
        }
        let note = |says| Finding {
            level: Level::Note,
            says,
            about: WHOLE,
        };
        if glued {
            found.push(note(says![
                "A glued scarf is as strong as its glue line. The Wood Handbook: \"Joints cut \
                 with a slope of 1 in 12 or flatter (12 times the cross-sectional area) produce \
                 the highest strength.\""
            ]));
        } else {
            found.push(note(says![
                "A bolted scarf does not hold itself together: bolt or strap it through. Kerf \
                 does not draw the bolts."
            ]));
            if !nibs {
                found.push(note(says![
                    "Pushed end on, the thin end of each wedge bears on a slope, and \"the \
                     angular point of one piece tends to tear or split the other\" (Fidler, after \
                     Tredgold): for a timber that carries load, choose the nibbed scarf."
                ]));
            }
        }
        found
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout_of(site, values)?;
        let sizes = sizes(values);
        let Layout {
            ends, plane, deep, ..
        } = layout;
        let [a, b] = shares(sizes.length);
        let d = deep.nm();
        let [top, mid, bottom] = heights(&layout, sizes.nib);
        // The slope's corners: the end of the second part's wedge, the
        // joint line, the end of the first's.
        let (p1, p2, p3) = ((-a, top), (0, mid), (b, bottom));
        // The first part keeps its wedge past its end; the second keeps
        // its own past its end, in the first part's frame.
        let mine = plane.across(&[(0, 0), (b, 0), p3, p2], ends.one)?;
        let theirs = plane.across(&[p1, p2, (0, d), (-a, d)], ends.one)?;
        let first_side = reach_out(ends.span(Length::from_nm(-a), Length::ZERO), ends.one);
        let second_side = reach_out(ends.span(Length::ZERO, Length::from_nm(b)), ends.other);
        let from_first = plane.beside(p1, p2, true, first_side)?;
        let from_second = plane.beside(p2, p3, false, second_side)?;
        let carry = |solid: &kerf_geom::Solid| site.stance(0).solid(solid).map_err(|_| fault());
        let n = ends.n;
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(n),
                        by: Length::from_nm(b),
                        keeps: vec![Piece {
                            label: "scarf",
                            solid: mine,
                        }],
                    }],
                    removes: vec![Piece {
                        label: "scarf",
                        solid: from_first,
                    }],
                },
                PartCut {
                    grows: vec![Growth {
                        face: site.parts[1].face,
                        by: Length::from_nm(a),
                        keeps: vec![Piece {
                            label: "scarf",
                            solid: carry(&theirs)?,
                        }],
                    }],
                    removes: vec![Piece {
                        label: "scarf",
                        solid: carry(&from_second)?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: plane.up.reversed(),
                travel: deep,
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
            name: "Nibbed scarf",
            about: "A scarf whose wedges end square, each in a nib that seats against a shoulder \
                    in the other timber, so that no end runs out to a feather edge and the joint \
                    bears square when it is pushed end on: a stop-splayed scarf. Tredgold makes \
                    the two nibs together a third of the depth.",
            settings: vec![kerf_core::Setting::new(NIBS, Value::Toggle(true))],
            case: NIBBED_CASE,
        }]
    }
}

/// The case that is the nibbed scarf's picture, counted from nothing.
const NIBBED_CASE: usize = 1;

/// The made-up joints of this kind. The first is its picture: two 4 by 6
/// in hardwood timbers on edge, 30 in long, the slope across their 6 in.
fn cases(kind: &Scarf) -> Vec<Case> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let odd = stock("odd", inches_64(383), inches_64(255));
    let heavy = stock("heavy", inches_64(768), inches_64(512));
    let board = stock("board", inches_64(256), inches_64(32));
    let thin = stock("thin", inches_64(480), inches_64(48));
    let deep = stock("deep", inches_64(896), inches_64(256));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let nibbed = || set(NIBS, Value::Toggle(true));
    vec![
        case(
            "two 4x6 beams scarfed across their depth",
            end_to_end(kind, &beam, [1920, 1920], true, Vec::new()),
        ),
        case(
            "two 4x6 beams, nibbed",
            end_to_end(kind, &beam, [1920, 1920], true, vec![nibbed()]),
        ),
        case(
            "across the thickness",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![set(ACROSS, Value::Choice(THICKNESS.to_owned()))],
            ),
        ),
        case(
            "sloped the other way, nibbed",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![nibbed(), set(FLIP, Value::Toggle(true))],
            ),
        ),
        case(
            "softwood beams, twice as long",
            of_wood(
                end_to_end(kind, &beam, [3072, 3072], true, Vec::new()),
                SpeciesKind::Softwood,
            ),
        ),
        case(
            "a scarf in plywood strips",
            of_wood(
                end_to_end(kind, &board, [1920, 1920], false, Vec::new()),
                SpeciesKind::Panel,
            ),
        ),
        case(
            "odd sizes, off centre by half a nanometre",
            end_to_end(kind, &odd, [1919, 1921], true, vec![nibbed()]),
        ),
        case(
            "heavy timbers lying flat",
            end_to_end(kind, &heavy, [4000, 3000], false, Vec::new()),
        ),
        case(
            "a scarf a quarter as long as the timbers are deep",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![set(LENGTH, length(96))],
            ),
        ),
        case(
            "a scarf 1/64 in long across a timber 14 in deep",
            end_to_end(
                kind,
                &deep,
                [1536, 1536],
                true,
                vec![
                    set(ACROSS, Value::Choice(WIDTH.to_owned())),
                    set(LENGTH, length(1)),
                ],
            ),
        ),
        case(
            "a nibbed scarf 1/64 in long across a timber 14 in deep",
            end_to_end(
                kind,
                &deep,
                [1536, 1536],
                true,
                vec![
                    set(ACROSS, Value::Choice(WIDTH.to_owned())),
                    set(NIBS, Value::Toggle(true)),
                    set(LENGTH, length(1)),
                ],
            ),
        ),
        case(
            "a 3/4 in board, glued across its thickness",
            end_to_end(kind, &thin, [1920, 1920], false, Vec::new()),
        ),
        case(
            "two 4x6 beams, glued",
            end_to_end(
                kind,
                &beam,
                [3072, 3072],
                true,
                vec![set(HELD, Value::Choice(GLUE.to_owned()))],
            ),
        ),
        case(
            "the longest scarf, 1/64 in short of the end of each timber",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![set(LENGTH, length(3838))],
            ),
        ),
        case(
            "the deepest nibs that leave a slope",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![nibbed(), set(NIB, length(191))],
            ),
        ),
        case(
            "timbers of two lengths",
            end_to_end_of(kind, [&beam, &beam], [1000, 2500], true, Vec::new()),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Scarf) -> Vec<Refusal> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let narrow = stock("narrow", inches_64(320), inches_64(256));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        refusal(
            "timbers of two sizes",
            end_to_end_of(kind, [&beam, &narrow], [1920, 1920], true, Vec::new()),
            "Left and Right are not the same size across, lined up: their sides are 1\" apart. \
             A scarf joins two timbers of one size end to end.",
        ),
        refusal(
            "a scarf longer than twice a timber",
            end_to_end(
                kind,
                &beam,
                [1920, 1000],
                true,
                vec![set(LENGTH, length(2000))],
            ),
            "Half the scarf, 15 5/8\", reaches as far as the other end of Right, which is 15 \
             5/8\" long: make the scarf shorter than twice that.",
        ),
        refusal(
            "nibs that leave no slope",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![set(NIBS, Value::Toggle(true)), set(NIB, length(192))],
            ),
            "The nibs are 3\" deep each, and leave no slope between them across the 6\" of the \
             scarf: make them less than half that.",
        ),
        refusal(
            "a scarf of no length",
            end_to_end(
                kind,
                &beam,
                [1920, 1920],
                true,
                vec![set(LENGTH, length(0))],
            ),
            "The scarf's length must be more than nothing.",
        ),
    ]
}

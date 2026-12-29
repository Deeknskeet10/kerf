// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kinds of joint that are not built in, and projects to join, for the
//! tests.
//!
//! A kind made up here proves that a kind the app has never heard of gets
//! its line in the chooser and its whole panel from its declaration alone
//! (`AGENTS.md`: a new joint must not need UI changes). Its words and its
//! keys appear nowhere in the app's own code.

use kerf_catalog::Catalog;
use kerf_core::{Document, Joint, Length, PartId, Value};
use kerf_io::Autosave;
use kerf_joints::{
    Case, Choice, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut,
    Refusal, Registry, Resolved, Says, Site, Step, Values, says,
};

use crate::session::Session;
use crate::test_folder::TestFolder;

/// The heading the made-up kind groups its sizes under.
pub const SIZES: &str = "Made-up sizes";

/// The choices of the made-up kind's one choice.
const FINISHES: &[Choice] = &[
    Choice {
        key: "rough",
        label: "Left rough",
    },
    Choice {
        key: "planed",
        label: "Planed smooth",
    },
];

/// One parameter of each of the five sorts, in two groups.
const PARAMS: &[Param] = &[
    Param {
        key: "gap",
        label: "Made-up gap",
        help: "A length the made-up joint keeps between its parts.",
        group: SIZES,
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: "pins",
        label: "Made-up pins",
        help: "How many pins the made-up joint has.",
        group: SIZES,
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: "glued",
        label: "Made-up glue",
        help: "Whether the made-up joint is glued.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: "finish",
        label: "Made-up finish",
        help: "How the made-up joint is finished.",
        group: "",
        kind: ParamKind::Choice(FINISHES),
        only_where_it_applies: false,
    },
    Param {
        key: "lean",
        label: "Made-up lean",
        help: "The slope the made-up joint leans at. It means nothing unless the joint is glued.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
];

/// What the made-up kind says about its pins when there are more than
/// four.
pub const TOO_MANY_PINS: &str = "More than four made-up pins is a warning.";

/// What the made-up kind says about its glue, which is advice and no
/// fault.
pub const GLUE_SETS_FAST: &str = "Made-up glue sets fast: have the clamps ready.";

/// A kind that fits any two parts that meet, cuts nothing, and declares
/// one parameter of each sort.
pub struct Anything;

impl JointKind for Anything {
    fn key(&self) -> &'static str {
        "made-up-anything"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Made-up anything"
    }

    fn about(&self) -> &'static str {
        "A made-up joint for the tests, which fits anything and cuts nothing."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, _site: &Site) -> Result<(), Says> {
        Ok(())
    }

    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let value = |key: &'static str, worked_out: Value, limits: Limits, applies: bool| {
            let set = joint.setting(key).cloned();
            Resolved {
                key,
                set: set.is_some(),
                value: set.unwrap_or(worked_out),
                limits,
                applies,
            }
        };
        let glued = matches!(joint.setting("glued"), Some(Value::Toggle(true)));
        Values(vec![
            value(
                "gap",
                Value::Length(Length::SIXTY_FOURTH_INCH),
                Limits::Length {
                    least: Length::ZERO,
                    most: Length::from_nm(Length::NM_PER_INCH),
                },
                true,
            ),
            value(
                "pins",
                Value::Count(2),
                Limits::Count { least: 1, most: 9 },
                true,
            ),
            value("glued", Value::Toggle(false), Limits::None, true),
            value(
                "finish",
                Value::Choice("rough".to_owned()),
                Limits::None,
                true,
            ),
            value(
                "lean",
                Value::Slope { rise: 1, run: 6 },
                Limits::None,
                glued,
            ),
        ])
    }

    fn check(&self, _site: &Site, values: &Values) -> Vec<Finding> {
        let mut findings = Vec::new();
        if values.count("pins").is_some_and(|pins| pins > 4) {
            findings.push(Finding {
                level: Level::Warning,
                says: says![TOO_MANY_PINS],
                about: "pins",
            });
        }
        if values.toggle("glued") == Some(true) {
            findings.push(Finding {
                level: Level::Note,
                says: says![GLUE_SETS_FAST],
                about: "glued",
            });
        }
        if values
            .length("gap")
            .is_some_and(|gap| gap > Length::from_nm(Length::NM_PER_INCH))
        {
            findings.push(Finding {
                level: Level::Wrong,
                says: says![
                    "The made-up gap is more than ",
                    Length::from_nm(Length::NM_PER_INCH),
                    "."
                ],
                about: "gap",
            });
        }
        findings
    }

    fn cut(&self, _site: &Site, _values: &Values) -> Result<JointResult, Says> {
        Ok(JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: kerf_core::Direction::plus(kerf_core::Axis::Z),
                travel: Length::ZERO,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        Vec::new()
    }

    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

/// What the made-up kind that never fits says.
pub const NEVER: &str = "A made-up never fits anything.";

/// A kind that fits nothing.
pub struct Never;

impl JointKind for Never {
    fn key(&self) -> &'static str {
        "made-up-never"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Made-up never"
    }

    fn about(&self) -> &'static str {
        "A made-up joint for the tests, which fits nothing."
    }

    fn params(&self) -> &'static [Param] {
        &[]
    }

    fn accepts(&self, _site: &Site) -> Result<(), Says> {
        Err(says![NEVER])
    }

    fn resolve(&self, _site: &Site, _joint: &Joint) -> Values {
        Values::default()
    }

    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }

    fn cut(&self, _site: &Site, _values: &Values) -> Result<JointResult, Says> {
        Err(says![NEVER])
    }

    fn cases(&self) -> Vec<Case> {
        Vec::new()
    }

    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

/// A registry of the two made-up kinds: the one that fits anything, then
/// the one that fits nothing.
#[must_use]
pub fn made_up_registry() -> Registry {
    Registry::of(vec![Box::new(Anything), Box::new(Never)])
}

/// The name of the made-up kind that brings pegs and a screw.
pub const PEGGED: &str = "Made-up pegged";
/// Its entry that fits wherever the kind does.
pub const FOUR_PEGS: &str = "Made-up four pegs";
/// What that entry is said to be.
pub const FOUR_PEGS_ABOUT: &str = "The made-up pegged joint with four pegs in a row.";
/// Its entry that never fits, because its gap is set past the most.
pub const WIDE_GAP: &str = "Made-up wide gap";

/// Three eighths of an inch: the side of a made-up peg.
const PEG: Length = Length::from_nm(9_525_000);
/// A quarter inch: how far a made-up peg stands proud of the face.
const PROUD: Length = Length::from_nm(6_350_000);

/// A kind that fits any two parts that meet, as [`Anything`] does with its
/// parameters, and brings with it a square peg for each of its pins,
/// through the thickness of the first part and standing a quarter inch
/// proud of both its faces, and one screw, which has no shape. It gives
/// two named entries: four pegs, which fits, and a gap of two inches,
/// which is past the most and so never fits.
pub struct Pegged;

impl Pegged {
    /// The peg at `place` of `pins` in a part of `size`, in its own frame:
    /// 3/8 inch square, centred across the width, an inch apart along the
    /// length about its middle, through the thickness and a quarter inch
    /// past each face.
    fn peg(size: kerf_core::PartSize, place: u32, pins: u32) -> Option<kerf_geom::Solid> {
        let inch = Length::NM_PER_INCH;
        let middle =
            size.length.nm() / 2 + i64::from(place) * inch - i64::from(pins - 1) * inch / 2;
        let half = PEG.nm() / 2;
        let back = -size.thickness.nm() / 2 - PROUD.nm();
        let front = size.thickness.nm() / 2 + PROUD.nm();
        let point = |x: i64, y: i64, z: i64| {
            kerf_core::Point3::new(Length::from_nm(x), Length::from_nm(y), Length::from_nm(z))
        };
        kerf_geom::Cuboid::new(
            point(-half, back, middle - half),
            point(half, front, middle + half),
        )
        .ok()
        .map(kerf_geom::Solid::Cuboid)
    }
}

impl JointKind for Pegged {
    fn key(&self) -> &'static str {
        "made-up-pegged"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        PEGGED
    }

    fn about(&self) -> &'static str {
        "A made-up joint for the tests, which brings pegs and a screw."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        Anything.accepts(site)
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        Anything.resolve(site, joint)
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        Anything.check(site, values)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let pins = values.count("pins").unwrap_or(2).max(1);
        let size = site.parts[0].size;
        let mut cuts = [PartCut::default(), PartCut::default()];
        let mut accessories = Vec::new();
        for place in 0..pins {
            let solid = Self::peg(size, place, pins).ok_or_else(|| says!["No room for a peg."])?;
            cuts[0].removes.push(kerf_joints::Piece {
                label: "peg hole",
                solid: solid.clone(),
            });
            accessories.push(kerf_joints::Accessory {
                label: "peg",
                source: kerf_joints::Source::Made,
                size: kerf_joints::Size::Flat {
                    width: PEG,
                    thickness: PEG,
                    length: Length::from_nm(size.thickness.nm() + 2 * PROUD.nm()),
                },
                trimmed: false,
                within: 0,
                solid: Some(solid),
                out: kerf_core::Direction::plus(kerf_core::Axis::Y),
                travel: Length::from_nm(size.thickness.nm() + 2 * PROUD.nm()),
                locks: false,
            });
        }
        accessories.push(kerf_joints::Accessory {
            label: "screw",
            source: kerf_joints::Source::Bought,
            size: kerf_joints::Size::Long {
                length: Length::from_nm(Length::NM_PER_INCH * 5 / 4),
            },
            trimmed: false,
            within: 1,
            solid: None,
            out: kerf_core::Direction::plus(kerf_core::Axis::Z),
            travel: Length::from_nm(Length::NM_PER_INCH * 5 / 4),
            locks: true,
        });
        Ok(JointResult {
            cuts,
            voids: Vec::new(),
            accessories,
            steps: vec![Step {
                moves: 0,
                along: kerf_core::Direction::plus(kerf_core::Axis::Z),
                travel: Length::ZERO,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        let as_pegged = |settings: Vec<kerf_core::Setting>| {
            let mut contents = unjoined_case("butt").contents().clone();
            let builtin = Registry::builtin();
            let butt = builtin.kind("butt").expect("Kerf has the butt joint");
            let found = &butt.cases()[0].document;
            let mut joint = found.joints()[0].clone();
            joint.kind = self.key().to_owned();
            joint.rules = self.rules();
            joint.settings = settings;
            contents.joints = vec![joint];
            Document::new(contents).expect("the butt's case with this joint is a project")
        };
        vec![
            Case {
                name: "defaults".to_owned(),
                document: as_pegged(Vec::new()),
            },
            Case {
                name: "four pegs".to_owned(),
                document: as_pegged(vec![kerf_core::Setting::new("pins", Value::Count(4))]),
            },
        ]
    }

    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }

    fn variants(&self) -> Vec<kerf_joints::Variant> {
        vec![
            kerf_joints::Variant {
                name: FOUR_PEGS,
                about: FOUR_PEGS_ABOUT,
                settings: vec![kerf_core::Setting::new("pins", Value::Count(4))],
                case: 1,
            },
            kerf_joints::Variant {
                name: WIDE_GAP,
                about: "The made-up pegged joint with its gap set past the most.",
                settings: vec![kerf_core::Setting::new(
                    "gap",
                    Value::Length(Length::from_nm(2 * Length::NM_PER_INCH)),
                )],
                case: 0,
            },
        ]
    }
}

/// A door frame standing up with a panel in it, nothing joined: part 1 is
/// the panel, 2 and 3 the left and right stiles, 4 and 5 the bottom and
/// top rails. Made-up sizes on the 1/64 in grid, as the kinds' own cases
/// are (`kerf_joints::made_up`):
///
/// - The stiles are 2 1/2 x 3/4 in and 30 in tall, standing from x = 0
///   and x = 12 1/2 in, y from 0 to 3/4 in.
/// - The rails are of the same stock, 10 in long, lying on edge along X
///   between the stiles, from z = 0 and from z = 27 1/2 in.
/// - The panel is 10 in wide and 25 in tall, of 1/4 in stock 12 in wide,
///   standing in the opening with its grain upright, from y = 1/4 in.
///
/// By hand, the places where two parts meet: the panel's two long edges on
/// the stiles' inner edges, its two ends on the rails' inner edges, and
/// each rail's two ends on the stiles' inner edges. Eight. The stiles do
/// not touch each other and nor do the rails.
#[must_use]
pub fn framed_panel() -> Document {
    use kerf_core::{Axis, Point3, Sizing};
    use kerf_joints::made_up::{STANDING, document, inches_64, lying, part, part_at, plus, put_at};
    let stile = kerf_joints::made_up::stock("stile", inches_64(160), inches_64(48));
    let board = kerf_joints::made_up::stock("panel", inches_64(768), inches_64(16));
    let at = |x, y, z| Point3::new(inches_64(x), inches_64(y), inches_64(z));
    let mut panel = part(
        1,
        "Panel",
        &board,
        inches_64(1600),
        STANDING,
        Point3::default(),
    );
    panel.width = Sizing::Own(inches_64(640));
    let on_edge = lying(plus(Axis::Z), plus(Axis::X)).expect("a facing");
    let parts = vec![
        put_at(panel, &board, at(160, 16, 160)),
        part_at(
            2,
            "Left stile",
            &stile,
            inches_64(1920),
            STANDING,
            at(0, 0, 0),
        ),
        part_at(
            3,
            "Right stile",
            &stile,
            inches_64(1920),
            STANDING,
            at(800, 0, 0),
        ),
        part_at(
            4,
            "Bottom rail",
            &stile,
            inches_64(640),
            on_edge,
            at(160, 0, 0),
        ),
        part_at(
            5,
            "Top rail",
            &stile,
            inches_64(640),
            on_edge,
            at(160, 0, 1760),
        ),
    ];
    document(vec![stile, board], parts, Vec::new()).expect("the frame is a project")
}

/// The panel of [`framed_panel`] with four members round it, each as long
/// as the side of the panel it lies along, so that a groove along each
/// runs out through both its ends: the stiles stand from z = 2 1/2 in, 25
/// in tall. The corners are left open, so no member meets another (a
/// stile's end and a rail's end touch along a line, which is not a
/// meeting). By hand: four places, the panel's two edges and two ends.
#[must_use]
pub fn panel_in_four_members() -> Document {
    let mut contents = framed_panel().contents().clone();
    let tall = kerf_joints::made_up::inches_64(1600);
    let up = kerf_joints::made_up::inches_64(160);
    for part in &mut contents.parts {
        if part.name.ends_with("stile") {
            part.length = tall;
            let z = part.placement.origin.z.checked_add(up).expect("in reach");
            part.placement.origin = part.placement.origin.with(kerf_core::Axis::Z, z);
        }
    }
    Document::new(contents).expect("the panel and its four members are a project")
}

/// The sample workbench's four legs and four aprons, with nothing else and
/// no joint: by hand, each apron's two ends meet two legs, eight places.
#[must_use]
pub fn legs_and_aprons() -> Document {
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/workbench.kerf");
    let bench = kerf_io::load(&sample).expect("the sample workbench opens");
    let mut contents = bench.contents().clone();
    contents.joints.clear();
    contents
        .parts
        .retain(|part| ["Leg", "Long apron", "Short apron"].contains(&part.name.as_str()));
    assert_eq!(contents.parts.len(), 8, "four legs and four aprons");
    Document::new(contents).expect("the legs and aprons are a project")
}

/// A registry of the made-up kinds that fits anything, that brings pegs,
/// and that fits nothing, in that order.
#[must_use]
pub fn pegged_registry() -> Registry {
    Registry::of(vec![Box::new(Anything), Box::new(Pegged), Box::new(Never)])
}

/// The first case of the built-in kind `key`, with its joint taken away:
/// two parts that meet as that joint wants, ready to be joined.
#[must_use]
pub fn unjoined_case(key: &str) -> Document {
    unjoined_case_where(key, |_| true)
}

/// The first case of the built-in kind `key` whose name `wanted` says yes
/// to, with its joint taken away.
#[must_use]
pub fn unjoined_case_where(key: &str, wanted: impl Fn(&str) -> bool) -> Document {
    let registry = Registry::builtin();
    let kind = registry
        .kind(key)
        .unwrap_or_else(|| panic!("Kerf has the joint {key}"));
    let case = kind
        .cases()
        .into_iter()
        .find(|case| wanted(&case.name))
        .expect("the kind has such a case");
    let mut contents = case.document.contents().clone();
    contents.joints.clear();
    Document::new(contents).expect("the case without its joint is a project")
}

/// A session on `document`, opened from a file in `folder` as the app opens
/// one, with these kinds of joint, and the two parts of the document.
pub fn session_on(
    folder: &TestFolder,
    document: &Document,
    registry: Registry,
) -> (Session, [PartId; 2]) {
    let path = folder.path().join("joinable.kerf");
    kerf_io::save(&path, document).expect("the project is saved");
    let catalog = Catalog::builtin().expect("the built-in catalogue loads");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let mut session =
        Session::with_registry(catalog, Some(copies), registry).expect("an empty project");
    session.open(&path).expect("the project opens");
    let parts: Vec<PartId> = session
        .document()
        .parts()
        .iter()
        .map(|part| part.id)
        .collect();
    (session, [parts[0], parts[1]])
}

/// The choices of the made-up kind whose words name its parts.
const GLUED_ON: &[Choice] = &[
    Choice {
        key: "first",
        label: "Spread on {first}",
    },
    Choice {
        key: "second",
        label: "Spread on {second}",
    },
];

/// Two settings whose label, help and choices hold both `{first}` and
/// `{second}` (`kerf_joints::naming`), and one whose words hold neither.
const NAMED_PARAMS: &[Param] = &[
    Param {
        key: "glue",
        label: "Glue on",
        help: "Which board takes the glue, {first} or {second}.",
        group: "",
        kind: ParamKind::Choice(GLUED_ON),
        only_where_it_applies: false,
    },
    Param {
        key: "gap",
        label: "{first} to {second}",
        help: "The gap left between {first} and {second}.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: "pins",
        label: "Made-up pins",
        help: "How many pins the made-up joint has.",
        group: "",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
];

/// The name of the made-up kind whose words name its parts.
pub const NAMED: &str = "Made-up named";

/// A kind that fits any two parts that meet and cuts nothing, as
/// [`Anything`] does, whose settings' words name the joint's parts.
pub struct Named;

impl JointKind for Named {
    fn key(&self) -> &'static str {
        "made-up-named"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        NAMED
    }

    fn about(&self) -> &'static str {
        "A made-up joint for the tests, whose words name its parts."
    }

    fn params(&self) -> &'static [Param] {
        NAMED_PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        Anything.accepts(site)
    }

    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let value = |key: &'static str, worked_out: Value, limits: Limits| {
            let set = joint.setting(key).cloned();
            Resolved {
                key,
                set: set.is_some(),
                value: set.unwrap_or(worked_out),
                limits,
                applies: true,
            }
        };
        Values(vec![
            value("glue", Value::Choice("first".to_owned()), Limits::None),
            value(
                "gap",
                Value::Length(Length::SIXTY_FOURTH_INCH),
                Limits::None,
            ),
            value("pins", Value::Count(2), Limits::None),
        ])
    }

    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        Anything.cut(site, values)
    }

    fn cases(&self) -> Vec<Case> {
        Vec::new()
    }

    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

/// A registry of the made-up kind whose words name its parts alone.
#[must_use]
pub fn named_registry() -> Registry {
    Registry::of(vec![Box::new(Named)])
}

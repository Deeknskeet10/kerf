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

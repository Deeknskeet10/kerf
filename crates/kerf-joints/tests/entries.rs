// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Named entries and accessories, whatever the kind
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`,
//! `docs/adr/0021-the-library-and-joining-several.md`): the chooser's
//! offers list each kind's entries in order and say whether each fits, a
//! joint made from an entry has exactly its settings, and a project's
//! accessories are those of the joints that fit, each with its part.
//!
//! A kind made up for these tests, "strap", fits only an end against a
//! side away from a corner, and is wrong when its width is set past 2 in.
//! It has two entries, one of which is always wrong, and brings two
//! accessories, one in each part.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Joint, Length, Meeting, PartId, Point3, Setting, Value};
use kerf_geom::Cuboid;
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{
    Accessory, Butt, Case, Finding, JointKind, JointResult, JointState, Level, Limits, Param,
    ParamKind, PartCut, Refusal, Registry, Resolved, Says, Site, Size, Source, Step, Values,
    Variant, derive, new_joint, new_joint_as, offers, says,
};

struct Strap;

const WIDTH: &str = "width";
const STRAP_PARAMS: &[Param] = &[Param {
    key: WIDTH,
    label: "Width",
    help: "How wide the strap is.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
}];

/// 1 in, the width worked out when none is set.
const INCH: Length = Length::from_nm(25_400_000);

fn width(inches_in_64ths: i64) -> Vec<Setting> {
    vec![Setting::new(
        WIDTH,
        Value::Length(inches_64(inches_in_64ths)),
    )]
}

/// A small box at the origin of a part's frame, `size` nm on a side,
/// for an accessory's solid.
fn little(size: i64) -> kerf_geom::Solid {
    Cuboid::new(Point3::from_nm(0, 0, 0), Point3::from_nm(size, size, size))
        .unwrap()
        .into()
}

impl JointKind for Strap {
    fn key(&self) -> &'static str {
        "strap"
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        "Strap"
    }
    fn about(&self) -> &'static str {
        "A strap across an end, for tests."
    }
    fn params(&self) -> &'static [Param] {
        STRAP_PARAMS
    }
    fn accepts(&self, site: &Site) -> Result<(), Says> {
        match site.meeting {
            Meeting::Butt { .. } => Ok(()),
            _ => Err(says![
                "A strap needs an end against a side, away from a corner."
            ]),
        }
    }
    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let set = match joint.setting(WIDTH) {
            Some(Value::Length(length)) => Some(*length),
            _ => None,
        };
        Values(vec![Resolved {
            key: WIDTH,
            value: Value::Length(set.unwrap_or(INCH)),
            set: set.is_some(),
            limits: Limits::None,
            applies: true,
        }])
    }
    fn check(&self, _site: &Site, values: &Values) -> Vec<Finding> {
        if values.length(WIDTH).unwrap() > inches_64(128) {
            vec![Finding {
                level: Level::Wrong,
                says: says!["The strap is wider than 2\"."],
                about: WIDTH,
            }]
        } else {
            Vec::new()
        }
    }
    fn cut(&self, _site: &Site, _values: &Values) -> Result<JointResult, Says> {
        let accessory = |label, within, size: i64| Accessory {
            label,
            source: Source::Bought,
            size: Size::Flat {
                width: Length::from_nm(size),
                thickness: Length::from_nm(size),
                length: Length::from_nm(size),
            },
            trimmed: false,
            within,
            solid: Some(little(size)),
            out: Face::Top.outward(),
            travel: Length::from_nm(size),
            locks: false,
        };
        Ok(JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: vec![accessory("buckle", 0, 7), accessory("rivet", 1, 3)],
            steps: vec![Step {
                moves: 0,
                along: Face::Top.outward(),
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
    fn variants(&self) -> Vec<Variant> {
        vec![
            Variant {
                name: "Narrow strap",
                about: "A strap 1 1/2\" wide.",
                settings: width(96),
                case: 0,
            },
            Variant {
                name: "Wide strap",
                about: "A strap 3\" wide, which is always too wide.",
                settings: width(192),
                case: 0,
            },
        ]
    }
}

fn registry() -> Registry {
    Registry::of(vec![Box::new(Butt), Box::new(Strap)])
}

/// The made-up rail and post with nothing joined: the rail on edge
/// against the post's right face, its upper edge `top` sixty-fourths up a
/// 30 in post.
fn loose(top: i64) -> Document {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let parts = rail_and_post(
        &rail,
        &post,
        inches_64(1280),
        inches_64(1920),
        inches_64(top),
        false,
    );
    made_up::document(vec![rail, post], parts, Vec::new()).unwrap()
}

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

/// Away from the post's ends the rail butts it. The strap fits, and its
/// entries are listed in the order the kind gives them: the narrow one
/// fits, and the wide one gives the words of the finding that makes it
/// wrong. The butt has no entries.
#[test]
fn offers_list_each_entry_in_order_and_say_whether_it_fits() {
    let document = loose(1600);
    let found = offers(&document, &registry(), RAIL, POST);
    assert!(matches!(found.meeting, Ok(Meeting::Butt { .. })));
    assert_eq!(found.kinds.len(), 2);
    assert!(found.kinds[0].entries.is_empty());
    let strap = &found.kinds[1];
    assert_eq!((strap.key, strap.name), ("strap", "Strap"));
    assert_eq!(strap.fits, Ok(()));
    let names: Vec<_> = strap.entries.iter().map(|entry| entry.name).collect();
    assert_eq!(names, ["Narrow strap", "Wide strap"]);
    assert_eq!(strap.entries[0].fits, Ok(()));
    assert_eq!(
        strap.entries[1]
            .fits
            .as_ref()
            .map_err(|why| why.show(&document)),
        Err("The strap is wider than 2\".".to_owned())
    );
}

/// With the rail level with the post's top the parts stand at a corner,
/// where the strap does not fit: every entry gives the kind's own reason,
/// though the narrow one's settings are in order.
#[test]
fn an_entry_fits_only_where_its_kind_fits() {
    let document = loose(1920);
    let found = offers(&document, &registry(), RAIL, POST);
    assert!(matches!(found.meeting, Ok(Meeting::Corner { .. })));
    let strap = &found.kinds[1];
    let reason = "A strap needs an end against a side, away from a corner.";
    assert_eq!(
        strap.fits.as_ref().map_err(|why| why.show(&document)),
        Err(reason.to_owned())
    );
    for entry in &strap.entries {
        assert_eq!(
            entry.fits.as_ref().map_err(|why| why.show(&document)),
            Err(reason.to_owned()),
            "{}",
            entry.name
        );
    }
}

/// Where the parts do not meet at all, every kind and every entry gives
/// that reason.
#[test]
fn an_entry_of_parts_that_do_not_meet_gives_their_reason() {
    let mut contents = loose(1600).contents().clone();
    contents.parts[0].placement.origin.x =
        Length::from_nm(contents.parts[0].placement.origin.x.nm() + inches_64(16).nm());
    let document = Document::new(contents).unwrap();
    let found = offers(&document, &registry(), RAIL, POST);
    let reason = found.meeting.clone().unwrap_err().show(&document);
    assert!(reason.contains("1/4\" apart"), "{reason}");
    for offer in &found.kinds {
        assert_eq!(
            offer.fits.as_ref().map_err(|why| why.show(&document)),
            Err(reason.clone())
        );
        for entry in &offer.entries {
            assert_eq!(
                entry.fits.as_ref().map_err(|why| why.show(&document)),
                Err(reason.clone())
            );
        }
    }
}

/// A joint made from an entry holds exactly that entry's settings, and
/// one made from the kind alone, or from an entry the kind does not have,
/// holds none. Each takes the next free number and the kind's key and
/// rules.
#[test]
fn a_joint_from_an_entry_has_exactly_its_settings() {
    let document = loose(1600);
    let meeting = kerf_joints::detect(&document, RAIL, POST).unwrap();
    let bare = new_joint(&document, &Strap, meeting);
    assert!(bare.settings.is_empty());
    assert_eq!((bare.kind.as_str(), bare.rules), ("strap", 1));
    assert_eq!(bare.meeting, meeting);
    for (place, settings) in [(0, width(96)), (1, width(192))] {
        let joint = new_joint_as(&document, &Strap, Some(place), meeting);
        assert_eq!(joint.settings, settings);
        assert_eq!(
            (joint.id, &joint.kind, joint.meeting),
            (bare.id, &bare.kind, meeting)
        );
    }
    assert!(
        new_joint_as(&document, &Strap, Some(2), meeting)
            .settings
            .is_empty()
    );
    assert!(
        new_joint_as(&document, &Strap, None, meeting)
            .settings
            .is_empty()
    );
    assert!(
        new_joint_as(&document, &Butt, Some(0), meeting)
            .settings
            .is_empty()
    );
}

/// Three rails against one post, each joined by a strap: the first and
/// the third as the narrow entry, the second as the wide one, which does
/// not fit. The project's accessories are the two of the first joint and
/// the two of the third, in the order of the joints' numbers and then as
/// each lists them, each with the part it sits in: the buckle in the rail,
/// the rivet in the post. The second joint gives none.
#[test]
fn a_projects_accessories_are_those_of_the_joints_that_fit() {
    let document = loose(1600);
    let mut contents = document.contents().clone();
    let rail = contents.parts[0].clone();
    for (id, down) in [(3, 320), (4, 640)] {
        let mut lower = rail.clone();
        lower.id = PartId::new(id);
        lower.name = format!("Rail {id}");
        lower.placement.origin.z =
            Length::from_nm(lower.placement.origin.z.nm() - inches_64(down).nm());
        contents.parts.push(lower);
    }
    let mut document = Document::new(contents).unwrap();
    for (rail, entry) in [(RAIL, 0), (PartId::new(3), 1), (PartId::new(4), 0)] {
        let meeting = kerf_joints::detect(&document, rail, POST).unwrap();
        let joint = new_joint_as(&document, &Strap, Some(entry), meeting);
        let mut contents = document.contents().clone();
        contents.joints.push(joint);
        document = Document::new(contents).unwrap();
    }
    let derived = derive(&document, &registry());
    let ids: Vec<_> = document.joints().iter().map(|joint| joint.id).collect();
    assert_eq!(derived.joints[&ids[0]].state, JointState::Fits);
    assert!(matches!(
        derived.joints[&ids[1]].state,
        JointState::DoesNotFit(_)
    ));
    assert_eq!(derived.joints[&ids[2]].state, JointState::Fits);

    let found: Vec<_> = derived
        .accessories(&document)
        .into_iter()
        .map(|fitted| (fitted.joint, fitted.part, fitted.accessory.label))
        .collect();
    assert_eq!(
        found,
        [
            (ids[0], RAIL, "buckle"),
            (ids[0], POST, "rivet"),
            (ids[2], PartId::new(4), "buckle"),
            (ids[2], POST, "rivet"),
        ]
    );
    // Each is the joint's own accessory, not a copy of another.
    let first = &derived.accessories(&document)[0];
    assert_eq!(
        first.accessory,
        &derived.joints[&ids[0]].result.as_ref().unwrap().accessories[0]
    );
}

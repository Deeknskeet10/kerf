// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The joint between two mirrored copies (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! A mirrored copy of a part is the same box, turned: its own Z is turned
//! over and it stands on the image of the original's top end, and its X
//! and Y are the images of the original's. Its top and bottom change
//! names, so a joint's stored meeting goes through `Meeting::mirrored`.
//! Its settings are the kind's to say, through
//! [`crate::JointKind::mirrored`]: every kind built in keeps every value
//! it measures across a part's section, or along a part's length from an
//! end the meeting names. A rail midway up a post measures a mortise and
//! tenon's set-back from the post's top, or from its bottom when set to
//! measure from the other edge; the copy's setting is turned over.
//!
//! A stand that is the same both ways round is told apart only by a name.
//! Where the original's parts stand at a corner at both ends of one of
//! them, and the joint stores a butt, the corner is at the top end
//! (`Site`'s rule); the copy stores a corner at the image of that end, so
//! that it is cut there and not at its own top. Stored as a corner, the
//! copy is worked out as the original is wherever else the parts are
//! later moved: a stored corner's end is taken only while it is level,
//! and otherwise the rule is the butt's.

use kerf_core::{Document, Joint, Meeting};

use crate::{Registry, Site};

/// The joint between the mirrored copies of `joint`'s two parts (ADR 0017),
/// `joint` being a joint of `document`: its meeting through
/// `Meeting::mirrored`, and its settings as its kind says they reflect. A
/// kind this registry does not know keeps its settings. Where the original
/// stores a butt and its parts stand at a corner at both ends of the part
/// it meets, the copy stores the corner the original stands at, mirrored.
/// The joint's number and its parts' numbers are left for the caller to
/// change.
#[must_use]
pub fn mirrored(registry: &Registry, document: &Document, joint: &Joint) -> Joint {
    let stands = match joint.meeting {
        Meeting::Butt { .. } => Site::of(document, &joint.meeting)
            .ok()
            .filter(Site::level_at_both_ends)
            .map_or(joint.meeting, |site| site.meeting),
        stored => stored,
    };
    let settings = registry
        .kind(&joint.kind)
        .map_or_else(|| joint.settings.clone(), |kind| kind.mirrored(joint));
    Joint {
        meeting: stands.mirrored(),
        settings,
        ..joint.clone()
    }
}

#[cfg(test)]
mod tests {
    use kerf_core::{Face, JointId, Length, Meeting, Member, PartId, Setting, Value};

    use super::*;

    fn joint(kind: &str) -> Joint {
        Joint {
            id: JointId::new(4),
            kind: kind.to_owned(),
            rules: 1,
            meeting: Meeting::Corner {
                meets: Member::new(PartId::new(1), Face::Bottom),
                receives: Member::new(PartId::new(2), Face::Right),
                end: Face::Top,
            },
            settings: vec![
                Setting::new("set-back", Value::Length(Length::ZERO)),
                Setting::new("through", Value::Toggle(true)),
            ],
        }
    }

    /// The meeting goes through `Meeting::mirrored`: the rail's bottom end
    /// becomes its top, the post's right side stays its right, and the
    /// corner's top end becomes its bottom. Every kind built in keeps its
    /// settings, in their order, and so does a kind the registry does not
    /// know; the mortise and tenon adds its other-edge setting, switched
    /// on, the image of the top it takes when nothing is set; and the
    /// kinds that lay a row along a part's grain add theirs, switched on,
    /// the image of the high end they take when nothing is set; the
    /// wedged half dovetail adds its wedge-below setting and the nuki that
    /// and its wedge-other-way, switched on, for the same reason.
    /// The joint's number, kind and rules are left as they were.
    #[test]
    fn a_mirrored_joint_carries_its_meeting_over_and_keeps_its_settings() {
        let registry = Registry::builtin();
        // The parts are not in the document: the stored meeting is all
        // there is to go by.
        let document = crate::made_up::document(Vec::new(), Vec::new(), Vec::new()).unwrap();
        for kind in registry
            .kinds()
            .map(|kind| kind.key())
            .chain(["no-such-kind"])
        {
            let original = joint(kind);
            let image = mirrored(&registry, &document, &original);
            assert_eq!(
                image.meeting,
                Meeting::Corner {
                    meets: Member::new(PartId::new(1), Face::Top),
                    receives: Member::new(PartId::new(2), Face::Right),
                    end: Face::Bottom,
                }
            );
            let mut kept = original.settings.clone();
            if kind == "mortise-and-tenon" {
                kept.push(Setting::new("from-other-edge", Value::Toggle(true)));
            }
            if ["dowel", "biscuit", "pocket-screw"].contains(&kind) {
                kept.push(Setting::new("row-from-other-end", Value::Toggle(true)));
            }
            if kind == "wedged-half-dovetail" {
                kept.push(Setting::new("wedge-below", Value::Toggle(true)));
            }
            if kind == "nuki" {
                kept.push(Setting::new("wedge-below", Value::Toggle(true)));
                kept.push(Setting::new("wedge-other-way", Value::Toggle(true)));
            }
            assert_eq!(image.settings, kept, "{kind}");
            assert_eq!(
                (image.id, &image.kind, image.rules),
                (original.id, &original.kind, original.rules)
            );
        }
    }

    /// The mortise and tenon's other-edge setting is turned over, both
    /// ways; a value that is not yes or no is left as it is, and so is
    /// every other setting.
    #[test]
    fn a_mirrored_mortise_and_tenon_measures_from_the_other_edge() {
        let registry = Registry::builtin();
        let document = crate::made_up::document(Vec::new(), Vec::new(), Vec::new()).unwrap();
        let with = |other_edge: Value| Joint {
            settings: vec![
                Setting::new("from-other-edge", other_edge),
                Setting::new("through", Value::Toggle(true)),
            ],
            ..joint("mortise-and-tenon")
        };
        let wrong = || Value::Choice("bottom".to_owned());
        for (was, is) in [
            (Value::Toggle(false), Value::Toggle(true)),
            (Value::Toggle(true), Value::Toggle(false)),
            (wrong(), wrong()),
        ] {
            assert_eq!(
                mirrored(&registry, &document, &with(was)).settings,
                with(is).settings
            );
        }
    }

    /// A post standing at the origin, 224/64 in long, and a rail on edge
    /// 224/64 in wide against its right face with its upper edge 224/64 in
    /// up (`made_up::rail_and_post`): the rail's edges are level with both
    /// ends of the post. Stored as a butt, it stands as a corner at the
    /// post's top, the first end tried. The copy stores a corner at the
    /// image of that end: the copy's bottom.
    #[test]
    fn a_butt_standing_at_both_ends_carries_its_corner_over_by_name() {
        use crate::made_up::{inches_64, rail_and_post, stock};
        let registry = Registry::builtin();
        let rail = stock("rail", inches_64(224), inches_64(96));
        let post = stock("post", inches_64(224), inches_64(224));
        let as_butt = |post_length: i64| {
            let parts = rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(post_length),
                inches_64(224),
                false,
            );
            let butt = Joint {
                meeting: Meeting::Butt {
                    meets: Member::new(PartId::new(1), Face::Bottom),
                    receives: Member::new(PartId::new(2), Face::Right),
                },
                ..joint("butt")
            };
            let document = crate::made_up::document(
                vec![rail.clone(), post.clone()],
                parts,
                vec![butt.clone()],
            )
            .unwrap();
            mirrored(&registry, &document, &butt).meeting
        };
        assert_eq!(
            as_butt(224),
            Meeting::Corner {
                meets: Member::new(PartId::new(1), Face::Top),
                receives: Member::new(PartId::new(2), Face::Right),
                end: Face::Bottom,
            }
        );
        // A post twice as long: the rail, 0 to 224/64 in up, is level with
        // its bottom only. That corner is told apart by where the parts
        // stand, so the copy stores the butt, mirrored.
        assert_eq!(
            as_butt(448),
            Meeting::Butt {
                meets: Member::new(PartId::new(1), Face::Top),
                receives: Member::new(PartId::new(2), Face::Right),
            }
        );
    }
}

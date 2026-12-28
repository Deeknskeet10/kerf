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
//! [`crate::JointKind::mirrored`]: every kind built in keeps every value,
//! because each measures them across a part's section, or along a part's
//! length from an end the meeting names.

use kerf_core::Joint;

use crate::Registry;

/// The joint between the mirrored copies of `joint`'s two parts (ADR 0017):
/// its meeting through `Meeting::mirrored`, and its settings as its kind
/// says they reflect. A kind this registry does not know keeps its settings.
/// The joint's number and its parts' numbers are left for the caller to change.
#[must_use]
pub fn mirrored(registry: &Registry, joint: &Joint) -> Joint {
    let settings = registry
        .kind(&joint.kind)
        .map_or_else(|| joint.settings.clone(), |kind| kind.mirrored(joint));
    Joint {
        meeting: joint.meeting.mirrored(),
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
    /// know. The joint's number, kind and rules are left as they were.
    #[test]
    fn a_mirrored_joint_carries_its_meeting_over_and_keeps_its_settings() {
        let registry = Registry::builtin();
        for kind in registry
            .kinds()
            .map(|kind| kind.key())
            .chain(["no-such-kind"])
        {
            let original = joint(kind);
            let image = mirrored(&registry, &original);
            assert_eq!(
                image.meeting,
                Meeting::Corner {
                    meets: Member::new(PartId::new(1), Face::Top),
                    receives: Member::new(PartId::new(2), Face::Right),
                    end: Face::Bottom,
                }
            );
            assert_eq!(image.settings, original.settings, "{kind}");
            assert_eq!(
                (image.id, &image.kind, image.rules),
                (original.id, &original.kind, original.rules)
            );
        }
    }
}

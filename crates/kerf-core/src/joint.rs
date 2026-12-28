// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A joint, as a document holds it: which kind, how its parts meet, and
//! what the user set.
//!
//! This crate does not know what a mortise is. A [`Joint`] is a plain
//! record: the key of its kind, the parts and faces it works on, and the
//! values the user gave. `kerf-joints` knows the kinds and works out what
//! each joint cuts, every time the project changes; nothing it works out
//! is kept here (`docs/adr/0012-joints-in-the-document.md`).
//!
//! A joint holds nothing together. Moving a part does not move the part it
//! is joined to. The joint is worked out again from where the parts then
//! stand, and when they no longer meet the way it says, it cuts nothing
//! and says why.

use std::fmt;

use crate::{Face, JointId, Length, PartId};

/// One of the ways two parts can meet (SPEC section 2, "Arrangement").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arrangement {
    /// An end or an edge of one part against a face of the other.
    Butt,
    /// A butt where the receiving part ends at the joint too.
    Corner,
    /// The parts pass through each other.
    Cross,
    /// End to end.
    Splice,
    /// Side by side along the grain.
    EdgeToEdge,
}

impl Arrangement {
    /// The five, in the order above.
    pub const ALL: [Self; 5] = [
        Self::Butt,
        Self::Corner,
        Self::Cross,
        Self::Splice,
        Self::EdgeToEdge,
    ];

    /// The name a file holds: `butt`, `corner`, `cross`, `splice` or
    /// `edge-to-edge`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Butt => "butt",
            Self::Corner => "corner",
            Self::Cross => "cross",
            Self::Splice => "splice",
            Self::EdgeToEdge => "edge-to-edge",
        }
    }

    /// The arrangement a file names by `word`, if it names one.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|arrangement| arrangement.word() == word)
    }
}

impl fmt::Display for Arrangement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.word())
    }
}

/// One part of a joint, and the face of it that the joint works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Member {
    /// The part.
    pub part: PartId,
    /// The face. What it means depends on how the parts meet: see
    /// [`Meeting`].
    pub face: Face,
}

impl Member {
    /// The face `face` of the part `part`.
    #[must_use]
    pub const fn new(part: PartId, face: Face) -> Self {
        Self { part, face }
    }
}

/// How the two parts of a joint meet.
///
/// It is found once, when the joint is made, and kept. A joint is checked
/// against it each time the project is worked out, and never has it found
/// again behind the user's back: a part nudged out of place gives a joint
/// that says so, not a joint of another sort.
///
/// It holds names and no sizes. Where the faces are comes from the parts,
/// each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meeting {
    /// An end or an edge of one part rests against a face of the other,
    /// away from that part's ends.
    Butt {
        /// The part that meets the other with an end or an edge, and which
        /// of its faces that is. A joint that adds wood adds it here, past
        /// this face.
        meets: Member,
        /// The part that is met, and the face of it that is met.
        receives: Member,
    },
    /// A butt at the end of the receiving part: that part ends at the
    /// joint as well, level with the outer side of the part that meets it.
    Corner {
        /// As for a butt.
        meets: Member,
        /// As for a butt.
        receives: Member,
        /// The end of the receiving part that is at the joint.
        end: Face,
    },
    /// The parts pass through each other, their grain square to each
    /// other.
    Cross {
        /// One part, and the face its share of the shared wood is cut
        /// from.
        one: Member,
        /// The other part, and the face its share is cut from. The two
        /// faces look in opposite directions.
        other: Member,
    },
    /// The parts stand end to end, their grain in one line.
    Splice {
        /// One part and its end at the joint. A joint that adds wood adds
        /// it here, past this end.
        one: Member,
        /// The other part and its end at the joint.
        other: Member,
    },
    /// The parts lie side by side, their grain the same way.
    EdgeToEdge {
        /// One part and its side at the joint.
        one: Member,
        /// The other part and its side at the joint.
        other: Member,
    },
}

impl Meeting {
    /// Which of the five ways this is.
    #[must_use]
    pub const fn arrangement(&self) -> Arrangement {
        match self {
            Self::Butt { .. } => Arrangement::Butt,
            Self::Corner { .. } => Arrangement::Corner,
            Self::Cross { .. } => Arrangement::Cross,
            Self::Splice { .. } => Arrangement::Splice,
            Self::EdgeToEdge { .. } => Arrangement::EdgeToEdge,
        }
    }

    /// The two parts with their faces, in the order the meeting names
    /// them: the part that meets and then the part that receives, or one
    /// and then the other. A joint's results name a part by its place in
    /// this list, 0 or 1.
    #[must_use]
    pub const fn members(&self) -> [Member; 2] {
        match *self {
            Self::Butt { meets, receives }
            | Self::Corner {
                meets, receives, ..
            } => [meets, receives],
            Self::Cross { one, other }
            | Self::Splice { one, other }
            | Self::EdgeToEdge { one, other } => [one, other],
        }
    }

    /// The two parts, in the order of [`Meeting::members`].
    #[must_use]
    pub const fn parts(&self) -> [PartId; 2] {
        let [first, second] = self.members();
        [first.part, second.part]
    }

    /// Whether `part` is one of the two.
    #[must_use]
    pub fn joins(&self, part: PartId) -> bool {
        self.parts().contains(&part)
    }

    /// How the mirrored copies of the same two parts meet: every face
    /// through [`Face::mirrored`] (`docs/adr/0017-a-mirrored-copy.md`). The
    /// parts keep their numbers and their order; a caller that copies them
    /// puts the copies' numbers in.
    #[must_use]
    pub fn mirrored(&self) -> Self {
        let image = |member: Member| Member::new(member.part, member.face.mirrored());
        match *self {
            Self::Butt { meets, receives } => Self::Butt {
                meets: image(meets),
                receives: image(receives),
            },
            Self::Corner {
                meets,
                receives,
                end,
            } => Self::Corner {
                meets: image(meets),
                receives: image(receives),
                end: end.mirrored(),
            },
            Self::Cross { one, other } => Self::Cross {
                one: image(one),
                other: image(other),
            },
            Self::Splice { one, other } => Self::Splice {
                one: image(one),
                other: image(other),
            },
            Self::EdgeToEdge { one, other } => Self::EdgeToEdge {
                one: image(one),
                other: image(other),
            },
        }
    }
}

/// A value the user gave to one parameter of a joint.
///
/// There are five kinds, and a kind of joint builds all its parameters
/// from them, so that a new joint needs no new field in a file and no new
/// widget in the app.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Value {
    /// A length, such as how long a tenon is. It may be nothing or less
    /// than nothing where the parameter is an offset.
    Length(Length),
    /// A whole number, such as how many fingers.
    Count(u32),
    /// Yes or no, such as whether a tenon goes right through.
    Toggle(bool),
    /// One of the choices the kind lists, by its key.
    Choice(String),
    /// A slope, as a rise over a run: 1 in 6 for a dovetail in softwood.
    Slope {
        /// The rise. More than nothing.
        rise: u32,
        /// The run. More than nothing.
        run: u32,
    },
}

/// One parameter of a joint that the user set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Setting {
    /// The parameter's key, as the kind of joint declares it.
    pub key: String,
    /// The value given.
    pub value: Value,
}

impl Setting {
    /// The parameter `key` set to `value`.
    #[must_use]
    pub fn new(key: impl Into<String>, value: Value) -> Self {
        Self {
            key: key.into(),
            value,
        }
    }
}

/// A joint of a document.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Joint {
    /// Its number. It never changes while the joint exists.
    pub id: JointId,
    /// The key of its kind, such as `mortise-and-tenon`. `kerf-joints`
    /// knows what the key means; a key it does not know gives a joint that
    /// is kept and cuts nothing.
    pub kind: String,
    /// The number of the kind's rules that the joint was made under. A
    /// kind that changes how it works a value out raises its number and
    /// keeps the old rule for joints that carry the old one.
    pub rules: u32,
    /// How its two parts meet.
    pub meeting: Meeting,
    /// The parameters the user set, each once. Every other parameter is
    /// worked out from the parts each time.
    pub settings: Vec<Setting>,
}

impl Joint {
    /// What the user set for the parameter `key`, if anything.
    #[must_use]
    pub fn setting(&self, key: &str) -> Option<&Value> {
        self.settings
            .iter()
            .find(|setting| setting.key == key)
            .map(|setting| &setting.value)
    }

    /// This joint with the parameter `key` set to `value`, or left to be
    /// worked out if `value` is `None`. The other settings keep their
    /// order, and a new one goes at the end.
    #[must_use]
    pub fn with_setting(mut self, key: &str, value: Option<Value>) -> Self {
        let place = self.settings.iter().position(|setting| setting.key == key);
        match (place, value) {
            (Some(at), Some(value)) => self.settings[at].value = value,
            (Some(at), None) => {
                self.settings.remove(at);
            }
            (None, Some(value)) => self.settings.push(Setting::new(key, value)),
            (None, None) => {}
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: PartId = PartId::new(1);
    const TWO: PartId = PartId::new(2);

    /// ADR 0017: the mirrored copies of the same two parts meet as the
    /// originals do, with each face named through `Face::mirrored`. The
    /// parts keep their numbers and their order; top and bottom change
    /// places and the four sides keep their names.
    #[test]
    fn a_mirrored_meeting_names_each_face_as_the_copy_has_it() {
        let cases = [
            // A rail's top end against a leg's right side: on the copies,
            // the rail's bottom end against the same side of the leg.
            (
                Meeting::Butt {
                    meets: Member::new(ONE, Face::Top),
                    receives: Member::new(TWO, Face::Right),
                },
                Meeting::Butt {
                    meets: Member::new(ONE, Face::Bottom),
                    receives: Member::new(TWO, Face::Right),
                },
            ),
            // A rail's left edge on a leg's front, at the leg's top: the
            // edge and the side keep their names, and the leg's end at the
            // corner is now its bottom.
            (
                Meeting::Corner {
                    meets: Member::new(ONE, Face::Left),
                    receives: Member::new(TWO, Face::Front),
                    end: Face::Top,
                },
                Meeting::Corner {
                    meets: Member::new(ONE, Face::Left),
                    receives: Member::new(TWO, Face::Front),
                    end: Face::Bottom,
                },
            ),
            // A corner at the bottom end, the rail meeting with its bottom
            // end: both ends become tops.
            (
                Meeting::Corner {
                    meets: Member::new(ONE, Face::Bottom),
                    receives: Member::new(TWO, Face::Left),
                    end: Face::Bottom,
                },
                Meeting::Corner {
                    meets: Member::new(ONE, Face::Top),
                    receives: Member::new(TWO, Face::Left),
                    end: Face::Top,
                },
            ),
            // Two shares of a crossing, cut from the right of one and the
            // back of the other: sides, so nothing changes name.
            (
                Meeting::Cross {
                    one: Member::new(ONE, Face::Right),
                    other: Member::new(TWO, Face::Back),
                },
                Meeting::Cross {
                    one: Member::new(ONE, Face::Right),
                    other: Member::new(TWO, Face::Back),
                },
            ),
            // Two ends, the top of one on the bottom of the other: on the
            // copies, the bottom of one on the top of the other.
            (
                Meeting::Splice {
                    one: Member::new(ONE, Face::Top),
                    other: Member::new(TWO, Face::Bottom),
                },
                Meeting::Splice {
                    one: Member::new(ONE, Face::Bottom),
                    other: Member::new(TWO, Face::Top),
                },
            ),
            // Edge to edge, the right edge of one on the left edge of the
            // other: sides, so nothing changes name.
            (
                Meeting::EdgeToEdge {
                    one: Member::new(ONE, Face::Right),
                    other: Member::new(TWO, Face::Left),
                },
                Meeting::EdgeToEdge {
                    one: Member::new(ONE, Face::Right),
                    other: Member::new(TWO, Face::Left),
                },
            ),
        ];
        let mut ways = Vec::new();
        for (meeting, image) in cases {
            assert_eq!(meeting.mirrored(), image, "{meeting:?}");
            assert_eq!(meeting.mirrored().mirrored(), meeting, "{meeting:?}");
            assert_eq!(meeting.mirrored().parts(), meeting.parts());
            ways.push(meeting.arrangement());
        }
        // Every one of the five ways is among the cases.
        for arrangement in Arrangement::ALL {
            assert!(ways.contains(&arrangement), "{arrangement}");
        }
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a joint tells the user, with its lengths and parts kept as values.
//!
//! A joint's reasons and warnings are read in the app and in
//! `kerf-cli validate`, in a project that may show inches or millimetres
//! and whose parts may be renamed at any time. So a message is not text
//! until it is shown: a [`Says`] holds its words, and between them the
//! lengths and the parts it speaks of. [`Says::show`] writes the lengths
//! in the project's units and each part by its present name.
//!
//! Messages are in the words of the shop: "The mortise leaves 1/8" of wood
//! behind it in Leg 1." A face is said by what it does, not by its name in
//! a file.

use kerf_core::units::show;
use kerf_core::{Document, Length, PartId};

/// One piece of a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Bit {
    /// Words, with the spaces around them.
    Words(String),
    /// A length, shown in the project's units.
    Length(Length),
    /// A part, shown by its name.
    Part(PartId),
}

impl From<&str> for Bit {
    fn from(words: &str) -> Self {
        Self::Words(words.to_owned())
    }
}

impl From<String> for Bit {
    fn from(words: String) -> Self {
        Self::Words(words)
    }
}

impl From<Length> for Bit {
    fn from(length: Length) -> Self {
        Self::Length(length)
    }
}

impl From<PartId> for Bit {
    fn from(part: PartId) -> Self {
        Self::Part(part)
    }
}

/// A message for the user. Build one with [`says!`](crate::says).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Says(Vec<Bit>);

impl Says {
    /// The message made of these pieces, in order.
    #[must_use]
    pub const fn of(bits: Vec<Bit>) -> Self {
        Self(bits)
    }

    /// The pieces, in order.
    #[must_use]
    pub fn bits(&self) -> &[Bit] {
        &self.0
    }

    /// The message as text for `document`: each length in the project's
    /// units, and each part by the name it has now. A part that is no
    /// longer in the project is said by its number.
    #[must_use]
    pub fn show(&self, document: &Document) -> String {
        let mut text = String::new();
        for bit in &self.0 {
            match bit {
                Bit::Words(words) => text.push_str(words),
                Bit::Length(length) => {
                    text.push_str(&show(*length, document.units()).to_string());
                }
                Bit::Part(part) => match document.part(*part) {
                    Some(part) => text.push_str(&part.name),
                    None => text.push_str(&part.to_string()),
                },
            }
        }
        text
    }
}

/// Builds a [`Says`] from words, lengths and parts, in order:
/// `says!["The mortise leaves ", left, " of wood behind it in ", leg, "."]`.
#[macro_export]
macro_rules! says {
    ($($bit:expr),+ $(,)?) => {
        $crate::Says::of(vec![$($crate::Bit::from($bit)),+])
    };
}

#[cfg(test)]
mod tests {
    use kerf_core::{Colour, Species, SpeciesId, SpeciesKind, Units};

    use super::*;

    fn project(units: Units) -> Document {
        let wood = Species {
            id: SpeciesId::new("pine"),
            name: "Pine".to_owned(),
            kind: SpeciesKind::Softwood,
            colour: Colour::new(200, 170, 120),
        };
        Document::empty(units, wood, "Layer 1").unwrap()
    }

    /// 1/8 in is 3,175,000 nm, which is 3.175 mm. The same message is
    /// shown in each project's own units, and a part that is not in the
    /// project is said by its number.
    #[test]
    fn a_message_is_shown_in_the_units_of_the_project() {
        let left = Length::from_nm(3_175_000);
        let said = says![
            "The mortise leaves ",
            left,
            " of wood in ",
            PartId::new(3),
            "."
        ];
        assert_eq!(said.bits().len(), 5);
        assert_eq!(
            said.show(&project(Units::FractionalInches)),
            "The mortise leaves 1/8\" of wood in part 3."
        );
        assert_eq!(
            said.show(&project(Units::Millimetres)),
            "The mortise leaves 3.175 mm of wood in part 3."
        );
        assert_eq!(
            says![String::from("No sizes here.")].show(&project(Units::Millimetres)),
            "No sizes here."
        );
        assert_eq!(Says::default().show(&project(Units::Millimetres)), "");
    }
}

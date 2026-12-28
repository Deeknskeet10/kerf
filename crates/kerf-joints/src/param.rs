// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A joint's parameters: what a kind declares, and what one joint has.
//!
//! A kind of joint declares its parameters as a list of [`Param`]s, and
//! the app builds the joint's panel from that list alone, so a new joint
//! needs no change to the app (`AGENTS.md`). There are five sorts of
//! parameter ([`ParamKind`]), one for each sort of
//! `kerf_core::Value`, and no others
//! (`docs/adr/0012-joints-in-the-document.md`).
//!
//! For one joint, each parameter has a value: the one the user set, or the
//! one the kind works out from the parts. [`Values`] is all of them, in
//! the order the kind declares them.

use kerf_core::{Length, Value};

/// One parameter a kind of joint has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    /// The key a file holds a set value under. It never changes once a
    /// released Kerf has written it.
    pub key: &'static str,
    /// What the panel calls it: "Tenon length".
    pub label: &'static str,
    /// A sentence of help, in the words of the shop.
    pub help: &'static str,
    /// The heading it is shown under, or nothing for none. Parameters with
    /// the same heading are listed together.
    pub group: &'static str,
    /// What sort of value it takes.
    pub kind: ParamKind,
    /// Whether the panel shows it only where it applies
    /// ([`Resolved::applies`]), for a parameter that means something only
    /// in a rare stand of the parts. Otherwise, as for most, it is always
    /// shown, and greyed out where it does not apply.
    pub only_where_it_applies: bool,
}

/// The sort of value a parameter takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// A length, typed and shown as any length in the app.
    Length,
    /// A whole number.
    Count,
    /// Yes or no.
    Toggle,
    /// One of these choices.
    Choice(&'static [Choice]),
    /// A slope: a rise over a run.
    Slope,
}

/// One of the choices of a [`ParamKind::Choice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// The key a file holds.
    pub key: &'static str,
    /// What the panel calls it.
    pub label: &'static str,
}

/// How far a value may go for one joint as its parts stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Limits {
    /// The value has no range, or its range is not known.
    #[default]
    None,
    /// A length from `least` to `most`, both included.
    Length {
        /// The least it may be.
        least: Length,
        /// The most it may be.
        most: Length,
    },
    /// A count from `least` to `most`, both included.
    Count {
        /// The least it may be.
        least: u32,
        /// The most it may be.
        most: u32,
    },
}

/// One parameter of one joint, as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The parameter's key.
    pub key: &'static str,
    /// Its value: what the user set, or what the kind works out.
    pub value: Value,
    /// Whether the user set it.
    pub set: bool,
    /// How far it may go.
    pub limits: Limits,
    /// Whether it means anything as the other values stand. How far a
    /// tenon stands proud means nothing for a tenon that stops inside. A
    /// parameter that does not apply is shown greyed out.
    pub applies: bool,
}

/// Every parameter of one joint, in the order its kind declares them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Values(pub Vec<Resolved>);

impl Values {
    /// The parameter `key`, if the kind has one.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Resolved> {
        self.0.iter().find(|resolved| resolved.key == key)
    }

    /// The length of the parameter `key`, if it is a length.
    #[must_use]
    pub fn length(&self, key: &str) -> Option<Length> {
        match self.get(key)?.value {
            Value::Length(length) => Some(length),
            _ => None,
        }
    }

    /// The count of the parameter `key`, if it is a count.
    #[must_use]
    pub fn count(&self, key: &str) -> Option<u32> {
        match self.get(key)?.value {
            Value::Count(count) => Some(count),
            _ => None,
        }
    }

    /// Whether the parameter `key` is switched on, if it is a yes or no.
    #[must_use]
    pub fn toggle(&self, key: &str) -> Option<bool> {
        match self.get(key)?.value {
            Value::Toggle(on) => Some(on),
            _ => None,
        }
    }

    /// The key of the choice made for the parameter `key`, if it is a
    /// choice.
    #[must_use]
    pub fn choice(&self, key: &str) -> Option<&str> {
        match &self.get(key)?.value {
            Value::Choice(choice) => Some(choice),
            _ => None,
        }
    }

    /// The rise and the run of the parameter `key`, if it is a slope.
    #[must_use]
    pub fn slope(&self, key: &str) -> Option<(u32, u32)> {
        match self.get(key)?.value {
            Value::Slope { rise, run } => Some((rise, run)),
            _ => None,
        }
    }
}

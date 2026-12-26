// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A document together with its history: undo and redo without limit.
//!
//! An [`Editor`] owns a [`Document`] and is the way the app changes it.
//! [`Editor::run`] applies a command and remembers how to undo it.
//! [`Editor::undo`] and [`Editor::redo`] walk back and forth through what
//! was done.
//!
//! Every state the document passes through has a [`StateId`]. Undoing a
//! step brings back the state's number along with the state, so two equal
//! numbers always mean an equal document. A cache of something worked out
//! from the document, such as the meshes on screen, is keyed by it, and
//! "changed since the last save" is a comparison of two numbers.

use crate::{Command, Document, ModelError};

/// The number of one state of the document in an [`Editor`]. Equal numbers
/// from one editor mean equal documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StateId(u64);

/// One step that can be undone or done again.
#[derive(Debug, Clone)]
struct Step {
    /// What the user did, for the Edit menu: "Move part".
    label: String,
    /// The command that takes this step.
    command: Command,
    /// The state the document is in once the step is taken.
    leads_to: StateId,
}

/// A document and its history.
#[derive(Debug, Clone)]
pub struct Editor {
    document: Document,
    state: StateId,
    /// The next number to give to a state never seen before.
    fresh: u64,
    /// The state that was last saved, if any.
    saved: Option<StateId>,
    /// Steps that undo what was done, the latest last.
    undo: Vec<Step>,
    /// Steps that do again what was undone, the next one last.
    redo: Vec<Step>,
}

impl Editor {
    /// An editor for `document`, with nothing to undo. The document counts
    /// as changed until [`Editor::mark_saved`] is called.
    #[must_use]
    pub const fn new(document: Document) -> Self {
        Self {
            document,
            state: StateId(0),
            fresh: 1,
            saved: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The document as it is now.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// The number of the document's present state.
    #[must_use]
    pub const fn state(&self) -> StateId {
        self.state
    }

    /// Makes a change, and remembers it under `label` so that it can be
    /// undone. Anything that had been undone can no longer be done again.
    ///
    /// Returns whether the document changed. A command that leaves it as it
    /// was, such as setting a length to the length it has, is not a step.
    ///
    /// # Errors
    ///
    /// The rule the command would break. Nothing has changed then.
    pub fn run(&mut self, label: impl Into<String>, command: Command) -> Result<bool, ModelError> {
        let before = self.document.clone();
        let inverse = self.document.apply(command)?;
        if self.document == before {
            return Ok(false);
        }
        self.undo.push(Step {
            label: label.into(),
            command: inverse,
            leads_to: self.state,
        });
        self.redo.clear();
        self.state = StateId(self.fresh);
        self.fresh += 1;
        Ok(true)
    }

    /// Undoes the latest step. Returns its label, or `None` if there was
    /// nothing to undo.
    ///
    /// # Errors
    ///
    /// None in practice: a step's undo was made by the document itself and
    /// fits the state it is applied to. If one were refused, the document
    /// and the history are left as they were.
    pub fn undo(&mut self) -> Result<Option<String>, ModelError> {
        Self::step(
            &mut self.document,
            &mut self.state,
            &mut self.undo,
            &mut self.redo,
        )
    }

    /// Does again the step that was last undone. Returns its label, or
    /// `None` if there was nothing to do again.
    ///
    /// # Errors
    ///
    /// As for [`Editor::undo`].
    pub fn redo(&mut self) -> Result<Option<String>, ModelError> {
        Self::step(
            &mut self.document,
            &mut self.state,
            &mut self.redo,
            &mut self.undo,
        )
    }

    /// Takes the last step of `from`, and puts the step that reverses it on
    /// `onto`.
    fn step(
        document: &mut Document,
        state: &mut StateId,
        from: &mut Vec<Step>,
        onto: &mut Vec<Step>,
    ) -> Result<Option<String>, ModelError> {
        let Some(step) = from.pop() else {
            return Ok(None);
        };
        match document.apply(step.command.clone()) {
            Ok(reverse) => {
                onto.push(Step {
                    label: step.label.clone(),
                    command: reverse,
                    leads_to: *state,
                });
                *state = step.leads_to;
                Ok(Some(step.label))
            }
            Err(error) => {
                from.push(step);
                Err(error)
            }
        }
    }

    /// The label of the step [`Editor::undo`] would undo.
    #[must_use]
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|step| step.label.as_str())
    }

    /// The label of the step [`Editor::redo`] would do again.
    #[must_use]
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|step| step.label.as_str())
    }

    /// Notes that the document as it is now is what is on disk.
    pub const fn mark_saved(&mut self) {
        self.saved = Some(self.state);
    }

    /// Whether the document differs from what was last saved. Undoing back
    /// to the saved state makes it unchanged again.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.saved != Some(self.state)
    }
}

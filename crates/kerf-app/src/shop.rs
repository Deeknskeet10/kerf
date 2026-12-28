// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the middle of the window shows, and the lists the shop is given.
//!
//! The middle of the window shows one [`Page`]: the model, the cut list,
//! the shopping list or the cutting layout. Which parts the lists cover is
//! a [`Cover`]. Both are settings of the window: they are not saved with
//! the project and not undone.
//!
//! The lists are `kerf_io::shop`'s, worked out from the session's document
//! and from what the session has already worked out of it. They are worked
//! out again only when the project or the parts they cover change, not on
//! every frame, and they are kept beside the state they were worked out
//! for. They are exact and quick, with no kernel, so they are worked out
//! on the UI thread.
//!
//! Nothing here knows a rule of woodworking: what a list holds is the
//! `kerf_io::shop` module's, and every word of it comes from its `words`.

use std::collections::BTreeSet;
use std::path::Path;

use kerf_core::{LayerId, PartId};
use kerf_io::shop::table::{self, Layout, Table};
use kerf_io::shop::{self, CutList, Plan, Scope, ShoppingList, words};

use crate::session::{Revision, Session, UNTITLED};

/// What the middle of the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// The 3D view.
    #[default]
    Model,
    /// Every piece to cut.
    CutList,
    /// What to buy.
    ShoppingList,
    /// Which part comes out of which board.
    Layout,
}

impl Page {
    /// Every page, in the order the tabs show them.
    pub const ALL: [Self; 4] = [Self::Model, Self::CutList, Self::ShoppingList, Self::Layout];

    /// The page's name on its tab and in the View menu.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Model => "Model",
            Self::CutList => words::CUT_LIST,
            Self::ShoppingList => words::SHOPPING_LIST,
            Self::Layout => words::CUTTING_LAYOUT,
        }
    }
}

/// Which parts the lists cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cover {
    /// Every part, whatever its layer shows.
    #[default]
    Project,
    /// The parts in the layers that are ticked.
    Layers,
    /// The parts selected now.
    Selection,
}

impl Cover {
    /// Every choice, in the order the control shows them.
    pub const ALL: [Self; 3] = [Self::Project, Self::Layers, Self::Selection];

    /// The choice's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Project => "Whole project",
            Self::Layers => "Layers",
            Self::Selection => "Selection",
        }
    }
}

/// A file the window exports: a list for a spreadsheet, the three lists
/// for printing, or the model for another program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// The cut list, as CSV.
    CutList,
    /// The shopping list, as CSV.
    ShoppingList,
    /// The three lists, as PDF.
    Lists,
    /// The model, as 3MF.
    ThreeMf,
    /// The model, as binary STL.
    Stl,
}

impl Saved {
    /// Every export, in the order the File menu lists them.
    pub const ALL: [Self; 5] = [
        Self::CutList,
        Self::ShoppingList,
        Self::Lists,
        Self::ThreeMf,
        Self::Stl,
    ];

    /// What is saved, in a sentence: `the cut list`.
    #[must_use]
    pub const fn said(self) -> &'static str {
        match self {
            Self::CutList => "the cut list",
            Self::ShoppingList => "the shopping list",
            Self::Lists => "the lists",
            Self::ThreeMf | Self::Stl => "the model",
        }
    }

    /// What the file's name ends with.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::CutList | Self::ShoppingList => CSV,
            Self::Lists => PDF,
            Self::ThreeMf => THREE_MF,
            Self::Stl => STL,
        }
    }

    /// What comes after the project's name in the file's: `-cut-list`.
    const fn tail(self) -> &'static str {
        match self {
            Self::CutList => "-cut-list",
            Self::ShoppingList => "-shopping-list",
            Self::Lists => "-lists",
            Self::ThreeMf | Self::Stl => "",
        }
    }

    /// The kind of file, as the File menu and the dialog name it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::CutList | Self::ShoppingList => "CSV",
            Self::Lists => "PDF",
            Self::ThreeMf => "3MF",
            Self::Stl => "STL",
        }
    }

    /// Whether it is worked out and written on the worker, out of the
    /// window's way, rather than at once.
    #[must_use]
    pub const fn on_the_worker(self) -> bool {
        matches!(self, Self::Lists | Self::ThreeMf | Self::Stl)
    }

    /// The heading of the file dialog that asks where to save it.
    #[must_use]
    pub const fn heading(self) -> &'static str {
        match self {
            Self::CutList => "Save the cut list as CSV",
            Self::ShoppingList => "Save the shopping list as CSV",
            Self::Lists => "Save the lists as PDF",
            Self::ThreeMf => "Save the model as 3MF",
            Self::Stl => "Save the model as STL",
        }
    }

    /// The name the file dialog starts with: the project's name, without
    /// its `.kerf`, then what is saved, as `bench-cut-list.csv`,
    /// `bench-lists.pdf` or `bench.3mf`.
    #[must_use]
    pub fn file_name(self, project: &str) -> String {
        format!("{}{}.{}", stem(project), self.tail(), self.extension())
    }
}

/// A project's name without its `.kerf`, as the files exported from it
/// and the title of its lists begin: `Untitled` for none.
#[must_use]
pub fn stem(project: &str) -> String {
    Path::new(project).file_stem().map_or_else(
        || UNTITLED.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// What a list saved for a spreadsheet ends with.
pub const CSV: &str = "csv";
/// What the lists saved for printing end with.
pub const PDF: &str = "pdf";
/// What a model saved as 3MF ends with.
pub const THREE_MF: &str = "3mf";
/// What a model saved as STL ends with.
pub const STL: &str = "stl";

/// The lists for one state of the project and one set of parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lists {
    /// The state of the project they were worked out for.
    revision: Revision,
    /// The parts they cover.
    scope: Scope,
    /// The cut list.
    pub cut: CutList,
    /// What the parts are cut from.
    pub plan: Plan,
    /// What to buy.
    pub shopping: ShoppingList,
    /// The cut list as the PDF and the command line set it out.
    pub cut_table: Table,
    /// The shopping list as the PDF and the command line set it out.
    pub shopping_table: Table,
    /// The cutting layout as the PDF and the command line set it out.
    pub layout: Layout,
}

impl Lists {
    /// Whether they cover no part at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cut.lines.is_empty()
    }

    /// The parts they cover.
    #[must_use]
    pub const fn scope(&self) -> &Scope {
        &self.scope
    }
}

/// The window's pages and the lists on them.
#[derive(Debug, Default)]
pub struct Shop {
    /// What the middle of the window shows.
    pub page: Page,
    /// Which parts the lists cover.
    pub cover: Cover,
    /// The layers whose tick for [`Cover::Layers`] has been taken off.
    /// Every other layer is ticked, a layer added later too: a list errs
    /// towards holding wood rather than leaving it out without a word.
    unticked: BTreeSet<LayerId>,
    lists: Option<Lists>,
    /// How many times the lists have been worked out, for a test to see
    /// that it is not on every frame.
    workings: u64,
}

impl Shop {
    /// Chooses which parts the lists cover.
    pub const fn choose_cover(&mut self, cover: Cover) {
        self.cover = cover;
    }

    /// Ticks a layer for the lists, or takes the tick off.
    pub fn tick(&mut self, layer: LayerId, ticked: bool) {
        if ticked {
            self.unticked.remove(&layer);
        } else {
            self.unticked.insert(layer);
        }
    }

    /// Whether a layer is ticked for the lists.
    #[must_use]
    pub fn is_ticked(&self, layer: LayerId) -> bool {
        !self.unticked.contains(&layer)
    }

    /// Another project is open: its layers are not this one's.
    pub fn another_project(&mut self) {
        self.unticked.clear();
        self.lists = None;
        if self.cover == Cover::Layers {
            self.cover = Cover::Project;
        }
    }

    /// The parts the lists cover now, in the document's order.
    #[must_use]
    pub fn scope(&self, session: &Session) -> Scope {
        match self.cover {
            Cover::Project => Scope::Project,
            Cover::Layers => Scope::Layers(
                session
                    .document()
                    .layers()
                    .iter()
                    .map(|layer| layer.id)
                    .filter(|layer| self.is_ticked(*layer))
                    .collect(),
            ),
            Cover::Selection => {
                Scope::Parts(session.selection().iter().copied().collect::<Vec<PartId>>())
            }
        }
    }

    /// The lists for the project as it is and the parts covered now,
    /// worked out again only if either has changed since they last were.
    pub fn lists(&mut self, session: &Session) -> &Lists {
        let revision = session.revision();
        let scope = self.scope(session);
        let fresh = self
            .lists
            .as_ref()
            .is_some_and(|lists| lists.revision == revision && lists.scope == scope);
        if !fresh {
            self.workings += 1;
            self.lists = None;
        }
        self.lists
            .get_or_insert_with(|| work_out(session, revision, scope))
    }

    /// How many times the lists have been worked out.
    #[cfg(test)]
    #[must_use]
    pub const fn workings(&self) -> u64 {
        self.workings
    }
}

/// The lists of the parts in `scope`, from what the session has already
/// worked out of the project.
fn work_out(session: &Session, revision: Revision, scope: Scope) -> Lists {
    let document = session.document();
    let derived = session.derived();
    let cut = shop::cut_list(document, derived, &scope);
    let plan = shop::plan(document, derived, &scope);
    let shopping = shop::shopping_list(document, &plan);
    let cut_table = table::cut_list(document, &cut);
    let shopping_table = table::shopping_list(document, &plan, &shopping);
    let layout = table::layout(document, &plan, &shopping);
    Lists {
        revision,
        scope,
        cut,
        plan,
        shopping,
        cut_table,
        shopping_table,
        layout,
    }
}

/// The bytes of a list saved for a spreadsheet, as `kerf_io` writes them,
/// or `None` for what is not a list for a spreadsheet.
#[must_use]
pub fn csv(session: &Session, lists: &Lists, list: Saved) -> Option<String> {
    let document = session.document();
    match list {
        Saved::CutList => Some(shop::csv::cut_list_csv(document, &lists.cut)),
        Saved::ShoppingList => Some(shop::csv::shopping_list_csv(document, &lists.shopping)),
        Saved::Lists | Saved::ThreeMf | Saved::Stl => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_named_after_its_project() {
        assert_eq!(
            Saved::CutList.file_name("reference-bench.kerf"),
            "reference-bench-cut-list.csv"
        );
        assert_eq!(
            Saved::ShoppingList.file_name("bench v1.2.kerf"),
            "bench v1.2-shopping-list.csv"
        );
        assert_eq!(Saved::CutList.file_name(UNTITLED), "Untitled-cut-list.csv");
        assert_eq!(Saved::CutList.file_name(""), "Untitled-cut-list.csv");
        assert_eq!(
            Saved::Lists.file_name("reference-bench.kerf"),
            "reference-bench-lists.pdf"
        );
        assert_eq!(Saved::ThreeMf.file_name("bench.kerf"), "bench.3mf");
        assert_eq!(Saved::Stl.file_name("bench.kerf"), "bench.stl");
    }
}

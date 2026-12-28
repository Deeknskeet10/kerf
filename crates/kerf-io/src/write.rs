// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writing a document as the text of a project file.
//!
//! The lines are written here one by one, not handed to a serialiser. The
//! file is read by people and kept in git, so the order of its keys, the
//! blank lines and the way a list is laid out are part of the format
//! (`docs/adr/0010-the-project-file.md`), and they must not move when a
//! library is updated. The reader in `read.rs` and the tests hold this
//! writer to TOML: everything written here is read back by the TOML reader.

use kerf_core::{
    Dimension, Document, Joint, Layer, Length, Meeting, Part, Sizing, Species, Stock, Turn, Value,
};

use crate::FORMAT;
use crate::spelling::{
    axis, category, colour_text, degrees_text, direction_word, grain, key, list, quoted,
    species_kind, units, visibility,
};

/// The text of a project file that holds `document`.
///
/// The same document always gives the same bytes: lists are in the
/// document's order, keys in a fixed order, and a key is left out only where
/// the document has nothing to say (a part that takes its stock's size has
/// no `width`, a stock with no rough thickness has no `rough_thickness`, a
/// part in no group has no `group`, a part that stands square has no `turns`, a joint whose parts do not meet
/// at a corner has no `end`, and a joint with nothing set has no
/// `[joint.set]`). Lengths are written in their exact form, which
/// does not depend on the project's units, so changing the units changes
/// one line.
#[must_use]
pub fn to_text(document: &Document) -> String {
    let held = document.contents();
    let mut file = Lines::default();
    file.key("kerf", &FORMAT.to_string());
    file.key("units", &quoted(units::word(held.units)));
    file.key("default_species", &quoted(held.default_species.as_str()));
    file.key("saw_kerf", &length(held.saw.kerf));
    file.key(
        "allow_saw_kerf",
        if held.saw.allow_kerf { "true" } else { "false" },
    );
    for one in &held.species {
        species(&mut file, one);
    }
    for one in &held.stock {
        stock(&mut file, one);
    }
    for one in &held.layers {
        layer(&mut file, one);
    }
    for one in &held.parts {
        part(&mut file, one);
    }
    for one in &held.joints {
        joint(&mut file, one);
    }
    file.text
}

/// The text of a file, built a line at a time.
#[derive(Default)]
struct Lines {
    text: String,
}

impl Lines {
    /// One `key = value` line. The value is already spelt as TOML.
    fn key(&mut self, key: &str, value: &str) {
        self.text.push_str(key);
        self.text.push_str(" = ");
        self.text.push_str(value);
        self.text.push('\n');
    }

    /// The heading of one more table in the list `name`, after a blank line.
    fn table(&mut self, name: &str) {
        self.text.push_str("\n[[");
        self.text.push_str(name);
        self.text.push_str("]]\n");
    }

    /// The heading of the table `name` inside the table before it, after a
    /// blank line: `joint.set` is the table `set` of the `[[joint]]` just
    /// written.
    fn table_inside(&mut self, name: &str) {
        self.text.push_str("\n[");
        self.text.push_str(name);
        self.text.push_str("]\n");
    }
}

/// A length in its exact form, in double quotes.
fn length(length: Length) -> String {
    quoted(&length.to_string())
}

fn species(file: &mut Lines, species: &Species) {
    file.table("species");
    file.key("key", &quoted(species.id.as_str()));
    file.key("name", &quoted(&species.name));
    file.key("kind", &quoted(species_kind::word(species.kind)));
    file.key("colour", &quoted(&colour_text(species.colour)));
}

fn stock(file: &mut Lines, stock: &Stock) {
    file.table("stock");
    file.key("key", &quoted(stock.id.as_str()));
    file.key("name", &quoted(&stock.name));
    file.key("category", &quoted(category::word(stock.category)));
    file.key("width", &side(stock.width));
    file.key("thickness", &side(stock.thickness));
    if let Some(rough) = stock.rough_thickness {
        file.key("rough_thickness", &length(rough));
    }
    file.key("suggested_length", &length(stock.suggested_length));
    file.key("lengths", &list(stock.lengths.iter().copied().map(length)));
    file.key("grain", &quoted(grain::word(stock.grain)));
    file.key(
        "species",
        &list(stock.species.iter().map(|species| quoted(species.as_str()))),
    );
    file.key("source", &quoted(&stock.source));
}

/// One side of a stock's section: a length where the stock settles the
/// size, a small table with its two ends where the stock comes within a
/// range, and a small table with `suggested` where the stock leaves the
/// size to the part.
fn side(dimension: Dimension) -> String {
    match dimension {
        Dimension::Fixed(size) => length(size),
        Dimension::Range { least, most } => {
            format!("{{ least = {}, most = {} }}", length(least), length(most))
        }
        Dimension::Free {
            suggested,
            most: None,
        } => format!("{{ suggested = {} }}", length(suggested)),
        Dimension::Free {
            suggested,
            most: Some(most),
        } => format!(
            "{{ suggested = {}, most = {} }}",
            length(suggested),
            length(most)
        ),
    }
}

fn layer(file: &mut Lines, layer: &Layer) {
    file.table("layer");
    file.key("id", &layer.id.get().to_string());
    file.key("name", &quoted(&layer.name));
    file.key("visibility", &quoted(visibility::word(layer.visibility)));
    file.key("locked", if layer.locked { "true" } else { "false" });
}

fn part(file: &mut Lines, part: &Part) {
    file.table("part");
    file.key("id", &part.id.get().to_string());
    file.key("name", &quoted(&part.name));
    file.key("stock", &quoted(part.stock.as_str()));
    file.key("species", &quoted(part.species.as_str()));
    file.key("layer", &part.layer.get().to_string());
    // A part in no group has no `group`, so a file of a project with no
    // groups is a file of format 3 under another number.
    if let Some(group) = part.group {
        file.key("group", &group.get().to_string());
    }
    file.key("length", &length(part.length));
    // A side the part takes from its stock is not written: the stock's own
    // entry holds that size, and it must be written once.
    if let Sizing::Own(width) = part.width {
        file.key("width", &length(width));
    }
    if let Sizing::Own(thickness) = part.thickness {
        file.key("thickness", &length(thickness));
    }
    let origin = part.placement.origin;
    file.key("at", &list([origin.x, origin.y, origin.z].map(length)));
    // The world directions of the part's own X and Y. Its Z follows from
    // them by the right-hand rule, so it is not written.
    let square = part.placement.orientation.square();
    file.key(
        "facing",
        &list(
            [kerf_core::Axis::X, kerf_core::Axis::Y]
                .map(|own| quoted(direction_word(square.direction_of(own)))),
        ),
    );
    let turns = part.placement.orientation.turns();
    if !turns.is_empty() {
        file.key("turns", &list(turns.iter().map(turn)));
    }
}

/// One free turn about a world axis, as a small table.
fn turn(turn: &Turn) -> String {
    format!(
        "{{ about = {}, degrees = {} }}",
        quoted(axis::word(turn.axis)),
        quoted(&degrees_text(turn.angle))
    )
}

/// One joint: its own table, and after it a table of what the user set, if
/// anything (`docs/adr/0012-joints-in-the-document.md`).
fn joint(file: &mut Lines, joint: &Joint) {
    file.table("joint");
    file.key("id", &joint.id.get().to_string());
    file.key("kind", &quoted(&joint.kind));
    file.key("rules", &joint.rules.to_string());
    file.key("meeting", &quoted(joint.meeting.arrangement().word()));
    // The two members in the order the meeting names them: the part that
    // meets and then the part that receives, or one and then the other.
    // The reader puts them back by the same order.
    let members = joint.meeting.members();
    file.key(
        "parts",
        &list(members.map(|member| member.part.get().to_string())),
    );
    file.key(
        "faces",
        &list(members.map(|member| quoted(member.face.word()))),
    );
    // Only a corner names an end. `Meeting::members` does not give it, so
    // it is taken from the meeting itself. There is no catch-all arm: a
    // way of meeting added to `kerf-core` does not compile until it is
    // decided here what the file holds for it.
    match joint.meeting {
        Meeting::Corner { end, .. } => file.key("end", &quoted(end.word())),
        Meeting::Butt { .. }
        | Meeting::Cross { .. }
        | Meeting::Splice { .. }
        | Meeting::EdgeToEdge { .. } => {}
    }
    if joint.settings.is_empty() {
        return;
    }
    file.table_inside("joint.set");
    for setting in &joint.settings {
        file.key(&key(&setting.key), &value(&setting.value));
    }
}

/// What the user set a parameter of a joint to. Each of the five kinds of
/// value has a form of its own, so the reader can tell them apart without
/// knowing the kind of joint: text for a length, a whole number for a
/// count, `true` or `false` for a toggle, and a small table for a choice
/// and for a slope.
fn value(value: &Value) -> String {
    match value {
        Value::Length(set) => length(*set),
        Value::Count(count) => count.to_string(),
        Value::Toggle(on) => on.to_string(),
        Value::Choice(choice) => format!("{{ choice = {} }}", quoted(choice)),
        Value::Slope { rise, run } => format!("{{ rise = {rise}, run = {run} }}"),
    }
}

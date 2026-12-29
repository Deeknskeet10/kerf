// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The chooser of joints, in a box over the window: for two parts, or for
//! every place where several selected parts meet.
//!
//! It is built from `kerf_joints::offers` and nothing else. For two parts:
//! how they meet, in one sentence of shop words, and every kind in the
//! registry's order with its name, what it is for and its picture, each
//! followed by its named entries (`JointKind::variants`), each with its own
//! name, words and picture (`docs/adr/0021-the-library-and-joining-several.md`).
//! A kind or an entry that does not fit is listed greyed out, with its
//! reason in words. If the parts do not meet, the reason is all there is,
//! and nothing can be chosen. No kind is named here: a kind added to the
//! registry, and every entry it gives, is in the chooser with no change to
//! this file.
//!
//! The kinds are in two lists. The first holds every kind of which the kind
//! itself or any of its entries fits, with all its entries, the ones that
//! do not fit greyed with their reasons, so that a kind and its entries are
//! always found together. The second holds the rest, folded under one line
//! that says how many joints, kinds and entries, do not fit ("12 joints do
//! not fit here"). The fold is open from the start only when nothing fits,
//! and stays as the user leaves it for as long as the chooser is open.
//!
//! For several parts the list is the same, and each kind and entry says
//! at how many of the places where two of the parts meet with no joint yet
//! it fits ("Fits 4 of 8 meetings"). One that fits none says why, in the
//! words most of those places give. Where each fits is worked out on a
//! thread of its own (`crate::places`), and the counts with it: the
//! chooser opens at once, says it is working, and lists nothing to choose
//! until the answer is in.
//!
//! Each button joins with its kind or entry at once, as one step. Tab goes
//! from one to the next, and Enter or the space bar presses one; the fold's
//! line is reached by Tab too, and Enter or the space bar opens or closes
//! it. Escape, a click outside the box, or Cancel closes it with nothing
//! done.

use std::collections::HashMap;

use eframe::egui;
use kerf_core::{Axis, Document, Face, Meeting, PartId, PartSize};
use kerf_joints::{JointKind, Offers};

use crate::fields::problem_text;
use crate::joint_pictures::picture_key;
use crate::places::Found;
use crate::session::joints::{LockedOut, Reason, Tally, count_of};
use crate::session::{Revision, Session};

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// The kind with this key, as it is or as its named entry at this
    /// place in its list.
    Kind {
        /// The kind's key.
        key: String,
        /// The entry's place, or `None` for the kind as it is.
        entry: Option<usize>,
    },
    /// Nothing: the box is closed.
    Cancel,
}

/// What came of drawing a kind's picture, by its picture key: drawn, or
/// why it could not be. A key not held is still being drawn.
pub type Pictures = HashMap<String, Picture>;

/// What came of drawing one picture.
#[derive(Clone)]
pub enum Picture {
    /// Drawn, and loaded for the window.
    Drawn(egui::TextureHandle),
    /// Not drawn, and never will be this run: why.
    Failed(String),
}

/// What stands in a picture's frame while the worker draws it.
pub const DRAWING: &str = "Drawing\u{2026}";
/// What stands in a picture's frame where it could not be drawn. Why is
/// given when the pointer rests on it.
pub const NO_PICTURE: &str = "No picture";

/// The button that closes the chooser.
pub const CANCEL: &str = "Cancel";
/// What is written before the reason a kind does not fit. The words say
/// it; the grey only draws the eye away.
pub const DOES_NOT_FIT: &str = "Does not fit:";

/// How wide the chooser is, how big a picture is, and how far an entry is
/// set in under its kind, in points.
const WIDTH: f32 = 560.0;
const PICTURE: egui::Vec2 = egui::vec2(120.0, 90.0);
const ENTRY_INDENT: f32 = 28.0;

/// The heading of the chooser for two parts.
#[must_use]
pub fn heading(session: &Session, parts: [PartId; 2]) -> String {
    format!("Join {}", session.pair_names(parts))
}

/// What the chooser for several parts says while the worker works out
/// where each joint fits.
pub const WORKING: &str = "Working out where each joint fits at the places where these parts \
                           meet\u{2026}";

/// What the chooser for several parts says where working out where each
/// joint fits ran into a fault in Kerf itself.
#[must_use]
pub fn could_not_work_out(why: &str) -> String {
    format!(
        "Kerf could not work out where the joints fit, because of a fault in Kerf itself \
         ({why}). Close this and try again; if it happens again, save your work and start Kerf \
         again."
    )
}

/// The heading of the chooser for several parts.
#[must_use]
pub fn several_heading(parts: usize) -> String {
    format!("Join {parts} parts")
}

/// The name of the button that joins the parts with a kind, or with one
/// of its named entries.
#[must_use]
pub fn kind_button(name: &str) -> String {
    format!("Join with {name}")
}

/// The name of a kind or an entry in a sentence. A name may be plural
/// ("Pocket screws") or not ("Groove"), and the window does not know
/// which, so no sentence puts an article or a verb that agrees with it
/// beside it: the name is set off after a colon, as the undo labels set it,
/// in lower case as words in the middle of a sentence are.
#[must_use]
pub fn named(name: &str) -> String {
    crate::session::joints::lower_first(name)
}

/// What the status line says once two parts are joined with the kind or
/// entry `name`: "Joined Rail and Post: pocket screws. Its sizes are in the
/// panel on the right."
#[must_use]
pub fn joined_said(pair: &str, name: &str) -> String {
    format!(
        "Joined {pair}: {}. Its sizes are in the panel on the right.",
        named(name)
    )
}

/// What the status line says first once several parts are joined with the
/// kind or entry `name`: "Made 4 joints: groove."
#[must_use]
pub fn made_said(made: usize, name: &str) -> String {
    format!(
        "Made {}: {}.",
        count_of(made, "joint", "joints"),
        named(name)
    )
}

/// What the status line says first once a joint's mark is clicked: "Picked
/// the joint between Rail and Post: pocket screws."
#[must_use]
pub fn picked_said(pair: &str, name: &str) -> String {
    format!("Picked the joint between {pair}: {}.", named(name))
}

/// What the chooser for two parts says when they are joined already: "They
/// are joined already: pocket screws. Click its mark to change it, or
/// remove it first."
#[must_use]
pub fn joined_already(name: &str) -> String {
    format!(
        "They are joined already: {}. Click its mark to change it, or remove it first.",
        named(name)
    )
}

/// What a kind or an entry says of the places it fits among several parts:
/// "Fits 4 of 8 meetings."
#[must_use]
pub fn fits_count(fits: usize, of: usize) -> String {
    format!("Fits {fits} of {}.", count_of(of, "meeting", "meetings"))
}

/// The line over the joints that do not fit, kinds and entries counted
/// alike: "12 joints do not fit here."
#[must_use]
pub fn unfit_heading(count: usize) -> String {
    let verb = if count == 1 { "does" } else { "do" };
    format!("{} {verb} not fit here", count_of(count, "joint", "joints"))
}

/// One line of the chooser: a kind or one of its entries.
struct Row {
    /// Its name, on its button.
    name: &'static str,
    /// What it is, under its name.
    about: &'static str,
    /// The key of its picture.
    picture: String,
    /// Whether it can be chosen.
    fits: bool,
    /// What is said under it besides: how many places it fits, and why it
    /// does not fit, each a line, the second as a problem.
    count: Option<String>,
    why_not: Option<String>,
    /// Whether it is an entry, set in under its kind.
    entry: bool,
}

/// What can join two parts, as it was for one state of the project: worked
/// out when the chooser opens, and again only when that state has passed,
/// since each kind's offer works out its values and checks them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairOffers {
    /// The state of the project it was worked out for.
    pub revision: Revision,
    /// What can join the two parts.
    pub offers: Offers,
}

impl PairOffers {
    /// What can join `parts` in the project as it now is.
    #[must_use]
    pub fn work_out(session: &Session, parts: [PartId; 2]) -> Self {
        Self {
            revision: session.revision(),
            offers: kerf_joints::offers(session.document(), session.registry(), parts[0], parts[1]),
        }
    }
}

/// Draws the chooser for `parts` and says what was chosen, if anything was
/// in this frame. `found` is what [`PairOffers::work_out`] found for them.
/// `pictures` holds the picture of each kind and entry that has one, by
/// its [`picture_key`]. `unfit_open` is whether the fold of what does not
/// fit is open, `None` until the user opens or closes it.
pub fn show(
    ctx: &egui::Context,
    session: &Session,
    parts: [PartId; 2],
    found: &Offers,
    pictures: &Pictures,
    unfit_open: &mut Option<bool>,
) -> Option<Chosen> {
    let document = session.document();
    let joined = document.joint_between(parts[0], parts[1]);
    let can_join = found.meeting.is_ok() && joined.is_none();
    framed(&heading(session, parts), &parts, |ui| {
        match &found.meeting {
            Ok(meeting) => {
                ui.add(egui::Label::new(meeting_words(document, meeting)).wrap());
            }
            Err(why) => {
                ui.add(
                    egui::Label::new(problem_text(
                        ui,
                        &format!("These parts do not meet. {}", why.show(document)),
                    ))
                    .wrap(),
                );
            }
        }
        if let Some(joint) = joined {
            ui.add(
                egui::Label::new(problem_text(
                    ui,
                    &joined_already(&session.kind_name(&joint.kind)),
                ))
                .wrap(),
            );
        }
    })
    .rows(ctx, pictures, unfit_open, |rows| {
        // In the registry's order; `rows` puts what fits first.
        for offer in &found.kinds {
            let Some(kind) = session.registry().kind(offer.key) else {
                continue;
            };
            let why = |fits: &Result<(), kerf_joints::Says>| match fits {
                Err(why) if can_join => Some(format!("{DOES_NOT_FIT} {}", why.show(document))),
                _ => None,
            };
            let mut group = vec![(
                None,
                Row {
                    name: offer.name,
                    about: kind.about(),
                    picture: picture_key(offer.key, None),
                    fits: offer.fits.is_ok() && can_join,
                    count: None,
                    why_not: why(&offer.fits),
                    entry: false,
                },
            )];
            for (place, (entry, variant)) in offer.entries.iter().zip(kind.variants()).enumerate() {
                group.push((
                    Some(place),
                    Row {
                        name: entry.name,
                        about: variant.about,
                        picture: picture_key(offer.key, Some(place)),
                        fits: entry.fits.is_ok() && can_join,
                        count: None,
                        why_not: why(&entry.fits),
                        entry: true,
                    },
                ));
            }
            rows.push((offer.key, group));
        }
    })
}

/// Draws the chooser for joining every place where two of `parts` meet,
/// three parts or more, and says what was chosen, if anything was in this
/// frame. `found` is what the worker has found for them so far
/// (`crate::places`): while it works nothing can be chosen, and once
/// `say_working`, the chooser says it is working; until then it shows its
/// heading and Cancel and nothing else. `unfit_open` is as for [`show`].
pub fn show_several(
    ctx: &egui::Context,
    session: &Session,
    parts: &[PartId],
    found: &Found,
    say_working: bool,
    pictures: &Pictures,
    unfit_open: &mut Option<bool>,
) -> Option<Chosen> {
    let heading = several_heading(parts.len());
    let among = match found {
        Found::Ready(among) => among,
        Found::Working => {
            return framed(&heading, parts, |ui| {
                if say_working {
                    ui.add(egui::Label::new(WORKING).wrap());
                }
            })
            .rows(ctx, pictures, unfit_open, |_| {});
        }
        Found::Failed(_, why) => {
            return framed(&heading, parts, |ui| {
                ui.add(egui::Label::new(problem_text(ui, &could_not_work_out(why))).wrap());
            })
            .rows(ctx, pictures, unfit_open, |_| {});
        }
    };
    let open = among.open.len();
    // The places that can be joined now: the list counts only these.
    let to_join = among.open_to_join();
    framed(&heading, parts, |ui| {
        let joined = match among.joined {
            0 => String::new(),
            1 => " One more is joined already.".to_owned(),
            more => format!(" {more} more are joined already."),
        };
        if open == 0 {
            let words = if among.joined == 0 {
                "No two of these parts meet, so there is nothing to join. Move them so that \
                 they touch, or select the parts that do."
                    .to_owned()
            } else {
                format!(
                    "Every place where two of these parts meet has a joint already, {} in \
                     all. Click a joint's mark to change it.",
                    among.joined
                )
            };
            ui.add(egui::Label::new(problem_text(ui, &words)).wrap());
        } else {
            ui.add(
                egui::Label::new(format!(
                    "These parts meet in {} with no joint yet.{joined} Each choice joins every \
                     one of them it fits, as one step.",
                    count_of(open, "place", "places")
                ))
                .wrap(),
            );
        }
        // Said once, here, and not under every kind.
        if let Some(locked) = &among.locked {
            ui.add(egui::Label::new(problem_text(ui, &locked_out(locked, open))).wrap());
        }
    })
    .rows(ctx, pictures, unfit_open, |rows| {
        // With no place to join, a list of kinds none of which can be
        // chosen would only be read for nothing: the words above and
        // Cancel are all there is.
        if to_join == 0 {
            return;
        }
        // Each kind's and entry's count was worked out with the rest, once:
        // here it is only looked up.
        for kind in session.registry().kinds() {
            let Some(tally) = among.tallied(kind.key(), None) else {
                continue;
            };
            let mut group = vec![(None, several_row(session, kind, None, tally, to_join))];
            for (place, _) in kind.variants().iter().enumerate() {
                let Some(tally) = among.tallied(kind.key(), Some(place)) else {
                    continue;
                };
                group.push((
                    Some(place),
                    several_row(session, kind, Some(place), tally, to_join),
                ));
            }
            rows.push((kind.key(), group));
        }
    })
}

/// What the chooser for several parts says, once, of the `locked` places
/// left out of the `open` places where the parts meet with no joint yet:
/// "2 of them are left out, because a part at each is on a locked layer.
/// Leg is on the layer Front legs, which is locked: unlock it to join this
/// part. The joints below are counted at the other 6."
#[must_use]
pub fn locked_out(locked: &LockedOut, open: usize) -> String {
    let words = &locked.words;
    let rest = open.saturating_sub(locked.places);
    let left = match (locked.places, open) {
        (1, 1) => "It is left out, because a part at it is on a locked layer.".to_owned(),
        (all, _) if all == open => {
            format!("All {all} are left out, because a part at each is on a locked layer.")
        }
        (1, _) => "1 of them is left out, because a part at it is on a locked layer.".to_owned(),
        (some, _) => {
            format!("{some} of them are left out, because a part at each is on a locked layer.")
        }
    };
    match rest {
        0 => format!("{left} {words}"),
        1 => format!("{left} {words} The joints below are counted at the other one."),
        rest => format!("{left} {words} The joints below are counted at the other {rest}."),
    }
}

/// The line of a kind, or of its entry at `entry`, among several parts
/// that meet in `open` places with no joint yet.
fn several_row(
    session: &Session,
    kind: &dyn JointKind,
    entry: Option<usize>,
    tally: &Tally,
    open: usize,
) -> Row {
    let variant = entry.and_then(|place| kind.variants().into_iter().nth(place));
    let (name, about) = variant
        .as_ref()
        .map_or((kind.name(), kind.about()), |variant| {
            (variant.name, variant.about)
        });
    let count = (tally.fits > 0).then(|| fits_count(tally.fits, open));
    let why_not = tally
        .why_not
        .as_ref()
        .map(|reason| not_fitting(session, tally, reason));
    Row {
        name,
        about,
        picture: picture_key(kind.key(), entry),
        fits: tally.fits > 0,
        count,
        why_not,
        entry: entry.is_some(),
    }
}

/// Why a kind does not fit some of the places where several parts meet,
/// in words: the reason most of them give, with the place it is quoted
/// from where more than one place does not fit, since the words name that
/// place's parts.
///
/// - It fits none, and one place: "Does not fit: …".
/// - It fits none, all for one reason: "Does not fit at any of the 8. At
///   Left stile and Bottom rail: …".
/// - It fits none, for several reasons: "Does not fit at any of the 8. At 4
///   of them, as at Left stile and Bottom rail: …".
/// - It fits some: "At the other 6, as at …: …", or "At 4 of the other 6,
///   as at …: …".
#[must_use]
pub fn not_fitting(session: &Session, tally: &Tally, reason: &Reason) -> String {
    let at = session.pair_names(reason.at);
    let words = &reason.words;
    let fails = tally.fails;
    match (tally.fits, fails, reason.given == fails) {
        (0, 1, _) => format!("{DOES_NOT_FIT} {words}"),
        (0, _, true) => format!("Does not fit at any of the {fails}. At {at}: {words}"),
        (0, _, false) => format!(
            "Does not fit at any of the {fails}. At {} of them, as at {at}: {words}",
            reason.given
        ),
        (_, 1, _) => format!("At the other one, {at}: {words}"),
        (_, _, true) => format!("At the other {fails}, as at {at}: {words}"),
        (_, _, false) => format!(
            "At {} of the other {fails}, as at {at}: {words}",
            reason.given
        ),
    }
}

/// The chooser's box, with what is said above its list.
struct Framed<'a, F: FnOnce(&mut egui::Ui)> {
    heading: &'a str,
    /// The parts the choice is for. The list keeps where it is scrolled
    /// to under them, so a choice for other parts starts at its top.
    parts: &'a [PartId],
    above: F,
}

/// The chooser's box for `parts` with `heading`, and `above` drawing what
/// is said above its list.
fn framed<'a, F: FnOnce(&mut egui::Ui)>(
    heading: &'a str,
    parts: &'a [PartId],
    above: F,
) -> Framed<'a, F> {
    Framed {
        heading,
        parts,
        above,
    }
}

/// The groups of the list: each a kind's key, then its rows, the kind's
/// own first and then its entries', each with its entry's place.
type Groups = Vec<(&'static str, Vec<(Option<usize>, Row)>)>;

impl<F: FnOnce(&mut egui::Ui)> Framed<'_, F> {
    /// Draws the box, with the list `fill` makes, and says what was
    /// chosen. The groups that have a row that fits come first, in the
    /// order `fill` gave them; the rest are folded under one line, open as
    /// `unfit_open` says, or when nothing fits if it says nothing.
    fn rows(
        self,
        ctx: &egui::Context,
        pictures: &Pictures,
        unfit_open: &mut Option<bool>,
        fill: impl FnOnce(&mut Groups),
    ) -> Option<Chosen> {
        let mut groups: Groups = Vec::new();
        fill(&mut groups);
        let (fitting, unfit): (Groups, Groups) = groups
            .into_iter()
            .partition(|(_, group)| group.iter().any(|(_, row)| row.fits));
        let unfit_count: usize = unfit.iter().map(|(_, group)| group.len()).sum();
        let mut chosen = None;
        let modal = egui::Modal::new(egui::Id::unique("kerf join chooser")).show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.heading(self.heading);
            ui.add_space(4.0);
            (self.above)(ui);
            ui.add_space(8.0);
            // A list longer than this is this tall from the first frame,
            // and a shorter one is as tall as what it holds. Given only a
            // most, a long list took the room the box had and grew by 30
            // points in each frame the window drew, until it came to the
            // most: with no frame asked for meanwhile, every button moved
            // 15 points whenever anything woke the window, a picture
            // coming or the pointer moving.
            let tall = (ctx.content_rect().height() - 220.0).max(160.0);
            egui::ScrollArea::vertical()
                .id_salt(("kerf join chooser list", self.parts))
                .max_height(tall)
                .min_scrolled_height(tall)
                .show(ui, |ui| {
                    chosen = draw_groups(ui, &fitting, pictures);
                    if unfit.is_empty() {
                        return;
                    }
                    let open = unfit_open.unwrap_or(fitting.is_empty());
                    let fold = egui::CollapsingHeader::new(unfit_heading(unfit_count))
                        .id_salt(("kerf join chooser fold", self.parts))
                        .open(Some(open))
                        // Nothing in the fold fits, so nothing there can be
                        // pressed: there is no choice to take from it.
                        .show_unindented(ui, |ui| {
                            draw_groups(ui, &unfit, pictures);
                        });
                    // Pressed by the pointer, or by Enter or the space bar
                    // when Tab has brought it the focus.
                    if fold.header_response.clicked() {
                        *unfit_open = Some(!open);
                    }
                });
            ui.add_space(6.0);
            if ui.button(CANCEL).clicked() {
                chosen = Some(Chosen::Cancel);
            }
        });
        if chosen.is_none() && modal.should_close() {
            chosen = Some(Chosen::Cancel);
        }
        chosen
    }
}

/// Draws `groups`, each kind's rows and then a line under them, and says
/// which kind or entry was chosen, if one was.
fn draw_groups(ui: &mut egui::Ui, groups: &Groups, pictures: &Pictures) -> Option<Chosen> {
    let mut chosen = None;
    for (key, group) in groups {
        for (entry, row) in group {
            if draw_row(ui, row, pictures) {
                chosen = Some(Chosen::Kind {
                    key: (*key).to_owned(),
                    entry: *entry,
                });
            }
        }
        ui.separator();
    }
    chosen
}

/// One kind or entry in the chooser: its picture, its button, what it is
/// for, how many places it fits, and why it does not fit if it does not.
/// Returns whether it was chosen.
fn draw_row(ui: &mut egui::Ui, row: &Row, pictures: &Pictures) -> bool {
    let mut chosen = false;
    ui.horizontal(|ui| {
        if row.entry {
            ui.add_space(ENTRY_INDENT);
        }
        let (rect, frame) = ui.allocate_exact_size(PICTURE, egui::Sense::hover());
        // A picture not drawn says so in its frame, in words: still being
        // drawn, or not drawn at all, and then why when the pointer rests
        // on it.
        let in_the_frame = |ui: &mut egui::Ui, words: &str| {
            ui.painter().rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.0, ui.visuals().weak_text_color()),
                egui::StrokeKind::Inside,
            );
            ui.put(
                rect,
                egui::Label::new(egui::RichText::new(words).small().weak()).selectable(false),
            )
        };
        match pictures.get(&row.picture) {
            Some(Picture::Drawn(picture)) => {
                let tint = if row.fits {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_gray(110)
                };
                egui::Image::new(picture)
                    .fit_to_exact_size(PICTURE)
                    .tint(tint)
                    .paint_at(ui, rect);
            }
            Some(Picture::Failed(why)) => {
                let why = format!("The picture could not be drawn: {why}");
                in_the_frame(ui, NO_PICTURE).on_hover_text(&why);
                frame.on_hover_text(why);
            }
            None => {
                in_the_frame(ui, DRAWING);
            }
        }
        // The button and the words under it are known to egui by the row's
        // own id, and not by how many widgets came before them in the row:
        // what stands in the picture's frame is a widget until the picture
        // comes, and then it is not. A button whose id changed between a
        // press and its let-go, or while it had the focus, would lose the
        // click or the focus, under a hand or under the keyboard.
        let column = egui::UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .scope_id(ui.scope_id().with(("kerf join chooser row", &row.picture)));
        ui.scope_builder(column, |ui| {
            let button = ui
                .add_enabled(
                    row.fits,
                    egui::Button::new(egui::RichText::new(row.name).strong()),
                )
                .accessible_name(kind_button(row.name));
            if button.clicked() {
                chosen = true;
            }
            ui.add(egui::Label::new(egui::RichText::new(row.about).weak()).wrap());
            if let Some(count) = &row.count {
                ui.add(egui::Label::new(count.as_str()).wrap());
            }
            if let Some(why) = &row.why_not {
                ui.add(egui::Label::new(problem_text(ui, why)).wrap());
            }
        });
    });
    chosen
}

/// How two parts meet, in one sentence of shop words. A face is said by
/// what it is to its part (an end, an edge, a broad face), never by its
/// name in a file.
#[must_use]
pub fn meeting_words(document: &Document, meeting: &Meeting) -> String {
    let name = |part: PartId| {
        document
            .part(part)
            .map_or_else(|| part.to_string(), |held| held.name.clone())
    };
    let side = |part: PartId, face: Face| {
        let what = match document.size_of(part) {
            Some(size) => side_word(face, size),
            None => "a side",
        };
        format!("{what} of {}", name(part))
    };
    let [one, other] = meeting.members();
    let sentence = match meeting {
        Meeting::Butt { .. } => format!(
            "{} meets {}, away from its ends.",
            side(one.part, one.face),
            side(other.part, other.face)
        ),
        Meeting::Corner { .. } => format!(
            "{} meets {} at its end, making a corner.",
            side(one.part, one.face),
            side(other.part, other.face)
        ),
        Meeting::Cross { .. } => format!(
            "{} and {} pass through each other, crossing.",
            name(one.part),
            name(other.part)
        ),
        Meeting::Splice { .. } => format!(
            "{} and {} meet end to end.",
            name(one.part),
            name(other.part)
        ),
        Meeting::EdgeToEdge { .. } => format!(
            "{} and {} lie side by side, edge to edge.",
            name(one.part),
            name(other.part)
        ),
    };
    capitalised(&sentence)
}

/// What a face is to a part of `size`: an end, an edge (one of the
/// narrower pair of sides), or a broad face. On a part as wide as it is
/// thick, such as a square post, no side is an edge or a face more than
/// another: it is a side.
const fn side_word(face: Face, size: PartSize) -> &'static str {
    let edge = match face.axis() {
        Axis::Z => return "the end",
        _ if size.width.nm() == size.thickness.nm() => return "a side",
        // Across the width the sides are the thickness wide.
        Axis::X => size.thickness.nm() <= size.width.nm(),
        Axis::Y => size.width.nm() <= size.thickness.nm(),
    };
    if edge { "an edge" } else { "a face" }
}

/// A sentence with its first letter in upper case.
fn capitalised(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use kerf_joints::Registry;

    use super::*;

    /// How the parts of the first case of the built-in kind `key` meet, in
    /// words, with the names of its two parts.
    fn first_case_words(key: &str) -> (String, [String; 2]) {
        let registry = Registry::builtin();
        let case = registry
            .kind(key)
            .expect("a built-in kind")
            .cases()
            .into_iter()
            .next()
            .expect("a case");
        let document = &case.document;
        let meeting = &document.joints()[0].meeting;
        let names = meeting.parts().map(|part| {
            document
                .part(part)
                .map(|held| held.name.clone())
                .expect("a part")
        });
        (meeting_words(document, meeting), names)
    }

    /// Every sentence that holds a joint's name reads right whatever the
    /// name, plural or not: the name stands after a colon with no article
    /// or verb of its own. Walked over every kind of the registry and every
    /// entry, with two of the sentences written out by hand.
    #[test]
    fn a_joints_name_reads_right_in_every_sentence() {
        let registry = Registry::builtin();
        let pair = "Rail and Post";
        let mut names = Vec::new();
        for kind in registry.kinds() {
            names.push(kind.name());
            names.extend(kind.variants().iter().map(|variant| variant.name));
        }
        for name in names {
            let lower = crate::session::joints::lower_first(name);
            let sentences = [
                (
                    joined_said(pair, name),
                    format!(
                        "Joined Rail and Post: {lower}. Its sizes are in the panel on the right."
                    ),
                ),
                (made_said(4, name), format!("Made 4 joints: {lower}.")),
                (
                    picked_said(pair, name),
                    format!("Picked the joint between Rail and Post: {lower}."),
                ),
                (
                    joined_already(name),
                    format!(
                        "They are joined already: {lower}. Click its mark to change it, or \
                         remove it first."
                    ),
                ),
            ];
            for (said, expected) in sentences {
                assert_eq!(said, expected, "{name}");
                for article in [" a ", " an ", " the "] {
                    assert!(
                        !said.contains(&format!("{article}{lower}")),
                        "an article before {name:?}: {said}"
                    );
                }
            }
        }
        // By hand: a plural name and one that is not.
        let screws = registry.kind("pocket-screw").expect("pocket screws").name();
        assert_eq!(
            joined_said(pair, screws),
            "Joined Rail and Post: pocket screws. Its sizes are in the panel on the right."
        );
        let groove = registry.kind("groove").expect("the groove").name();
        assert_eq!(made_said(4, groove), "Made 4 joints: groove.");
    }

    /// Every wording of why a kind does not fit some of the places where
    /// several parts meet, each sentence written out by hand: it fits none
    /// and there is one place; it fits none, all for one reason; it fits
    /// none, for several; it fits all but one; it fits some, the others for
    /// one reason; it fits some, the others for several.
    #[test]
    fn every_wording_of_not_fitting() {
        use crate::session::joints::{Reason, Tally};
        use crate::test_folder::TestFolder;
        use crate::test_kinds::{panel_in_four_members, session_on};

        let folder = TestFolder::new("chooser-not-fitting");
        let (session, _) = session_on(&folder, &panel_in_four_members(), Registry::builtin());
        let reason = |given| Reason {
            given,
            at: [PartId::new(1), PartId::new(2)],
            words: "It is too short.".to_owned(),
        };
        let said = |fits, fails, given| {
            not_fitting(
                &session,
                &Tally {
                    fits,
                    fails,
                    why_not: Some(reason(given)),
                },
                &reason(given),
            )
        };
        assert_eq!(said(0, 1, 1), "Does not fit: It is too short.");
        assert_eq!(
            said(0, 8, 8),
            "Does not fit at any of the 8. At Panel and Left stile: It is too short."
        );
        assert_eq!(
            said(0, 8, 4),
            "Does not fit at any of the 8. At 4 of them, as at Panel and Left stile: It is \
             too short."
        );
        assert_eq!(
            said(3, 1, 1),
            "At the other one, Panel and Left stile: It is too short."
        );
        assert_eq!(
            said(2, 6, 6),
            "At the other 6, as at Panel and Left stile: It is too short."
        );
        assert_eq!(
            said(2, 6, 4),
            "At 4 of the other 6, as at Panel and Left stile: It is too short."
        );
    }

    /// What is said once of the places left out for a locked layer, in each
    /// of its wordings, written out by hand.
    #[test]
    fn the_places_left_for_a_lock_are_said_once_in_words() {
        use crate::session::joints::LockedOut;

        let words = "Leg is on the layer Legs, which is locked: unlock it to join this part.";
        let locked = |places| LockedOut {
            places,
            words: words.to_owned(),
        };
        assert_eq!(
            locked_out(&locked(2), 8),
            format!(
                "2 of them are left out, because a part at each is on a locked layer. {words} \
                 The joints below are counted at the other 6."
            )
        );
        assert_eq!(
            locked_out(&locked(1), 2),
            format!(
                "1 of them is left out, because a part at it is on a locked layer. {words} The \
                 joints below are counted at the other one."
            )
        );
        assert_eq!(
            locked_out(&locked(3), 3),
            format!("All 3 are left out, because a part at each is on a locked layer. {words}")
        );
        assert_eq!(
            locked_out(&locked(1), 1),
            format!("It is left out, because a part at it is on a locked layer. {words}")
        );
    }

    /// A rail's end into a post three and a half inches square: no side of
    /// the post is an edge or a face more than another.
    #[test]
    fn a_square_post_has_sides() {
        let (words, [rail, post]) = first_case_words("mortise-and-tenon");
        assert_eq!(
            words,
            format!("The end of {rail} meets a side of {post}, away from its ends.")
        );
    }

    /// A shelf's end into the broad face of a case side, a board.
    #[test]
    fn a_board_has_an_edge_and_a_face() {
        let (words, [shelf, side]) = first_case_words("dado");
        assert_eq!(
            words,
            format!("The end of {shelf} meets a face of {side}, away from its ends.")
        );
    }
}

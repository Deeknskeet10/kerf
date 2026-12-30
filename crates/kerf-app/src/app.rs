// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The app's one window: a menu bar, the library on the left, the 3D view
//! in the middle, properties and layers on the right, and a status line.
//!
//! The app holds a [`Session`] and draws it. Each frame the widgets say
//! what the user asked for as [`Action`]s, and once they are all drawn the
//! app carries the actions out: one call to the session for each, with the
//! result, or the refusal in its own words, in the status line. Nothing
//! here changes the project any other way.
//!
//! What is open over the window is one [`Dialog`]: nothing, the question
//! about unsaved changes, the file dialog, or the offer of copies an
//! earlier run left behind. While one is open the shortcuts do nothing and
//! Escape closes it.
//!
//! The window is drawn only when something has changed. egui calls the app
//! when the pointer or a key does something, and the app asks for a frame
//! of its own accord in three cases: after it has carried out an action,
//! when a copy of unsaved work will be due, and from the command line,
//! while it counts frames for `--exit-after-frames` or waits to take a
//! picture of the window.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::mutex::Mutex;
use eframe::wgpu;
use kerf_core::units::show_angle;
use kerf_core::{Angle, PartId};
use kerf_io::Recovered;
use kerf_render::AdapterReport;

use crate::action::{Action, Actions, Asked};
use crate::chooser::{self, Chosen};
use crate::dialogs::{self, Answer, Intent, Recovery};
use crate::error::{AppError, one_line};
use crate::fields::Fields;
use crate::files::{self, FileDialog, Reply, Request};
use crate::offers::{self, Now, Switches};
use crate::outcome::Outcome;
use crate::panels::library::Library;
use crate::panels::properties::TurnEntry;
use crate::panels::status::Status;
use crate::panels::{array, layers, library, lists, menu, notices, properties, status, toolbar};
use crate::pictures::{PicturePlan, Pictures};
use crate::places::{Found, Places};
use crate::session::joints::{Deleted, count_of, entry_name, lower_first};
use crate::session::{Session, SessionError, UNTITLED, axis_name};
use crate::shaper::Shaper;
use crate::shop::{self, Page, Saved, Shop};
use crate::shortcuts;
use crate::tool::measuring::{self, Measuring};
use crate::viewport::{Extras, KEY_ZOOM, Told, Viewport};

/// The app's name, which ends the window's title.
pub const APP_NAME: &str = "Kerf";

/// What the title says after the project's name while it has changes that
/// are not saved.
pub const CHANGED_MARK: &str = " (not saved)";

/// How wide the library is when the app opens, in points.
const LIBRARY_WIDTH: f32 = 300.0;
/// How wide the properties and the layers are when the app opens: room for
/// the last line of a layer's block, with its mark and its two buttons, on
/// one line. Narrower than that, the buttons go on a line of their own.
const SIDE_WIDTH: f32 = 340.0;
/// How tall the layers are when the app opens: room for two layers, so
/// that the properties of a part, with its turns, fit above them in a
/// window 800 points tall. More layers scroll, and the edge can be dragged.
const LAYERS_HEIGHT: f32 = 220.0;
/// The most room the notices take before they scroll: a few sentences, so
/// that many notices do not push the properties out of the window.
const NOTICES_MOST: f32 = 150.0;

/// The longest the app sleeps while a copy of unsaved work is due, so that
/// a clock that jumps cannot put the copy off for long.
const LONGEST_NAP: Duration = Duration::from_secs(60);

/// How long the chooser for several parts waits for its answer before it
/// says it is working: about the least wait a hand notices.
pub const SAY_WORKING_AFTER: Duration = Duration::from_millis(150);

/// What the command line asked of the running app, and what `main` found
/// out before the window opened.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// Close the window once this many frames have been shown.
    pub exit_after_frames: Option<u64>,
    /// Pictures of the window to save, and a drag to make between them.
    pub pictures: PicturePlan,
    /// Why the file named on the command line was not opened, to show in
    /// the status line.
    pub not_opened: Option<String>,
    /// The folder the file dialog starts in. `None` for the project's own
    /// folder, or the user's home.
    pub folder: Option<PathBuf>,
    /// Which file dialog to ask through: Kerf's own unless `main` says
    /// otherwise.
    pub chooser: files::Chooser,
}

/// What the graphics device has reported since the app last looked. The
/// device reports on whichever thread it likes, between frames.
type DeviceReport = Arc<Mutex<Option<AppError>>>;

/// What is open over the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// Nothing: the window is the user's.
    None,
    /// The question about changes that are not saved, before doing `then`.
    Unsaved {
        /// What the user was about to do.
        then: Intent,
    },
    /// The file dialog, asking for a project to open.
    OpenFile,
    /// The file dialog, asking where to save.
    SaveFile {
        /// What the user was about to do when the save was asked for, to
        /// go on with once the project is saved.
        then: Option<Intent>,
    },
    /// The offer of copies of unsaved work that earlier runs left behind.
    Recovery,
    /// The chooser of joints for these two parts.
    Join {
        /// The two parts, the lower number first.
        parts: [kerf_core::PartId; 2],
        /// What can join them, worked out when the chooser opened and
        /// again only if the project changes under it: not in every frame.
        offers: Arc<chooser::PairOffers>,
        /// Whether the fold of the joints that do not fit is open: `None`
        /// until the user opens or closes it, and then open from the start
        /// only if nothing fits. A chooser opened again starts at `None`.
        unfit_open: Option<bool>,
    },
    /// The chooser of joints for every place where two of these parts
    /// meet, three or more (`docs/adr/0021-the-library-and-joining-several.md`).
    JoinSeveral {
        /// The parts, in the order of their numbers, each once.
        parts: Vec<kerf_core::PartId>,
        /// Where they meet with no joint yet, and what fits each place,
        /// worked out on a thread of its own (`crate::places`): asked for
        /// when the chooser opens, and nothing can be chosen until it is
        /// in. What it shows is what joining uses. The box is modal, but
        /// should the project change under it all the same, as by an undo,
        /// what was found is dropped and asked for again for the state it
        /// then shows. Nothing is worked out on the window's thread.
        found: Found,
        /// As for [`Dialog::Join`].
        unfit_open: Option<bool>,
        /// A kind, and its named entry, chosen when what was found no
        /// longer held, as in the frame the project changed under the
        /// chooser: the places are asked for again, the chooser says it is
        /// working, and the parts are joined when the answer for the
        /// present state comes. Closing the chooser drops it; an answer
        /// that is a fault drops it too, and the chooser says why.
        pending: Option<(String, Option<usize>)>,
    },
    /// The file dialog, asking where to save a list for a spreadsheet.
    SaveList {
        /// The list.
        list: Saved,
    },
    /// The array's dialog, with what is typed in it.
    Array(array::Asked),
}

/// An export under way on the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exporting {
    /// The errand's number.
    number: u64,
    /// The file's name, as the window says it.
    file: String,
}

impl Exporting {
    /// What the window says while it runs: `Writing bench.3mf…`.
    #[must_use]
    pub fn said(&self) -> String {
        format!("Writing {}\u{2026}", self.file)
    }
}

/// Where Join is in asking for its parts by clicks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Joining {
    /// It is not asking.
    #[default]
    Off,
    /// It asks for the first part.
    First,
    /// It has the first part and asks for the part that meets it.
    Second(kerf_core::PartId),
}

/// What the status line says while Join asks for the first part.
pub const JOIN_FIRST: &str = "Click the first part to join.";
/// What the status line says while Join asks for the second part.
pub const JOIN_SECOND: &str = "Click the part it meets.";

/// What the status line says when Join stops asking for its parts.
pub const JOIN_STOPPED: &str = "Stopped joining. No parts were joined.";
/// What the status line says when the tape measure is taken up.
pub const MEASURE_FIRST: &str =
    "Tape measure: click a corner or a face for the first point. Escape puts it away.";
/// What the status line says once the first point is taken.
pub const MEASURE_SECOND: &str = "Now click the second point.";
/// What the status line says when the tape measure is put away.
pub const MEASURE_PUT_AWAY: &str = "Put the tape measure away.";

/// "1 part" or "3 parts".
fn count_parts(count: usize) -> String {
    match count {
        1 => "1 part".to_owned(),
        many => format!("{many} parts"),
    }
}

/// The app.
pub struct KerfApp {
    session: Session,
    /// How many key presses and pieces of typed text the window has been
    /// given, for a test that must be done by pointer alone.
    #[cfg(test)]
    keys_heard: usize,
    view: Viewport,
    /// The meshes of joined parts and the clashes, worked out on a thread
    /// of their own.
    shaper: Shaper,
    /// Where each joint fits among several parts, worked out on a thread
    /// of its own for the chooser.
    places: Places,
    /// The change a value typed in the joint's panel would make, shown in
    /// the view before it is made.
    joint_change: Option<kerf_core::Command>,
    /// The pictures of the kinds of joint, by key, once they are drawn.
    joint_pictures: crate::chooser::Pictures,
    fields: Fields,
    library: Library,
    /// What the middle of the window shows, and the lists on it.
    shop: Shop,
    /// The export the worker is working out and writing, if one is.
    exporting: Option<Exporting>,
    /// How many errands have been handed to the worker: the next one's
    /// number.
    errands: u64,
    /// The angle typed in the properties panel, and the axis chosen for it.
    turn: TurnEntry,
    status: Status,
    /// What was done while a tool in the view had a change in hand, as a
    /// save by its keys is. The tool says what it is doing in every frame,
    /// and this is shown in front of that until the change is made or
    /// given up.
    in_passing: Option<Status>,
    dialog: Dialog,
    /// When, in the window's own time (`egui::InputState::time`), the
    /// chooser for several parts began to wait for its answer, while it
    /// waits. It says it is working only once the wait has passed
    /// [`SAY_WORKING_AFTER`]: an answer that comes sooner is not worth a
    /// sentence that flashes.
    working_since: Option<f64>,
    /// What the array's dialog asks for, worked out once for each change.
    array_checked: array::Remembered,
    files: Box<dyn FileDialog>,
    /// The folder the file dialog was last used in, or was told to start
    /// in.
    folder: Option<PathBuf>,
    /// The copies an earlier run left behind that have not been dealt
    /// with.
    left_behind: Vec<Recovered>,
    /// When the app started. The copies of unsaved work are timed from it.
    started: Instant,
    /// The title the window was last given.
    title: Option<String>,
    /// Whether the user has agreed that the window may close with the
    /// project as it is.
    may_close: bool,
    /// Whether a text field had the keyboard when the last frame ended.
    was_typing: bool,

    pictures: Pictures,
    exit_after_frames: Option<u64>,
    /// How many frames have been drawn.
    frames_shown: u64,
    /// The last frame counted, by egui's own number for it. egui may run
    /// the app's `ui` more than once for one frame.
    counted_frame: Option<u64>,
    /// Whether the app has asked its window to close because the command
    /// line's frames are up.
    asked_to_close: bool,
    /// The window's switches: Select several, X-ray and the joints'
    /// marks. They are the window's, not the project's.
    switches: Switches,
    /// Where Join is in asking for its parts.
    joining: Joining,
    /// The tape measure: whether it is in use, and its points.
    measuring: Measuring,
    device_report: DeviceReport,
    outcome: Outcome,
}

impl KerfApp {
    /// Sets the app up on the window `cc` describes, with `session` open.
    ///
    /// `outcome` is where the app leaves the reason it stopped, if it
    /// stops for a reason, and what it showed; `main` holds the other end.
    ///
    /// # Errors
    ///
    /// [`AppError::NoRenderState`] if the window has no graphics device,
    /// and [`AppError::Render`] if the device refuses the view's renderer.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        session: Session,
        options: Options,
        outcome: Outcome,
    ) -> Result<Self, AppError> {
        let gpu = cc
            .wgpu_render_state
            .clone()
            .ok_or(AppError::NoRenderState)?;
        let device_report = listen_to_device(&gpu.device, &cc.egui_ctx);
        // The adapter the window library chose, which draws the window and
        // the view in it.
        outcome.drawn_by(AdapterReport::from(&gpu.adapter.get_info()));
        set_the_look(&cc.egui_ctx);

        let mut status = match options.not_opened {
            Some(why) => Status::refused(why),
            None if session.document().parts().is_empty() => Status::did(HOW_TO_START),
            None => Status::default(),
        };
        // Copies an earlier run left behind are offered as the app opens.
        let left_behind = match session.left_behind() {
            Ok(copies) => copies,
            Err(error) => {
                status = Status::refused(error);
                Vec::new()
            }
        };
        let dialog = if left_behind.is_empty() {
            Dialog::None
        } else {
            Dialog::Recovery
        };
        let files = options.chooser.dialog(&cc.egui_ctx);
        let files_own_only = files.own_only();
        let wake = cc.egui_ctx.clone();
        let wake_for_places = cc.egui_ctx.clone();
        Ok(Self {
            session,
            view: Viewport::new(gpu)?,
            shaper: Shaper::new(Arc::new(move || wake.request_repaint())),
            places: Places::new(Arc::new(move || wake_for_places.request_repaint())),
            joint_change: None,
            joint_pictures: HashMap::new(),
            fields: Fields::default(),
            library: Library::default(),
            shop: Shop::default(),
            exporting: None,
            errands: 0,
            turn: TurnEntry::default(),
            status,
            in_passing: None,
            dialog,
            working_since: None,
            array_checked: array::Remembered::default(),
            files,
            folder: options.folder,
            left_behind,
            started: Instant::now(),
            title: None,
            may_close: false,
            was_typing: false,
            pictures: Pictures::new(options.pictures),
            exit_after_frames: options.exit_after_frames,
            frames_shown: 0,
            counted_frame: None,
            asked_to_close: false,
            switches: Switches {
                own_file_dialog: files_own_only,
                ..Switches::default()
            },
            joining: Joining::Off,
            measuring: Measuring::Off,
            #[cfg(test)]
            keys_heard: 0,
            device_report,
            outcome,
        })
    }

    /// [`KerfApp::new`] with a fault planted in the view.
    #[cfg(test)]
    pub fn with_fault(
        cc: &eframe::CreationContext<'_>,
        session: Session,
        options: Options,
        outcome: Outcome,
        fault: crate::viewport::Fault,
    ) -> Result<Self, AppError> {
        let mut app = Self::new(cc, session, options, outcome)?;
        let gpu = cc
            .wgpu_render_state
            .clone()
            .ok_or(AppError::NoRenderState)?;
        app.view = Viewport::with_fault(gpu, fault)?;
        Ok(app)
    }

    /// The window's title: the project's name, a mark while it has changes
    /// that are not saved, and the app's name.
    #[must_use]
    pub fn window_title(session: &Session) -> String {
        let mark = if session.is_changed() {
            CHANGED_MARK
        } else {
            ""
        };
        format!("{}{mark} \u{2014} {APP_NAME}", session.name())
    }

    // ----- Carrying out what was asked for ------------------------------

    /// Carries out one thing the user asked for, and says in the status
    /// line what came of it.
    fn carry_out(&mut self, ctx: &egui::Context, asked: Asked) {
        let Asked { action, field } = asked;
        match self.act(ctx, action) {
            Ok(said) => {
                if let Some(key) = field {
                    self.fields.accept(key);
                }
                if let Some(said) = said {
                    self.status = Status::did(said);
                }
            }
            Err(error) => {
                if let Some(key) = field {
                    self.fields.refuse(ctx, key, error.to_string());
                }
                self.status = Status::refused(error);
            }
        }
        // A tool with a change in hand says what it is doing in every
        // frame. What was done meanwhile is kept in front of that.
        if self.view.is_changing() {
            self.in_passing = Some(self.status.clone());
        }
    }

    /// Does `action`. Returns what to say in the status line, if anything.
    fn act(&mut self, ctx: &egui::Context, action: Action) -> Result<Option<String>, SessionError> {
        let session = &mut self.session;
        let said = match action {
            Action::New => return Ok(self.begin(ctx, Intent::New)),
            Action::Open => return Ok(self.begin(ctx, Intent::Open)),
            Action::Quit => return Ok(self.begin(ctx, Intent::Quit)),
            Action::Save => return self.save(ctx, None),
            Action::SaveAs => {
                self.ask_where_to_save(None);
                return Ok(None);
            }

            Action::Undo => match session.undo()? {
                Some(label) => format!("Undid: {label}."),
                None => "There is nothing to undo.".to_owned(),
            },
            Action::Redo => match session.redo()? {
                Some(label) => format!("Did again: {label}."),
                None => "There is nothing to do again.".to_owned(),
            },
            Action::DeleteSelected => match session.delete()? {
                Deleted::Joint => "Removed the joint. Its parts are as they were.".to_owned(),
                Deleted::Parts(1) => "Deleted 1 part.".to_owned(),
                Deleted::Parts(count) => format!("Deleted {count} parts."),
            },
            Action::DeleteParts => match session.delete_selected()? {
                1 => "Deleted 1 part.".to_owned(),
                count => format!("Deleted {count} parts."),
            },
            Action::OpenJoin => {
                if self.joining != Joining::Off {
                    self.joining = Joining::Off;
                    return Ok(Some(JOIN_STOPPED.to_owned()));
                }
                // Join takes over from the tape measure.
                self.measuring = self.measuring.cancel();
                self.switches.measure = false;
                // Two parts selected: they are the two to join. Otherwise
                // Join asks for them by clicks, if there are two to click.
                if session.selection().len() == 2 || session.document().parts().len() < 2 {
                    let parts = session.selected_pair()?;
                    self.dialog = Dialog::Join {
                        parts,
                        offers: Arc::new(chooser::PairOffers::work_out(session, parts)),
                        unfit_open: None,
                    };
                    return Ok(None);
                }
                // Three or more: every place where two of them meet.
                if session.selection().len() > 2 {
                    // The selection is a set: its parts come each once, in
                    // the order of their numbers.
                    let parts: Vec<kerf_core::PartId> =
                        session.selection().iter().copied().collect();
                    self.places.ask(session, &parts);
                    self.working_since = None;
                    self.dialog = Dialog::JoinSeveral {
                        parts,
                        found: Found::Working,
                        unfit_open: None,
                        pending: None,
                    };
                    return Ok(None);
                }
                self.joining = Joining::First;
                JOIN_FIRST.to_owned()
            }
            Action::PickToJoin(part) => match self.joining {
                Joining::Off => return Ok(None),
                _ if !session.can_select(part) => return Ok(None),
                Joining::First => {
                    session.select_only(part);
                    self.joining = Joining::Second(part);
                    JOIN_SECOND.to_owned()
                }
                Joining::Second(first) if first == part => {
                    format!("That is the first part. {JOIN_SECOND}")
                }
                Joining::Second(first) => {
                    session.select_only(first);
                    session.toggle(part);
                    self.joining = Joining::Off;
                    let parts = session.selected_pair()?;
                    self.dialog = Dialog::Join {
                        parts,
                        offers: Arc::new(chooser::PairOffers::work_out(session, parts)),
                        unfit_open: None,
                    };
                    return Ok(None);
                }
            },
            Action::StopJoining => {
                if self.joining == Joining::Off {
                    return Ok(None);
                }
                self.joining = Joining::Off;
                JOIN_STOPPED.to_owned()
            }
            Action::Join(kind, entry) => {
                let joint = session.join_as(&kind, entry)?;
                self.dialog = Dialog::None;
                let parts = session
                    .document()
                    .joint(joint)
                    .map(|joint| joint.meeting.parts());
                let name = session.registry().kind(&kind).map_or_else(
                    || session.kind_name(&kind),
                    |found| entry_name(found, entry).to_owned(),
                );
                match parts {
                    Some(parts) => chooser::joined_said(&session.pair_names(parts), &name),
                    None => "Joined the parts.".to_owned(),
                }
            }
            Action::JoinAll(kind, entry) => {
                // What the chooser showed is what is joined: its places,
                // worked out once on the places' worker. Where they no
                // longer hold, because the project changed since, they are
                // asked of the worker again, and the parts are joined when
                // its answer for the present state comes (`show_dialog`):
                // working them out here could take far longer than a frame.
                let now = session.revision();
                let joined = match &self.dialog {
                    Dialog::JoinSeveral {
                        found: Found::Ready(among),
                        ..
                    } if among.revision == now => {
                        let among = Arc::clone(among);
                        session.join_among(&kind, entry, &among)?
                    }
                    Dialog::JoinSeveral {
                        parts, unfit_open, ..
                    } => {
                        let parts = parts.clone();
                        let unfit_open = *unfit_open;
                        self.places.ask(session, &parts);
                        self.working_since = None;
                        let name = session.registry().kind(&kind).map_or_else(
                            || session.kind_name(&kind),
                            |found| entry_name(found, entry).to_owned(),
                        );
                        self.dialog = Dialog::JoinSeveral {
                            parts,
                            found: Found::Working,
                            unfit_open,
                            pending: Some((kind, entry)),
                        };
                        return Ok(Some(format!(
                            "The project changed under the chooser. Finding again where this \
                             fits, and then joining: {}.",
                            lower_first(&name)
                        )));
                    }
                    // Joining several is chosen in their chooser alone.
                    _ => return Err(SessionError::Stale),
                };
                self.dialog = Dialog::None;
                let name = session.registry().kind(&kind).map_or_else(
                    || session.kind_name(&kind),
                    |found| entry_name(found, entry).to_owned(),
                );
                // A place the kind fits and that was left all the same is
                // left for a locked layer, and unlocking it is the way on.
                // It is said first, where a narrow status line still shows it.
                // Where the places left are on more than one locked layer,
                // it says layers.
                let document = session.document();
                let mut layers: Vec<kerf_core::LayerId> = joined
                    .left
                    .iter()
                    .flatten()
                    .filter_map(|part| document.layer_of(*part))
                    .filter(|layer| layer.locked)
                    .map(|layer| layer.id)
                    .collect();
                layers.sort_unstable();
                layers.dedup();
                let lock = match (joined.locked, layers.len() > 1) {
                    (0, _) => String::new(),
                    (1, false) => {
                        " 1 place was left for a locked layer: unlock it to join it.".to_owned()
                    }
                    (1, true) => {
                        " 1 place was left for locked layers: unlock them to join it.".to_owned()
                    }
                    (locked, false) => format!(
                        " {locked} places were left for a locked layer: unlock it to join them."
                    ),
                    (locked, true) => format!(
                        " {locked} places were left for locked layers: unlock them to join them."
                    ),
                };
                let made = format!("{}{lock}", chooser::made_said(joined.made, &name));
                // The places left are named where they are few enough to
                // read in a line, and counted where they are not; either
                // way their parts are now selected, the work still to do.
                let selected = session.selection().len();
                let next = "press J to join them another way.";
                match joined.left.as_slice() {
                    [] => format!(
                        "{made} Every place where two of them meet is joined. Undo takes them \
                         all away."
                    ),
                    few @ ([_] | [_, _] | [_, _, _]) => {
                        let named: Vec<String> =
                            few.iter().map(|pair| session.pair_names(*pair)).collect();
                        format!(
                            "{made} Undo takes them all away. Left without a joint: {}. Their {} \
                             selected: {next}",
                            named.join("; "),
                            count_of(selected, "part is", "parts are")
                        )
                    }
                    many => format!(
                        "{made} Undo takes them all away. {} where two of them meet are left \
                         without a joint. The {} at them are selected: {next}",
                        count_of(many.len(), "place", "places"),
                        count_of(selected, "part", "parts")
                    ),
                }
            }
            Action::SelectJoint(joint) => {
                session.select_joint(joint)?;
                let picked = session.document().joint(joint).map_or_else(
                    || "Picked the joint.".to_owned(),
                    |held| {
                        chooser::picked_said(
                            &session.pair_names(held.meeting.parts()),
                            &session.kind_name(&held.kind),
                        )
                    },
                );
                format!(
                    "{picked} Both parts are selected and move together; Delete removes the \
                     joint."
                )
            }
            Action::SelectJoined => {
                let count = session.select_joined();
                format!("Selected everything joined: {count} parts.")
            }
            Action::RemoveJoint(joint) => {
                session.remove_joint(joint)?;
                "Removed the joint. Its parts are as they were.".to_owned()
            }
            Action::SwapJoint(joint) => {
                session.swap_joint(joint)?;
                "Swapped which part does what in the joint.".to_owned()
            }
            Action::FitAgain(joint) => {
                session.fit_again(joint)?;
                "Fitted the joint again to the way its parts now meet.".to_owned()
            }
            Action::SetJointValue(joint, key, value) => {
                let worked_out = value.is_none();
                if !session.set_joint_value(joint, key, value)? {
                    "Nothing was changed.".to_owned()
                } else if worked_out {
                    "The value is worked out again from the parts.".to_owned()
                } else {
                    "Changed the joint.".to_owned()
                }
            }
            Action::SelectAll => {
                session.select_all();
                selection_note(session)
            }
            Action::SelectNeighbour { forward, adding } => {
                session.select_neighbour(forward, adding);
                selection_note(session)
            }
            Action::SelectLayer(layer) => {
                session.select_layer(layer);
                layers::selected_said(session, layer)
            }
            Action::ClearSelection => {
                session.clear_selection();
                selection_note(session)
            }
            Action::SelectOnly(part) => {
                session.select_only(part);
                selection_note(session)
            }
            Action::ClickPart { part, adding } => {
                session.click_part(part, adding);
                selection_note(session)
            }
            Action::SelectForMenu(part) => {
                // A click that changes the selection says what is selected,
                // as a left click does. One on what is already selected
                // leaves the status line as it was.
                let before = session.selection().clone();
                session.select_for_menu(part);
                if *session.selection() == before {
                    return Ok(None);
                }
                selection_note(session)
            }

            Action::SetUnits(units) => {
                session.set_units(units)?;
                // What is typed in a field was typed in the old units.
                self.fields.forget_all();
                format!("Lengths are shown in {}.", units_name(units))
            }
            Action::FrameAll => {
                self.view.frame_all();
                "The view shows the whole project.".to_owned()
            }
            Action::ZoomIn => {
                self.view.zoom(KEY_ZOOM);
                return Ok(None);
            }
            Action::ZoomOut => {
                self.view.zoom(1.0 / KEY_ZOOM);
                return Ok(None);
            }
            Action::Hide => {
                let count = session.hide_selected()?;
                format!(
                    "{} out of sight. Show all brings {} back.",
                    count_parts(count),
                    if count == 1 { "it" } else { "them" }
                )
            }
            Action::Isolate => {
                let count = session.isolate_selected()?;
                format!(
                    "Only the selected parts are on show: {} out of sight. Show all brings \
                     them back.",
                    count_parts(count)
                )
            }
            Action::ShowAll => match session.show_all() {
                0 => "Every part is on show already.".to_owned(),
                count => format!("{} back in sight.", count_parts(count)),
            },
            Action::SetXRay(on) => {
                self.switches.xray = on;
                if on {
                    "X-ray: parts are see-through and show every edge. Parts can still be \
                     clicked."
                        .to_owned()
                } else {
                    "X-ray is off: parts are solid.".to_owned()
                }
            }
            Action::SetJointMarks(on) => {
                self.switches.joint_marks = on;
                if on {
                    "The joints' marks are shown. Click one to pick its joint.".to_owned()
                } else {
                    "The joints' marks are taken away. No joint can be clicked until they \
                     are shown again."
                        .to_owned()
                }
            }
            Action::SetSeveral(on) => {
                self.switches.several = on;
                if on {
                    "Select several: each click adds a part or takes it away.".to_owned()
                } else {
                    "Select several is off: a click selects one part.".to_owned()
                }
            }
            Action::SetOwnFileDialog(on) => {
                self.files.set_own_only(on);
                self.switches.own_file_dialog = self.files.own_only();
                if on {
                    "Kerf's own file dialog is used from now on.".to_owned()
                } else {
                    "Kerf asks the desktop for its file chooser from now on.".to_owned()
                }
            }
            Action::SetLift(on) => {
                self.switches.lift = on;
                if on {
                    "Lift: a drag on a part lifts it or lowers it, and moves it nowhere else."
                        .to_owned()
                } else {
                    "Lift is off: a drag on a part moves it across the floor.".to_owned()
                }
            }
            Action::SetMeasure(on) => {
                self.measuring = if on {
                    self.joining = Joining::Off;
                    self.measuring.start()
                } else {
                    self.measuring.cancel()
                };
                self.switches.measure = on;
                if on {
                    MEASURE_FIRST.to_owned()
                } else {
                    MEASURE_PUT_AWAY.to_owned()
                }
            }
            Action::MeasureAt(point) => {
                self.measuring = self.measuring.click(point);
                match self.measuring {
                    Measuring::From(_) => MEASURE_SECOND.to_owned(),
                    Measuring::Between(from, to) => {
                        measuring::said(from, to, session.document().units())
                    }
                    Measuring::Off | Measuring::First => return Ok(None),
                }
            }
            Action::AddLayerToSelection(layer) => {
                session.add_layer_to_selection(layer);
                selection_note(session)
            }

            Action::AddStock(stock) => {
                let part = session.add_offered(&stock)?;
                self.view.reveal(part);
                added_note(session, part)
            }
            Action::Commit(change) => {
                let said = change.said.clone();
                if session.commit(*change)? {
                    said
                } else {
                    // The drag ended where it began.
                    "Nothing was changed.".to_owned()
                }
            }
            Action::Duplicate => {
                let count = session.duplicate_selected()?;
                if let Some(copy) = session.selection().first() {
                    self.view.reveal(*copy);
                }
                match count {
                    1 => "Made a copy beside the part. The copy is selected.".to_owned(),
                    count => {
                        format!("Made {count} copies beside the parts. The copies are selected.")
                    }
                }
            }
            Action::Mirror(across) => {
                let count = session.mirror_selected(across)?;
                if let Some(copy) = session.selection().first() {
                    self.view.reveal(*copy);
                }
                format!(
                    "Mirrored {} {}. The {} selected.",
                    count_parts(count),
                    offers::mirror_words(across)
                        .trim_start_matches("Mirror ")
                        .to_owned(),
                    if count == 1 { "copy is" } else { "copies are" }
                )
            }
            Action::OpenArray => {
                session.require_selection()?;
                self.dialog = Dialog::Array(array::Asked::opening(session));
                return Ok(None);
            }
            Action::Array { count, step, along } => {
                let made = session.array_selected(count, step, along)?;
                self.dialog = Dialog::None;
                // The last copy is the farthest: the view backs off to take
                // the row in if it runs out of sight.
                if let Some(last) = session.selection().last() {
                    self.view.reveal(*last);
                }
                format!(
                    "Made {} along {}. The copies are selected with the parts they copy.",
                    count_parts(made),
                    axis_name(along)
                )
            }
            Action::Group => {
                let count = session.group_selected()?;
                format!(
                    "Grouped {count} parts. A click on one selects them all; a second click \
                     the one."
                )
            }
            Action::Ungroup => {
                let count = session.ungroup_selected()?;
                format!("Took {} out of {{their}} group.", count_parts(count))
                    .replace("{their}", if count == 1 { "its" } else { "their" })
            }
            Action::QuarterTurn(about, quarters) => {
                session.turn_selected(about, Angle::from_degrees(90).times(quarters))?;
                let back = if quarters < 0 { " back" } else { "" };
                format!("Turned a quarter turn{back} about {}.", axis_name(about))
            }
            Action::TurnBy(about, angle) => {
                session.turn_selected(about, angle)?;
                format!("Turned {} about {}.", show_angle(angle), axis_name(about))
            }
            Action::SquareUp => match session.square_up_selected()? {
                0 => "Every selected part stands square already.".to_owned(),
                1 => "Squared the part up.".to_owned(),
                count => format!("Squared {count} parts up."),
            },

            Action::RenamePart(part, name) => {
                session.rename_part(part, &name)?;
                "Renamed the part.".to_owned()
            }
            Action::SetLength(part, length) => {
                session.set_length(part, length)?;
                "Changed the length.".to_owned()
            }
            Action::SetSide(part, side, size) => {
                session.set_side(part, side, size)?;
                format!("Changed the {side}.")
            }
            Action::UseStockSize(part, side) => {
                session.use_stock_size(part, side)?;
                properties::back_to_stock_said(session.document(), part, side)
            }
            Action::SetPosition(part, axis, to) => {
                session.set_position(part, axis, to)?;
                "Moved the part.".to_owned()
            }
            Action::SetSpecies(wood) => {
                session.set_species(&wood)?;
                "Changed the wood.".to_owned()
            }
            Action::SetDefaultWood(wood) => {
                session.set_default_wood(&wood)?;
                menu::default_wood_said(session)
            }
            Action::MoveToLayer(layer) => {
                session.move_selected_to_layer(layer)?;
                "Moved to the layer.".to_owned()
            }

            Action::AddLayer => {
                session.add_layer()?;
                "Added a layer. New parts go to it.".to_owned()
            }
            Action::RemoveLayer(layer) => {
                session.remove_layer(layer)?;
                "Removed the layer.".to_owned()
            }
            Action::RenameLayer(layer, name) => {
                session.rename_layer(layer, &name)?;
                "Renamed the layer.".to_owned()
            }
            Action::SetVisibility(layer, visibility) => {
                session.set_visibility(layer, visibility)?;
                match visibility {
                    kerf_core::Visibility::Shown => "The layer is shown.",
                    kerf_core::Visibility::Ghosted => {
                        "The layer is a ghost: it can be seen and cannot be picked."
                    }
                    kerf_core::Visibility::Hidden => "The layer is hidden.",
                }
                .to_owned()
            }
            Action::SetLocked(layer, locked) => {
                session.set_locked(layer, locked)?;
                if locked {
                    "The layer is locked: its parts cannot be changed.".to_owned()
                } else {
                    "The layer is unlocked.".to_owned()
                }
            }
            Action::MoveLayer(layer, shift) => {
                session.move_layer(layer, shift)?;
                "Reordered the layers.".to_owned()
            }
            Action::MakeCurrent(layer) => {
                session.set_current_layer(layer)?;
                "New parts go to that layer.".to_owned()
            }

            Action::ShowPage(page) => {
                if page != Page::Model {
                    // The view goes out of sight: a drag in it ends as
                    // Escape ends it.
                    self.view.let_go();
                }
                self.shop.page = page;
                return Ok(None);
            }
            Action::CoverParts(cover) => {
                self.shop.choose_cover(cover);
                return Ok(None);
            }
            Action::TickLayer(layer, ticked) => {
                self.shop.tick(layer, ticked);
                return Ok(None);
            }
            Action::SelectParts(parts) => {
                session.select_parts(&parts);
                selection_note(session)
            }
            Action::SetSaw(saw) => {
                if session.set_saw(saw)? {
                    let units = session.document().units();
                    format!(
                        "The layouts are for a {}.",
                        kerf_io::shop::words::saw(units, saw)
                    )
                } else {
                    "Nothing was changed.".to_owned()
                }
            }
            Action::SetStockLengths(stock, lengths) => {
                let empty = lengths.is_empty();
                if !session.set_stock_lengths(&stock, lengths)? {
                    "Nothing was changed.".to_owned()
                } else if empty {
                    "No lengths are listed for that stock now.".to_owned()
                } else {
                    "Changed the lengths that stock is sold in.".to_owned()
                }
            }
            Action::SaveList(list) => {
                if let Some(exporting) = self.exporting.as_ref().filter(|_| list.on_the_worker()) {
                    // Refused before the dialog opens, so that nobody picks
                    // a name for a file that will not be written.
                    return Err(SessionError::Busy(exporting.file.clone()));
                }
                self.ask_where_to_save_list(list);
                return Ok(None);
            }
        };
        Ok(Some(said))
    }

    // ----- New, Open, Save and closing ----------------------------------

    /// Starts on New, Open or Quit: asks about unsaved changes first if
    /// there are any, and otherwise goes on at once.
    fn begin(&mut self, ctx: &egui::Context, then: Intent) -> Option<String> {
        if self.session.is_changed() {
            self.dialog = Dialog::Unsaved { then };
            None
        } else {
            self.go_on(ctx, then)
        }
    }

    /// Does what the user was about to do, now that the changes are saved
    /// or are not wanted.
    fn go_on(&mut self, ctx: &egui::Context, then: Intent) -> Option<String> {
        self.dialog = Dialog::None;
        match then {
            Intent::New => match self.session.new_project() {
                Ok(()) => {
                    self.another_project();
                    Some("Started a new project.".to_owned())
                }
                Err(error) => {
                    self.status = Status::refused(error);
                    None
                }
            },
            Intent::Open => {
                let folder = self.dialog_folder();
                self.files.ask(Request::Open, &folder);
                self.dialog = Dialog::OpenFile;
                None
            }
            Intent::Quit => {
                if self.writing_holds_the_window() {
                    return None;
                }
                // The copy of unsaved work goes with the changes: they
                // are saved, or the user has said they are not wanted.
                if let Err(error) = self.session.close() {
                    self.status = Status::refused(error);
                }
                self.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                None
            }
        }
    }

    /// Saves the project to its file, or asks where if it has none. `then`
    /// is what to go on with once it is saved.
    fn save(
        &mut self,
        ctx: &egui::Context,
        then: Option<Intent>,
    ) -> Result<Option<String>, SessionError> {
        if self.session.path().is_none() {
            self.ask_where_to_save(then);
            return Ok(None);
        }
        self.session.save()?;
        let said = if self.view.is_changing() {
            // Saved in the middle of a drag: the file is the project as it
            // stands, and the drag goes on.
            format!("Saved {}, without the change in hand.", self.session.name())
        } else {
            format!("Saved {}.", self.session.name())
        };
        Ok(match then {
            Some(then) => self.go_on(ctx, then).or(Some(said)),
            None => Some(said),
        })
    }

    fn ask_where_to_save(&mut self, then: Option<Intent>) {
        let name = match self.session.path() {
            Some(_) => self.session.name(),
            None => format!("{UNTITLED}.{}", kerf_io::EXTENSION),
        };
        let folder = self.dialog_folder();
        self.files.ask(Request::Save { name }, &folder);
        self.dialog = Dialog::SaveFile { then };
    }

    /// Opens the file dialog to export a list or the model, with a name
    /// made from the project's.
    fn ask_where_to_save_list(&mut self, list: Saved) {
        let name = list.file_name(&self.session.name());
        let folder = self.dialog_folder();
        self.files.ask(
            Request::Export {
                name,
                extension: list.extension(),
                heading: list.heading(),
            },
            &folder,
        );
        self.dialog = Dialog::SaveList { list };
    }

    /// Exports to `file`: a list for a spreadsheet at once, as the lists
    /// stand now; the lists as PDF or the model handed to the worker, as
    /// the project stands now. A project file is never written over this
    /// way.
    fn save_list(&mut self, list: Saved, file: &Path) -> Result<Option<String>, SessionError> {
        if files::has_extension(file, kerf_io::EXTENSION) {
            return Err(SessionError::NotAnExport(file.to_owned()));
        }
        let name = file.file_name().map_or_else(
            || file.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        // A list for a spreadsheet is written at once, here, so it goes
        // through while the worker writes another file.
        if let Some(exporting) = self.exporting.as_ref().filter(|_| list.on_the_worker()) {
            return Err(SessionError::Busy(exporting.file.clone()));
        }
        let document = self.session.document().clone();
        let work = match list {
            Saved::CutList | Saved::ShoppingList => {
                let lists = self.shop.lists(&self.session);
                if let Some(text) = shop::csv(&self.session, lists, list) {
                    kerf_io::write_in_one_step(file, text.as_bytes())?;
                }
                return Ok(Some(format!("Saved {} as {name}.", list.said())));
            }
            Saved::Lists => {
                let lists = self.shop.lists(&self.session).clone();
                let title = kerf_io::export::words::lists_title(
                    &document,
                    &shop::stem(&self.session.name()),
                    lists.scope(),
                );
                crate::export::lists(document, title, lists, file.to_owned())
            }
            Saved::ThreeMf | Saved::Stl => {
                let derived = self.session.derived().clone();
                let kept = crate::export::kept_meshes(&derived, |solid| self.shaper.mesh(solid));
                crate::export::model(document, derived, kept, list, file.to_owned())
            }
        };
        self.errands += 1;
        let exporting = Exporting {
            number: self.errands,
            file: name,
        };
        self.shaper.send_errand(crate::shaper::Errand {
            number: exporting.number,
            work,
        });
        let said = exporting.said();
        self.exporting = Some(exporting);
        Ok(Some(said))
    }

    /// Takes the answer of the export under way, if it has come, and says
    /// what it did or why it did not.
    fn take_export(&mut self) {
        let Some(exporting) = &self.exporting else {
            return;
        };
        let done = match self.shaper.take_errand(exporting.number) {
            Some(done) => done,
            // No answer will come from a worker that has stopped.
            None if self.shaper.gone() => Err(format!(
                "{} was not written: {}",
                exporting.file,
                crate::shaper::WORKER_STOPPED
            )),
            None => return,
        };
        self.exporting = None;
        self.status = match done {
            Ok(said) => Status::did(said),
            Err(why) => Status::refused(why),
        };
    }

    /// The folder the file dialog opens in: the one it was last used in,
    /// or the project's own, or the user's home.
    fn dialog_folder(&self) -> PathBuf {
        self.folder
            .clone()
            .or_else(|| {
                self.session
                    .path()
                    .and_then(Path::parent)
                    .map(Path::to_owned)
            })
            .unwrap_or_else(files::starting_folder)
    }

    /// Puts the window in order for another project: nothing typed is
    /// kept, and the view frames the project whole.
    fn another_project(&mut self) {
        self.fields.forget_all();
        self.shop.another_project();
        self.view.frame_all();
    }

    /// The user asked the window to close, by its close button or the
    /// window manager. With changes that are not saved, the close is put
    /// off and the question is asked.
    /// Whether an export being written keeps the window open. The close is
    /// refused in words, as a second export is, so that no export is lost
    /// without a word and no half-written file is left beside its place.
    fn writing_holds_the_window(&mut self) -> bool {
        let Some(exporting) = &self.exporting else {
            return false;
        };
        self.status = Status::refused(SessionError::WritingOnClose(exporting.file.clone()));
        true
    }

    fn hear_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        // The app is closing itself, or stopping for a fault: a copy of
        // unsaved work stays where it is, to be offered next time.
        if self.asked_to_close || self.outcome.failed() {
            return;
        }
        if self.writing_holds_the_window() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.request_repaint();
            return;
        }
        if self.may_close {
            return;
        }
        if !self.session.is_changed() {
            if let Err(error) = self.session.close() {
                self.status = Status::refused(error);
            }
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        // A file dialog that is open is left open: the user is in the
        // middle of saving.
        if !self.files.is_open() {
            self.dialog = Dialog::Unsaved { then: Intent::Quit };
        }
        ctx.request_repaint();
    }

    // ----- What is open over the window ---------------------------------

    /// Draws whatever is open over the window and acts on the answer.
    fn show_dialog(&mut self, ctx: &egui::Context) {
        // The chooser for several parts, closed however it was, wants
        // nothing more of its worker.
        if !matches!(self.dialog, Dialog::JoinSeveral { .. }) && self.places.is_asked() {
            self.places.forget();
        }
        match self.dialog.clone() {
            Dialog::None => {}
            Dialog::Unsaved { then } => {
                let Some(answer) = dialogs::unsaved(ctx, &self.session.name(), then) else {
                    return;
                };
                self.dialog = Dialog::None;
                let said = match answer {
                    Answer::Cancel => None,
                    Answer::Discard => self.go_on(ctx, then),
                    Answer::Save => match self.save(ctx, Some(then)) {
                        Ok(said) => said,
                        Err(error) => {
                            self.status = Status::refused(error);
                            None
                        }
                    },
                };
                if let Some(said) = said {
                    self.status = Status::did(said);
                }
                ctx.request_repaint();
            }
            Dialog::OpenFile | Dialog::SaveFile { .. } | Dialog::SaveList { .. } => {
                self.show_file_dialog(ctx);
            }
            Dialog::Recovery => {
                let Some(answer) = dialogs::recovery(ctx, &self.left_behind) else {
                    return;
                };
                self.answer_recovery(answer);
                ctx.request_repaint();
            }
            Dialog::Array(mut asked) => {
                let answer = array::show(
                    ctx,
                    &self.session,
                    &mut asked,
                    &mut self.array_checked,
                    self.view.room(),
                );
                if answer.is_some() {
                    self.array_checked.forget();
                }
                match answer {
                    None => {
                        if self.dialog != Dialog::Array(asked.clone()) {
                            self.dialog = Dialog::Array(asked);
                            ctx.request_repaint();
                        }
                    }
                    Some(array::Answer::Cancel) => {
                        self.dialog = Dialog::None;
                        ctx.request_repaint();
                    }
                    Some(array::Answer::Make(count, step, along)) => self.carry_out(
                        ctx,
                        Asked {
                            action: Action::Array { count, step, along },
                            field: None,
                        },
                    ),
                }
            }
            Dialog::Join {
                parts,
                offers,
                unfit_open,
            } => {
                self.keep_pictures(ctx);
                // Worked out when the chooser opened. Should the project
                // change under it, it is worked out again, once.
                let fresh = offers.revision != self.session.revision();
                let offers = if fresh {
                    Arc::new(chooser::PairOffers::work_out(&self.session, parts))
                } else {
                    offers
                };
                let mut fold = unfit_open;
                let chosen = chooser::show(
                    ctx,
                    &self.session,
                    parts,
                    &offers.offers,
                    &self.joint_pictures,
                    &mut fold,
                );
                match chosen {
                    // The fold opened or closed: kept for as long as this
                    // chooser is open.
                    None if fresh || fold != unfit_open => {
                        self.dialog = Dialog::Join {
                            parts,
                            offers,
                            unfit_open: fold,
                        };
                        ctx.request_repaint();
                    }
                    None => {}
                    Some(Chosen::Cancel) => {
                        self.dialog = Dialog::None;
                        ctx.request_repaint();
                    }
                    Some(Chosen::Kind { key, entry }) => self.carry_out(
                        ctx,
                        Asked {
                            action: Action::Join(key, entry),
                            field: None,
                        },
                    ),
                }
            }
            Dialog::JoinSeveral {
                parts,
                found,
                unfit_open,
                pending,
            } => {
                self.keep_pictures(ctx);
                // Worked out on the worker, and kept, so that joining uses
                // what is shown. What was found for a project that has
                // changed under the chooser is dropped, and asked for again.
                let now = self.session.revision();
                let mut fresh = found.clone();
                if !fresh.is_for(now) {
                    fresh = self
                        .places
                        .take()
                        .filter(|answer| answer.is_for(now))
                        .unwrap_or(Found::Working);
                    if fresh == Found::Working {
                        self.places.ask(&self.session, &parts);
                    }
                }
                // A kind chosen while the places were asked for again is
                // joined once the answer for the present state is in, by
                // that answer. A fault in working it out drops the choice,
                // and the chooser says why.
                let still = match (&fresh, pending.clone()) {
                    (Found::Ready(_), Some((key, entry))) => {
                        self.dialog = Dialog::JoinSeveral {
                            parts,
                            found: fresh,
                            unfit_open,
                            pending: None,
                        };
                        self.carry_out(
                            ctx,
                            Asked {
                                action: Action::JoinAll(key, entry),
                                field: None,
                            },
                        );
                        ctx.request_repaint();
                        return;
                    }
                    (Found::Failed(..), Some(_)) => None,
                    (_, kept) => kept,
                };
                // The sentence that says it is working waits a moment: most
                // answers come before it would be read.
                let say_working = if fresh == Found::Working {
                    let now = ctx.input(|input| input.time);
                    let waited = now - *self.working_since.get_or_insert(now);
                    let left = SAY_WORKING_AFTER.as_secs_f64() - waited;
                    if left > 0.0 {
                        ctx.request_repaint_after(Duration::from_secs_f64(left));
                    }
                    left <= 0.0
                } else {
                    self.working_since = None;
                    false
                };
                let mut fold = unfit_open;
                let chosen = chooser::show_several(
                    ctx,
                    &self.session,
                    &parts,
                    &fresh,
                    say_working,
                    &self.joint_pictures,
                    &mut fold,
                );
                match chosen {
                    None if fresh != found || fold != unfit_open || still != pending => {
                        self.dialog = Dialog::JoinSeveral {
                            parts,
                            found: fresh,
                            unfit_open: fold,
                            pending: still,
                        };
                        ctx.request_repaint();
                    }
                    None => {}
                    Some(Chosen::Cancel) => {
                        // Nothing more is wanted of the worker: it gives up
                        // what it is working on.
                        self.places.forget();
                        self.dialog = Dialog::None;
                        ctx.request_repaint();
                    }
                    Some(Chosen::Kind { key, entry }) => {
                        // Joining reads what the chooser drew the choice
                        // from, which may have come in this frame.
                        self.dialog = Dialog::JoinSeveral {
                            parts,
                            found: fresh,
                            unfit_open: fold,
                            pending: None,
                        };
                        self.carry_out(
                            ctx,
                            Asked {
                                action: Action::JoinAll(key, entry),
                                field: None,
                            },
                        );
                    }
                }
            }
        }
    }

    /// Asks for the picture of each kind of joint, and of each of its named
    /// entries, that has not been asked for, and keeps each that has come
    /// as a texture the chooser shows.
    fn keep_pictures(&mut self, ctx: &egui::Context) {
        crate::joint_pictures::ask_all(&mut self.shaper, &self.session);
        let keys: Vec<String> = self
            .session
            .registry()
            .kinds()
            .flat_map(crate::joint_pictures::pictures_of)
            .map(|(key, _)| key)
            .collect();
        for key in keys {
            if self.joint_pictures.contains_key(&key) {
                continue;
            }
            match self.shaper.picture(&key) {
                Some(Ok(image)) => {
                    let size = [image.size.width as usize, image.size.height as usize];
                    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &image.rgba);
                    let texture = ctx.load_texture(
                        format!("kerf joint picture {key}"),
                        picture,
                        egui::TextureOptions::LINEAR,
                    );
                    self.joint_pictures
                        .insert(key, crate::chooser::Picture::Drawn(texture));
                }
                // A picture that could not be drawn says so in its frame,
                // and is not asked for again: it would fail the same way.
                Some(Err(why)) => {
                    self.joint_pictures
                        .insert(key, crate::chooser::Picture::Failed(why.clone()));
                }
                None => {}
            }
        }
    }

    fn show_file_dialog(&mut self, ctx: &egui::Context) {
        let reply = self.files.show(ctx);
        // Before what came of the answer, which is said after it.
        if let Some(news) = self.files.take_news() {
            self.status = match news {
                files::News::Said(said) => Status::did(said),
                files::News::Refused(why) => Status::refused(why),
            };
            ctx.request_repaint();
        }
        let chosen = match reply {
            Reply::Waiting => return,
            Reply::Closed | Reply::Cancelled => None,
            Reply::Chosen(file) => Some(file),
        };
        let asked_for = std::mem::replace(&mut self.dialog, Dialog::None);
        ctx.request_repaint();
        let Some(file) = chosen else {
            return;
        };
        if let Some(folder) = file.parent() {
            self.folder = Some(folder.to_owned());
        }
        let done = match asked_for {
            Dialog::OpenFile => self.session.open(&file).map(|()| {
                self.another_project();
                Some(format!("Opened {}.", self.session.name()))
            }),
            Dialog::SaveFile { then } => self.session.save_as(&file).map(|()| {
                let said = format!("Saved {}.", self.session.name());
                match then {
                    Some(then) => self.go_on(ctx, then).or(Some(said)),
                    None => Some(said),
                }
            }),
            Dialog::SaveList { list } => self.save_list(list, &file),
            Dialog::None
            | Dialog::Unsaved { .. }
            | Dialog::Recovery
            | Dialog::Join { .. }
            | Dialog::JoinSeveral { .. }
            | Dialog::Array(_) => Ok(None),
        };
        match done {
            Ok(Some(said)) => self.status = Status::did(said),
            Ok(None) => {}
            Err(error) => self.status = Status::refused(error),
        }
    }

    fn answer_recovery(&mut self, answer: Recovery) {
        match answer {
            Recovery::Leave => {
                self.dialog = Dialog::None;
                self.status =
                    Status::did("The copies are kept. Kerf offers them again when it next starts.");
            }
            Recovery::Open(place) => {
                let Some(copy) = self.left_behind.get(place).cloned() else {
                    return;
                };
                match self.session.open_recovered(&copy) {
                    Ok(()) => {
                        self.left_behind.remove(place);
                        self.dialog = Dialog::None;
                        self.another_project();
                        self.status = Status::did(format!(
                            "Opened the copy of {}. Save it to keep it.",
                            self.session.name()
                        ));
                    }
                    // The copy stays in the list, to be discarded.
                    Err(error) => self.status = Status::refused(error),
                }
            }
            Recovery::Discard(place) => {
                let Some(copy) = self.left_behind.get(place).cloned() else {
                    return;
                };
                match self.session.discard_recovered(&copy) {
                    Ok(()) => {
                        self.left_behind.remove(place);
                        self.status = Status::did("Discarded the copy.");
                        if self.left_behind.is_empty() {
                            self.dialog = Dialog::None;
                        }
                    }
                    Err(error) => self.status = Status::refused(error),
                }
            }
        }
    }

    // ----- Each frame ---------------------------------------------------

    /// Writes a copy of unsaved work if one is due, removes the copy once
    /// nothing is unsaved, and asks to be woken when the next will be due.
    fn keep_a_copy(&mut self, ctx: &egui::Context) {
        let now = self.started.elapsed();
        if let Err(error) = self.session.autosave_if_due(now) {
            self.status = if self.session.is_changed() {
                Status::refused(format_args!(
                    "a copy of your unsaved work could not be kept: {error}"
                ))
            } else {
                Status::refused(format_args!(
                    "the copy of the changes you undid could not be removed, and Kerf will \
                     offer it when it next starts: {error}"
                ))
            };
        }
        if let Some(wait) = self.session.next_copy_due_in(now) {
            ctx.request_repaint_after(wait.min(LONGEST_NAP));
        }
    }

    /// Gives the window its title, when the title has changed.
    fn keep_the_title(&mut self, ctx: &egui::Context) {
        let title = Self::window_title(&self.session);
        if self.title.as_ref() != Some(&title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = Some(title);
        }
    }

    /// Draws the panels and the view, and gathers what the user asked for.
    /// `nothing_open` says that no dialog, menu or list of choices is open,
    /// so the keys that move the view are the view's.
    fn show_window(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Actions,
        nothing_open: bool,
    ) -> Result<(), AppError> {
        let Self {
            session,
            view,
            shaper,
            joint_change,
            fields,
            library,
            shop,
            turn,
            status,
            in_passing,
            exporting,
            switches,
            joining,
            measuring,
            dialog,
            array_checked,
            ..
        } = self;
        let session: &Session = session;
        let now = Now {
            session,
            page: shop.page,
            switches: *switches,
            joining: *joining != Joining::Off,
        };

        egui::Panel::top("kerf menu bar").show(ui, |ui| {
            menu::show_bar(ui, &now, actions);
        });
        egui::Panel::top("kerf toolbar").show(ui, |ui| {
            toolbar::show(ui, &now, actions);
        });
        egui::Panel::bottom("kerf status line").show(ui, |ui| {
            status::show_line(
                ui,
                &now,
                status,
                exporting.as_ref().map(Exporting::said),
                actions,
            );
        });
        let mut hint = None;
        egui::Panel::left("kerf library")
            .resizable(true)
            .default_size(LIBRARY_WIDTH)
            .min_size(200.0)
            .show(ui, |ui| {
                hint = library::show_panel(ui, session, library, actions);
            });
        egui::Panel::right("kerf properties and layers")
            .resizable(true)
            .default_size(SIDE_WIDTH)
            .min_size(300.0)
            .show(ui, |ui| {
                egui::Panel::bottom("kerf layers")
                    .resizable(true)
                    .default_size(LAYERS_HEIGHT)
                    .min_size(120.0)
                    .show(ui, |ui| {
                        layers::show_panel(ui, &now, fields, actions);
                    });
                // The notices have a strip of their own, under the
                // properties. They come and go with the worker's answers,
                // whenever those arrive. When they stood above the
                // properties, every control there moved as they did, and a
                // click meant for one button could land on another.
                let said = notices::sentences(session, shaper);
                if !said.is_empty() {
                    egui::Panel::bottom("kerf notices")
                        .resizable(false)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("kerf notices")
                                .max_height(NOTICES_MOST)
                                // A strip starts one line high, and a list
                                // that scrolls takes what room it is given
                                // or egui's least, 64 points, so the strip
                                // stayed three lines high with room to
                                // spare above it. Its least is its most:
                                // the list still shrinks to fit less.
                                .min_scrolled_height(NOTICES_MOST)
                                .show(ui, |ui| notices::show(ui, &said));
                        });
                }
                egui::ScrollArea::vertical()
                    .id_salt("kerf properties")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // egui names a widget by how many came before it in
                        // its region and in the regions around it, and takes
                        // a click by that name. The notices come and go
                        // above, so without a name of their own the
                        // properties' buttons were renamed in the frame a
                        // notice went, and a click in that frame was lost.
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .scope_id(egui::Id::unique("kerf properties held")),
                            |ui| {
                                *joint_change =
                                    properties::show_panel(ui, &now, fields, turn, actions);
                            },
                        );
                    });
            });
        if let Some(hint) = hint {
            *status = Status::did(hint);
        }
        // While the array's dialog is open and what it holds is good, its
        // copies are shown as ghosts before they are made.
        let array_shown = match dialog {
            Dialog::Array(asked) => {
                array_checked.check(session, asked);
                array_checked.shown()
            }
            _ => None,
        };
        let ghosts: Option<BTreeSet<PartId>> =
            array_shown.map(|(_, copies, _)| copies.iter().copied().collect());
        let extras = Extras {
            shaper,
            joint_change: array_shown
                .map(|(command, _, _)| command)
                .or(joint_change.as_ref()),
            made: array_shown.map(|(_, _, made)| made),
            now: &now,
            measuring: *measuring,
            ghosted: ghosts.as_ref(),
        };
        let drawn = egui::CentralPanel::no_frame()
            .show(ui, |ui| {
                // The tabs stand over the middle only, so the panels round
                // it stay where they are whichever page is on show.
                egui::Panel::top("kerf pages").show(ui, |ui| {
                    lists::show_tabs(ui, shop.page, actions);
                });
                if shop.page == Page::Model {
                    view.show(ui, session, extras, actions, nothing_open)
                } else {
                    egui::CentralPanel::default_margins().show(ui, |ui| {
                        lists::show_page(ui, session, shop, fields, actions);
                    });
                    Ok(())
                }
            })
            .inner;
        if let Some(problem) = view.take_problem() {
            *status = Status::refused(problem);
        }
        // What a tool in the view has to say: a refusal or an ending once,
        // and otherwise what it is doing, for as long as it is doing it.
        if !view.is_changing() {
            *in_passing = None;
        }
        let said = view
            .take_told()
            .or_else(|| view.note())
            .map(|told| match told {
                Told::Did(what) => Status::did(what),
                Told::Refused(why) => Status::refused(why),
            })
            .map(|said| match in_passing {
                Some(first) => first.then(&said),
                None => said,
            });
        if let Some(said) = said.filter(|said| said != &*status) {
            *status = said;
            // The status line was drawn before the view was.
            ui.ctx().request_repaint();
        }
        drawn
    }

    /// Records why the app is stopping and asks the window to close.
    /// `main` prints the reason once the window has gone.
    ///
    /// Work that is not saved is copied first, at once, whatever the minute
    /// between copies says: nobody is asked about unsaved changes on this
    /// way out, and the next start offers the copy. If even that cannot be
    /// written, the reason says so too.
    fn stop(&mut self, ctx: &egui::Context, error: AppError) {
        let error = match self.session.copy_now(self.started.elapsed()) {
            Ok(_) => error,
            Err(no_copy) => AppError::NoLastCopy {
                reason: Box::new(error),
                copy: no_copy.to_string(),
            },
        };
        self.outcome.fail(error);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// With `--exit-after-frames`: asks the window to close once that many
    /// frames have been shown and every picture that was asked for is in
    /// its file. A picture takes as long as it takes, so the window may
    /// stay open for more frames than were asked for, and never fewer.
    fn close_when_finished(&mut self, ctx: &egui::Context) {
        let Some(wanted) = self.exit_after_frames else {
            return;
        };
        if self.asked_to_close || self.frames_shown < wanted || !self.pictures.done() {
            return;
        }
        self.asked_to_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// If a picture of the window is still to save, that is why the app is
    /// stopping.
    fn fail_if_a_picture_is_unsaved(&self) {
        if let Some(path) = self.pictures.unsaved() {
            self.outcome.fail(AppError::PictureNotSaved {
                frames: self.frames_shown,
                path: path.to_owned(),
            });
        }
    }
}

/// What a test may look at and meddle with.
#[cfg(test)]
impl KerfApp {
    /// How many key presses and pieces of typed text the window has heard.
    pub const fn keys_heard(&self) -> usize {
        self.keys_heard
    }

    /// How many times the array's dialog has worked its copies out.
    pub const fn array_works(&self) -> usize {
        self.array_checked.works
    }

    /// The project that is open.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The export the worker is writing, if one is.
    pub const fn exporting(&self) -> Option<&Exporting> {
        self.exporting.as_ref()
    }

    /// The project that is open, for a test to set a scene up with.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The 3D view.
    pub fn view(&self) -> &Viewport {
        &self.view
    }

    /// The pages of the window and the lists on them.
    pub fn shop(&self) -> &Shop {
        &self.shop
    }

    /// The worker for meshes and clashes, and what it has answered.
    pub fn shaper(&self) -> &Shaper {
        &self.shaper
    }

    /// The worker, for a test to plant a fault in.
    pub fn shaper_mut(&mut self) -> &mut Shaper {
        &mut self.shaper
    }

    /// When the chooser for several parts began to wait for its answer, in
    /// the window's own time, while it waits.
    pub const fn working_since(&self) -> Option<f64> {
        self.working_since
    }

    /// The worker that works out where joints fit among several parts.
    pub const fn places(&self) -> &crate::places::Places {
        &self.places
    }

    /// The change the joint's panel shows before it is made, if any.
    pub fn joint_change(&self) -> Option<&kerf_core::Command> {
        self.joint_change.as_ref()
    }

    /// Whether the chooser has every picture it shows, drawn or not: the
    /// worker has nothing more to send it.
    pub fn every_joint_picture_is_in(&self) -> bool {
        self.session
            .registry()
            .kinds()
            .flat_map(crate::joint_pictures::pictures_of)
            .all(|(key, _)| self.joint_pictures.contains_key(&key))
    }

    /// Whether the chooser has the picture of the kind `key`, drawn.
    pub fn has_joint_picture(&self, key: &str) -> bool {
        matches!(
            self.joint_pictures.get(key),
            Some(crate::chooser::Picture::Drawn(_))
        )
    }
    /// The window's switches.
    pub const fn switches(&self) -> Switches {
        self.switches
    }

    /// Where Join is in asking for its parts.
    pub const fn joining(&self) -> Joining {
        self.joining
    }

    /// Where the tape measure is.
    pub const fn measuring(&self) -> Measuring {
        self.measuring
    }

    /// How things stand, as the table of offers reads them.
    pub fn now(&self) -> Now<'_> {
        Now {
            session: &self.session,
            page: self.shop.page,
            switches: self.switches,
            joining: self.joining != Joining::Off,
        }
    }

    /// What is open over the window.
    pub fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    /// Puts `dialog` over the window, as a test needs it to be.
    #[cfg(test)]
    pub fn set_dialog(&mut self, dialog: Dialog) {
        self.dialog = dialog;
    }

    /// Carries out `action` at once, as a dialog's choice is carried out
    /// in the frame it is made: for a choice that no frame can show, such
    /// as one made in the frame the project changed under the chooser.
    /// Only a test may carry out an action outside a frame.
    #[cfg(test)]
    pub fn carry_out_now(&mut self, ctx: &egui::Context, action: Action) {
        self.carry_out(
            ctx,
            Asked {
                action,
                field: None,
            },
        );
    }

    /// What the status line says.
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// How many frames have been drawn.
    pub fn frames_shown(&self) -> u64 {
        self.frames_shown
    }

    /// The plan for pictures of the window, for a test to meddle with.
    pub fn pictures_mut(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    /// The first picture that was asked for and is not yet in its file.
    pub fn unsaved_picture(&self) -> Option<&Path> {
        self.pictures.unsaved()
    }
}

impl eframe::App for KerfApp {
    /// Runs before each frame is drawn, and also while the window is
    /// hidden and no frame is drawn at all.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.outcome.failed() {
            // Already stopping. The window closes after this frame.
            return;
        }
        // A lost device draws nothing and says nothing more. Without this
        // the window would stay open with the last picture in it.
        let reported = self.device_report.lock().take();
        if let Some(error) = reported {
            self.stop(ctx, error);
            return;
        }
        self.hear_close_request(ctx);
        self.keep_a_copy(ctx);
        if let Err(error) = self.pictures.advance(ctx, &mut self.view) {
            self.stop(ctx, error);
        }
        // A hidden window gets no frames, and may still be waiting for a
        // picture when its frames are up.
        self.close_when_finished(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut actions = Actions::default();
        #[cfg(test)]
        {
            self.keys_heard += ctx.input(|input| {
                input
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            egui::Event::Key { .. }
                                | egui::Event::Text(_)
                                | egui::Event::Paste(_)
                                | egui::Event::Copy
                                | egui::Event::Cut
                                | egui::Event::Ime(_)
                        ) || matches!(
                            event,
                            egui::Event::AccessKitActionRequest(request)
                                if matches!(
                                    request.action,
                                    egui::accesskit::Action::SetValue
                                        | egui::accesskit::Action::ReplaceSelectedText
                                )
                        )
                    })
                    .count()
            });
        }

        // The shortcuts act on the project only while the window is the
        // user's and no text is being typed. Escape with a dialog open is
        // the dialog's, in a field it is the field's, and with a menu or a
        // list of choices open it closes that.
        //
        // egui takes the keyboard out of a field at the start of the frame
        // in which Escape or Tab is pressed, before the app sees the key,
        // so a field that had the keyboard when the last frame ended counts
        // as being typed in.
        //
        // While a drag is under way in the view the keys are the drag's:
        // Escape gives it up, and what is typed is a size for it.
        //
        // Save and Save As are the exception to both: they are taken
        // whenever no dialog is open. A field that is being typed in is
        // read first, so that what it holds is in the file. In the middle
        // of a drag the project is saved as it stands, without the change
        // in hand, and the status line says so.
        let typing = ctx.text_edit_focused() || self.was_typing;
        // The file dialog holds the File menu's switch; the table reads it
        // here.
        self.switches.own_file_dialog = self.files.own_only();
        let no_dialog = self.dialog == Dialog::None;
        let nothing_open = no_dialog && !egui::Popup::is_any_open(&ctx);
        let save = no_dialog.then(|| shortcuts::take_save(&ctx)).flatten();
        if save.is_some() && typing {
            self.fields.enter_now();
        }
        // Join asks for parts only while there are parts it can be given.
        if let Joining::Second(first) = self.joining
            && !self.session.can_select(first)
        {
            self.joining = Joining::First;
        }
        // A dialog over the window, as New and Open bring, ends it too.
        if self.joining != Joining::Off
            && (self.session.document().parts().len() < 2 || self.dialog != Dialog::None)
        {
            self.joining = Joining::Off;
        }
        if nothing_open && !typing && !self.view.is_dragging() {
            let now = Now {
                session: &self.session,
                page: self.shop.page,
                switches: self.switches,
                joining: self.joining != Joining::Off,
            };
            if let Some(why) = shortcuts::take(&ctx, &now, &mut actions) {
                self.status = Status::refused(why);
            }
            let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
            // Escape leaves Join's asking first, then the tape measure, and
            // the selection with a further press.
            if escape && self.joining != Joining::Off {
                actions.push(Action::StopJoining);
            } else if escape && self.measuring.is_on() {
                actions.push(Action::SetMeasure(false));
            } else if escape && !self.session.selection().is_empty() {
                actions.push(Action::ClearSelection);
            }
        }
        if !no_dialog {
            // What is typed now is the dialog's, not a size for a drag.
            self.view.give_up();
        }
        // What the worker has finished since the last frame, and the check
        // for clashes of the project as it now is.
        self.shaper.take_answers();
        self.take_export();
        self.shaper.ask_clashes(
            self.session.revision(),
            self.session.document(),
            self.session.derived(),
        );

        if let Err(error) = self.show_window(ui, &mut actions, nothing_open) {
            self.stop(&ctx, error);
            return;
        }
        // After whatever a field handed over in this frame.
        if let Some(save) = save {
            actions.push(save);
        }
        self.show_dialog(&ctx);

        if !actions.is_empty() {
            for asked in actions.take() {
                self.carry_out(&ctx, asked);
            }
            // The panels were drawn before the change was made.
            ctx.request_repaint();
        }
        self.fields.end_frame();
        self.was_typing = ctx.text_edit_focused();
        self.keep_the_title(&ctx);

        // A widget may ask for its first try at a frame to be thrown away,
        // and egui then runs this again for the same frame. Only one of
        // those reaches the window, so a frame is counted once.
        let frame = ctx.cumulative_frame_nr();
        if self.counted_frame != Some(frame) {
            self.counted_frame = Some(frame);
            self.frames_shown += 1;
            self.outcome.frames_shown(self.frames_shown);
        }
        if self
            .exit_after_frames
            .is_some_and(|wanted| self.frames_shown < wanted)
        {
            // Nothing has changed, so egui would not draw again.
            ctx.request_repaint();
        }
        self.close_when_finished(&ctx);
    }

    fn on_exit(&mut self) {
        // The last frame's own drawing may have made the device report an
        // error after `logic` last looked. This runs before the window
        // library takes the device down, so shutting down cannot set it off.
        if let Some(error) = self.device_report.lock().take() {
            self.outcome.fail(error);
        }
        // The window was closed by hand, or by the window manager.
        self.fail_if_a_picture_is_unsaved();
    }
}

/// What the status line says when the app opens on a project with no parts.
pub const HOW_TO_START: &str =
    "To start, drag a stock from the library on the left into the view, or press its Add button.";

/// Gives the window its look.
pub(crate) fn set_the_look(ctx: &egui::Context) {
    // One look, whatever the desktop's setting: the 3D view's own colours
    // do not change with it.
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        // A list that goes on past the end of its panel shows a bar that
        // says so, without waiting for the pointer to find it.
        style.spacing.scroll = egui::style::ScrollStyle::solid();
    });
}

/// What is selected, for the status line.
fn selection_note(session: &Session) -> String {
    let selection = session.selection();
    let mut selected = selection.iter();
    match (selected.next(), selection.len()) {
        (None, _) => "Nothing is selected.".to_owned(),
        (Some(part), 1) => session.document().part(*part).map_or_else(
            || "1 part is selected.".to_owned(),
            |part| format!("{} is selected.", part.name),
        ),
        (Some(_), count) => format!("{count} parts are selected."),
    }
}

/// What to say when a part has been added from the library.
fn added_note(session: &Session, part: kerf_core::PartId) -> String {
    let document = session.document();
    let name = document
        .part(part)
        .map_or_else(|| part.to_string(), |part| part.name.clone());
    match document.layer_of(part) {
        // The part is there and cannot be seen: say so.
        Some(layer) if layer.visibility == kerf_core::Visibility::Hidden => format!(
            "Added {name} to {}, which is hidden. Show the layer to see the part.",
            layer.name
        ),
        Some(layer) => format!("Added {name} to {}.", layer.name),
        None => format!("Added {name}."),
    }
}

/// A units setting in the words of the status line.
const fn units_name(units: kerf_core::Units) -> &'static str {
    match units {
        kerf_core::Units::FractionalInches => "fractional inches",
        kerf_core::Units::DecimalInches => "decimal inches",
        kerf_core::Units::Millimetres => "millimetres",
    }
}

/// Has the device tell the app when it is lost and when it reports an error
/// that no one was waiting for, and wakes the app to hear it.
///
/// A device has one place for each of these, and the app owns the device,
/// so they are set here and nowhere else. The graphics library's own answer
/// to an error no one waits for is to panic. Its answer to a lost device is
/// to say nothing: every call after that succeeds and draws nothing
/// (`kerf_render::SceneRenderer::draw`).
fn listen_to_device(device: &wgpu::Device, ctx: &egui::Context) -> DeviceReport {
    let report = DeviceReport::default();

    let (lost, wake) = (Arc::clone(&report), ctx.clone());
    device.set_device_lost_callback(move |reason, message| {
        let said = one_line(&message);
        let detail = match (reason, said.is_empty()) {
            (wgpu::DeviceLostReason::Destroyed, true) => "it was shut down".to_owned(),
            (_, true) => "the driver gave no reason".to_owned(),
            (_, false) => said,
        };
        lost.lock().get_or_insert(AppError::DeviceLost(detail));
        wake.request_repaint();
    });

    let (failed, wake) = (Arc::clone(&report), ctx.clone());
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        failed.lock().get_or_insert(AppError::Gpu(one_line(&error)));
        wake.request_repaint();
    }));

    report
}

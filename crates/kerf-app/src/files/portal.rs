// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The desktop's own file chooser, asked for through the XDG desktop
//! portal (ADR 0019). Linux only.
//!
//! [`PortalDialog`] asks on a thread of its own, so the window stays live
//! while the desktop's chooser is open, and `show` looks for the answer
//! once a frame. The answer's arrival wakes the window.
//!
//! - A file chosen is the answer, with the extension added to a name that
//!   lacks it. If the name with the extension is a file that is there,
//!   Kerf's own dialog asks about replacing it: the desktop's chooser asked
//!   only about the name it saw.
//! - The chooser closed without a file is not a failure, whichever way it
//!   was closed: the portal answers "cancelled" for its Cancel button, and
//!   "other" both for a window closed by hand and for a backend that broke.
//!   This request ends, nothing opens, and the next request goes to the
//!   desktop's chooser again. If the chooser never showed, the status line
//!   says where the switch is.
//! - The desktop refusing the request (`NotAllowed`, its lockdown of files)
//!   ends this request and says why. Kerf's own dialog is not opened in its
//!   place.
//! - Anything else, from no bus to the portal leaving the bus while its
//!   chooser is open, opens Kerf's own dialog on the same request, says so
//!   in the status line, and turns on the File menu's switch "Use Kerf's
//!   own file dialog". The user can turn it off to try the desktop's
//!   chooser again.
//! - While it waits, the card over the window has a button that turns the
//!   switch on and opens Kerf's own dialog for this request, for a desktop
//!   whose chooser never shows. Escape stops waiting and ends this request
//!   only.
//!
//! The bus is handed in when the dialog is made: the session bus for the
//! app, a private bus's address for a test. Nothing here reads the
//! environment except through `zbus`'s own `session()`, which the app
//! alone asks for.

use std::ffi::OsStr;
use std::future::{Future, poll_fn};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::task::{Poll, Waker};
use std::time::Duration;

use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use ashpd::desktop::{Request as PortalRequest, ResponseError};
use ashpd::zbus;
use ashpd::zbus::export::futures_core::Stream;
use eframe::egui;

use super::browser::{has_extension, shown_name};
use super::in_app::{OPEN_HEADING, SAVE_HEADING};
use super::{FileDialog, InAppDialog, News, Reply, Request};

/// The portal's well-known name on the bus.
pub const PORTAL: &str = "org.freedesktop.portal.Desktop";

/// How long a call to the portal may take before Kerf gives up on it. The
/// first call may start the portal, which takes some seconds. The user's
/// own time with the chooser open is never counted.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// What the status line says while the desktop's chooser is open.
pub const CHOOSER_OPEN: &str = "The desktop's file chooser is open: choose the file there. \
                                Escape stops waiting.";
/// What the status line says when the desktop's chooser's Cancel button
/// closed it.
pub const CHOOSER_CANCELLED: &str = "The file chooser was closed. Nothing was chosen.";
/// What the status line says when the desktop's chooser closed without a
/// file some other way: its window closed, or it never showed.
pub const CHOOSER_CLOSED: &str = "The file chooser closed without a file. If it never showed, \
                                  turn on File > Use Kerf's own file dialog.";
/// What the status line says when Escape stops the wait.
pub const STOPPED_WAITING: &str =
    "Stopped waiting for the desktop's file chooser. Nothing was opened or saved.";
/// What the status line says first when the desktop's chooser could not be
/// used, before why.
pub const FELL_BACK: &str = "The desktop's file chooser could not be used, so Kerf's own file \
                             dialog is open, and File > Use Kerf's own file dialog is now on.";
/// What the status line says when the card's button opened Kerf's own.
pub const TURNED_TO_OWN: &str = "Kerf's own file dialog is open, and File > Use Kerf's own file \
                                 dialog is now on. Turn it off to try the desktop's chooser \
                                 again.";
/// What the button on the card says that gives up on the desktop's chooser.
pub const USE_OWN: &str = "Use Kerf's own file dialog";
/// The heading of the card shown over the window while the desktop's
/// chooser is open.
pub const WAITING_HEADING: &str = "Waiting for the desktop's file chooser";

/// The bus the portal is asked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bus {
    /// The user's session bus. The app's.
    Session,
    /// A bus at this address. A test's private bus.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the app asks on the session bus; tests on their own"
        )
    )]
    Address(String),
}

/// Where the portal is, and how long a call to it may take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// The bus.
    pub bus: Bus,
    /// How long one call may take: connecting, a property's read, the
    /// request itself. Not the user's time with the chooser open.
    ///
    /// A portal that hangs can take several of these before Kerf falls
    /// back, since `ashpd` reads a `version` property of the chooser and
    /// another of the request before it sends the request itself. The
    /// card's button and Escape give the wait up at any time.
    pub call_timeout: Duration,
}

impl Reach {
    /// The user's session bus, with [`CALL_TIMEOUT`].
    #[must_use]
    pub const fn session() -> Self {
        Self {
            bus: Bus::Session,
            call_timeout: CALL_TIMEOUT,
        }
    }
}

/// What the thread that asks the portal comes back with.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    /// The portal's URI of the file the user chose.
    Chosen(String),
    /// The user pressed the chooser's Cancel.
    Cancelled,
    /// The chooser ended without a file and said no more: its window was
    /// closed, or its backend broke.
    Closed,
    /// The desktop would not let Kerf choose a file, in its words.
    Refused(String),
    /// Why there is no answer, in words for the status line.
    Failed(String),
}

/// What the dialog is doing.
#[derive(Debug)]
enum State {
    /// Nothing is asked of the portal. Kerf's own dialog may be open.
    Idle,
    /// The portal has been asked and the answer has not come.
    Waiting(Waiting),
}

/// A request the portal has been asked and not yet answered.
#[derive(Debug)]
struct Waiting {
    answers: mpsc::Receiver<Answer>,
    request: Request,
    folder: PathBuf,
    /// Tells the thread to stop waiting. Its connection is dropped then,
    /// which the portal takes as the end of the request.
    stop: Stop,
}

/// What the user did on the card while the desktop's chooser is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnTheCard {
    /// Nothing yet.
    Nothing,
    /// Its button: Kerf's own dialog, for this request and from now on.
    UseOwn,
    /// Escape: stop waiting, and end this request.
    StopWaiting,
}

/// The desktop's file chooser, with Kerf's own dialog behind it.
#[derive(Debug)]
pub struct PortalDialog {
    /// The window's context, woken when an answer comes.
    ctx: egui::Context,
    reach: Reach,
    state: State,
    own: InAppDialog,
    /// The File menu's switch: every request goes to Kerf's own dialog.
    /// The user turns it, and a failure turns it on.
    own_only: bool,
    /// What to say in the status line, once.
    news: Option<News>,
}

impl Drop for PortalDialog {
    /// No thread or connection outlives the dialog.
    fn drop(&mut self) {
        if let State::Waiting(waiting) = &self.state {
            waiting.stop.stop();
        }
    }
}

impl PortalDialog {
    /// A dialog that asks the portal on `reach`, and wakes `ctx` when the
    /// answer comes.
    #[must_use]
    pub fn new(ctx: egui::Context, reach: Reach) -> Self {
        Self {
            ctx,
            reach,
            state: State::Idle,
            own: InAppDialog::default(),
            own_only: false,
            news: None,
        }
    }

    /// Whether the desktop's chooser is open and its answer awaited.
    #[cfg(test)]
    pub const fn is_waiting(&self) -> bool {
        matches!(self.state, State::Waiting(_))
    }

    /// Kerf's own dialog, which answers when the portal does not.
    #[cfg(test)]
    pub const fn own(&self) -> &InAppDialog {
        &self.own
    }

    fn say(&mut self, said: impl Into<String>) {
        self.news = Some(News::Said(said.into()));
    }

    /// Turns the switch on and opens Kerf's own dialog on the same
    /// request.
    fn fall_back(&mut self, request: Request, folder: &Path, why: &str) {
        self.own_only = true;
        self.own.ask(request, folder);
        // What it means first: the reason may be long, and the status line
        // shows the whole of it only when the pointer rests on it.
        self.say(format!("{FELL_BACK} Why: {why}."));
        self.ctx.request_repaint();
    }

    /// The answer to `request` once the user has chosen `file` in the
    /// desktop's chooser.
    fn chosen(&mut self, ctx: &egui::Context, request: &Request, file: PathBuf) -> Reply {
        let extension = match request {
            Request::Open => return Reply::Chosen(file),
            Request::Save { .. } => kerf_io::EXTENSION,
            Request::Export { extension, .. } => *extension,
        };
        if has_extension(&file, extension) {
            // The desktop's chooser asked before replacing it.
            return Reply::Chosen(file);
        }
        // Added to the name's own bytes, so that a name that is not text
        // is the name written.
        let mut named = file.into_os_string();
        named.push(".");
        named.push(extension);
        let file = PathBuf::from(named);
        if file.try_exists().unwrap_or(true) {
            // Nobody has been asked about this name.
            self.say(format!(
                "Kerf added .{extension} to the name, and \u{201c}{}\u{201d} is already \
                 there: Kerf asks before replacing it.",
                shown_name(&file)
            ));
            self.own.ask_before_replacing(request, &file);
            return self.own.show(ctx);
        }
        Reply::Chosen(file)
    }
}

impl FileDialog for PortalDialog {
    fn ask(&mut self, request: Request, folder: &Path) {
        if self.own_only {
            self.own.ask(request, folder);
            return;
        }
        // The window asks for one file at a time, so this is not expected;
        // the earlier request is given up if it comes.
        if let State::Waiting(earlier) = &self.state {
            earlier.stop.stop();
        }
        let (answer, answers) = mpsc::channel();
        let stop = Stop::default();
        let asked = (
            self.reach.clone(),
            request.clone(),
            folder.to_owned(),
            stop.clone(),
            self.ctx.clone(),
        );
        let started = std::thread::Builder::new()
            .name("kerf file chooser".to_owned())
            .spawn(move || {
                let (reach, request, folder, stop, ctx) = asked;
                let said = async_io::block_on(ask_portal(&reach, &request, &folder, &stop));
                // Nobody listens once the window has stopped waiting.
                if answer.send(said).is_ok() {
                    ctx.request_repaint();
                }
            });
        match started {
            Ok(_) => {
                self.state = State::Waiting(Waiting {
                    answers,
                    request,
                    folder: folder.to_owned(),
                    stop,
                });
                self.say(CHOOSER_OPEN);
            }
            Err(error) => {
                self.state = State::Idle;
                self.fall_back(
                    request,
                    folder,
                    &format!("Kerf could not start the work of asking for it ({error})"),
                );
            }
        }
    }

    fn show(&mut self, ctx: &egui::Context) -> Reply {
        let State::Waiting(waiting) = &self.state else {
            return self.own.show(ctx);
        };
        let answer = match waiting.answers.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => match waiting_card(ctx) {
                OnTheCard::Nothing => return Reply::Waiting,
                OnTheCard::StopWaiting => {
                    waiting.stop.stop();
                    self.state = State::Idle;
                    self.say(STOPPED_WAITING);
                    ctx.request_repaint();
                    return Reply::Cancelled;
                }
                OnTheCard::UseOwn => {
                    waiting.stop.stop();
                    let State::Waiting(waiting) = std::mem::replace(&mut self.state, State::Idle)
                    else {
                        // Matched as Waiting above, and nothing has changed
                        // it since.
                        return Reply::Waiting;
                    };
                    self.own_only = true;
                    self.own.ask(waiting.request, &waiting.folder);
                    self.say(TURNED_TO_OWN);
                    ctx.request_repaint();
                    return self.own.show(ctx);
                }
            },
            Err(mpsc::TryRecvError::Disconnected) => {
                Answer::Failed("the work of asking for it stopped without an answer".to_owned())
            }
        };
        let State::Waiting(waiting) = std::mem::replace(&mut self.state, State::Idle) else {
            // Matched as Waiting above, and nothing has changed it since.
            return Reply::Waiting;
        };
        ctx.request_repaint();
        match answer {
            Answer::Cancelled => {
                self.say(CHOOSER_CANCELLED);
                Reply::Cancelled
            }
            Answer::Closed => {
                self.say(CHOOSER_CLOSED);
                Reply::Cancelled
            }
            Answer::Refused(why) => {
                self.news = Some(News::Refused(format!(
                    "the desktop does not allow Kerf to choose a file ({why})."
                )));
                Reply::Cancelled
            }
            Answer::Failed(why) => {
                self.fall_back(waiting.request, &waiting.folder, &why);
                self.own.show(ctx)
            }
            Answer::Chosen(uri) => match file_of_uri(&uri) {
                Ok(file) => self.chosen(ctx, &waiting.request, file),
                Err(why) => {
                    self.fall_back(waiting.request, &waiting.folder, &why);
                    self.own.show(ctx)
                }
            },
        }
    }

    fn is_open(&self) -> bool {
        matches!(self.state, State::Waiting(_)) || self.own.is_open()
    }

    fn take_news(&mut self) -> Option<News> {
        self.news.take()
    }

    fn own_only(&self) -> Option<bool> {
        Some(self.own_only)
    }

    fn set_own_only(&mut self, own: bool) {
        self.own_only = own;
    }
}

/// Draws the card over the window that says the desktop's chooser is open,
/// with the way to Kerf's own and the way out. Says what the user did on
/// it.
fn waiting_card(ctx: &egui::Context) -> OnTheCard {
    let escape = ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let mut use_own = false;
    egui::Modal::new(egui::Id::unique(
        "kerf waiting for the desktop's file chooser",
    ))
    .show(ctx, |ui| {
        ui.set_width(400.0);
        ui.heading(WAITING_HEADING);
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                "Kerf has asked the desktop for its file chooser. Choose the file there; it \
                 may have opened behind this window.",
            )
            .wrap(),
        );
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                "If it does not show, use Kerf's own dialog instead. Escape stops waiting.",
            )
            .wrap(),
        );
        ui.add_space(8.0);
        use_own = ui
            .button(USE_OWN)
            .on_hover_text(
                "Stop waiting, and choose the file in Kerf's own dialog, now and from now on. \
                 File > Use Kerf's own file dialog turns it off again.",
            )
            .clicked();
    });
    if use_own {
        OnTheCard::UseOwn
    } else if escape {
        OnTheCard::StopWaiting
    } else {
        OnTheCard::Nothing
    }
}

// ----- The thread that asks the portal --------------------------------------

/// Asks the portal for a file, and waits for the answer: the user's choice,
/// a cancel, a failure, or the window's word to stop.
async fn ask_portal(reach: &Reach, request: &Request, folder: &Path, stop: &Stop) -> Answer {
    let asked = async {
        let connection = match connect(reach).await {
            Ok(connection) => connection,
            Err(why) => return Answer::Failed(why),
        };
        // The portal leaving the bus while its chooser is open would leave
        // the window waiting for ever. It is watched from before the
        // request is sent.
        let gone = match portal_gone(&connection).await {
            Ok(gone) => gone,
            Err(error) => return Answer::Failed(unreachable_said(&error)),
        };
        let sent = async {
            match send(request, folder, connection).await {
                Ok(request) => answered(&request),
                Err(error) => said_of(&error),
            }
        };
        first(sent, gone).await
    };
    first(asked, async {
        stop.wait().await;
        Answer::Failed("Kerf stopped waiting for it".to_owned())
    })
    .await
}

/// A connection of its own to the bus, so that the portal's request ends
/// when it is dropped. Building it may take no longer than one call.
async fn connect(reach: &Reach) -> Result<zbus::Connection, String> {
    let builder = match &reach.bus {
        Bus::Session => zbus::connection::Builder::session(),
        Bus::Address(address) => zbus::connection::Builder::address(address.as_str()),
    }
    .map_err(|error| no_bus_said(&error))?;
    let built = async {
        builder
            .method_timeout(reach.call_timeout)
            .build()
            .await
            .map_err(|error| no_bus_said(&error))
    };
    let timeout = reach.call_timeout;
    first(built, async move {
        async_io::Timer::after(timeout).await;
        Err("the desktop's message bus did not answer in time".to_owned())
    })
    .await
}

/// A future that ends when the portal leaves the bus.
async fn portal_gone(
    connection: &zbus::Connection,
) -> zbus::Result<impl Future<Output = Answer> + use<>> {
    let bus = zbus::fdo::DBusProxy::new(connection).await?;
    let changes = bus
        .receive_name_owner_changed_with_args(&[(0, PORTAL)])
        .await?;
    Ok(async move {
        let mut changes = pin!(changes);
        while let Some(change) = poll_fn(|cx| changes.as_mut().poll_next(cx)).await {
            // The owner that took the request left, or another took the
            // name from it: either way the request is gone with it. A name
            // that only gains an owner, as a portal started on demand does,
            // is not that.
            let lost = change
                .args()
                .is_ok_and(|args| args.old_owner().as_ref().is_some());
            if lost {
                return Answer::Failed(
                    "the desktop's portal stopped or was replaced while its chooser was open"
                        .to_owned(),
                );
            }
        }
        Answer::Failed("the connection to the desktop's message bus closed".to_owned())
    })
}

/// Sends the request for `request`, and waits for the portal's response.
///
/// No parent window is passed (`identifier` is left out). The portal allows
/// that, and the chooser is then not tied to Kerf's window, which stays
/// live anyway. X11 could pass the window's number; Wayland's handle needs
/// code the workspace's rule against `unsafe` does not allow.
async fn send(
    request: &Request,
    folder: &Path,
    connection: zbus::Connection,
) -> ashpd::Result<PortalRequest<SelectedFiles>> {
    let connection = Some(connection);
    match request {
        Request::Open => {
            SelectedFiles::open_file()
                .title(OPEN_HEADING)
                .filter(project_filter())
                .current_folder::<&Path>(folder)?
                .connection(connection)
                .send()
                .await
        }
        Request::Save { name } => {
            SelectedFiles::save_file()
                .title(SAVE_HEADING)
                .current_name(name.as_str())
                .filter(project_filter())
                .current_folder::<&Path>(folder)?
                .connection(connection)
                .send()
                .await
        }
        Request::Export {
            name,
            extension,
            heading,
        } => {
            SelectedFiles::save_file()
                .title(*heading)
                .current_name(name.as_str())
                .filter(
                    FileFilter::new(&format!("{} file", extension.to_uppercase()))
                        .glob(&format!("*.{extension}")),
                )
                .current_folder::<&Path>(folder)?
                .connection(connection)
                .send()
                .await
        }
    }
}

/// The filter for Kerf's project files.
fn project_filter() -> FileFilter {
    FileFilter::new("Kerf project").glob(&format!("*.{}", kerf_io::EXTENSION))
}

/// The answer in a response that has come.
fn answered(request: &PortalRequest<SelectedFiles>) -> Answer {
    match request.response() {
        Ok(files) => match files.uris().first() {
            Some(uri) => Answer::Chosen(uri.as_str().to_owned()),
            None => Answer::Failed("it answered without a file".to_owned()),
        },
        Err(error) => said_of(&error),
    }
}

/// An error from the portal, as an answer.
fn said_of(error: &ashpd::Error) -> Answer {
    match error {
        ashpd::Error::Response(ResponseError::Cancelled) => Answer::Cancelled,
        ashpd::Error::Response(ResponseError::Other) => Answer::Closed,
        ashpd::Error::Portal(ashpd::PortalError::NotAllowed(why)) => Answer::Refused(one_line(why)),
        ashpd::Error::PortalNotFound(_) => Answer::Failed(NO_CHOOSER.to_owned()),
        ashpd::Error::Zbus(error) | ashpd::Error::Portal(ashpd::PortalError::ZBus(error))
            if lacks_the_chooser(error) =>
        {
            Answer::Failed(NO_CHOOSER.to_owned())
        }
        ashpd::Error::Zbus(zbus::Error::MethodError(name, _, _))
        | ashpd::Error::Portal(ashpd::PortalError::ZBus(zbus::Error::MethodError(name, _, _)))
            if NOT_RUNNING.contains(&name.as_str()) =>
        {
            Answer::Failed("no desktop portal is running".to_owned())
        }
        ashpd::Error::Zbus(zbus::Error::InputOutput(error))
        | ashpd::Error::Portal(ashpd::PortalError::ZBus(zbus::Error::InputOutput(error)))
            if error.kind() == std::io::ErrorKind::TimedOut =>
        {
            Answer::Failed("the desktop's portal did not answer in time".to_owned())
        }
        ashpd::Error::NoResponse => {
            Answer::Failed("the connection to the desktop's message bus closed".to_owned())
        }
        other => Answer::Failed(unreachable_said(other)),
    }
}

/// What the bus answers when nothing owns the portal's name and nothing it
/// knows of can be started to own it.
const NOT_RUNNING: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// Why the chooser could not be used, when the portal is there and has no
/// file chooser.
const NO_CHOOSER: &str = "the desktop's portal has no file chooser";

/// Whether the portal answered that it serves no file chooser. A portal
/// built on GLib says so to the version's read, which `ashpd` reports as
/// [`ashpd::Error::PortalNotFound`]; others say so to the request itself.
fn lacks_the_chooser(error: &zbus::Error) -> bool {
    const NOT_SERVED: [&str; 3] = [
        "org.freedesktop.DBus.Error.UnknownInterface",
        "org.freedesktop.DBus.Error.UnknownMethod",
        "org.freedesktop.DBus.Error.UnknownObject",
    ];
    match error {
        zbus::Error::MethodError(name, _, _) => NOT_SERVED.contains(&name.as_str()),
        zbus::Error::FDO(error) => matches!(
            **error,
            zbus::fdo::Error::UnknownInterface(_)
                | zbus::fdo::Error::UnknownMethod(_)
                | zbus::fdo::Error::UnknownObject(_)
        ),
        _ => false,
    }
}

/// Why the desktop's message bus could not be reached, on one line.
fn no_bus_said(error: &dyn std::fmt::Display) -> String {
    let said = error.to_string();
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("the desktop's message bus could not be reached ({said})")
}

/// Words on one line, their runs of spaces and line breaks made one space.
fn one_line(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Why the portal could not be reached, on one line.
fn unreachable_said(error: &dyn std::fmt::Display) -> String {
    let said = error.to_string();
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("the desktop's portal could not be reached ({said})")
}

/// The path of a `file://` URI, its `%XX` escapes decoded.
///
/// # Errors
///
/// Why it is not a file on this computer, in words for the status line.
fn file_of_uri(uri: &str) -> Result<PathBuf, String> {
    let not_here =
        || format!("it gave back \u{201c}{uri}\u{201d}, which is not a file on this computer");
    let rest = uri.strip_prefix("file://").ok_or_else(not_here)?;
    // A host may be named only as this computer.
    let path = match rest.find('/') {
        Some(0) => rest,
        Some(at) if rest[..at].eq_ignore_ascii_case("localhost") => &rest[at..],
        _ => return Err(not_here()),
    };
    let bytes = decode_percents(path).ok_or_else(not_here)?;
    if bytes.contains(&0) {
        return Err(not_here());
    }
    Ok(PathBuf::from(OsStr::from_bytes(&bytes)))
}

/// `text` with each `%XX` turned into the byte it stands for. `None` for a
/// `%` that is not followed by two hexadecimal digits.
fn decode_percents(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        if byte == b'%' {
            let [high, low, ..] = *after else {
                return None;
            };
            let digit = |digit: u8| char::from(digit).to_digit(16);
            let value = digit(high)? * 16 + digit(low)?;
            bytes.push(u8::try_from(value).ok()?);
            rest = after.get(2..)?;
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    Some(bytes)
}

/// Whichever of `a` and `b` finishes first; the other is dropped.
async fn first<T>(a: impl Future<Output = T>, b: impl Future<Output = T>) -> T {
    let mut a = pin!(a);
    let mut b = pin!(b);
    poll_fn(|cx| {
        if let Poll::Ready(done) = a.as_mut().poll(cx) {
            return Poll::Ready(done);
        }
        b.as_mut().poll(cx)
    })
    .await
}

/// The window's word to the thread to stop waiting.
#[derive(Debug, Clone, Default)]
struct Stop(Arc<Mutex<Stopping>>);

#[derive(Debug, Default)]
struct Stopping {
    stopped: bool,
    waker: Option<Waker>,
}

impl Stop {
    /// Tells the thread to stop.
    fn stop(&self) {
        let mut stopping = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        stopping.stopped = true;
        if let Some(waker) = stopping.waker.take() {
            waker.wake();
        }
    }

    /// Ends once the thread has been told to stop.
    async fn wait(&self) {
        poll_fn(|cx| {
            let mut stopping = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if stopping.stopped {
                Poll::Ready(())
            } else {
                stopping.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_uri_is_a_path_with_its_escapes_decoded() {
        assert_eq!(
            file_of_uri("file:///home/me/Shop%20plans/bench.kerf"),
            Ok(PathBuf::from("/home/me/Shop plans/bench.kerf"))
        );
        assert_eq!(
            file_of_uri("file://localhost/tmp/a%25b.kerf"),
            Ok(PathBuf::from("/tmp/a%b.kerf"))
        );
        // UTF-8 escaped byte by byte: "é" is C3 A9.
        assert_eq!(
            file_of_uri("file:///tmp/caf%C3%A9.kerf"),
            Ok(PathBuf::from("/tmp/caf\u{e9}.kerf"))
        );
    }

    #[test]
    fn a_uri_that_is_not_a_file_here_is_refused_in_words() {
        for uri in [
            "https://example.org/bench.kerf",
            "file://elsewhere/tmp/bench.kerf",
            "file:///tmp/bad%2",
            "file:///tmp/bad%zz",
            "file:///tmp/nul%00here",
            "file:relative",
        ] {
            let why = file_of_uri(uri).expect_err(uri);
            assert!(why.contains("not a file on this computer"), "{uri}: {why}");
        }
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The desktop's file chooser, against a stand-in portal on a private bus
//! (ADR 0019). Linux only.
//!
//! Each test starts a `dbus-daemon` of its own, from `KERF_DBUS_DAEMON`,
//! on a socket in a folder of its own, and names that bus's address to the
//! dialog. Nothing here reads `DBUS_SESSION_BUS_ADDRESS` or reaches the
//! user's own bus. The stand-in is a `zbus` service on the private bus that
//! owns the portal's name and answers `org.freedesktop.portal.FileChooser`
//! as the portal specification says: it returns the request's handle, then
//! sends `Response` on it.
//!
//! The dialog is driven through [`FileDialog`] and `show`, a frame at a
//! time, on a bare egui context. One flow goes through the app's window.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ashpd::zbus;
use ashpd::zbus::export::futures_core::Stream as _;
use ashpd::zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::{Bench, Setup, keep};
use crate::app::{Dialog, Options};
use crate::files::portal::{
    self, Bus, CHOOSER_CANCELLED, CHOOSER_CLOSED, CHOOSER_OPEN, FELL_BACK, PortalDialog, Reach,
    STOPPED_WAITING, TURNED_TO_OWN, USE_OWN, WAITING_HEADING,
};
use crate::files::{Chooser, FileDialog, News, Reply, Request};
use crate::offers::{NO_OTHER_CHOOSER, OWN_FILE_DIALOG, Offer};
use crate::panels::status::NOT_DONE;
use crate::test_folder::TestFolder;

/// How long a test waits for an answer that should come, before it fails.
const PATIENCE: Duration = Duration::from_secs(10);
/// The call timeout the dialog is given in these tests.
const SHORT: Duration = Duration::from_millis(800);

// ----- The private bus -------------------------------------------------------

/// The daemon's process and its folder. Made before anything else can fail,
/// so that a test that fails on the way still stops the daemon and removes
/// the folder.
struct Daemon {
    child: Option<Child>,
    folder: PathBuf,
}

impl Daemon {
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A `dbus-daemon` of the test's own, stopped when the test ends.
struct PrivateBus {
    daemon: Daemon,
    address: String,
    /// What the daemon wrote to its standard error: every message it
    /// refused. Printed if the test fails.
    complaints: Arc<Mutex<String>>,
}

impl PrivateBus {
    fn start() -> Self {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let program = std::env::var_os("KERF_DBUS_DAEMON").unwrap_or_else(|| {
            panic!(
                "KERF_DBUS_DAEMON is not set. It names the dbus-daemon program these tests \
                 start a private bus with; `nix develop` and the flake's test check set it."
            )
        });
        // A Unix socket's path may be at most 108 bytes, so the folder's
        // name is short and it is put in /tmp if the system's temporary
        // folder is deep.
        let temporary = std::env::temp_dir();
        let base = if temporary.as_os_str().len() > 40 {
            PathBuf::from("/tmp")
        } else {
            temporary
        };
        let folder = base.join(format!(
            "kb{}-{}",
            std::process::id(),
            STARTED.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let mut daemon = Daemon {
            child: None,
            folder,
        };
        std::fs::create_dir_all(daemon.folder.join("sock")).expect("the bus's folder is made");
        let config = daemon.folder.join("bus.conf");
        std::fs::write(
            &config,
            format!(
                "<busconfig>\n  <listen>unix:dir={}</listen>\n  <policy \
                 context=\"default\">\n    <allow send_destination=\"*\"/>\n    <allow \
                 receive_sender=\"*\"/>\n    <allow own=\"*\"/>\n  </policy>\n</busconfig>\n",
                daemon.folder.join("sock").display()
            ),
        )
        .expect("the bus's config is written");
        let child = daemon.child.insert(
            Command::new(&program)
                .arg(format!("--config-file={}", config.display()))
                .args(["--nofork", "--print-address"])
                .env_clear()
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap_or_else(|error| panic!("{} does not start: {error}", program.display())),
        );
        let output = child.stdout.take().expect("its output is piped");
        let errors = child.stderr.take().expect("its errors are piped");
        let complaints = Arc::new(Mutex::new(String::new()));
        let heard = Arc::clone(&complaints);
        std::thread::spawn(move || {
            let mut text = String::new();
            let mut errors = errors;
            let _ = errors.read_to_string(&mut text);
            heard.lock().expect("the complaints").push_str(&text);
        });
        let mut address = String::new();
        BufReader::new(output)
            .read_line(&mut address)
            .expect("the daemon says its address");
        let address = address.trim().to_owned();
        assert!(
            address.starts_with("unix:"),
            "the daemon's address: {address:?}"
        );
        Self {
            daemon,
            address,
            complaints,
        }
    }

    /// The bus, as the dialog is told it, with a call timeout that waits
    /// for a slow machine.
    fn reach(&self) -> Reach {
        Reach {
            bus: Bus::Address(self.address.clone()),
            call_timeout: PATIENCE,
        }
    }

    /// The bus with a short call timeout, for a call that never answers.
    fn hasty_reach(&self) -> Reach {
        Reach {
            call_timeout: SHORT,
            ..self.reach()
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        self.daemon.stop();
        if std::thread::panicking() {
            // The daemon has stopped, so its errors are all written.
            std::thread::sleep(Duration::from_millis(50));
            eprintln!(
                "dbus-daemon said:\n{}",
                self.complaints
                    .lock()
                    .map(|said| said.clone())
                    .unwrap_or_default()
            );
        }
    }
}

// ----- The stand-in portal ---------------------------------------------------

/// One request the stand-in was sent, with the options the tests read.
#[derive(Debug, Clone)]
struct Call {
    method: String,
    title: String,
    current_name: Option<String>,
    current_folder: Option<PathBuf>,
    /// Each filter's label and its globs.
    filters: Vec<(String, Vec<String>)>,
    handle: OwnedObjectPath,
    /// The unique name of the connection that asked.
    sender: String,
}

impl Call {
    /// The request `method` sent by `sender`, with its options read as the
    /// specification gives them, and the handle the portal answers with:
    /// the sender's unique name without its colon and with its dots as
    /// underscores, then the request's token.
    fn read(
        method: &str,
        title: String,
        sender: String,
        options: &HashMap<String, OwnedValue>,
    ) -> Result<Self, String> {
        let owned = |key: &str| options.get(key).map(OwnedValue::try_clone).transpose();
        let text = |key: &str| -> Result<Option<String>, String> {
            owned(key)
                .map_err(|error| error.to_string())?
                .map(String::try_from)
                .transpose()
                .map_err(|error| format!("{key}: {error}"))
        };
        let token = text("handle_token")?.ok_or("no handle_token")?;
        let current_folder = owned("current_folder")
            .map_err(|error| error.to_string())?
            .map(|value| -> Result<PathBuf, String> {
                let mut bytes = Vec::<u8>::try_from(value).map_err(|error| error.to_string())?;
                if bytes.pop() != Some(0) {
                    return Err("a path that does not end in a NUL".to_owned());
                }
                Ok(PathBuf::from(std::ffi::OsStr::from_bytes(&bytes)))
            })
            .transpose()?;
        let filters = owned("filters")
            .map_err(|error| error.to_string())?
            .map(Vec::<(String, Vec<(u32, String)>)>::try_from)
            .transpose()
            .map_err(|error| format!("filters: {error}"))?
            .unwrap_or_default()
            .into_iter()
            .map(|(label, patterns)| {
                let globs = patterns
                    .into_iter()
                    .filter(|(kind, _)| *kind == 0)
                    .map(|(_, glob)| glob)
                    .collect();
                (label, globs)
            })
            .collect();
        let handle = OwnedObjectPath::try_from(format!(
            "/org/freedesktop/portal/desktop/request/{}/{token}",
            sender.trim_start_matches(':').replace('.', "_")
        ))
        .map_err(|error| error.to_string())?;
        Ok(Self {
            method: method.to_owned(),
            title,
            current_name: text("current_name")?,
            current_folder,
            filters,
            handle,
            sender,
        })
    }
}

use std::os::unix::ffi::OsStrExt as _;

/// What the stand-in does with the next request.
#[derive(Debug, Clone)]
enum Plan {
    /// Sends `Response` with this code and these URIs, once it has
    /// answered the call.
    Answer(u32, Vec<String>),
    /// Answers the call and sends no `Response` until the test says.
    Hold,
    /// Never answers the call.
    NeverReply,
    /// Refuses the call as the desktop's lockdown does, with these words.
    Refuse(String),
}

#[derive(Debug)]
struct Stand {
    calls: Mutex<Vec<Call>>,
    plan: Mutex<Plan>,
}

/// The portal's FileChooser, as the stand-in serves it.
struct FileChooser(Arc<Stand>);

impl FileChooser {
    async fn called(
        &self,
        method: &str,
        header: &zbus::message::Header<'_>,
        connection: &zbus::Connection,
        title: String,
        options: HashMap<String, OwnedValue>,
    ) -> Result<OwnedObjectPath, ashpd::PortalError> {
        let sender = header.sender().map(ToString::to_string).unwrap_or_default();
        let call = Call::read(method, title, sender, &options)
            .map_err(ashpd::PortalError::InvalidArgument)?;
        let handle = call.handle.clone();
        self.0.calls.lock().expect("the calls").push(call);
        let plan = self.0.plan.lock().expect("the plan").clone();
        match plan {
            Plan::Answer(code, uris) => {
                let (connection, path) = (connection.clone(), handle.clone());
                // After the reply has gone, as a real portal does it.
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(30));
                    // A test that has ended has taken its bus away.
                    let _ = async_io::block_on(respond(&connection, &path, code, &uris));
                });
            }
            Plan::Hold => {}
            Plan::NeverReply => std::future::pending::<()>().await,
            Plan::Refuse(why) => return Err(ashpd::PortalError::NotAllowed(why)),
        }
        Ok(handle)
    }
}

#[zbus::interface(name = "org.freedesktop.portal.FileChooser", crate = "ashpd::zbus")]
impl FileChooser {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }

    async fn open_file(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
    ) -> Result<OwnedObjectPath, ashpd::PortalError> {
        self.called("OpenFile", &header, connection, title, options)
            .await
    }

    async fn save_file(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        _parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
    ) -> Result<OwnedObjectPath, ashpd::PortalError> {
        self.called("SaveFile", &header, connection, title, options)
            .await
    }
}

/// Another of the portal's interfaces, for a portal that has no file
/// chooser.
struct Settings;

#[zbus::interface(name = "org.freedesktop.portal.Settings", crate = "ashpd::zbus")]
impl Settings {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

/// Sends the request's `Response` signal.
async fn respond(
    connection: &zbus::Connection,
    handle: &OwnedObjectPath,
    code: u32,
    uris: &[String],
) -> zbus::Result<()> {
    let mut results: HashMap<&str, Value<'_>> = HashMap::new();
    if code == 0 {
        results.insert("uris", Value::from(uris.to_vec()));
    }
    connection
        .emit_signal(
            None::<&str>,
            handle.as_ref(),
            "org.freedesktop.portal.Request",
            "Response",
            &(code, results),
        )
        .await
}

/// The stand-in portal: a connection to the private bus that owns the
/// portal's name.
struct StandIn {
    connection: zbus::Connection,
    stand: Arc<Stand>,
}

impl StandIn {
    /// A portal with a file chooser that does `plan` with each request.
    fn start(bus: &PrivateBus, plan: Plan) -> Self {
        let stand = Arc::new(Stand {
            calls: Mutex::new(Vec::new()),
            plan: Mutex::new(plan),
        });
        let connection = async_io::block_on(
            zbus::connection::Builder::address(bus.address.as_str())
                .expect("the address")
                .serve_at(
                    "/org/freedesktop/portal/desktop",
                    FileChooser(Arc::clone(&stand)),
                )
                .expect("the chooser is served")
                .name(portal::PORTAL)
                .expect("the portal's name")
                .build(),
        )
        .expect("the stand-in joins the private bus");
        Self { connection, stand }
    }

    /// A portal that owns the name and has no file chooser.
    fn without_chooser(bus: &PrivateBus) -> Self {
        let connection = async_io::block_on(
            zbus::connection::Builder::address(bus.address.as_str())
                .expect("the address")
                .serve_at("/org/freedesktop/portal/desktop", Settings)
                .expect("the settings are served")
                .name(portal::PORTAL)
                .expect("the portal's name")
                .build(),
        )
        .expect("the stand-in joins the private bus");
        Self {
            connection,
            stand: Arc::new(Stand {
                calls: Mutex::new(Vec::new()),
                plan: Mutex::new(Plan::Hold),
            }),
        }
    }

    /// A portal that owns the name, has no file chooser, and says so as a
    /// portal built on GLib does: every call, the version's read first, is
    /// refused with `InvalidArgs` naming the interface.
    fn like_glib_without_chooser(bus: &PrivateBus) -> Self {
        let connection = async_io::block_on(
            zbus::connection::Builder::address(bus.address.as_str())
                .expect("the address")
                .name(portal::PORTAL)
                .expect("the portal's name")
                .build(),
        )
        .expect("the stand-in joins the private bus");
        let answering = connection.clone();
        std::thread::spawn(move || {
            async_io::block_on(async {
                let stream = zbus::MessageStream::from(&answering);
                let mut stream = std::pin::pin!(stream);
                // Ends when the bus goes, at the end of the test.
                while let Some(Ok(message)) =
                    std::future::poll_fn(|cx| stream.as_mut().poll_next(cx)).await
                {
                    let header = message.header();
                    if header.message_type() != zbus::message::Type::MethodCall {
                        continue;
                    }
                    let _ = answering
                        .reply_dbus_error(
                            &header,
                            zbus::fdo::Error::InvalidArgs(
                                "No such interface \u{201c}org.freedesktop.portal.FileChooser\
                                 \u{201d} on object at path /org/freedesktop/portal/desktop"
                                    .to_owned(),
                            ),
                        )
                        .await;
                }
            });
        });
        Self {
            connection,
            stand: Arc::new(Stand {
                calls: Mutex::new(Vec::new()),
                plan: Mutex::new(Plan::Hold),
            }),
        }
    }

    /// A second portal that queues for the name, and takes it when the
    /// first lets it go.
    fn queued(bus: &PrivateBus) -> Self {
        let stand = Arc::new(Stand {
            calls: Mutex::new(Vec::new()),
            plan: Mutex::new(Plan::Hold),
        });
        let connection = async_io::block_on(async {
            let connection = zbus::connection::Builder::address(bus.address.as_str())?
                .serve_at(
                    "/org/freedesktop/portal/desktop",
                    FileChooser(Arc::clone(&stand)),
                )?
                .build()
                .await?;
            let bus = zbus::fdo::DBusProxy::new(&connection).await?;
            let name =
                zbus::names::WellKnownName::try_from(portal::PORTAL).map_err(zbus::Error::from)?;
            let queued = bus
                .request_name(name, zbus::fdo::RequestNameFlags::AllowReplacement.into())
                .await?;
            assert_eq!(queued, zbus::fdo::RequestNameReply::InQueue);
            zbus::Result::Ok(connection)
        })
        .expect("the second stand-in queues for the name");
        Self { connection, stand }
    }

    /// Lets the portal's name go, staying on the bus.
    fn let_the_name_go(&self) {
        async_io::block_on(self.connection.release_name(portal::PORTAL))
            .expect("the name is let go");
    }

    fn calls(&self) -> Vec<Call> {
        self.stand.calls.lock().expect("the calls").clone()
    }

    fn plan(&self, plan: Plan) {
        *self.stand.plan.lock().expect("the plan") = plan;
    }

    /// Answers the last request now.
    fn answer_last(&self, code: u32, uris: &[String]) {
        let last = self.calls().pop().expect("a request was sent");
        async_io::block_on(respond(&self.connection, &last.handle, code, uris))
            .expect("the stand-in sends its response");
    }

    /// Whether a connection of this unique name is still on the bus.
    fn is_on_the_bus(&self, name: &str) -> bool {
        async_io::block_on(async {
            let bus = zbus::fdo::DBusProxy::new(&self.connection).await?;
            let name = zbus::names::BusName::try_from(name).map_err(zbus::Error::from)?;
            bus.name_has_owner(name).await
        })
        .expect("the bus answers")
    }
}

// ----- Driving the dialog ----------------------------------------------------

/// The dialog on a bare egui context, a frame at a time.
struct Driven {
    ctx: egui::Context,
    dialog: PortalDialog,
    said: Vec<String>,
    /// What the last frame told a screen reader, to find a button by.
    seen: Option<egui::accesskit::TreeUpdate>,
}

impl Driven {
    fn new(reach: Reach) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            dialog: PortalDialog::new(ctx.clone(), reach),
            ctx,
            said: Vec::new(),
            seen: None,
        }
    }

    /// Where the button with these words was drawn in the last frame.
    fn button_rect(&self, words: &str) -> egui::Rect {
        let update = self.seen.as_ref().expect("a frame was drawn");
        update
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let bounds = node.bounds()?;
                (node.role() == egui::accesskit::Role::Button
                    && node.label().is_some_and(|label| label.starts_with(words)))
                .then(|| {
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                })
            })
            .unwrap_or_else(|| panic!("a button that says {words:?}"))
    }

    /// A click of the button with these words. Returns the dialog's reply
    /// in the frame the button is let go.
    fn click(&mut self, words: &str) -> Reply {
        let _ = self.frame(Vec::new());
        let at = self.button_rect(words).center();
        let _ = self.frame(vec![egui::Event::PointerMoved(at)]);
        let mut reply = Reply::Waiting;
        for pressed in [true, false] {
            reply = self.frame(vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        reply
    }

    /// One frame with these events.
    fn frame(&mut self, events: Vec<egui::Event>) -> Reply {
        let mut reply = Reply::Closed;
        let input = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..egui::RawInput::default()
        };
        let dialog = &mut self.dialog;
        let mut output = self.ctx.run_ui(input, |ui| {
            reply = dialog.show(ui.ctx());
        });
        // Nothing draws these frames, so their textures are let go.
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            self.seen = Some(update);
        }
        self.hear();
        reply
    }

    /// Frames until the dialog answers, or until `PATIENCE` runs out.
    fn answer(&mut self) -> Reply {
        let started = Instant::now();
        loop {
            let reply = self.frame(Vec::new());
            if reply != Reply::Waiting || !self.dialog.is_waiting() {
                return reply;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "no answer from the portal in {PATIENCE:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn ask(&mut self, request: Request, folder: &Path) {
        self.dialog.ask(request, folder);
        self.hear();
    }

    /// Takes what the dialog has to say, as the status line would show it.
    fn hear(&mut self) {
        match self.dialog.take_news() {
            Some(News::Said(said)) => self.said.push(said),
            Some(News::Refused(why)) => self.said.push(format!("{NOT_DONE} {why}")),
            None => {}
        }
    }

    fn last_said(&self) -> &str {
        self.said.last().map_or("", String::as_str)
    }

    /// Whether the File menu's switch is on.
    fn own_only(&self) -> bool {
        self.dialog
            .own_only()
            .expect("the desktop's dialog offers a choice")
    }

    /// Asks, and frames until the request reaches the stand-in as its
    /// `count`th call. The dialog is then waiting for the answer.
    fn ask_and_reach(&mut self, stand_in: &StandIn, request: Request, folder: &Path, count: usize) {
        self.ask(request, folder);
        assert!(self.dialog.is_waiting(), "the portal is asked");
        let started = Instant::now();
        while stand_in.calls().len() < count {
            assert_eq!(self.frame(Vec::new()), Reply::Waiting);
            assert!(
                started.elapsed() < PATIENCE,
                "the request reaches the portal"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Checks that Kerf's own dialog is open on `request` and that the
    /// switch is turned on, and says so once.
    fn fell_back(&self, request: &Request, folder: &Path, why: &str) {
        assert!(self.own_only(), "the switch is turned on");
        assert!(self.dialog.is_open());
        let browser = self
            .dialog
            .own()
            .browser()
            .expect("Kerf's own dialog is open");
        assert_eq!(*browser, crate::files::in_app_browser(request, folder));
        let failures = self
            .said
            .iter()
            .filter(|said| said.starts_with("The desktop's file chooser could not be used"))
            .count();
        assert_eq!(failures, 1, "said once: {:?}", self.said);
        assert!(
            self.last_said().contains(why),
            "{:?} says {why:?}",
            self.last_said()
        );
    }
}

fn file_uri(path: &Path) -> String {
    let mut uri = "file://".to_owned();
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' => {
                uri.push(char::from(*byte));
            }
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

fn save(name: &str) -> Request {
    Request::Save {
        name: name.to_owned(),
    }
}

// ----- The cases ---------------------------------------------------------------

/// A file chosen in the desktop's chooser is the answer, its URI's `%20`
/// decoded. The request carried the folder, the filter and, for a save,
/// the starting name.
#[test]
fn a_file_chosen_in_the_desktops_chooser_is_the_answer() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-chosen");
    let file = folder.path().join("Shop bench.kerf");
    std::fs::write(&file, "").expect("the file is there");
    let stand_in = StandIn::start(&bus, Plan::Answer(0, vec![file_uri(&file)]));
    assert!(file_uri(&file).contains("%20"));

    let mut driven = Driven::new(bus.reach());
    let started = Instant::now();
    driven.ask(Request::Open, folder.path());
    assert!(driven.dialog.is_open());
    assert_eq!(driven.last_said(), CHOOSER_OPEN);
    assert_eq!(driven.answer(), Reply::Chosen(file.clone()));
    println!("the portal answered in {:?}", started.elapsed());
    assert!(!driven.dialog.is_open());
    assert!(!driven.own_only());

    let calls = stand_in.calls();
    assert_eq!(calls.len(), 1);
    let open = &calls[0];
    assert_eq!(open.method, "OpenFile");
    assert_eq!(open.title, crate::files::in_app::OPEN_HEADING);
    assert_eq!(open.current_folder.clone(), Some(folder.path().to_owned()));
    assert_eq!(
        open.filters,
        [("Kerf project".to_owned(), vec!["*.kerf".to_owned()])]
    );

    // A save says the name it starts with; an export, its own filter.
    let saved = folder.path().join("Hall table.kerf");
    stand_in.plan(Plan::Answer(0, vec![file_uri(&saved)]));
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(driven.answer(), Reply::Chosen(saved));
    let export = Request::Export {
        name: "bench-cut-list.csv".to_owned(),
        extension: "csv",
        heading: "Save the cut list as",
    };
    let list = folder.path().join("bench-cut-list.csv");
    stand_in.plan(Plan::Answer(0, vec![file_uri(&list)]));
    driven.ask(export, folder.path());
    assert_eq!(driven.answer(), Reply::Chosen(list));
    let calls = stand_in.calls();
    let [_, saving, exporting] = calls.as_slice() else {
        panic!("three requests: {calls:?}");
    };
    assert_eq!(saving.method, "SaveFile");
    assert_eq!(saving.current_name.as_deref(), Some("Untitled.kerf"));
    assert_eq!(
        saving.current_folder.clone(),
        Some(folder.path().to_owned())
    );
    assert_eq!(
        saving.filters,
        [("Kerf project".to_owned(), vec!["*.kerf".to_owned()])]
    );
    assert_eq!(exporting.method, "SaveFile");
    assert_eq!(exporting.title, "Save the cut list as");
    assert_eq!(
        exporting.current_name.as_deref(),
        Some("bench-cut-list.csv")
    );
    assert_eq!(
        exporting.filters,
        [("CSV file".to_owned(), vec!["*.csv".to_owned()])]
    );
    // Each request came on a connection of its own.
    assert_ne!(calls[0].sender, calls[1].sender);
}

/// Cancelling the desktop's chooser closes it and does nothing. The portal
/// is still asked next time.
#[test]
fn a_cancel_is_not_a_failure() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-cancel");
    let stand_in = StandIn::start(&bus, Plan::Answer(1, Vec::new()));
    let mut driven = Driven::new(bus.reach());
    driven.ask(Request::Open, folder.path());
    assert_eq!(driven.answer(), Reply::Cancelled);
    assert!(!driven.dialog.is_open(), "nothing opens");
    assert!(!driven.own_only());
    assert_eq!(driven.last_said(), CHOOSER_CANCELLED);

    driven.ask(Request::Open, folder.path());
    assert!(driven.dialog.is_waiting(), "the portal is asked again");
    assert_eq!(driven.answer(), Reply::Cancelled);
    assert_eq!(stand_in.calls().len(), 2);
}

/// The portal's "other" response (code 2) is what GTK and GNOME's backends
/// send when the chooser's window is closed by hand, as well as when the
/// backend breaks. It closes this request and nothing else: no dialog
/// opens, the switch is left alone, and the next request reaches the
/// portal. The status line says where the switch is, for a chooser that
/// never showed.
#[test]
fn the_other_response_closes_this_request_only() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-other");
    let stand_in = StandIn::start(&bus, Plan::Answer(2, Vec::new()));
    let mut driven = Driven::new(bus.reach());
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(driven.answer(), Reply::Cancelled);
    assert!(!driven.dialog.is_open(), "nothing opens");
    assert!(!driven.own_only(), "the switch is left alone");
    assert_eq!(driven.last_said(), CHOOSER_CLOSED);
    assert!(CHOOSER_CLOSED.contains("File > Use Kerf's own file dialog"));

    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 2);
    assert_eq!(driven.answer(), Reply::Cancelled);
}

/// The desktop refusing the request (its lockdown, `NotAllowed`) ends it
/// with the desktop's reason, as a refusal. Kerf's own dialog does not open
/// in its place, the switch is the user's, and the next request reaches the
/// portal.
#[test]
fn a_refusal_by_the_desktop_ends_the_request_with_its_reason() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-refused");
    let stand_in = StandIn::start(
        &bus,
        Plan::Refuse("Saving files is disabled by the administrator".to_owned()),
    );
    let mut driven = Driven::new(bus.reach());
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(driven.answer(), Reply::Cancelled);
    assert!(!driven.dialog.is_open(), "Kerf's own does not open");
    assert!(!driven.own_only(), "the switch is left alone");
    assert_eq!(
        driven.last_said(),
        format!(
            "{NOT_DONE} the desktop does not allow Kerf to choose a file (Saving files is \
             disabled by the administrator)."
        )
    );
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 2);
}

/// The switch on sends a request to Kerf's own dialog without touching the
/// bus; off again, the request reaches the portal.
#[test]
fn the_switch_sends_requests_to_kerfs_own_dialog() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-switch");
    let stand_in = StandIn::start(&bus, Plan::Answer(1, Vec::new()));
    let mut driven = Driven::new(bus.reach());
    assert!(!driven.own_only(), "it starts off");
    driven.dialog.set_own_only(true);
    driven.ask(Request::Open, folder.path());
    assert!(!driven.dialog.is_waiting());
    let browser = driven.dialog.own().browser().expect("Kerf's own dialog");
    assert_eq!(
        *browser,
        crate::files::in_app_browser(&Request::Open, folder.path())
    );
    let _ = driven.frame(vec![escape()]);
    assert!(!driven.dialog.is_open());
    std::thread::sleep(Duration::from_millis(100));
    assert!(stand_in.calls().is_empty(), "the portal was not asked");

    driven.dialog.set_own_only(false);
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 1);
    assert_eq!(driven.answer(), Reply::Cancelled);
}

/// Each way the portal can fail opens Kerf's own dialog on the same
/// request, says so once, and turns the switch on, so the next request
/// goes straight to Kerf's own. Turning the switch off tries the portal
/// again.
#[test]
fn every_failure_opens_kerfs_own_dialog_on_the_same_request() {
    let folder = TestFolder::new("portal-failures");
    let request = save("Untitled.kerf");
    let check = |driven: &mut Driven, case: &str, why: &str| {
        let started = Instant::now();
        driven.ask(request.clone(), folder.path());
        assert_eq!(
            driven.answer(),
            Reply::Waiting,
            "{case}: Kerf's own dialog waits"
        );
        println!("{case}: fell back in {:?}", started.elapsed());
        driven.fell_back(&request, folder.path(), why);
        // The next request goes straight to Kerf's own.
        let _ = driven.frame(vec![escape()]);
        assert!(!driven.dialog.is_open(), "{case}: Escape closes Kerf's own");
        driven.ask(Request::Open, folder.path());
        assert!(
            !driven.dialog.is_waiting(),
            "{case}: the portal is not asked again"
        );
        let browser = driven.dialog.own().browser().expect("Kerf's own dialog");
        assert_eq!(
            *browser,
            crate::files::in_app_browser(&Request::Open, folder.path())
        );
        let _ = driven.frame(vec![escape()]);
        assert_eq!(
            driven
                .said
                .iter()
                .filter(|said| said.starts_with(FELL_BACK))
                .count(),
            1,
            "{case}: said once"
        );
    };

    // Nobody owns the portal's name.
    let bus = PrivateBus::start();
    check(
        &mut Driven::new(bus.reach()),
        "no portal",
        "no desktop portal is running",
    );

    // The portal is there and has no file chooser, said as zbus says it
    // and as GLib says it.
    let bus = PrivateBus::start();
    let _stand_in = StandIn::without_chooser(&bus);
    check(
        &mut Driven::new(bus.reach()),
        "no file chooser",
        "has no file chooser",
    );
    let bus = PrivateBus::start();
    let _stand_in = StandIn::like_glib_without_chooser(&bus);
    check(
        &mut Driven::new(bus.reach()),
        "no file chooser, as GLib says it",
        "has no file chooser",
    );

    // The request is never answered: the one case with a short timeout.
    let bus = PrivateBus::start();
    let _stand_in = StandIn::start(&bus, Plan::NeverReply);
    check(
        &mut Driven::new(bus.hasty_reach()),
        "no reply",
        "did not answer in time",
    );

    // An address nobody listens on.
    let gone = PrivateBus::start();
    let reach = gone.reach();
    drop(gone);
    check(
        &mut Driven::new(reach),
        "no bus",
        "message bus could not be reached",
    );

    // A URI that is not a file on this computer; then the switch turned
    // off by hand tries the portal again.
    let bus = PrivateBus::start();
    let stand_in = StandIn::start(
        &bus,
        Plan::Answer(0, vec!["https://example.org/bench.kerf".to_owned()]),
    );
    let mut driven = Driven::new(bus.reach());
    check(
        &mut driven,
        "not a file here",
        "not a file on this computer",
    );
    assert_eq!(stand_in.calls().len(), 1);
    stand_in.plan(Plan::Answer(1, Vec::new()));
    driven.dialog.set_own_only(false);
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 2);
    assert_eq!(driven.answer(), Reply::Cancelled);
}

/// The portal leaving the bus while its chooser is open is a failure, not
/// a wait for ever.
#[test]
fn the_portal_leaving_while_its_chooser_is_open_is_a_failure() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-leaves");
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut driven = Driven::new(bus.reach());
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 1);
    drop(stand_in);
    assert_eq!(driven.answer(), Reply::Waiting);
    driven.fell_back(
        &Request::Open,
        folder.path(),
        "stopped or was replaced while its chooser was open",
    );
}

/// Another owner taking the portal's name while its chooser is open is the
/// portal gone too: the request was the old owner's.
#[test]
fn the_portal_replaced_while_its_chooser_is_open_is_a_failure() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-replaced");
    let first = StandIn::start(&bus, Plan::Hold);
    let second = StandIn::queued(&bus);
    let mut driven = Driven::new(bus.reach());
    driven.ask_and_reach(&first, Request::Open, folder.path(), 1);
    first.let_the_name_go();
    assert_eq!(driven.answer(), Reply::Waiting);
    driven.fell_back(
        &Request::Open,
        folder.path(),
        "stopped or was replaced while its chooser was open",
    );
    assert!(second.calls().is_empty());
}

/// The card's button stops waiting, turns the switch on and opens Kerf's
/// own dialog on this request. The request's connection is closed, which
/// ends the request at the portal.
#[test]
fn the_cards_button_opens_kerfs_own_dialog_and_turns_the_switch_on() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-card");
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut driven = Driven::new(bus.reach());
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 1);
    let asker = stand_in.calls()[0].sender.clone();
    assert!(stand_in.is_on_the_bus(&asker));
    assert_eq!(driven.click(USE_OWN), Reply::Waiting);
    assert!(driven.own_only(), "the switch is on");
    assert!(!driven.dialog.is_waiting());
    let browser = driven.dialog.own().browser().expect("Kerf's own dialog");
    assert_eq!(
        *browser,
        crate::files::in_app_browser(&Request::Open, folder.path())
    );
    assert_eq!(driven.last_said(), TURNED_TO_OWN);
    wait_until_gone(&stand_in, &asker);
}

/// Escape while the desktop's chooser is open stops waiting and cancels
/// this request only: nothing opens, the switch is not touched, and the
/// next request reaches the portal. The request's connection is closed.
#[test]
fn escape_stops_waiting_and_cancels_this_request_only() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-escape");
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut driven = Driven::new(bus.reach());
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 1);
    let asker = stand_in.calls()[0].sender.clone();
    assert_eq!(driven.frame(vec![escape()]), Reply::Cancelled);
    assert!(!driven.dialog.is_open(), "nothing opens");
    assert!(!driven.own_only(), "the switch is not touched");
    assert_eq!(driven.last_said(), STOPPED_WAITING);
    wait_until_gone(&stand_in, &asker);

    stand_in.plan(Plan::Answer(1, Vec::new()));
    driven.ask_and_reach(&stand_in, Request::Open, folder.path(), 2);
    assert_eq!(driven.answer(), Reply::Cancelled);
}

/// Waits until the connection of this unique name has left the bus.
fn wait_until_gone(stand_in: &StandIn, asker: &str) {
    let started = Instant::now();
    while stand_in.is_on_the_bus(asker) {
        assert!(
            started.elapsed() < PATIENCE,
            "the request's connection is closed"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A save whose name comes back without `.kerf` gets it. If a file of that
/// name is there, Kerf's own dialog asks about replacing it, since the
/// desktop's chooser asked only about the name it saw; that is not a
/// failure, and the portal is asked next time.
#[test]
fn a_name_without_the_extension_gets_it_and_a_file_there_is_asked_about() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-extension");
    let bare = folder.path().join("Hall table");
    let stand_in = StandIn::start(&bus, Plan::Answer(0, vec![file_uri(&bare)]));
    let mut driven = Driven::new(bus.reach());
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(
        driven.answer(),
        Reply::Chosen(folder.path().join("Hall table.kerf"))
    );
    assert!(!driven.dialog.is_open());

    // Now a file of the new name is there.
    let there = folder.path().join("Hall table.kerf");
    std::fs::write(&there, "").expect("the file is there");
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(driven.answer(), Reply::Waiting);
    assert!(!driven.own_only(), "not a failure");
    assert_eq!(
        driven.last_said(),
        "Kerf added .kerf to the name, and \u{201c}Hall table.kerf\u{201d} is already there: \
         Kerf asks before replacing it."
    );
    let browser = driven
        .dialog
        .own()
        .browser()
        .expect("Kerf's own dialog asks");
    assert_eq!(browser.replacing(), Some(there.as_path()));

    // Its Replace button answers with the file.
    assert_eq!(driven.click("Replace"), Reply::Chosen(there));

    // And an export's name gets the export's extension.
    let export = Request::Export {
        name: "bench-cut-list.csv".to_owned(),
        extension: "csv",
        heading: "Save the cut list as",
    };
    stand_in.plan(Plan::Answer(0, vec![file_uri(&folder.path().join("cuts"))]));
    driven.ask(export, folder.path());
    assert_eq!(
        driven.answer(),
        Reply::Chosen(folder.path().join("cuts.csv"))
    );
    assert_eq!(stand_in.calls().len(), 3, "the portal was asked each time");
}

/// A save whose name already ends in `.kerf`, in any capitals, and whose
/// file is there is the answer at once: the desktop's chooser asked about
/// replacing it, and Kerf does not ask again.
#[test]
fn a_name_with_the_extension_is_not_asked_about_again() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-asked");
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut driven = Driven::new(bus.reach());
    for name in ["Hall table.kerf", "Hall table.KERF"] {
        let there = folder.path().join(name);
        std::fs::write(&there, "").expect("the file is there");
        stand_in.plan(Plan::Answer(0, vec![file_uri(&there)]));
        driven.ask(save("Untitled.kerf"), folder.path());
        assert_eq!(driven.answer(), Reply::Chosen(there), "{name}");
        assert!(!driven.dialog.is_open(), "{name}: nothing is asked");
    }
}

/// A chosen name that is not text gets its extension on its own bytes, and
/// the question and the answer name that very file, not a name made
/// readable.
#[test]
fn a_name_that_is_not_text_is_kept_byte_for_byte() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-bytes");
    // "café" in Latin-1: the 0xE9 alone is not UTF-8.
    let bare = folder.path().join(std::ffi::OsStr::from_bytes(b"caf\xE9"));
    let mut named = bare.clone().into_os_string();
    named.push(".kerf");
    let there = PathBuf::from(named);
    std::fs::write(&there, "").expect("the file is there");
    let _stand_in = StandIn::start(&bus, Plan::Answer(0, vec![file_uri(&bare)]));
    let mut driven = Driven::new(bus.reach());
    driven.ask(save("Untitled.kerf"), folder.path());
    assert_eq!(driven.answer(), Reply::Waiting);
    let browser = driven
        .dialog
        .own()
        .browser()
        .expect("Kerf's own dialog asks");
    assert_eq!(browser.replacing(), Some(there.as_path()));
    assert_eq!(driven.click("Replace"), Reply::Chosen(there));
}

/// A press of the Escape key.
fn escape() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

// ----- Through the window ------------------------------------------------------

/// File, Open in the window, through the stand-in portal, to an open
/// project. While the desktop's chooser is open the window is drawn, says
/// so in its status line and on a card, and takes no shortcut.
#[test]
fn file_open_through_the_desktops_chooser_opens_the_project() {
    let bus = PrivateBus::start();
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut bench = Bench::with(
        "portal-open",
        Setup {
            options: Options {
                chooser: Chooser::Desktop(bus.reach()),
                ..Options::default()
            },
            stock: &["2x4"],
            saved: true,
            ..Setup::default()
        },
    );
    // A project to open, saved beside the bench's own.
    let other = bench.folder.path().join("Hall table.kerf");
    bench
        .harness
        .state_mut()
        .session_mut()
        .save_as(&other)
        .expect("the other project is saved");
    bench.harness.run();

    bench.choose("File", "Open\u{2026}");
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    let started = Instant::now();
    while stand_in.calls().is_empty() {
        bench.harness.step();
        assert!(
            started.elapsed() < PATIENCE,
            "the request reaches the portal"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    bench.harness.run();
    assert_eq!(bench.status(), CHOOSER_OPEN);
    assert!(bench.harness.query_by_label(WAITING_HEADING).is_some());
    let window = bench.window();
    if let Some(path) = keep("portal-1-the-desktops-chooser-is-open", &window) {
        println!("kerf-app picture: {}", path.display());
    }
    // A shortcut does nothing while it is open: Delete would delete the
    // part if the window were the user's.
    bench.harness.state_mut().session_mut().select_all();
    bench.press(egui::Key::Delete);
    assert_eq!(bench.parts().len(), 1, "no shortcut acts on the project");

    stand_in.answer_last(0, &[file_uri(&other)]);
    let started = Instant::now();
    while *bench.dialog() != Dialog::None {
        bench.harness.step();
        assert!(
            started.elapsed() < PATIENCE,
            "the answer reaches the window"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    bench.harness.run();
    assert_eq!(bench.status(), "Opened Hall table.kerf.");
    assert_eq!(bench.session().path(), Some(other.as_path()));
}

/// When the desktop's chooser cannot be reached, File, Open opens Kerf's
/// own dialog and the status line says why.
#[test]
fn file_open_without_a_portal_opens_kerfs_own_dialog_and_says_so() {
    let bus = PrivateBus::start();
    let mut bench = Bench::with(
        "portal-none",
        Setup {
            options: Options {
                chooser: Chooser::Desktop(bus.reach()),
                ..Options::default()
            },
            stock: &["2x4"],
            saved: true,
            ..Setup::default()
        },
    );
    bench.harness.run();
    bench.choose("File", "Open\u{2026}");
    let started = Instant::now();
    while !bench
        .status()
        .starts_with("The desktop's file chooser could not be used")
    {
        bench.harness.step();
        assert!(
            started.elapsed() < PATIENCE,
            "the failure reaches the window"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    bench.harness.run();
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    assert!(
        bench
            .harness
            .query_by_label(crate::files::in_app::OPEN_HEADING)
            .is_some(),
        "Kerf's own dialog is open"
    );
    let window = bench.window();
    if let Some(path) = keep("portal-2-kerfs-own-dialog-after-a-failure", &window) {
        println!("kerf-app picture: {}", path.display());
    }
    println!("the status line says: {}", bench.status());
    bench.click("Cancel");
    assert_eq!(*bench.dialog(), Dialog::None);

    // The failure turned the File menu's switch on; the pointer turns it
    // off again.
    assert_eq!(bench.app().switches().own_file_dialog, Some(true));
    bench.click("File");
    assert_eq!(
        bench.entry(OWN_FILE_DIALOG).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    bench.entry(OWN_FILE_DIALOG).hover();
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep("portal-3-the-file-menu-with-the-switch", &window) {
        println!("kerf-app picture: {}", path.display());
    }
    bench.entry(OWN_FILE_DIALOG).click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.app().switches().own_file_dialog, Some(false));
    assert_eq!(
        bench.status(),
        "Kerf asks the desktop for its file chooser from now on."
    );
}

/// Where Kerf's own dialog is all there is, the File menu's switch is shown
/// on and greyed, with the reason.
#[test]
fn without_a_choice_the_switch_is_on_and_greyed() {
    let mut bench = Bench::with_parts("portal-no-choice", &["2x4"]);
    bench.harness.run();
    assert_eq!(bench.app().switches().own_file_dialog, None);
    let entry = Offer::OwnFileDialog.entry(&bench.app().now());
    assert_eq!(entry.on, Some(true));
    assert_eq!(entry.why_not.as_deref(), Some(NO_OTHER_CHOOSER));
    bench.click("File");
    let node = bench.entry(OWN_FILE_DIALOG);
    assert!(node.accesskit_node().is_disabled());
    node.hover();
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep("portal-4-the-switch-without-a-choice", &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

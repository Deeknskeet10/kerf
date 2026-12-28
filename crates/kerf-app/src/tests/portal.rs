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
use egui_kittest::kittest::Queryable as _;

use super::{Bench, Setup, keep};
use crate::app::{Dialog, Options};
use crate::files::portal::{
    self, Bus, CHOOSER_CLOSED, CHOOSER_OPEN, PortalDialog, Reach, USE_OWN, WAITING_HEADING,
};
use crate::files::{Chooser, FileDialog, Reply, Request};
use crate::test_folder::TestFolder;

/// How long a test waits for an answer that should come, before it fails.
const PATIENCE: Duration = Duration::from_secs(10);
/// The call timeout the dialog is given in these tests.
const SHORT: Duration = Duration::from_millis(800);

// ----- The private bus -------------------------------------------------------

/// A `dbus-daemon` of the test's own, stopped when the test ends.
struct PrivateBus {
    daemon: Child,
    address: String,
    /// What the daemon wrote to its standard error: every message it
    /// refused. Printed if the test fails.
    complaints: Arc<Mutex<String>>,
    folder: PathBuf,
}

impl PrivateBus {
    fn start() -> Self {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let daemon = std::env::var_os("KERF_DBUS_DAEMON").unwrap_or_else(|| {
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
        std::fs::create_dir_all(folder.join("sock")).expect("the bus's folder is made");
        let config = folder.join("bus.conf");
        std::fs::write(
            &config,
            format!(
                "<busconfig>\n  <listen>unix:dir={}</listen>\n  <policy \
                 context=\"default\">\n    <allow send_destination=\"*\"/>\n    <allow \
                 receive_sender=\"*\"/>\n    <allow own=\"*\"/>\n  </policy>\n</busconfig>\n",
                folder.join("sock").display()
            ),
        )
        .expect("the bus's config is written");
        let mut daemon = Command::new(&daemon)
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("{} does not start: {error}", daemon.display()));
        let mut said = BufReader::new(daemon.stdout.take().expect("its output is piped"));
        let mut address = String::new();
        said.read_line(&mut address)
            .expect("the daemon says its address");
        let address = address.trim().to_owned();
        assert!(
            address.starts_with("unix:"),
            "the daemon's address: {address:?}"
        );
        let complaints = Arc::new(Mutex::new(String::new()));
        let mut errors = daemon.stderr.take().expect("its errors are piped");
        let heard = Arc::clone(&complaints);
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = errors.read_to_string(&mut text);
            heard.lock().expect("the complaints").push_str(&text);
        });
        Self {
            daemon,
            address,
            complaints,
            folder,
        }
    }

    /// The bus, as the dialog is told it, with a short call timeout.
    fn reach(&self) -> Reach {
        Reach {
            bus: Bus::Address(self.address.clone()),
            call_timeout: SHORT,
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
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
        let _ = std::fs::remove_dir_all(&self.folder);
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
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let sender = header.sender().map(ToString::to_string).unwrap_or_default();
        let call =
            Call::read(method, title, sender, &options).map_err(zbus::fdo::Error::InvalidArgs)?;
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
    ) -> zbus::fdo::Result<OwnedObjectPath> {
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
    ) -> zbus::fdo::Result<OwnedObjectPath> {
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
        if let Some(news) = self.dialog.take_news() {
            self.said.push(news);
        }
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
        if let Some(news) = self.dialog.take_news() {
            self.said.push(news);
        }
    }

    fn last_said(&self) -> &str {
        self.said.last().map_or("", String::as_str)
    }

    /// Checks that Kerf's own dialog is open on `request` and that the
    /// portal is given up, and says so once.
    fn fell_back(&self, request: &Request, folder: &Path, why: &str) {
        assert!(self.dialog.gave_up(), "the portal is given up");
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
    assert!(!driven.dialog.gave_up());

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
    assert!(!driven.dialog.gave_up());
    assert_eq!(driven.last_said(), CHOOSER_CLOSED);

    driven.ask(Request::Open, folder.path());
    assert!(driven.dialog.is_waiting(), "the portal is asked again");
    assert_eq!(driven.answer(), Reply::Cancelled);
    assert_eq!(stand_in.calls().len(), 2);
}

/// Each way the portal can fail opens Kerf's own dialog on the same
/// request, says so once, and sends the next request straight to Kerf's
/// own.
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
        assert_eq!(
            driven
                .said
                .iter()
                .filter(|said| said.starts_with("The desktop's file chooser could not be used"))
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

    // The request is never answered.
    let bus = PrivateBus::start();
    let _stand_in = StandIn::start(&bus, Plan::NeverReply);
    check(
        &mut Driven::new(bus.reach()),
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

    // The portal's "other" response.
    let bus = PrivateBus::start();
    let _stand_in = StandIn::start(&bus, Plan::Answer(2, Vec::new()));
    check(
        &mut Driven::new(bus.reach()),
        "other response",
        "ended without a file",
    );

    // A URI that is not a file on this computer.
    let bus = PrivateBus::start();
    let _stand_in = StandIn::start(
        &bus,
        Plan::Answer(0, vec!["https://example.org/bench.kerf".to_owned()]),
    );
    check(
        &mut Driven::new(bus.reach()),
        "not a file here",
        "not a file on this computer",
    );
}

/// The portal leaving the bus while its chooser is open is a failure, not
/// a wait for ever.
#[test]
fn the_portal_leaving_while_its_chooser_is_open_is_a_failure() {
    let bus = PrivateBus::start();
    let folder = TestFolder::new("portal-leaves");
    let stand_in = StandIn::start(&bus, Plan::Hold);
    let mut driven = Driven::new(bus.reach());
    driven.ask(Request::Open, folder.path());
    let started = Instant::now();
    while stand_in.calls().is_empty() {
        assert_eq!(driven.frame(Vec::new()), Reply::Waiting);
        assert!(
            started.elapsed() < PATIENCE,
            "the request reaches the portal"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(driven.dialog.is_waiting());
    drop(stand_in);
    assert_eq!(driven.answer(), Reply::Waiting);
    driven.fell_back(
        &Request::Open,
        folder.path(),
        "stopped while its chooser was open",
    );
}

/// Escape in Kerf's window, while the desktop's chooser is open, stops
/// waiting and opens Kerf's own dialog; the connection the request went on
/// is closed, which ends the request at the portal. So does the card's
/// button.
#[test]
fn escape_stops_waiting_for_the_desktops_chooser() {
    let folder = TestFolder::new("portal-escape");
    for by_button in [false, true] {
        let bus = PrivateBus::start();
        let stand_in = StandIn::start(&bus, Plan::Hold);
        let mut driven = Driven::new(bus.reach());
        driven.ask(Request::Open, folder.path());
        let started = Instant::now();
        while stand_in.calls().is_empty() {
            assert_eq!(driven.frame(Vec::new()), Reply::Waiting);
            assert!(
                started.elapsed() < PATIENCE,
                "the request reaches the portal"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let asker = stand_in.calls()[0].sender.clone();
        assert!(stand_in.is_on_the_bus(&asker));
        if by_button {
            let _ = driven.click(USE_OWN);
        } else {
            let _ = driven.frame(vec![escape()]);
        }
        driven.fell_back(&Request::Open, folder.path(), "Kerf stopped waiting for it");
        let started = Instant::now();
        while stand_in.is_on_the_bus(&asker) {
            assert!(
                started.elapsed() < PATIENCE,
                "the request's connection is closed"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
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
    assert!(!driven.dialog.gave_up(), "not a failure");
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
}

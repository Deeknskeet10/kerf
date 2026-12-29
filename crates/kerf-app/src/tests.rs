// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Flows through the app's window, with no window.
//!
//! `egui_kittest` runs the app's own `eframe::App` a frame at a time, feeds
//! it pointer and key events as egui would get them from a hand, and draws
//! each frame with egui's own renderer into a texture it reads back. No
//! display is needed, so these run wherever `just check` runs.
//!
//! Every picture is compared with another picture made in the same run,
//! never with a file in the repository (ADR 0007, the image rule).
//!
//! Every test has a folder of its own under the system's temporary folder.
//! Project files are saved there, and the copies of unsaved work are kept
//! there: no test touches the user's own folders.
//!
//! - [`view`] holds the flows of the 3D view: what it shows, how it turns,
//!   when it is drawn again, and the command line's frames and pictures.
//! - [`shell`] holds the flows of the app round it: the library, the
//!   fields, the layers, the menus, the files and the copies.
//! - [`gallery`] makes the pictures that are looked at by eye.
//!
//! Set `KERF_TEST_IMAGE_DIR` to a folder to keep the pictures the flows
//! look at, as PNG files.

mod breadth;
mod copies;
mod export;
mod gallery;
mod joints;
mod keeping;
mod library;
mod measure;
mod naming;
mod narrow;
mod offers;
#[cfg(target_os = "linux")]
mod portal;
mod rough;
mod sheet;
mod shell;
mod shop;
mod start;
mod steady;
mod tools;
mod turning;
mod view;
mod woods;
mod workbench;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
use eframe::egui_wgpu::{RenderState, RendererOptions, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state};
use kerf_catalog::Catalog;
use kerf_core::{PartId, StockId};
use kerf_io::Autosave;
use kerf_render::{Camera, Scene};

use self::measure::Picture;
use crate::app::{Dialog, KerfApp, Options};
use crate::outcome::Outcome;
use crate::pictures::save_png;
use crate::session::Session;
use crate::test_folder::TestFolder;
use crate::viewport::{Fault, VIEW_LABEL};

/// The window's size in the tests, in points: the size the app opens at.
const WINDOW: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// How the app under test is set up.
struct Setup {
    options: Options,
    fault: Fault,
    pixels_per_point: f32,
    /// How many frames the harness may take to settle.
    max_steps: u64,
    /// How much time passes with each frame, in seconds.
    seconds_a_frame: f32,
    /// The stock the project holds one part of each of, by key, in the
    /// order they are added.
    stock: &'static [&'static str],
    /// Whether the project is saved to a file before the app starts, so
    /// that it has no unsaved changes.
    saved: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            options: Options::default(),
            fault: Fault::None,
            pixels_per_point: 1.0,
            // The app settles in two or three frames after anything the
            // user does. The shapes worker then wakes the window once for
            // each answer it has: a shape for each joined part, the check
            // for clashes, a picture of each kind for the chooser. On a
            // slow machine each can come in a frame of its own, and with
            // 8 frames allowed a run on macOS that needed 10 failed. The
            // sample bench has some two dozen answers; 40 leaves room for
            // them and still catches a window that never settles.
            max_steps: 40,
            // The harness's own: a quarter of a second.
            seconds_a_frame: 0.25,
            stock: &[],
            saved: false,
        }
    }
}

/// The app on a test bench: running in a harness, with the device it draws
/// on in reach.
struct Bench {
    harness: Harness<'static, KerfApp>,
    /// The device, queue and adapter the app's view and egui both draw on.
    gpu: RenderState,
    outcome: Outcome,
    /// The test's own folder. Project files are saved in it, and the
    /// copies of unsaved work are kept in `copies` under it.
    folder: TestFolder,
}

/// A session on an empty project that keeps its copies of unsaved work in
/// `folder`.
fn session_in(folder: &TestFolder) -> Session {
    let catalog = Catalog::builtin().expect("the built-in catalogue loads");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    Session::new(catalog, Some(copies)).expect("an empty project")
}

impl Bench {
    /// The app on an empty project.
    fn new(test: &str) -> Self {
        Self::with(test, Setup::default())
    }

    /// The app on a project that holds one part of each of `stock` and has
    /// been saved, so that nothing in it is unsaved.
    fn with_parts(test: &str, stock: &'static [&'static str]) -> Self {
        Self::with(
            test,
            Setup {
                stock,
                saved: true,
                ..Setup::default()
            },
        )
    }

    fn with(test: &str, setup: Setup) -> Self {
        let folder = TestFolder::new(test);
        let mut session = session_in(&folder);
        for key in setup.stock {
            session
                .add_from_library(&StockId::new(*key))
                .unwrap_or_else(|error| panic!("{key} is added: {error}"));
        }
        if setup.saved {
            session
                .save_as(&folder.path().join("bench.kerf"))
                .expect("the project is saved");
        }
        session.clear_selection();
        Self::start(folder, session, setup)
    }

    /// The app on the repository's sample workbench, opened as the command
    /// line opens it, with the copies of unsaved work kept in the test's
    /// own folder. The sample is only read: a test on this bench must not
    /// save, because Save would write to the sample itself.
    fn with_workbench(test: &str) -> Self {
        let folder = TestFolder::new(test);
        let copies = Autosave::in_folder(folder.path().join("copies"));
        let (session, not_opened) =
            crate::open_session(Some(&start::workbench()), Some(copies)).expect("a session");
        assert_eq!(not_opened, None);
        let mut bench = Self::start(folder, session, Setup::default());
        bench.harness.run();
        bench
    }

    /// The app started on `session`, in `folder`.
    fn start(folder: TestFolder, session: Session, setup: Setup) -> Self {
        // The adapter is asked for as the app's window asks for it: the
        // window library's own defaults, with nothing chosen here. The
        // harness's own default would prefer a software adapter, which is
        // not what the app does. Only the window is missing.
        let gpu = create_render_state(
            WgpuSetup::CreateNew(WgpuSetupCreateNew::without_display_handle()),
            RendererOptions::PREDICTABLE,
        );
        let outcome = Outcome::default();
        let options = Options {
            folder: Some(folder.path().to_owned()),
            ..setup.options
        };

        let harness = Harness::builder()
            .with_size(WINDOW)
            .with_pixels_per_point(setup.pixels_per_point)
            // The harness would paint a pointer of its own on each picture.
            .with_render_cursor(false)
            .with_max_steps(setup.max_steps)
            .with_step_dt(setup.seconds_a_frame)
            .renderer(WgpuTestRenderer::from_render_state(gpu.clone()))
            .build_eframe(|cc| {
                KerfApp::with_fault(cc, session, options, outcome.clone(), setup.fault)
                    .expect("the app starts on the test's device")
            });
        Self {
            harness,
            gpu,
            outcome,
            folder,
        }
    }

    fn app(&self) -> &KerfApp {
        self.harness.state()
    }

    fn session(&self) -> &Session {
        self.app().session()
    }

    fn camera(&self) -> Camera {
        self.app().view().camera()
    }

    fn angles(&self) -> (f64, f64) {
        let camera = self.camera();
        (camera.yaw_degrees, camera.pitch_degrees)
    }

    fn draws(&self) -> u64 {
        self.app().view().draws()
    }

    fn scene(&self) -> &Scene {
        self.app().view().scene().expect("the view has a scene")
    }

    /// The numbers of the parts in the scene, in order.
    fn parts_on_show(&self) -> Vec<u64> {
        self.scene().items.iter().map(|item| item.id).collect()
    }

    /// The numbers of the selected parts, in order.
    fn selected(&self) -> Vec<u64> {
        self.session()
            .selection()
            .iter()
            .map(|part| part.get())
            .collect()
    }

    /// The numbers of the project's parts, in order.
    fn parts(&self) -> Vec<PartId> {
        self.session()
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .collect()
    }

    fn status(&self) -> String {
        self.app().status().text().to_owned()
    }

    /// The window as egui draws it: the last frame's output, drawn by
    /// egui's renderer on the bench's device and read back.
    fn window(&mut self) -> Picture {
        let image = self.harness.render().expect("egui draws the frame");
        Picture {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        }
    }

    /// Where the 3D view is in the window, in points.
    fn view_rect(&self) -> egui::Rect {
        self.harness.get_by_label(VIEW_LABEL).rect()
    }

    /// Where the 3D view's picture is in the window, in pixels: its left
    /// and top, and its width and height. The view starts and ends on
    /// whole pixels, the nearest to where its panel does.
    fn view_pixels(&self) -> [u32; 4] {
        let rect = self.view_rect();
        let scale = self.harness.ctx.pixels_per_point();
        let pixels = |points: f32| (points * scale).round() as u32;
        let (left, top) = (pixels(rect.left()), pixels(rect.top()));
        [
            left,
            top,
            pixels(rect.right()) - left,
            pixels(rect.bottom()) - top,
        ]
    }

    /// The part of the window that is the 3D view, as egui draws it.
    fn view_in_window(&mut self) -> Picture {
        let [left, top, width, height] = self.view_pixels();
        self.window().crop(left, top, width, height)
    }

    /// The texture the view has on show, read back from the device.
    fn texture(&self) -> Picture {
        let texture = self
            .app()
            .view()
            .texture()
            .expect("the view has a texture on show");
        read_back(&self.gpu, texture)
    }

    /// A place in the view where nothing stands: near its top left corner.
    /// The project is framed in the middle of the view, well clear of it.
    fn empty_place(&self) -> egui::Pos2 {
        self.view_rect().min + egui::vec2(24.0, 24.0)
    }

    /// Where a part is seen in the window: the middle of its box, through
    /// the view's camera.
    fn place_of(&self, part: PartId) -> egui::Pos2 {
        let rect = self.view_rect();
        let item = self
            .scene()
            .items
            .iter()
            .find(|item| item.id == part.get())
            .unwrap_or_else(|| panic!("{part} is in the scene"));
        let alone = Scene {
            items: vec![item.clone()],
            ground: None,
        };
        let (low, high) = alone.bounds_mm().expect("the part has a box");
        let middle = [
            f64::midpoint(low[0], high[0]),
            f64::midpoint(low[1], high[1]),
            f64::midpoint(low[2], high[2]),
        ];
        let [across, down] = self
            .camera()
            .project(middle, [f64::from(rect.width()), f64::from(rect.height())])
            .expect("the part is in front of the eye");
        rect.min + egui::vec2(across as f32, down as f32)
    }

    /// A drag by hand with the main button: it goes down at
    /// [`Bench::empty_place`], the pointer moves, it comes up. Each is its
    /// own frame, as egui gets them. Then the app is left to settle.
    fn pointer_drag(&mut self, right: f32, down: f32) {
        let from = self.empty_place();
        let to = from + egui::vec2(right, down);
        self.harness.drag_at(from);
        self.harness.hover_at(to);
        self.harness.drop_at(to);
        self.harness.run();
    }

    /// Where a place in the world is seen in the window, through the view's
    /// camera.
    fn seen_at(&self, at_mm: [f64; 3]) -> egui::Pos2 {
        let rect = self.view_rect();
        let [across, down] = self
            .camera()
            .project(at_mm, [f64::from(rect.width()), f64::from(rect.height())])
            .expect("the place is in front of the eye");
        rect.min + egui::vec2(across as f32, down as f32)
    }

    /// The line of sight through a place in the window.
    fn ray_at(&self, at: egui::Pos2) -> kerf_render::Ray {
        let rect = self.view_rect();
        let at = at - rect.min;
        self.camera()
            .ray(
                [f64::from(at.x), f64::from(at.y)],
                [f64::from(rect.width()), f64::from(rect.height())],
            )
            .expect("a line of sight")
    }

    /// The first half of a drag by hand: the main button goes down at
    /// `from` with these modifier keys held, and the pointer moves to each
    /// of `through` in turn, a frame for each, as egui gets them. The
    /// button stays down, and the app is left to settle.
    fn hold_and_move(
        &mut self,
        from: egui::Pos2,
        through: &[egui::Pos2],
        modifiers: egui::Modifiers,
    ) {
        self.harness.hover_at(from);
        self.harness.event(egui::Event::ModifiersChanged(modifiers));
        self.harness.event(egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        });
        for to in through {
            self.harness.hover_at(*to);
        }
        self.harness.run();
    }

    /// Moves the pointer, with whatever is held still held.
    fn move_to(&mut self, to: egui::Pos2) {
        self.harness.hover_at(to);
        self.harness.run();
    }

    /// Presses or lets go of modifier keys in the middle of a drag.
    fn hold_keys(&mut self, modifiers: egui::Modifiers) {
        self.harness.event(egui::Event::ModifiersChanged(modifiers));
        self.harness.run();
    }

    /// The second half of a drag by hand: the main button comes up where
    /// the pointer is, at `at`, and then every modifier key.
    fn let_go(&mut self, at: egui::Pos2) {
        self.harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        self.harness
            .event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        self.harness.run();
    }

    /// Where a stock's row is in the library, scrolled to first as a hand
    /// would with the wheel.
    fn row_place(&mut self, key: &str) -> egui::Pos2 {
        let name = {
            let stock = self
                .session()
                .catalog()
                .stock(&StockId::new(key))
                .unwrap_or_else(|| panic!("the catalogue has {key}"));
            crate::panels::library::row_text(stock, self.session().document().units())
        };
        self.harness.get_by_label(&name).scroll_to_me();
        self.harness.run();
        self.harness.get_by_label(&name).rect().center()
    }

    /// Picks a stock up from its row in the library and carries it to a
    /// place in the window, with the button still down.
    fn carry_from_library(&mut self, key: &str, to: egui::Pos2) {
        let from = self.row_place(key);
        self.hold_and_move(from, &[to], egui::Modifiers::NONE);
    }

    /// A click in the window with the main button, with these modifier
    /// keys held, and the app left to settle with the pointer still there.
    fn click_at(&mut self, at: egui::Pos2, modifiers: egui::Modifiers) {
        self.harness.hover_at(at);
        self.harness.event(egui::Event::ModifiersChanged(modifiers));
        for pressed in [true, false] {
            self.harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            });
        }
        self.harness
            .event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        self.harness.run();
    }

    fn press(&mut self, key: egui::Key) {
        self.harness.key_press(key);
        self.harness.run();
    }

    fn press_with(&mut self, modifiers: egui::Modifiers, key: egui::Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.harness.run();
    }

    /// Clicks the widget with this name and lets the app settle. The
    /// pointer is taken away afterwards, so that it marks nothing.
    ///
    /// A button of the toolbar is not it: the toolbar has its own buttons
    /// for what the panels offer, by the same names. [`Bench::press_tool`]
    /// clicks those.
    fn click(&mut self, name: &str) {
        self.widget(name).click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    /// Runs frames until the shapes worker has answered everything it was
    /// asked, every shape and the check for clashes of the project as it
    /// is, giving it time between them, for at most a minute; then lets the
    /// window settle. A frame that only waits for egui to settle can end
    /// before a slow worker answers, and its answer then wakes the window.
    fn wait_for_the_shaper(&mut self) {
        let started = std::time::Instant::now();
        while !self.app().shaper().at_rest(self.session().revision()) {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "waited a minute for the shapes worker"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.harness.step();
        }
        self.harness.run();
    }

    /// Where the widget `name` is once the window has come to rest: egui
    /// asks for no more frames, so no list is still turning after the wheel
    /// and no dialog is still opening. Nothing that comes later moves it, a
    /// picture or another answer from a worker included: the chooser, the
    /// one list a worker fills while it is open, keeps every button where
    /// it is and what it is as they come (`tests::steady`).
    fn at_rest(&mut self, name: &str) -> egui::Rect {
        self.harness.run();
        self.harness.get_by_label(name).rect()
    }

    /// Clicks a widget in a list that may go on past the end of its panel.
    /// The list is scrolled to the widget first, as a hand would with the
    /// wheel: a click lands where the pointer is, whatever is drawn there,
    /// so it is aimed once the list is at rest.
    fn click_in_list(&mut self, name: &str) {
        self.harness.get_by_label(name).scroll_to_me();
        self.at_rest(name);
        self.click(name);
    }

    /// The words of the chooser's line over the joints that do not fit, if
    /// it has one.
    fn unfit_line(&self) -> Option<String> {
        self.harness
            .query_all_by_label_contains(" not fit here")
            .find_map(|node| {
                let node = node.accesskit_node();
                (node.role() == egui::Role::DisclosureTriangle)
                    .then(|| node.label())
                    .flatten()
            })
    }

    /// Whether the chooser's fold of the joints that do not fit is open.
    fn unfit_open(&self) -> bool {
        let line = self
            .unfit_line()
            .expect("the chooser folds what does not fit");
        self.harness
            .get_by_label(&line)
            .accesskit_node()
            .data()
            .is_expanded()
            == Some(true)
    }

    /// Opens or closes the chooser's fold of the joints that do not fit,
    /// by a click on its line.
    fn click_unfit(&mut self) {
        let line = self
            .unfit_line()
            .expect("the chooser folds what does not fit");
        self.click_in_list(&line);
    }

    /// Adds a part of the stock with this key by its Add button in the
    /// library.
    fn add(&mut self, key: &str) {
        let name = {
            let stock = self
                .session()
                .catalog()
                .stock(&StockId::new(key))
                .unwrap_or_else(|| panic!("the catalogue has {key}"));
            crate::panels::library::add_button_name(stock)
        };
        self.click_in_list(&name);
    }

    /// The widget with this name outside the toolbar.
    fn widget<'a>(&'a self, name: &'a str) -> egui_kittest::Node<'a> {
        self.harness
            .get_by(move |node| !in_the_toolbar(node) && node.label().as_deref() == Some(name))
    }

    /// The toolbar's button with these words.
    fn tool<'a>(&'a self, words: &'a str) -> egui_kittest::Node<'a> {
        self.harness
            .get_by(move |node| in_the_toolbar(node) && node.label().as_deref() == Some(words))
    }

    /// Clicks the toolbar's button with these words, with the pointer, and
    /// lets the app settle.
    fn press_tool(&mut self, words: &str) {
        self.tool(words).click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    /// Opens a menu and clicks one of its entries.
    fn choose(&mut self, menu: &str, entry: &str) {
        self.click(menu);
        self.entry(entry).click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    /// The entry of the open menu with these words. An entry is named by
    /// its words and then its shortcut, as a screen reader says it. A
    /// button with the same words outside the menu, such as the joint
    /// panel's, is not it.
    fn entry<'a>(&'a self, words: &'a str) -> egui_kittest::Node<'a> {
        self.harness.get_by(move |node| {
            in_a_menu(node)
                && node
                    .label()
                    .is_some_and(|label| is_the_entry(&label, words))
        })
    }

    /// Whether the open menu has an entry with these words, and whether
    /// it can be chosen.
    fn entry_is_offered(&self, words: &str) -> Option<bool> {
        self.harness
            .query_by(move |node| {
                in_a_menu(node)
                    && node
                        .label()
                        .is_some_and(|label| is_the_entry(&label, words))
            })
            .map(|entry| !entry.accesskit_node().is_disabled())
    }

    /// Closes whatever menu is open.
    fn close_menu(&mut self) {
        self.press(egui::Key::Escape);
    }

    /// Types into the text field with this name, replacing what it holds,
    /// and presses Enter.
    fn enter(&mut self, field: &str, text: &str) {
        self.type_into(field, text);
        self.press(egui::Key::Enter);
    }

    /// Types into the text field with this name, replacing what it holds,
    /// and leaves the keyboard in the field.
    ///
    /// A field that is given the keyboard selects what it holds, so typing
    /// replaces it. A field that already has the keyboard does not, so the
    /// test selects it all as a hand would, with Ctrl+A.
    fn type_into(&mut self, field: &str, text: &str) {
        if !self.field(field).is_focused() {
            self.field(field).focus();
            self.harness.run();
        } else {
            self.press_with(egui::Modifiers::COMMAND, egui::Key::A);
        }
        self.field(field).type_text(text);
        self.harness.run();
    }

    /// The text field with this name.
    fn field<'a>(&'a self, name: &'a str) -> egui_kittest::Node<'a> {
        self.harness
            .get_by_role_and_label(egui::Role::TextInput, name)
    }

    /// What the text field with this name shows.
    fn shown_in(&self, field: &str) -> String {
        self.field(field).value().unwrap_or_default()
    }

    /// Whether a label, a button or anything else with exactly these words
    /// is in the window.
    fn says(&self, words: &str) -> bool {
        self.harness.query_all_by_label(words).next().is_some()
    }

    /// Whether anything in the window has these words in it.
    fn mentions(&self, words: &str) -> bool {
        self.harness
            .query_all_by_label_contains(words)
            .next()
            .is_some()
    }

    fn dialog(&self) -> &Dialog {
        self.app().dialog()
    }

    /// Waits, for at most a minute, until the chooser for several parts
    /// has what its worker found, and returns it.
    fn wait_for_the_places(&mut self) -> std::sync::Arc<crate::session::joints::Among> {
        let started = std::time::Instant::now();
        loop {
            match self.dialog() {
                Dialog::JoinSeveral {
                    found: crate::places::Found::Ready(among),
                    ..
                } => {
                    let among = std::sync::Arc::clone(among);
                    self.harness.run();
                    return among;
                }
                Dialog::JoinSeveral { .. } => {}
                other => panic!("the chooser for several parts is open: {other:?}"),
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "waited a minute for where the joints fit"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.harness.step();
        }
    }

    fn root_output(&self) -> &egui::ViewportOutput {
        &self.harness.output().viewport_output[&egui::ViewportId::ROOT]
    }

    /// How soon the last frame asked for another. Zero is at once, and
    /// `Duration::MAX` is never.
    fn repaint_delay(&self) -> Duration {
        self.root_output().repaint_delay
    }

    /// Whether the last frame asked the window to close.
    fn asked_to_close(&self) -> bool {
        self.root_output()
            .commands
            .contains(&egui::ViewportCommand::Close)
    }

    /// Whether the last frame put a close of the window off.
    fn put_the_close_off(&self) -> bool {
        self.root_output()
            .commands
            .contains(&egui::ViewportCommand::CancelClose)
    }

    /// Asks the window to close, as its close button does, and runs the
    /// frame that hears it.
    fn ask_to_close(&mut self) {
        self.harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        self.harness.step();
    }

    /// The copies of unsaved work in the test's folder.
    fn copies(&self) -> Vec<PathBuf> {
        copies_in(&self.folder)
    }
}

/// Whether a node is inside an open menu.
fn in_a_menu(node: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
    let mut above = node.parent();
    while let Some(up) = above {
        if up.role() == eframe::egui::accesskit::Role::Menu {
            return true;
        }
        above = up.parent();
    }
    false
}

/// Whether a node is one of the toolbar's.
fn in_the_toolbar(node: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
    let mut above = node.parent();
    while let Some(up) = above {
        if up.role() == eframe::egui::accesskit::Role::Toolbar {
            return true;
        }
        above = up.parent();
    }
    false
}

/// Whether a menu entry named `label` is the one with these words: the
/// words alone, or the words and then a shortcut, which is one word.
fn is_the_entry(label: &str, words: &str) -> bool {
    label == words
        || label
            .strip_prefix(words)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|shortcut| !shortcut.is_empty() && !shortcut.contains(' '))
}

/// The copies of unsaved work that are kept under `folder`.
fn copies_in(folder: &TestFolder) -> Vec<PathBuf> {
    std::fs::read_dir(folder.path().join("copies")).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == kerf_io::EXTENSION)
                })
                .collect()
        },
    )
}

/// Copies a texture into memory.
fn read_back(gpu: &RenderState, texture: &wgpu::Texture) -> Picture {
    let (width, height) = (texture.width(), texture.height());
    let row_bytes = width * 4;
    // The adapter copies whole rows, each padded to a multiple of 256 bytes.
    let padded_row_bytes = row_bytes.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kerf-app test read-back"),
        size: u64::from(padded_row_bytes) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("kerf-app test read-back"),
        });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row_bytes),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    let submission = gpu.queue.submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(60)),
        })
        .expect("the adapter finishes the copy");
    receiver
        .try_recv()
        .expect("the adapter says when the copy is ready")
        .expect("the copy can be read");

    let mapped = buffer.get_mapped_range(..).expect("the copy is in memory");
    let mut rgba = Vec::with_capacity(row_bytes as usize * height as usize);
    for row in mapped
        .chunks(padded_row_bytes as usize)
        .take(height as usize)
    {
        rgba.extend_from_slice(&row[..row_bytes as usize]);
    }
    drop(mapped);
    buffer.unmap();
    Picture {
        width,
        height,
        rgba,
    }
}

/// Keeps a picture for looking at, if `KERF_TEST_IMAGE_DIR` names a folder.
/// Returns where it was kept.
fn keep(name: &str, picture: &Picture) -> Option<PathBuf> {
    let folder = std::env::var_os("KERF_TEST_IMAGE_DIR")?;
    let path = PathBuf::from(folder).join(format!("{name}.png"));
    save_png(
        &path,
        [picture.width as usize, picture.height as usize],
        &picture.rgb(),
    )
    .expect("KERF_TEST_IMAGE_DIR names a folder that can be written to");
    Some(path)
}

/// Reads a PNG file the app saved. The app saves no alpha, so every pixel
/// comes back opaque.
fn read_png(path: &Path) -> Picture {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("the app saved the file"));
    let mut reader = png::Decoder::new(file).read_info().expect("a PNG file");
    let mut rgb = vec![
        0;
        reader
            .output_buffer_size()
            .expect("a picture that fits in memory")
    ];
    let info = reader.next_frame(&mut rgb).expect("one picture");
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    Picture {
        width: info.width,
        height: info.height,
        rgba: rgb
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[red, green, blue]| [red, green, blue, 255])
            .collect(),
    }
}

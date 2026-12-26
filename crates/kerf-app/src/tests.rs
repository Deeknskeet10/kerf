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
//! Each fault the plan names is planted once ([`Fault`]) and the flow that
//! should notice it is run again: the test passes only if the flow fails,
//! and fails for the right reason.
//!
//! Set `KERF_TEST_IMAGE_DIR` to a folder to keep the pictures the flows
//! look at, as PNG files, for looking at by eye.

mod measure;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
use eframe::egui_wgpu::{RenderState, RendererOptions, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state};
use kerf_render::{AdapterReport, Camera, ImageSize, SceneRenderer, render_offscreen};

use self::measure::{Picture, mean_difference, not_blank, share_differing};
use crate::app::{KerfApp, Options};
use crate::demo_part::{self, DemoPart};
use crate::error::{AppError, one_line};
use crate::orbit::{Drag, TurnTool, orbit};
use crate::outcome::{Outcome, Showed};
use crate::pictures::{PicturePlan, save_png};
use crate::view::{Fault, KEY_STEP_PIXELS, VIEW_LABEL};

// The limits, from the plan (docs/milestone-0-plan.md, 6D). Means are in
// 255ths, as `measure::mean_difference` gives them.

/// A drag must change the picture by at least this much on average.
const A_DRAG_CHANGES_AT_LEAST: f64 = 2.0;
/// Dragging back must bring the picture back to within this much.
const DRAGGING_BACK_RESTORES_WITHIN: f64 = 1.0;
/// The app's view and the offscreen render may differ by this much on
/// average,
const SAME_VIEW_MEAN_AT_MOST: f64 = 1.0;
/// and in this share of their pixels
const SAME_VIEW_SHARE_AT_MOST: f64 = 0.01;
/// by more than this.
const SAME_VIEW_FAR_OFF: u8 = 4;

/// The window's size in the tests, in points.
const WINDOW: egui::Vec2 = egui::vec2(400.0, 300.0);
/// Where the tests put the button down.
const PRESS_AT: egui::Pos2 = egui::pos2(170.0, 140.0);

/// How the app under test is set up.
struct Setup {
    options: Options,
    fault: Fault,
    pixels_per_point: f32,
    /// How many frames the harness may take to settle. `None` for its own
    /// limit.
    max_steps: Option<u64>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            options: Options::default(),
            fault: Fault::None,
            pixels_per_point: 1.0,
            max_steps: None,
        }
    }
}

/// The app on a test bench: running in a harness, with the device it draws
/// on in reach.
struct Bench {
    harness: Harness<'static, KerfApp>,
    /// The device, queue and adapter the app's view and egui both draw on.
    gpu: RenderState,
    part: DemoPart,
    outcome: Outcome,
}

impl Bench {
    fn new() -> Self {
        Self::with(Setup::default())
    }

    fn with_fault(fault: Fault) -> Self {
        Self::with(Setup {
            fault,
            ..Setup::default()
        })
    }

    fn with(setup: Setup) -> Self {
        let part = demo_part::build().expect("the demo part builds");
        // The adapter is asked for as the app's window asks for it: the
        // window library's own defaults, with nothing chosen here. The
        // harness's own default would prefer a software adapter, which is
        // not what the app does. Only the window is missing.
        let gpu = create_render_state(
            WgpuSetup::CreateNew(WgpuSetupCreateNew::without_display_handle()),
            RendererOptions::PREDICTABLE,
        );
        let outcome = Outcome::default();

        let mut builder = Harness::builder()
            .with_size(WINDOW)
            .with_pixels_per_point(setup.pixels_per_point)
            // The harness would paint a pointer of its own on each picture.
            .with_render_cursor(false)
            .renderer(WgpuTestRenderer::from_render_state(gpu.clone()));
        if let Some(max_steps) = setup.max_steps {
            builder = builder.with_max_steps(max_steps);
        }
        let harness = builder.build_eframe(|cc| {
            KerfApp::with_fault(cc, &part, setup.options, outcome.clone(), setup.fault)
                .expect("the app starts on the test's device")
        });
        Self {
            harness,
            gpu,
            part,
            outcome,
        }
    }

    fn app(&self) -> &KerfApp {
        self.harness.state()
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

    /// The texture the view has on show, read back from the device.
    fn texture(&self) -> Picture {
        let texture = self
            .app()
            .view()
            .texture()
            .expect("the view has a texture on show");
        read_back(&self.gpu, texture)
    }

    /// A drag by hand: the button goes down at [`PRESS_AT`], the pointer
    /// moves, the button comes up. Each is its own frame, as egui gets them.
    /// Then the app is left to settle.
    fn pointer_drag(&mut self, right: f32, down: f32) {
        let to = PRESS_AT + egui::vec2(right, down);
        self.harness.drag_at(PRESS_AT);
        self.harness.hover_at(to);
        self.harness.drop_at(to);
        self.harness.run();
    }

    fn press(&mut self, key: egui::Key) {
        self.harness.key_press(key);
        self.harness.run();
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
fn keep(name: &str, picture: &Picture) {
    let Some(folder) = std::env::var_os("KERF_TEST_IMAGE_DIR") else {
        return;
    };
    let path = PathBuf::from(folder).join(format!("{name}.png"));
    save_png(
        &path,
        [picture.width as usize, picture.height as usize],
        &picture.rgb(),
    )
    .expect("KERF_TEST_IMAGE_DIR names a folder that can be written to");
}

/// A folder of this test's own, under the system's temporary folder.
fn scratch_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("kerf-app-test-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written to");
    folder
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

/// Why a flow failed. The tests with a planted fault ask which.
#[derive(Debug, PartialEq)]
enum Failed {
    /// The view shows no part.
    Blank(String),
    /// A drag left the picture as it was.
    DragChangedNothing(String),
    /// Dragging back did not bring the picture back.
    NotRestored(String),
    /// The view is not what the renderer draws for the app's camera.
    NotTheSameView(String),
}

/// What the drag flow measured.
#[derive(Debug)]
struct DragMeasured {
    /// The share of the window the part takes before the drag.
    part_share: f64,
    /// How much the drag changed the window, in 255ths.
    changed_by: f64,
    /// How far the window is from where it began after dragging back.
    restored_within: f64,
    /// The view's angles after the drag.
    turned_to: (f64, f64),
}

impl std::fmt::Display for DragMeasured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the part takes {:.2}% of the window; the drag changed it by a mean of {:.3}/255 \
             (at least {A_DRAG_CHANGES_AT_LEAST}); dragging back left it {:.3}/255 from where \
             it began (at most {DRAGGING_BACK_RESTORES_WITHIN}); the drag turned the view to \
             yaw {} and pitch {}",
            self.part_share * 100.0,
            self.changed_by,
            self.restored_within,
            self.turned_to.0,
            self.turned_to.1
        )
    }
}

/// The UI test's flow: the window shows the part; a drag by hand of 60
/// pixels right and 20 down changes the picture; the same drag back
/// restores it.
fn drag_and_drag_back(bench: &mut Bench, name: &str) -> Result<DragMeasured, Failed> {
    // Panics if the app keeps asking for frames: a view that does not
    // settle fails here.
    bench.harness.run();
    let before = bench.window();
    keep(&format!("{name}-1-before"), &before);
    let part_share = not_blank(&before).map_err(Failed::Blank)?;

    bench.pointer_drag(60.0, 20.0);
    let turned_to = bench.angles();
    let after = bench.window();
    keep(&format!("{name}-2-after-the-drag"), &after);
    let changed_by = mean_difference(&before, &after).map_err(Failed::DragChangedNothing)?;
    if changed_by < A_DRAG_CHANGES_AT_LEAST {
        return Err(Failed::DragChangedNothing(format!(
            "a drag changed the window by a mean of {changed_by:.3}/255, and it must be at \
             least {A_DRAG_CHANGES_AT_LEAST}/255"
        )));
    }
    not_blank(&after).map_err(Failed::Blank)?;

    bench.pointer_drag(-60.0, -20.0);
    let back = bench.window();
    keep(&format!("{name}-3-dragged-back"), &back);
    let restored_within = mean_difference(&before, &back).map_err(Failed::NotRestored)?;
    if restored_within > DRAGGING_BACK_RESTORES_WITHIN {
        return Err(Failed::NotRestored(format!(
            "after dragging back the window is a mean of {restored_within:.3}/255 from where \
             it began, and it must be within {DRAGGING_BACK_RESTORES_WITHIN}/255"
        )));
    }
    Ok(DragMeasured {
        part_share,
        changed_by,
        restored_within,
        turned_to,
    })
}

/// How far apart two pictures that should be the same are: the mean
/// difference in 255ths, and the share of pixels more than
/// [`SAME_VIEW_FAR_OFF`] apart.
#[derive(Debug, Clone, Copy)]
struct Apart {
    mean: f64,
    far_off_share: f64,
}

impl std::fmt::Display for Apart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "mean {:.4}/255 (at most {SAME_VIEW_MEAN_AT_MOST}), {:.3}% of pixels more than \
             {SAME_VIEW_FAR_OFF}/255 apart (at most {}%)",
            self.mean,
            self.far_off_share * 100.0,
            SAME_VIEW_SHARE_AT_MOST * 100.0
        )
    }
}

/// `Ok` if the two pictures are the same view within the plan's limits.
fn same_view(a: &Picture, b: &Picture, what: &str) -> Result<Apart, Failed> {
    let failed = |reason: String| Failed::NotTheSameView(format!("{what}: {reason}"));
    let apart = Apart {
        mean: mean_difference(a, b).map_err(failed)?,
        far_off_share: share_differing(a, b, SAME_VIEW_FAR_OFF).map_err(failed)?,
    };
    if apart.mean > SAME_VIEW_MEAN_AT_MOST || apart.far_off_share > SAME_VIEW_SHARE_AT_MOST {
        return Err(failed(format!(
            "a mean of {:.3}/255 apart (at most {SAME_VIEW_MEAN_AT_MOST}), and {:.2}% of pixels \
             more than {SAME_VIEW_FAR_OFF}/255 apart (at most {:.0}%)",
            apart.mean,
            apart.far_off_share * 100.0,
            SAME_VIEW_SHARE_AT_MOST * 100.0
        )));
    }
    Ok(apart)
}

/// What the same-view flow measured.
#[derive(Debug)]
struct SameViewMeasured {
    /// The view's texture against `kerf_render::render_offscreen`.
    against_shot: Apart,
    /// The view's texture against a second renderer on the app's device.
    against_a_second_renderer: Apart,
    /// The window as egui draws it against the view's texture.
    window_against_texture: Apart,
}

impl std::fmt::Display for SameViewMeasured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "against the offscreen render: {}; against a second renderer on the same \
             device: {}; the window against the texture: {}",
            self.against_shot, self.against_a_second_renderer, self.window_against_texture
        )
    }
}

/// The same-view flow. The texture the app has on show is read back and
/// compared with three other pictures of the same mesh from the app's
/// camera, at the same size:
///
/// 1. What `kerf-cli shot` draws: `kerf_render::render_offscreen`. That
///    function makes a device of its own, so this is the same adapter (the
///    test checks that it is) and not the same device.
/// 2. What a second `SceneRenderer` draws into a second texture on the very
///    device and queue the app's view uses.
/// 3. The window as egui draws it, which must be the texture and nothing
///    else, pixel for pixel.
fn same_view_as_shot(bench: &mut Bench, name: &str) -> Result<SameViewMeasured, Failed> {
    let camera = bench.camera();
    let shown = bench.texture();
    keep(&format!("{name}-the-apps-texture"), &shown);

    let rendered = render_offscreen(
        &bench.part.mesh,
        &camera,
        ImageSize {
            width: shown.width,
            height: shown.height,
        },
    )
    .expect("the offscreen renderer draws the demo part");
    assert_eq!(
        rendered.adapter,
        AdapterReport::from(&bench.gpu.adapter.get_info()),
        "the offscreen render and the app's view were drawn by different adapters, so their \
         pictures cannot be held to these limits"
    );
    let shot = Picture {
        width: rendered.image.size.width,
        height: rendered.image.size.height,
        rgba: rendered.image.rgba,
    };
    keep(&format!("{name}-the-offscreen-render"), &shot);
    let against_shot = same_view(&shown, &shot, "the view and the offscreen render")?;

    let afresh = drawn_afresh(bench, &camera, &shown);
    let against_a_second_renderer = same_view(
        &shown,
        &afresh,
        "the view and a second renderer on the same device",
    )?;

    let window = bench.window();
    keep(&format!("{name}-the-window"), &window);
    let window_against_texture = same_view(&window, &shown, "the window and the view's texture")?;

    Ok(SameViewMeasured {
        against_shot,
        against_a_second_renderer,
        window_against_texture,
    })
}

/// The demo part drawn from `camera` by a renderer made for the purpose,
/// into a texture made for the purpose, on the bench's device and queue.
fn drawn_afresh(bench: &Bench, camera: &Camera, like: &Picture) -> Picture {
    let mut scene = SceneRenderer::new(&bench.gpu.device, &bench.gpu.queue)
        .expect("a second renderer on the app's device");
    scene
        .set_mesh(&bench.part.mesh)
        .expect("the demo part's mesh");
    let texture = bench.gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kerf-app test second picture"),
        size: wgpu::Extent3d {
            width: like.width,
            height: like.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: kerf_render::TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    scene
        .draw(camera, &texture)
        .expect("the second renderer draws");
    read_back(&bench.gpu, &texture)
}

/// The UI test. The view shows the part, a drag by hand turns it, and
/// dragging back restores it.
///
/// The drag is 60 pixels right and 20 down, at half a degree a pixel: yaw
/// 60 - 30 = 30, pitch 30 + 10 = 40. Dragging back: yaw 30 + 30 = 60,
/// pitch 40 - 10 = 30, the home view again.
#[test]
fn the_view_shows_the_part_and_a_drag_turns_it_and_dragging_back_restores_it() {
    let mut bench = Bench::new();
    // A screen reader, and a test, can find the view by its name.
    bench.harness.get_by_label(VIEW_LABEL);
    let home = bench.camera();
    assert_eq!(bench.angles(), (60.0, 30.0), "the home view");

    let measured = drag_and_drag_back(&mut bench, "ui").expect("the drag flow");
    println!("kerf-app measured, drag flow: {measured}");
    assert_eq!(measured.turned_to, (30.0, 40.0));
    assert_eq!(bench.camera(), home);
    assert_eq!(bench.app().view().tool(), TurnTool::Idle);
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// The same view as `shot`, at the home view and again after a drag by hand
/// of 90 pixels left and 40 down (yaw 60 + 45 = 105, pitch 30 + 20 = 50),
/// so that the texture is shown to follow the camera.
fn the_app_shows_what_shot_draws(pixels_per_point: f32, name: &str) {
    let mut bench = Bench::with(Setup {
        pixels_per_point,
        ..Setup::default()
    });
    bench.harness.run();
    let shown = bench.texture();
    let expected = [
        (WINDOW.x * pixels_per_point).round() as u32,
        (WINDOW.y * pixels_per_point).round() as u32,
    ];
    assert_eq!([shown.width, shown.height], expected);
    println!(
        "kerf-app adapter: {}",
        AdapterReport::from(&bench.gpu.adapter.get_info())
    );

    let at_home = same_view_as_shot(&mut bench, &format!("{name}-home")).expect("the home view");
    println!("kerf-app measured, same view at home, {pixels_per_point} pixels a point: {at_home}");

    bench.pointer_drag(-90.0, 40.0);
    assert_eq!(bench.angles(), (105.0, 50.0));
    let turned = same_view_as_shot(&mut bench, &format!("{name}-turned")).expect("the turned view");
    println!("kerf-app measured, same view turned, {pixels_per_point} pixels a point: {turned}");
    assert_eq!(bench.outcome.result(), Ok(()));
}

#[test]
fn the_app_shows_what_shot_draws_pixel_for_pixel() {
    the_app_shows_what_shot_draws(1.0, "same-view");
}

/// On a screen with one and a half pixels to the point the window of 400 x
/// 300 points is 600 x 450 pixels, and so is the texture.
#[test]
fn the_app_shows_what_shot_draws_on_a_screen_of_another_scale() {
    the_app_shows_what_shot_draws(1.5, "same-view-scaled");
}

/// Repaints only on change.
///
/// Once the view has settled the app asks for no frame and draws the scene
/// no more. A drag is drawn: once for each frame in which the pointer
/// moved, in that frame, and not for the press or the release. The same
/// holds for a key and for a new window size.
///
/// The app draws the turned view in the frame that turned it, so it never
/// has to ask for a frame to show a change. The frame after a pointer or
/// key event is one egui asks for itself; the test records that it does.
#[test]
fn the_scene_is_drawn_again_only_when_the_view_changes() {
    let mut bench = Bench::new();
    bench.harness.run();
    assert_eq!(bench.draws(), 1, "opening the window draws the scene once");

    let assert_at_rest = |bench: &mut Bench, draws: u64, when: &str| {
        for frame in 1..=5 {
            bench.harness.step();
            assert_eq!(
                bench.repaint_delay(),
                Duration::MAX,
                "{when}, frame {frame}: a repaint was asked for with nothing changed"
            );
            assert_eq!(bench.draws(), draws, "{when}, frame {frame}");
        }
    };
    assert_at_rest(&mut bench, 1, "settled after opening");

    // The button goes down: nothing has turned yet.
    bench.harness.drag_at(PRESS_AT);
    bench.harness.step();
    assert_eq!(bench.draws(), 1, "a press alone draws nothing");

    // The pointer moves: the scene is drawn in that frame, and the next
    // frame is asked for.
    bench.harness.hover_at(PRESS_AT + egui::vec2(60.0, 20.0));
    bench.harness.step();
    assert_eq!(bench.draws(), 2, "a move draws the scene once");
    assert_eq!(bench.repaint_delay(), Duration::ZERO, "after a drag");

    bench.harness.hover_at(PRESS_AT + egui::vec2(90.0, 20.0));
    bench.harness.step();
    assert_eq!(bench.draws(), 3, "a second move draws it once more");

    // The button comes up where it is: nothing has turned.
    bench.harness.drop_at(PRESS_AT + egui::vec2(90.0, 20.0));
    bench.harness.run();
    assert_eq!(bench.draws(), 3, "a release alone draws nothing");
    assert_at_rest(&mut bench, 3, "settled after the drag");

    // A key turns the view once: one draw.
    bench.press(egui::Key::ArrowLeft);
    assert_eq!(bench.draws(), 4, "an arrow key draws the scene once");
    assert_at_rest(&mut bench, 4, "settled after the key");

    // A new size needs a new picture: one draw, at the new size.
    bench.harness.set_size(egui::vec2(500.0, 320.0));
    bench.harness.run();
    assert_eq!(bench.draws(), 5, "a new size draws the scene once");
    let resized = bench.texture();
    assert_eq!((resized.width, resized.height), (500, 320));
    assert_at_rest(&mut bench, 5, "settled after the new size");
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// The keyboard's way to turn the view. An arrow key is a drag of 30
/// pixels that way, so 15 degrees:
///
/// - Left: yaw 60 + 15 = 75.
/// - Down: pitch 30 + 15 = 45.
/// - Right twice: yaw 75 - 30 = 45.
/// - Up: pitch 45 - 15 = 30.
/// - Home: the view the app opened with.
///
/// The keys work with nothing focused and with the view focused, and the
/// arrow keys do not move the focus off the view.
#[test]
fn the_arrow_keys_turn_the_view_and_home_turns_it_back() {
    let mut bench = Bench::new();
    let home = bench.camera();
    assert_eq!(KEY_STEP_PIXELS, 30.0);

    bench.press(egui::Key::ArrowLeft);
    assert_eq!(bench.angles(), (75.0, 30.0));
    assert_eq!(
        bench.camera(),
        orbit(
            home,
            Drag {
                right: -30.0,
                down: 0.0
            }
        ),
        "a key is the same turn as a drag of that many pixels"
    );
    bench.press(egui::Key::ArrowDown);
    assert_eq!(bench.angles(), (75.0, 45.0));

    // Tab gives the view the keyboard, and the keys still turn it.
    bench.press(egui::Key::Tab);
    assert!(bench.harness.get_by_label(VIEW_LABEL).is_focused());
    bench.press(egui::Key::ArrowRight);
    bench.press(egui::Key::ArrowRight);
    assert_eq!(bench.angles(), (45.0, 45.0));
    bench.press(egui::Key::ArrowUp);
    assert_eq!(bench.angles(), (45.0, 30.0));
    assert!(
        bench.harness.get_by_label(VIEW_LABEL).is_focused(),
        "the arrow keys moved the focus off the view"
    );

    bench.press(egui::Key::Home);
    assert_eq!(bench.camera(), home);
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// The cancel path. Escape in the middle of a drag puts the view back
/// where the drag began, whatever the hand does until the button comes up,
/// and the window shows it. The next drag works as usual.
#[test]
fn escape_gives_up_a_drag_and_puts_the_view_back() {
    let mut bench = Bench::new();
    bench.harness.run();
    let home = bench.camera();
    let before = bench.window();

    bench.harness.drag_at(PRESS_AT);
    bench.harness.hover_at(PRESS_AT + egui::vec2(80.0, 30.0));
    bench.harness.step();
    assert_eq!(bench.angles(), (20.0, 45.0), "yaw 60 - 40, pitch 30 + 15");
    assert_eq!(
        bench.app().view().tool(),
        TurnTool::Following { from: home }
    );

    // egui ends the drag itself on Escape, in the same frame, so the tool
    // goes through "given up" and is idle again by the end of the frame.
    bench.harness.key_press(egui::Key::Escape);
    bench.harness.step();
    assert_eq!(bench.camera(), home, "Escape puts the view back");
    assert_eq!(bench.app().view().tool(), TurnTool::Idle);

    // The button is still down. Moving on turns nothing.
    bench.harness.hover_at(PRESS_AT + egui::vec2(120.0, 60.0));
    bench.harness.step();
    assert_eq!(bench.camera(), home, "the rest of the drag is ignored");
    assert_eq!(bench.app().view().tool(), TurnTool::Idle);

    bench.harness.drop_at(PRESS_AT + egui::vec2(120.0, 60.0));
    bench.harness.run();
    assert_eq!(bench.app().view().tool(), TurnTool::Idle);
    let after = bench.window();
    let apart = mean_difference(&before, &after).expect("two pictures of one size");
    assert!(
        apart <= DRAGGING_BACK_RESTORES_WITHIN,
        "after Escape the window is a mean of {apart}/255 from where it began"
    );

    bench.pointer_drag(60.0, 20.0);
    assert_eq!(bench.angles(), (30.0, 40.0), "the next drag turns the view");
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// Planted fault: a blank view. The part never reaches the renderer, so
/// the window is all background. The UI test's flow fails because the view
/// is blank, and the same-view flow fails too.
#[test]
fn a_blank_view_is_caught() {
    let mut bench = Bench::with_fault(Fault::BlankView);
    let failed = drag_and_drag_back(&mut bench, "fault-blank").expect_err("a blank view");
    assert!(matches!(failed, Failed::Blank(_)), "{failed:?}");
    println!("kerf-app planted fault, blank view: {failed:?}");

    let failed = same_view_as_shot(&mut bench, "fault-blank").expect_err("a blank view");
    assert!(matches!(failed, Failed::NotTheSameView(_)), "{failed:?}");
}

/// Planted fault: a drag that does not move the camera. The UI test's flow
/// fails because the drag changed nothing.
#[test]
fn a_drag_that_does_not_move_the_camera_is_caught() {
    let mut bench = Bench::with_fault(Fault::DeadDrag);
    let home = bench.camera();
    let failed = drag_and_drag_back(&mut bench, "fault-dead-drag").expect_err("a dead drag");
    assert!(
        matches!(failed, Failed::DragChangedNothing(_)),
        "{failed:?}"
    );
    println!("kerf-app planted fault, dead drag: {failed:?}");
    assert_eq!(bench.camera(), home, "the fault is that the camera stays");
    assert_eq!(bench.draws(), 1, "and so nothing is drawn again");
}

/// Planted fault: a texture that is not updated after the camera moves.
/// The camera turns as it should and the picture stays. The UI test's flow
/// fails because the drag changed nothing in the window, and the same-view
/// flow fails because the texture is not what the camera sees.
#[test]
fn a_texture_that_is_not_updated_after_the_camera_moves_is_caught() {
    let mut bench = Bench::with_fault(Fault::StaleTexture);
    let failed = drag_and_drag_back(&mut bench, "fault-stale").expect_err("a stale texture");
    assert!(
        matches!(failed, Failed::DragChangedNothing(_)),
        "{failed:?}"
    );
    println!("kerf-app planted fault, stale texture: {failed:?}");
    assert_eq!(
        bench.angles(),
        (30.0, 40.0),
        "the fault is in the picture: the camera did turn"
    );

    let failed = same_view_as_shot(&mut bench, "fault-stale").expect_err("a stale texture");
    assert!(matches!(failed, Failed::NotTheSameView(_)), "{failed:?}");
    println!("kerf-app planted fault, stale texture: {failed:?}");
}

/// A lost device must not leave the last picture in the window without a
/// word. The device tells the app, and the app stops with the reason and
/// asks its window to close.
#[test]
fn a_lost_device_stops_the_app_with_a_reason() {
    let mut bench = Bench::new();
    bench.harness.run();
    assert_eq!(bench.outcome.result(), Ok(()));

    // The nearest a test can come to a driver that restarts. A driver
    // that really fails is reported at once, from the call that found it
    // out. A device shut down on purpose is reported once it has
    // finished the work it had been given, so the test waits for that.
    bench.gpu.device.destroy();
    let _ = bench.gpu.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(Duration::from_secs(60)),
    });

    bench.harness.step();
    let stopped = bench.outcome.result().expect_err("the app stops");
    assert!(matches!(stopped, AppError::DeviceLost(_)), "{stopped:?}");
    assert!(bench.asked_to_close(), "the window is asked to close");
    println!("kerf-app on a lost device: {}", stopped.one_line());
}

/// An error from the device that nothing was waiting for is the graphics
/// library's cue to panic. The app takes it instead and stops with it.
#[test]
fn a_device_error_no_one_waited_for_stops_the_app_and_does_not_panic() {
    let mut bench = Bench::new();
    bench.harness.run();

    ask_for_a_texture_the_device_refuses(&bench);

    bench.harness.step();
    let stopped = bench.outcome.result().expect_err("the app stops");
    assert!(matches!(stopped, AppError::Gpu(_)), "{stopped:?}");
    assert!(bench.asked_to_close(), "the window is asked to close");
    let line = stopped.one_line();
    assert!(!line.contains('\n'), "{line:?}");
    println!("kerf-app on a device error: {line}");
}

/// `--exit-after-frames 12`: each of the first eleven frames asks for the
/// next, since nothing else would, and the twelfth asks the window to
/// close. Closing takes one more frame, in which the app asks for nothing.
#[test]
fn the_app_closes_itself_after_the_frames_it_was_given() {
    const FRAMES: u64 = 12;
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: Some(FRAMES),
            ..Options::default()
        },
        ..Setup::default()
    });
    // Setting the bench up has shown some frames already.
    let mut shown = bench.app().frames_shown();
    assert!(
        (1..FRAMES - 1).contains(&shown),
        "the bench showed {shown} frames while it was set up, and the test needs fewer"
    );
    while shown < FRAMES - 1 {
        bench.harness.step();
        shown += 1;
        assert_eq!(bench.app().frames_shown(), shown);
        assert!(!bench.asked_to_close(), "frame {shown} closed the window");
        assert_eq!(
            bench.repaint_delay(),
            Duration::ZERO,
            "frame {shown} did not ask for the next"
        );
    }

    bench.harness.step();
    assert_eq!(bench.app().frames_shown(), FRAMES);
    assert!(
        bench.asked_to_close(),
        "frame {FRAMES} did not close the window"
    );

    bench.harness.step();
    assert!(!bench.asked_to_close(), "the app asked to close twice");
    assert_eq!(bench.outcome.result(), Ok(()));
    assert_eq!(
        bench.draws(),
        1,
        "counting frames draws the scene no more often"
    );
}

/// What the app says it showed once it has closed itself: the frames it
/// drew, and the adapter it draws its window with, which here is the one
/// the bench gave it.
///
/// `--exit-after-frames 12`: the twelfth frame asks the window to close and
/// closing takes one more, so 12 + 1 = 13 frames are shown.
#[test]
fn the_app_reports_the_frames_it_showed_and_the_adapter_that_drew_them() {
    const FRAMES: u64 = 12;
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: Some(FRAMES),
            ..Options::default()
        },
        ..Setup::default()
    });
    let adapter = AdapterReport::from(&bench.gpu.adapter.get_info());

    // The adapter is on record from the start, and the count keeps up.
    let so_far = bench
        .outcome
        .showed()
        .expect("the app records its adapter as it starts");
    assert_eq!(so_far.adapter, adapter);
    assert_eq!(so_far.frames, bench.app().frames_shown());
    assert!(
        so_far.frames < FRAMES,
        "the test needs frames still to come"
    );

    while !bench.asked_to_close() {
        assert!(
            bench.app().frames_shown() < FRAMES,
            "the frames are up and the app has not asked to close"
        );
        bench.harness.step();
    }
    // The frame in which the window closes.
    bench.harness.step();

    assert_eq!(
        bench.outcome.showed(),
        Some(Showed {
            frames: 13,
            adapter: adapter.clone()
        })
    );
    // The line is one line whatever the driver calls itself, so the words
    // expected here are put on one line too.
    let line = bench
        .outcome
        .report(Some(FRAMES))
        .expect("nothing went wrong")
        .expect("with the option there is a line");
    assert_eq!(
        line,
        one_line(&format_args!("kerf: showed 13 frames, drawn by {adapter}"))
    );
    println!("kerf-app report: {line}");

    // The same run started without the option prints nothing.
    assert_eq!(bench.outcome.report(None), Ok(None));
}

/// With `--picture-before`, `--drag` and `--picture-after` the app saves a
/// picture of its own window, turns the view as the pointer would, and
/// saves another. The pictures are the window as egui draws it.
///
/// The drag is 60 pixels right and 20 down: yaw 60 - 30 = 30, pitch 30 +
/// 10 = 40, as in the test that drags by hand.
#[test]
fn the_app_saves_a_picture_of_its_own_window_before_and_after_a_drag() {
    let folder = scratch_folder("pictures");
    let plan = PicturePlan {
        before: Some(folder.join("before.png")),
        drag: Some(Drag {
            right: 60.0,
            down: 20.0,
        }),
        after: Some(folder.join("after.png")),
    };
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: None,
            pictures: plan.clone(),
        },
        ..Setup::default()
    });
    let home = bench.app().view().home();

    // The plan takes a few frames: the view keeps its size, a picture is
    // asked for and comes, the view is turned, a picture is asked for and
    // comes.
    let mut frames = bench.app().frames_shown();
    while bench.app().unsaved_picture().is_some() {
        assert!(
            frames < 40,
            "after {frames} frames a picture is still unsaved"
        );
        bench.harness.step();
        frames += 1;
    }
    println!("kerf-app saved both window pictures within {frames} frames");
    assert_eq!(bench.outcome.result(), Ok(()));
    assert_eq!(bench.angles(), (30.0, 40.0));
    assert_eq!(
        bench.camera(),
        orbit(
            home,
            Drag {
                right: 60.0,
                down: 20.0
            }
        )
    );

    let (Some(before_path), Some(after_path)) = (&plan.before, &plan.after) else {
        unreachable!("the plan names both files");
    };
    let before = read_png(before_path);
    let after = read_png(after_path);
    keep("own-window-1-before", &before);
    keep("own-window-2-after", &after);
    assert_eq!((before.width, before.height), (400, 300));
    assert_eq!((after.width, after.height), (400, 300));
    let part_share = not_blank(&before).expect("the picture before shows the part");
    not_blank(&after).expect("the picture after shows the part");

    let changed_by = mean_difference(&before, &after).expect("two pictures of one size");
    assert!(
        changed_by >= A_DRAG_CHANGES_AT_LEAST,
        "the drag changed the saved pictures by a mean of {changed_by:.3}/255"
    );

    // What the app saved last is the window as it now is, and the window
    // is the view's texture.
    bench.harness.run();
    let window = bench.window();
    let apart = same_view(&after, &window, "the saved picture and the window")
        .expect("the saved picture is the window");
    println!(
        "kerf-app measured, own-window pictures: part share {part_share:.4}, changed by \
         {changed_by:.3}/255, saved against the window: {apart}"
    );

    std::fs::remove_dir_all(&folder).expect("the test's own folder can be removed");
}

/// `--exit-after-frames 1` with pictures asked for: the frames are up long
/// before the pictures are saved, and the app does not close until they
/// are. Then it closes with nothing wrong.
#[test]
fn the_app_does_not_close_until_its_pictures_are_saved() {
    let folder = scratch_folder("wait-for-pictures");
    let (before, after) = (folder.join("before.png"), folder.join("after.png"));
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: Some(1),
            pictures: PicturePlan {
                before: Some(before.clone()),
                drag: Some(Drag {
                    right: 60.0,
                    down: 20.0,
                }),
                after: Some(after.clone()),
            },
        },
        // So few frames that the bench is set up before the first picture
        // has been asked for.
        max_steps: Some(1),
        ..Setup::default()
    });
    assert_eq!(bench.app().unsaved_picture(), Some(before.as_path()));
    assert!(bench.app().frames_shown() > 1, "the frames are already up");

    let mut frames = 0;
    while bench.app().unsaved_picture().is_some() {
        assert!(
            frames < 40,
            "after {frames} more frames a picture is still unsaved"
        );
        bench.harness.step();
        frames += 1;
        if bench.app().unsaved_picture().is_some() {
            assert!(
                !bench.asked_to_close(),
                "the app asked to close with a picture still to save"
            );
        }
    }
    assert!(
        bench.asked_to_close(),
        "the frame that saved the last picture did not close the window"
    );
    assert!(before.exists() && after.exists());
    assert_eq!(bench.outcome.result(), Ok(()));

    bench.harness.step();
    assert!(!bench.asked_to_close(), "the app asked to close twice");
    std::fs::remove_dir_all(&folder).expect("the test's own folder can be removed");
}

/// If egui never hands a picture over, the app does not wait for ever: it
/// stops with a reason that names the file, and asks its window to close.
/// Here the picture is lost on purpose and the app's patience is nothing.
#[test]
fn a_picture_that_never_comes_stops_the_app_with_a_reason() {
    let path = PathBuf::from("never-comes.png");
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: Some(1),
            pictures: PicturePlan {
                before: Some(path.clone()),
                ..PicturePlan::default()
            },
        },
        max_steps: Some(1),
        ..Setup::default()
    });
    bench
        .harness
        .state_mut()
        .pictures_mut()
        .lose_pictures_and_wait(Duration::ZERO);

    let mut frames = 0;
    while bench.outcome.result().is_ok() {
        assert!(
            frames < 40,
            "after {frames} more frames the app is still waiting"
        );
        assert!(
            !bench.asked_to_close(),
            "the app closed as if nothing was wrong"
        );
        bench.harness.step();
        frames += 1;
    }
    let stopped = bench.outcome.result().expect_err("the app stops");
    assert_eq!(
        stopped,
        AppError::PictureNeverCame {
            path: path.clone(),
            seconds: 0
        }
    );
    assert!(bench.asked_to_close(), "the window is asked to close");
    assert!(!path.exists());
    assert_eq!(
        stopped.one_line(),
        "the picture of the window for never-comes.png had not come 0 seconds after it was \
         asked for"
    );
}

/// If the window is closed by hand with a picture still to save, that is an
/// error that names the file: the app is told it is
/// exiting, and says which picture it had not saved.
#[test]
fn closing_the_window_by_hand_before_a_picture_is_saved_is_an_error() {
    let path = PathBuf::from("never-written.png");
    let mut bench = Bench::with(Setup {
        options: Options {
            exit_after_frames: None,
            pictures: PicturePlan {
                before: Some(path.clone()),
                ..PicturePlan::default()
            },
        },
        // Too few frames for the view to have kept its size long enough.
        max_steps: Some(1),
        ..Setup::default()
    });
    assert_eq!(bench.app().unsaved_picture(), Some(path.as_path()));
    assert_eq!(bench.outcome.result(), Ok(()));

    let frames = bench.app().frames_shown();
    eframe::App::on_exit(bench.harness.state_mut());
    assert_eq!(
        bench.outcome.result(),
        Err(AppError::PictureNotSaved { frames, path })
    );
}

/// Makes the device report an error that nothing is waiting for: a texture
/// with no size is refused.
fn ask_for_a_texture_the_device_refuses(bench: &Bench) {
    let _refused = bench.gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kerf-app test texture with no size"),
        size: wgpu::Extent3d {
            width: 0,
            height: 0,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: kerf_render::TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
}

/// A device error raised after the app last looked, as the closing frame's
/// own drawing might raise one, is still the reason the app gives when its
/// window has gone.
#[test]
fn a_device_error_after_the_last_frame_is_still_the_reason_given() {
    let mut bench = Bench::new();
    bench.harness.run();
    assert_eq!(bench.outcome.result(), Ok(()));

    ask_for_a_texture_the_device_refuses(&bench);
    eframe::App::on_exit(bench.harness.state_mut());

    let stopped = bench.outcome.result().expect_err("the error is kept");
    assert!(matches!(stopped, AppError::Gpu(_)), "{stopped:?}");
}

/// A widget may ask egui to throw its first try at a frame away, and egui
/// then runs the app's `ui` a second time for that frame. Five frames of
/// two passes each are five frames shown, not ten: `--exit-after-frames`
/// counts what reaches the window.
#[test]
fn a_frame_that_takes_two_passes_is_counted_once() {
    let mut bench = Bench::new();
    bench.harness.run();
    let shown = bench.app().frames_shown();
    let (frames, passes) = (
        bench.harness.ctx.cumulative_frame_nr(),
        bench.harness.ctx.cumulative_pass_nr(),
    );

    bench.harness.ctx.on_begin_pass(
        "kerf-app test: every frame takes two passes",
        std::sync::Arc::new(|ui: &mut egui::Ui| ui.ctx().request_discard("kerf-app test")),
    );
    for _ in 0..5 {
        bench.harness.step();
    }

    assert_eq!(bench.harness.ctx.cumulative_frame_nr() - frames, 5);
    assert_eq!(
        bench.harness.ctx.cumulative_pass_nr() - passes,
        10,
        "the test is only a test if each frame took two passes"
    );
    assert_eq!(bench.app().frames_shown() - shown, 5);
    assert_eq!(
        bench.outcome.showed().map(|showed| showed.frames),
        Some(bench.app().frames_shown())
    );
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The 3D view: what it shows, how it turns, when it is drawn again, and
//! what the command line's frames and pictures do.
//!
//! The project in most of these is one 2x4, saved, so that the view frames
//! one part as milestone 0's did and nothing is waiting to be copied.
//!
//! Each fault the milestone-0 plan names is planted once ([`Fault`]) and
//! the flow that should notice it is run again: the test passes only if
//! the flow fails, and fails for the right reason.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use eframe::wgpu;
use egui_kittest::kittest::Queryable as _;
use kerf_render::{AdapterReport, Camera, ImageSize, SceneRenderer, render_scene_offscreen};

use super::measure::{Picture, mean_difference, not_blank, share_differing};
use super::{Bench, Setup, keep, read_back, read_png};
use crate::app::Options;
use crate::error::{AppError, one_line};
use crate::orbit::{Drag, orbit};
use crate::outcome::Showed;
use crate::pictures::PicturePlan;
use crate::tool::Tool;
use crate::viewport::{Fault, KEY_STEP_PIXELS, KEY_ZOOM, VIEW_LABEL, empty_view};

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

/// The project the view is tried on: one part.
const ONE_PART: &[&str] = &["2x4"];

fn one_part(test: &str) -> Bench {
    Bench::with_parts(test, ONE_PART)
}

fn one_part_with(test: &str, setup: Setup) -> Bench {
    Bench::with(
        test,
        Setup {
            stock: ONE_PART,
            saved: true,
            ..setup
        },
    )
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
    /// The share of the view the part takes before the drag.
    part_share: f64,
    /// How much the drag changed the view, in 255ths.
    changed_by: f64,
    /// How far the view is from where it began after dragging back.
    restored_within: f64,
    /// The view's angles after the drag.
    turned_to: (f64, f64),
}

impl std::fmt::Display for DragMeasured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the part takes {:.2}% of the view; the drag changed it by a mean of {:.3}/255 \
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

/// The UI test's flow: the view shows the part; a drag by hand of 60
/// pixels right and 20 down changes the picture; the same drag back
/// restores it. The pictures are of the view as the window shows it.
fn drag_and_drag_back(bench: &mut Bench, name: &str) -> Result<DragMeasured, Failed> {
    // Panics if the app keeps asking for frames: a view that does not
    // settle fails here.
    bench.harness.run();
    let before = bench.view_in_window();
    keep(&format!("{name}-1-before"), &before);
    let part_share = not_blank(&before).map_err(Failed::Blank)?;

    bench.pointer_drag(60.0, 20.0);
    let turned_to = bench.angles();
    let after = bench.view_in_window();
    keep(&format!("{name}-2-after-the-drag"), &after);
    let changed_by = mean_difference(&before, &after).map_err(Failed::DragChangedNothing)?;
    if changed_by < A_DRAG_CHANGES_AT_LEAST {
        return Err(Failed::DragChangedNothing(format!(
            "a drag changed the view by a mean of {changed_by:.3}/255, and it must be at \
             least {A_DRAG_CHANGES_AT_LEAST}/255"
        )));
    }
    not_blank(&after).map_err(Failed::Blank)?;

    bench.pointer_drag(-60.0, -20.0);
    let back = bench.view_in_window();
    keep(&format!("{name}-3-dragged-back"), &back);
    let restored_within = mean_difference(&before, &back).map_err(Failed::NotRestored)?;
    if restored_within > DRAGGING_BACK_RESTORES_WITHIN {
        return Err(Failed::NotRestored(format!(
            "after dragging back the view is a mean of {restored_within:.3}/255 from where \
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
    /// The view's texture against `kerf_render::render_scene_offscreen`.
    /// Only where a line is one pixel wide in both, which is at one pixel
    /// to the point.
    against_shot: Option<Apart>,
    /// The view's texture against a second renderer on the app's device.
    against_a_second_renderer: Apart,
    /// The view as the window shows it against the view's texture.
    window_against_texture: Apart,
}

impl std::fmt::Display for SameViewMeasured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.against_shot {
            Some(apart) => write!(f, "against the offscreen render: {apart}; ")?,
            None => write!(f, "not held against the offscreen render at this scale; ")?,
        }
        write!(
            f,
            "against a second renderer on the same device: {}; the window against the texture: {}",
            self.against_a_second_renderer, self.window_against_texture
        )
    }
}

/// The same-view flow. The texture the app has on show is read back and
/// compared with three other pictures of the same scene from the app's
/// camera, at the same size:
///
/// 1. What `kerf-cli shot` draws: `kerf_render::render_scene_offscreen`.
///    That function makes a device of its own, so this is the same adapter
///    (the test checks that it is) and not the same device. It draws its
///    lines one pixel wide, so it is held against the app only where the
///    app does too.
/// 2. What a second `SceneRenderer` draws into a second texture on the very
///    device and queue the app's view uses, with the app's weight of line.
/// 3. The view as the window shows it, which must be the texture and
///    nothing else, pixel for pixel.
fn same_view_as_shot(bench: &mut Bench, name: &str) -> Result<SameViewMeasured, Failed> {
    let camera = bench.camera();
    let shown = bench.texture();
    keep(&format!("{name}-the-apps-texture"), &shown);
    let scale = f64::from(bench.harness.ctx.pixels_per_point());

    let against_shot = if scale == 1.0 {
        let rendered = render_scene_offscreen(
            bench.scene(),
            &camera,
            ImageSize {
                width: shown.width,
                height: shown.height,
            },
        )
        .expect("the offscreen renderer draws the scene");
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
        Some(same_view(
            &shown,
            &shot,
            "the view and the offscreen render",
        )?)
    } else {
        None
    };

    let afresh = drawn_afresh(bench, &camera, &shown, scale);
    let against_a_second_renderer = same_view(
        &shown,
        &afresh,
        "the view and a second renderer on the same device",
    )?;

    let window = bench.view_in_window();
    keep(&format!("{name}-the-view-in-the-window"), &window);
    let window_against_texture = same_view(&window, &shown, "the window and the view's texture")?;

    Ok(SameViewMeasured {
        against_shot,
        against_a_second_renderer,
        window_against_texture,
    })
}

/// The app's scene drawn from `camera` by a renderer made for the purpose,
/// into a texture made for the purpose, on the bench's device and queue.
fn drawn_afresh(bench: &Bench, camera: &Camera, like: &Picture, line_scale: f64) -> Picture {
    let mut renderer = SceneRenderer::new(&bench.gpu.device, &bench.gpu.queue)
        .expect("a second renderer on the app's device");
    renderer.set_scene(bench.scene()).expect("the app's scene");
    renderer.set_line_scale(line_scale);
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
    renderer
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
    let mut bench = one_part("view-drag");
    // A screen reader, and a test, can find the view by its name.
    bench.harness.get_by_label(VIEW_LABEL);
    let home = bench.camera();
    assert_eq!(bench.angles(), (60.0, 30.0), "the home view");

    let measured = drag_and_drag_back(&mut bench, "ui").expect("the drag flow");
    println!("kerf-app measured, drag flow: {measured}");
    assert_eq!(measured.turned_to, (30.0, 40.0));
    assert_eq!(bench.camera(), home);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(bench.outcome.result(), Ok(()));
    assert!(bench.selected().is_empty(), "a drag selects nothing");
}

/// The same view as `shot`, at the home view and again after a drag by hand
/// of 90 pixels left and 40 down (yaw 60 + 45 = 105, pitch 30 + 20 = 50),
/// so that the texture is shown to follow the camera.
fn the_app_shows_what_shot_draws(pixels_per_point: f32, name: &str) {
    let mut bench = one_part_with(
        name,
        Setup {
            pixels_per_point,
            ..Setup::default()
        },
    );
    bench.harness.run();
    let shown = bench.texture();
    let [_, _, width, height] = bench.view_pixels();
    let expected = [width, height];
    assert_eq!([shown.width, shown.height], expected);
    assert!(
        shown.width > 400 && shown.height > 400,
        "the view has room: {expected:?}"
    );
    println!(
        "kerf-app adapter: {}",
        AdapterReport::from(&bench.gpu.adapter.get_info())
    );

    let at_home = same_view_as_shot(&mut bench, &format!("{name}-home")).expect("the home view");
    println!("kerf-app measured, same view at home, {pixels_per_point} pixels a point: {at_home}");
    assert_eq!(at_home.against_shot.is_some(), pixels_per_point == 1.0);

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

/// On a screen with one and a half pixels to the point the view's texture
/// has one and a half pixels to the point too, and its lines are one and a
/// half pixels wide.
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
    let mut bench = one_part("view-draws");
    // The check for clashes comes from the worker when it comes, and wakes
    // the window: at rest is after it.
    bench.wait_for_the_shaper();
    assert_eq!(bench.draws(), 1, "opening the window draws the scene once");
    assert_eq!(bench.app().view().scenes(), 1, "and builds it once");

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

    // The button goes down where nothing stands: nothing has turned yet.
    let from = bench.empty_place();
    bench.harness.drag_at(from);
    bench.harness.step();
    assert_eq!(bench.draws(), 1, "a press alone draws nothing");

    // The pointer moves: the scene is drawn in that frame, and the next
    // frame is asked for.
    bench.harness.hover_at(from + egui::vec2(60.0, 20.0));
    bench.harness.step();
    assert_eq!(bench.draws(), 2, "a move draws the scene once");
    assert_eq!(bench.repaint_delay(), Duration::ZERO, "after a drag");
    assert_eq!(bench.angles(), (30.0, 40.0), "the whole move counts");

    bench.harness.hover_at(from + egui::vec2(90.0, 20.0));
    bench.harness.step();
    assert_eq!(bench.draws(), 3, "a second move draws it once more");

    // The button comes up where it is: nothing has turned.
    bench.harness.drop_at(from + egui::vec2(90.0, 20.0));
    bench.harness.run();
    assert_eq!(bench.draws(), 3, "a release alone draws nothing");
    assert_at_rest(&mut bench, 3, "settled after the drag");

    // A key turns the view once: one draw.
    bench.press(egui::Key::ArrowLeft);
    assert_eq!(bench.draws(), 4, "an arrow key draws the scene once");
    assert_at_rest(&mut bench, 4, "settled after the key");

    // A new size needs a new picture: one draw, at the new size. The
    // panels keep their widths, so the view takes all of the change.
    let before = bench.texture();
    bench.harness.set_size(egui::vec2(1380.0, 860.0));
    bench.harness.run();
    assert_eq!(bench.draws(), 5, "a new size draws the scene once");
    let resized = bench.texture();
    assert_eq!(
        (resized.width, resized.height),
        (before.width + 100, before.height + 60)
    );
    assert_at_rest(&mut bench, 5, "settled after the new size");
    // None of that built the scene again: the project did not change.
    assert_eq!(bench.app().view().scenes(), 1);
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
    let mut bench = one_part("view-keys");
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

    // With the keyboard in the view, the keys still turn it.
    bench.harness.get_by_label(VIEW_LABEL).focus();
    bench.harness.run();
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

/// The keyboard's way to slide the view and to zoom, and the wheel.
///
/// - Shift and an arrow key slide the view as a drag of 30 pixels with the
///   other button would: the angles and the distance stay, and what the
///   view looks at moves.
/// - Plus brings the eye to 0.8 of its distance, and minus takes it back:
///   0.8 x 1.25 = 1.
/// - Frame all, from the View menu, is the opening view again.
#[test]
fn the_keys_slide_and_zoom_the_view_and_the_menu_frames_it() {
    let mut bench = one_part("view-slide-zoom");
    let home = bench.camera();
    let rect = bench.view_rect();
    let view = [f64::from(rect.width()), f64::from(rect.height())];

    bench.press_with(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    assert_eq!(bench.camera(), home.panned([KEY_STEP_PIXELS, 0.0], view));
    assert_ne!(bench.camera().target_mm, home.target_mm);
    assert_eq!(bench.angles(), (60.0, 30.0), "sliding turns nothing");

    bench.press(egui::Key::Plus);
    let near = home.panned([KEY_STEP_PIXELS, 0.0], view).zoomed(KEY_ZOOM);
    assert_eq!(bench.camera(), near);
    assert!(bench.camera().distance_mm < home.distance_mm);
    bench.press(egui::Key::Minus);
    assert_eq!(bench.camera(), near.zoomed(1.0 / KEY_ZOOM));

    bench.choose("View", "Frame all");
    assert_eq!(bench.camera(), home);

    // The wheel, with the pointer in the view, brings the eye nearer.
    let middle = rect.center();
    bench.harness.hover_at(middle);
    bench.harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 100.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    bench.harness.run();
    assert!(
        bench.camera().distance_mm < home.distance_mm,
        "scrolling up zooms in: {} against {}",
        bench.camera().distance_mm,
        home.distance_mm
    );
    assert_eq!(bench.angles(), (60.0, 30.0));
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// A drag with the other button slides the view and does not turn it, and
/// Escape puts it back.
#[test]
fn a_drag_with_the_other_button_slides_the_view() {
    let mut bench = one_part("view-pan");
    let home = bench.camera();
    let rect = bench.view_rect();
    let view = [f64::from(rect.width()), f64::from(rect.height())];
    let from = bench.empty_place();
    let to = from + egui::vec2(50.0, 30.0);
    let button = |bench: &Bench, at: egui::Pos2, pressed: bool| {
        bench.harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    };

    button(&bench, from, true);
    bench.harness.hover_at(to);
    bench.harness.step();
    assert_eq!(*bench.app().view().tool(), Tool::Sliding { from: home });
    assert_eq!(bench.camera(), home.panned([50.0, 30.0], view));
    button(&bench, to, false);
    bench.harness.run();
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(bench.camera(), home.panned([50.0, 30.0], view));
    assert_eq!(bench.angles(), (60.0, 30.0));

    // And given up half way, it is as if it never began.
    let slid = bench.camera();
    button(&bench, from, true);
    bench.harness.hover_at(to);
    bench.harness.step();
    assert_ne!(bench.camera(), slid);
    bench.harness.key_press(egui::Key::Escape);
    bench.harness.step();
    assert_eq!(bench.camera(), slid);
    button(&bench, to, false);
    bench.harness.run();
    assert_eq!(bench.camera(), slid);
}

/// The cancel path. Escape in the middle of a drag puts the view back
/// where the drag began, whatever the hand does until the button comes up,
/// and the window shows it. The next drag works as usual.
#[test]
fn escape_gives_up_a_drag_and_puts_the_view_back() {
    let mut bench = one_part("view-escape");
    bench.harness.run();
    let home = bench.camera();
    let before = bench.view_in_window();
    let from = bench.empty_place();

    bench.harness.drag_at(from);
    bench.harness.hover_at(from + egui::vec2(80.0, 30.0));
    bench.harness.step();
    assert_eq!(bench.angles(), (20.0, 45.0), "yaw 60 - 40, pitch 30 + 15");
    assert_eq!(*bench.app().view().tool(), Tool::Turning { from: home });

    // egui ends the drag itself on Escape, in the same frame, so the tool
    // goes through "given up" and is idle again by the end of the frame.
    bench.harness.key_press(egui::Key::Escape);
    bench.harness.step();
    assert_eq!(bench.camera(), home, "Escape puts the view back");
    assert_eq!(*bench.app().view().tool(), Tool::Idle);

    // The button is still down. Moving on turns nothing.
    bench.harness.hover_at(from + egui::vec2(120.0, 60.0));
    bench.harness.step();
    assert_eq!(bench.camera(), home, "the rest of the drag is ignored");
    assert_eq!(*bench.app().view().tool(), Tool::Idle);

    bench.harness.drop_at(from + egui::vec2(120.0, 60.0));
    bench.harness.run();
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    let after = bench.view_in_window();
    let apart = mean_difference(&before, &after).expect("two pictures of one size");
    assert!(
        apart <= DRAGGING_BACK_RESTORES_WITHIN,
        "after Escape the view is a mean of {apart}/255 from where it began"
    );

    bench.pointer_drag(60.0, 20.0);
    assert_eq!(bench.angles(), (30.0, 40.0), "the next drag turns the view");
    assert_eq!(bench.outcome.result(), Ok(()));
}

/// An empty project shows the floor round the origin, and its grid turns
/// with the view: the packaged start-up checks open the app on an empty
/// project and need a drag to change the picture.
#[test]
fn an_empty_project_shows_a_grid_that_turns_with_the_view() {
    let mut bench = Bench::new("view-empty");
    bench.harness.run();
    assert_eq!(bench.camera(), empty_view());
    assert!(bench.parts_on_show().is_empty());
    let before = bench.view_in_window();
    keep("empty-1-before", &before);

    bench.pointer_drag(60.0, 20.0);
    let after = bench.view_in_window();
    keep("empty-2-after-the-drag", &after);
    let changed = share_differing(&before, &after, SAME_VIEW_FAR_OFF).expect("one size");
    assert!(
        changed > 0.005,
        "the drag changed {:.3}% of an empty view's pixels",
        changed * 100.0
    );

    // Frame all on an empty project is the floor round the origin again.
    bench.press(egui::Key::Home);
    assert_eq!(bench.camera(), empty_view());
}

/// Planted fault: a blank view. The scene never reaches the renderer, so
/// the view is all background. The UI test's flow fails because the view
/// is blank, and the same-view flow fails too.
#[test]
fn a_blank_view_is_caught() {
    let mut bench = one_part_with(
        "view-fault-blank",
        Setup {
            fault: Fault::BlankView,
            ..Setup::default()
        },
    );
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
    let mut bench = one_part_with(
        "view-fault-dead-drag",
        Setup {
            fault: Fault::DeadDrag,
            ..Setup::default()
        },
    );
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
    let mut bench = one_part_with(
        "view-fault-stale",
        Setup {
            fault: Fault::StaleTexture,
            ..Setup::default()
        },
    );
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
    let mut bench = one_part("view-lost-device");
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
    let mut bench = one_part("view-device-error");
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

/// The app with `--exit-after-frames`, set up in so few frames that most
/// are still to come.
fn counting_frames(test: &str, frames: u64) -> Bench {
    one_part_with(
        test,
        Setup {
            options: Options {
                exit_after_frames: Some(frames),
                ..Options::default()
            },
            max_steps: 4,
            ..Setup::default()
        },
    )
}

/// Required test l, in four parts. `--exit-after-frames 12`: each of the
/// first eleven frames asks for the next, since nothing else would, and
/// the twelfth asks the window to close. Closing takes one more frame, in
/// which the app asks for nothing.
#[test]
fn the_app_closes_itself_after_the_frames_it_was_given() {
    const FRAMES: u64 = 12;
    let mut bench = counting_frames("view-exit-after", FRAMES);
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
    let mut bench = counting_frames("view-report", FRAMES);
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
/// 10 = 40, as in the test that drags by hand. The project is the empty
/// one the packaged checks start the app on, so what must change between
/// the pictures is the grid.
#[test]
fn the_app_saves_a_picture_of_its_own_window_before_and_after_a_drag() {
    let mut bench = Bench::new("view-pictures");
    let folder = bench.folder.path().to_owned();
    let plan = PicturePlan {
        before: Some(folder.join("before.png")),
        drag: Some(Drag {
            right: 60.0,
            down: 20.0,
        }),
        after: Some(folder.join("after.png")),
    };
    // The bench is started again with the plan, in the same folder.
    drop(bench);
    bench = Bench::with(
        "view-pictures",
        Setup {
            options: Options {
                pictures: plan.clone(),
                ..Options::default()
            },
            ..Setup::default()
        },
    );
    let home = empty_view();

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
    assert_eq!((before.width, before.height), (1280, 800));
    assert_eq!((after.width, after.height), (1280, 800));
    // The files differ, which is all the packaged check asks, and they
    // differ where the view is and nowhere else.
    assert_ne!(
        std::fs::read(before_path).expect("the file"),
        std::fs::read(after_path).expect("the file")
    );
    let changed = share_differing(&before, &after, SAME_VIEW_FAR_OFF).expect("one size");
    assert!(
        changed > 0.002,
        "the drag changed {:.3}% of the saved pictures' pixels",
        changed * 100.0
    );

    // What the app saved last is the window as it now is.
    bench.harness.run();
    let window = bench.window();
    let apart = same_view(&after, &window, "the saved picture and the window")
        .expect("the saved picture is the window");
    println!(
        "kerf-app measured, own-window pictures: {:.3}% of pixels changed, saved against the \
         window: {apart}",
        changed * 100.0
    );
}

/// `--exit-after-frames 1` with pictures asked for: the frames are up long
/// before the pictures are saved, and the app does not close until they
/// are. Then it closes with nothing wrong.
#[test]
fn the_app_does_not_close_until_its_pictures_are_saved() {
    let folder = super::TestFolder::new("view-wait-for-pictures-out");
    let (before, after) = (
        folder.path().join("before.png"),
        folder.path().join("after.png"),
    );
    let mut bench = one_part_with(
        "view-wait-for-pictures",
        Setup {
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
                ..Options::default()
            },
            // So few frames that the bench is set up before the first
            // picture has been asked for.
            max_steps: 1,
            ..Setup::default()
        },
    );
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
}

/// If egui never hands a picture over, the app does not wait for ever: it
/// stops with a reason that names the file, and asks its window to close.
/// Here the picture is lost on purpose and the app's patience is nothing.
#[test]
fn a_picture_that_never_comes_stops_the_app_with_a_reason() {
    let path = PathBuf::from("never-comes.png");
    let mut bench = one_part_with(
        "view-picture-never-comes",
        Setup {
            options: Options {
                exit_after_frames: Some(1),
                pictures: PicturePlan {
                    before: Some(path.clone()),
                    ..PicturePlan::default()
                },
                ..Options::default()
            },
            max_steps: 1,
            ..Setup::default()
        },
    );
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
    let mut bench = one_part_with(
        "view-closed-by-hand",
        Setup {
            options: Options {
                pictures: PicturePlan {
                    before: Some(path.clone()),
                    ..PicturePlan::default()
                },
                ..Options::default()
            },
            // Too few frames for the view to have kept its size long enough.
            max_steps: 1,
            ..Setup::default()
        },
    );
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
pub(super) fn ask_for_a_texture_the_device_refuses(bench: &Bench) {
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
    let mut bench = one_part("view-late-device-error");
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
    let mut bench = one_part("view-two-passes");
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

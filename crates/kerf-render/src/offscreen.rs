// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawing with no window, and bringing the picture back as pixels.

use std::sync::mpsc;
use std::time::Duration;

use kerf_geom::Mesh;

use crate::drawable::drawable;
use crate::error::one_line;
use crate::renderer::{PassSetup, Plan, SceneRenderer, TARGET_FORMAT, guarded};
use crate::scene::Scene;
use crate::{AdapterReport, Camera, RenderError};

/// How long to wait for the adapter to hand a finished picture back before
/// giving up. A software driver draws Kerf's pictures in well under a
/// second; this only keeps a stuck driver from hanging the program.
const READ_BACK_TIMEOUT: Duration = Duration::from_secs(60);

/// The longest side of a picture, in pixels: what every adapter allows by
/// default, and what the app asks of the device it shares with egui.
const LARGEST_SIDE: u32 = 8192;

/// The size of a picture in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageSize {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

/// A finished picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// How many pixels there are.
    pub size: ImageSize,
    /// The pixels: four bytes each, red, green, blue and alpha, row after row
    /// from the top, each row from the left. The colours are as a screen or a
    /// PNG file holds them (sRGB-encoded), and every pixel is opaque.
    pub rgba: Vec<u8>,
}

impl Image {
    /// The pixel `x` from the left and `y` from the top, both counted from
    /// zero, as red, green, blue and alpha. `None` outside the picture.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        let width = usize::try_from(self.size.width).ok()?;
        let start = usize::try_from(y)
            .ok()?
            .checked_mul(width)?
            .checked_add(usize::try_from(x).ok()?)?
            .checked_mul(4)?;
        let bytes = self.rgba.get(start..start.checked_add(4)?)?;
        bytes.try_into().ok()
    }
}

/// A picture, and which adapter drew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The picture.
    pub image: Image,
    /// The adapter that drew it. Pictures from different adapters differ in
    /// a few pixels, so anything that compares or keeps one should check
    /// this.
    pub adapter: AdapterReport,
}

/// Draws `scene`, seen from `camera`, with no window and returns the pixels.
///
/// The picture is the one [`SceneRenderer::set_scene`] and
/// [`SceneRenderer::draw`] give the app: items in their colours with edge
/// lines, ghosts, marks and the ground grid. [`Scene::bounds_mm`] gives the
/// box that [`Camera::home`] frames. No display is needed, and the adapter
/// is picked as [`render_offscreen`] says.
///
/// An empty scene is fine: its picture is the background, and the grid if
/// one is asked for.
///
/// # Errors
///
/// Returns a [`RenderError`] if the size is zero or too large, if the camera
/// or the scene cannot be drawn, if there is no adapter or it will not start,
/// if the adapter reports an error, or if the picture cannot be read back.
pub fn render_scene_offscreen(
    scene: &Scene,
    camera: &Camera,
    size: ImageSize,
) -> Result<Rendered, RenderError> {
    // Whatever can be refused without an adapter is refused first, so that
    // a mistake in what was asked for is reported as that mistake on any
    // machine. Nothing is on the adapter yet, so every mesh is made ready.
    check_size(size, LARGEST_SIDE)?;
    camera.sight(size.width, size.height, None)?;
    let plan = Plan::new(scene, &|_| None, None)?;

    let gpu = Headless::new()?;
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue)?;
    renderer.set_plan(plan)?;
    let image = picture(&mut renderer, camera, size)?;
    Ok(Rendered {
        image,
        adapter: gpu.adapter,
    })
}

/// Draws `mesh` alone, seen from `camera`, with no window and returns the
/// pixels: the plain picture of one part in one colour, with no edge lines
/// and no grid, as [`SceneRenderer::set_mesh`] draws it. This is the
/// picture that is held against a reference image, and it does not change.
/// [`render_scene_offscreen`] draws everything else.
///
/// The mesh is in millimetres, each triangle counter-clockwise seen from
/// outside. [`Camera::home`] gives the usual view of it. The picture is drawn
/// by [`SceneRenderer`], the same code that draws the app's 3D view: lit,
/// with a depth buffer and four samples per pixel, which the adapter
/// averages. No display is needed.
///
/// The adapter is the one the graphics library picks when it is asked the
/// way the app's window library asks it, so the app and the command line
/// draw with the same adapter wherever that adapter can show the app's
/// window. The library is offered every adapter the machine has through
/// Vulkan, Metal, Direct3D 12 and OpenGL, and picks by kind first: a
/// separate GPU, then a GPU that shares the processor's memory, then the
/// rest, and a software driver last. Between two of one kind it takes
/// Vulkan, Metal or Direct3D 12 before OpenGL.
///
/// So a GPU that has only an OpenGL driver is used ahead of a software
/// Vulkan driver. That is on purpose. Many Linux systems install Mesa's
/// software Vulkan driver beside the real drivers, and on such a system an
/// older GPU with no Vulkan driver of its own must still do the drawing, not
/// leave it to the processor.
///
/// The graphics library's environment variables apply. `WGPU_BACKEND` names
/// the interfaces that may be used. `WGPU_POWER_PREF=low` puts the GPU that
/// shares memory first, and `none` takes the adapters as they come,
/// whatever their kind. On Linux the Vulkan loader's `VK_DRIVER_FILES` names
/// the Vulkan drivers. A run that must be drawn by the software Vulkan
/// driver, as Kerf's checks are, sets `VK_DRIVER_FILES` to that driver and
/// also `WGPU_BACKEND=vulkan`: the first alone leaves a GPU's OpenGL driver
/// ahead of it. [`Rendered::adapter`] says which adapter drew.
///
/// # Errors
///
/// Returns a [`RenderError`] if the size is zero or too large, if the camera
/// or the mesh cannot be drawn, if there is no adapter or it will not start,
/// if the adapter reports an error, or if the picture cannot be read back.
pub fn render_offscreen(
    mesh: &Mesh,
    camera: &Camera,
    size: ImageSize,
) -> Result<Rendered, RenderError> {
    render_with(PassSetup::PLAN, mesh, camera, size)
}

/// [`render_offscreen`] with the picture built as `setup` says.
pub(crate) fn render_with(
    setup: PassSetup,
    mesh: &Mesh,
    camera: &Camera,
    size: ImageSize,
) -> Result<Rendered, RenderError> {
    // Whatever can be refused without an adapter is refused first, so that
    // a mistake in what was asked for is reported as that mistake on any
    // machine.
    check_size(size, LARGEST_SIDE)?;
    camera.sight(size.width, size.height, None)?;
    let ready = drawable(mesh)?;

    let gpu = Headless::new()?;
    let mut renderer = SceneRenderer::with_setup(&gpu.device, &gpu.queue, setup)?;
    renderer.set_drawable(&ready)?;
    let image = picture(&mut renderer, camera, size)?;
    Ok(Rendered {
        image,
        adapter: gpu.adapter,
    })
}

/// A picture must have pixels, and no more along a side than `largest`.
fn check_size(size: ImageSize, largest: u32) -> Result<(), RenderError> {
    if (1..=largest).contains(&size.width) && (1..=largest).contains(&size.height) {
        Ok(())
    } else {
        Err(RenderError::BadSize {
            width: size.width,
            height: size.height,
            largest,
        })
    }
}

/// Draws what `renderer` holds, seen from `camera`, into a texture of its
/// own and brings the pixels back.
pub(crate) fn picture(
    renderer: &mut SceneRenderer,
    camera: &Camera,
    size: ImageSize,
) -> Result<Image, RenderError> {
    let device = renderer.device().clone();
    check_size(size, device.limits().max_texture_dimension_2d)?;
    let target = guarded(&device, "making the picture's texture", || {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kerf offscreen picture"),
            size: wgpu::Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    })?;
    renderer.draw(camera, &target)?;
    let rgba = read_back(&device, renderer.queue(), &target)?;
    Ok(Image { size, rgba })
}

/// A device that belongs to no window.
pub(crate) struct Headless {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) adapter: AdapterReport,
}

impl Headless {
    /// The graphics library, set up as the app's window library sets it up:
    /// with Vulkan, Metal, Direct3D 12 and OpenGL, unless `WGPU_BACKEND` names
    /// others.
    pub(crate) fn instance() -> wgpu::Instance {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends =
            wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL);
        descriptor.flags = wgpu::InstanceFlags::from_build_config().with_env();
        descriptor.backend_options = wgpu::BackendOptions::from_env_or_default();
        wgpu::Instance::new(descriptor)
    }

    /// Takes the adapter the graphics library picks and starts it, with the
    /// features every adapter has and nothing more.
    ///
    /// The request is the one the app's window library makes, less the
    /// window, so that both get the same adapter. [`render_offscreen`] says
    /// how the library picks.
    pub(crate) fn new() -> Result<Self, RenderError> {
        Self::with_limits(|limits| limits)
    }

    /// [`Headless::new`], with the limits the device is asked for passed
    /// through `adjust` first. A test asks for a small one to meet it.
    pub(crate) fn with_limits(
        adjust: impl FnOnce(wgpu::Limits) -> wgpu::Limits,
    ) -> Result<Self, RenderError> {
        let instance = Self::instance();
        let adapter =
            pollster::block_on(
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::from_env()
                        .unwrap_or(wgpu::PowerPreference::HighPerformance),
                    force_fallback_adapter: false,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                }),
            )
            .map_err(|error| RenderError::NoAdapter(one_line(&error)))?;
        let report = AdapterReport::from(&adapter.get_info());

        // The limits every adapter has by default. An OpenGL adapter often
        // cannot promise all of them, and nothing here needs the ones it
        // lacks, so it is asked for the smaller set that the app also asks
        // of it, with the same longest side of a texture.
        let limits = if adapter.get_info().backend == wgpu::Backend::Gl {
            wgpu::Limits {
                max_texture_dimension_2d: LARGEST_SIDE,
                ..wgpu::Limits::downlevel_webgl2_defaults()
            }
        } else {
            wgpu::Limits::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kerf offscreen"),
            required_features: wgpu::Features::empty(),
            required_limits: adjust(limits),
            ..Default::default()
        }))
        .map_err(|error| RenderError::NoDevice {
            adapter: report.name.clone(),
            message: one_line(&error),
        })?;

        Ok(Self {
            device,
            queue,
            adapter: report,
        })
    }
}

/// Copies `texture` into memory: four bytes per pixel, rows from the top.
pub(crate) fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, RenderError> {
    let too_large = || RenderError::ReadBack("the picture is too large to hold in memory".into());
    let row_bytes = texture.width().checked_mul(4).ok_or_else(too_large)?;
    // The adapter copies whole rows, each padded to a multiple of 256 bytes.
    let padded_row_bytes = row_bytes
        .checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        .ok_or_else(too_large)?;
    let rows = usize::try_from(texture.height()).map_err(|_| too_large())?;
    let row_len = usize::try_from(row_bytes).map_err(|_| too_large())?;
    let padded_row_len = usize::try_from(padded_row_bytes).map_err(|_| too_large())?;

    // Whatever the device reports on the way is a failed read-back.
    let failed = |error| match error {
        RenderError::Gpu { message, .. } => RenderError::ReadBack(message),
        other => other,
    };

    // The adapter answers through this channel once the copy is done and the
    // buffer can be read.
    let (sender, receiver) = mpsc::channel();
    let (buffer, submission) = guarded(device, "copying the picture out of its texture", || {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kerf offscreen read-back"),
            size: u64::from(padded_row_bytes) * u64::from(texture.height()),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("kerf offscreen read-back"),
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
        let submission = queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone only if this function already gave up.
            let _ = sender.send(result);
        });
        (buffer, submission)
    })
    .map_err(failed)?;

    // Waiting for the copy's submission also runs the answer.
    //
    // A device that is lost while this waits does not come back as an error.
    // In wgpu 30 `Device::poll` returns one only for a timeout or a wrong
    // submission index and panics on anything else. From
    // wgpu-30.0.2/src/backend/wgpu_core.rs, in `poll`:
    //
    //     Err(err) => {
    //         if let Some(poll_error) = err.to_poll_error() {
    //             return Err(poll_error);
    //         }
    //
    //         self.context.handle_error_fatal(err, "Device::poll")
    //     }
    //
    // where `handle_error_fatal` is
    // `panic!("Error in {operation}: {f}", f = self.format_error(&cause))`,
    // and from wgpu-core-30.0.2/src/device/life.rs, in `to_poll_error`:
    //
    //     WaitIdleError::Timeout => Some(wgt::PollError::Timeout),
    //     &WaitIdleError::WrongSubmissionIndex(a, b) => {
    //         Some(wgt::PollError::WrongSubmissionIndex(a, b))
    //     }
    //     _ => None,
    //
    // A device that was lost before this point is a typed error: the map
    // request above fails inside its error scope.
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(READ_BACK_TIMEOUT),
        })
        .map_err(|error| RenderError::ReadBack(one_line(&error)))?;
    match receiver.try_recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(RenderError::ReadBack(one_line(&error))),
        Err(_) => {
            return Err(RenderError::ReadBack(
                "the adapter finished without saying the picture was ready".into(),
            ));
        }
    }

    guarded(device, "reading the picture's bytes", || {
        let incomplete =
            || RenderError::ReadBack("the adapter handed back less than a whole picture".into());
        let mapped = buffer
            .get_mapped_range(..)
            .map_err(|error| RenderError::ReadBack(one_line(&error)))?;
        let mut rgba = Vec::with_capacity(row_len.saturating_mul(rows));
        for row in mapped.chunks(padded_row_len).take(rows) {
            rgba.extend_from_slice(row.get(..row_len).ok_or_else(incomplete)?);
        }
        drop(mapped);
        buffer.unmap();

        if rgba.len() == row_len.saturating_mul(rows) {
            Ok(rgba)
        } else {
            Err(incomplete())
        }
    })
    .map_err(failed)?
}

#[cfg(test)]
mod tests;

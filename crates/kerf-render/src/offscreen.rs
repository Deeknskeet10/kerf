// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawing with no window, and bringing the picture back as pixels.

use std::sync::mpsc;
use std::time::Duration;

use crate::error::one_line;
use crate::renderer::{PassSetup, SceneRenderer, TARGET_FORMAT, guarded};
use crate::{AdapterReport, RenderError, Scene};

/// How long to wait for the adapter to hand a finished picture back before
/// giving up. A software driver draws Kerf's pictures in well under a
/// second; this only keeps a stuck driver from hanging the program.
const READ_BACK_TIMEOUT: Duration = Duration::from_secs(60);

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

/// Draws `scene` with no window and returns the pixels.
///
/// The picture is drawn by [`SceneRenderer`], the same code that draws the
/// app's 3D view, with a depth buffer and four samples per pixel. No display
/// is needed.
///
/// The adapter is the one the graphics library prefers on this machine: a
/// GPU if there is one, otherwise a software driver. `OpenGL` is not used
/// unless asked for. The library's own environment variables apply:
/// `WGPU_BACKEND` and `WGPU_POWER_PREF`, and on Linux the Vulkan loader's
/// `VK_DRIVER_FILES`, which is how Kerf's checks pick the software driver.
///
/// # Errors
///
/// Returns a [`RenderError`] if the size is zero or too large, if there is
/// no adapter or it will not start, if the mesh cannot be drawn, if the
/// adapter reports an error, or if the picture cannot be read back.
pub fn render_offscreen(scene: &Scene<'_>, size: ImageSize) -> Result<Rendered, RenderError> {
    render_with(PassSetup::PLAN, scene, size)
}

/// [`render_offscreen`] with the pass built as `setup` says.
pub(crate) fn render_with(
    setup: PassSetup,
    scene: &Scene<'_>,
    size: ImageSize,
) -> Result<Rendered, RenderError> {
    // Asked of the device below, so known before there is one.
    let largest = wgpu::Limits::default().max_texture_dimension_2d;
    if !(1..=largest).contains(&size.width) || !(1..=largest).contains(&size.height) {
        return Err(RenderError::BadSize {
            width: size.width,
            height: size.height,
            largest,
        });
    }

    let gpu = Headless::new()?;
    let target = guarded(&gpu.device, "making the picture's texture", || {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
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

    let mut renderer = SceneRenderer::with_setup(&gpu.device, setup)?;
    renderer.draw(&gpu.device, &gpu.queue, scene, &target)?;
    let rgba = read_back(&gpu.device, &gpu.queue, &target)?;

    Ok(Rendered {
        image: Image { size, rgba },
        adapter: gpu.adapter,
    })
}

/// A device that belongs to no window.
pub(crate) struct Headless {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) adapter: AdapterReport,
}

impl Headless {
    /// Finds an adapter and starts it, with the features and limits every
    /// adapter has and nothing more.
    pub(crate) fn new() -> Result<Self, RenderError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        // Vulkan, Metal and Direct3D 12, unless WGPU_BACKEND says otherwise.
        // OpenGL is left out: a picture that quietly came from a fallback
        // after the Vulkan driver failed to load is worse than a clear error.
        descriptor.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
        descriptor.flags = wgpu::InstanceFlags::from_build_config().with_env();
        descriptor.backend_options = wgpu::BackendOptions::from_env_or_default();
        let instance = wgpu::Instance::new(descriptor);

        let adapter =
            pollster::block_on(
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    // A GPU before a software driver. eframe asks the same
                    // for a window, so the app and this call agree.
                    power_preference: wgpu::PowerPreference::from_env()
                        .unwrap_or(wgpu::PowerPreference::HighPerformance),
                    force_fallback_adapter: false,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                }),
            )
            .map_err(|error| RenderError::NoAdapter(one_line(&error)))?;
        let report = AdapterReport::from(&adapter.get_info());

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kerf offscreen"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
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
fn read_back(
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

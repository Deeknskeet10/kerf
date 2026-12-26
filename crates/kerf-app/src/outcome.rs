// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the running app leaves for `main` to read once the window has
//! closed: why it stopped, if it stopped for a reason, and what it showed.
//!
//! The window library runs the app and hands nothing back when the window
//! closes, so the app and `main` each hold one [`Outcome`].

use std::io::Write;
use std::sync::Arc;

use eframe::egui::mutex::Mutex;
use kerf_render::AdapterReport;

use crate::error::{AppError, one_line};

/// What the window showed, and which graphics adapter drew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Showed {
    /// How many frames the app drew in its window.
    pub frames: u64,
    /// The adapter the window is drawn with.
    pub adapter: AdapterReport,
}

impl Showed {
    /// The line the app prints on standard output when it was started with
    /// `--exit-after-frames` and ends with nothing wrong:
    /// `kerf: showed 31 frames, drawn by llvmpipe (LLVM 21.1.8, 256 bits),
    /// backend Vulkan, type Cpu, driver llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)`.
    ///
    /// The adapter is in `kerf_render`'s own words, as `kerf-cli shot`
    /// prints it. A driver may put a line break in its name, and this is
    /// one line whatever it does.
    #[must_use]
    pub fn line(&self) -> String {
        one_line(&format_args!(
            "kerf: showed {} frames, drawn by {}",
            self.frames, self.adapter
        ))
    }
}

/// The two things the app leaves behind.
#[derive(Default)]
struct Left {
    /// Why the app stopped, if it stopped for a reason.
    error: Option<AppError>,
    /// What the app has shown so far. `None` until the app has started.
    showed: Option<Showed>,
}

/// Where the running app leaves the reason it stopped and what it showed,
/// for `main` to read once the window has closed.
#[derive(Clone, Default)]
pub struct Outcome(Arc<Mutex<Left>>);

impl Outcome {
    /// Records why the app is stopping. The first reason is the one kept:
    /// what goes wrong afterwards usually follows from it.
    pub fn fail(&self, error: AppError) {
        self.0.lock().error.get_or_insert(error);
    }

    /// Whether a reason has been recorded.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.0.lock().error.is_some()
    }

    /// `Ok` if the app ran and closed with nothing wrong.
    ///
    /// # Errors
    ///
    /// The reason the app stopped, if it recorded one.
    pub fn result(&self) -> Result<(), AppError> {
        self.0.lock().error.clone().map_or(Ok(()), Err)
    }

    /// Records which adapter the window is drawn with. The app does this
    /// once, as it starts, before any frame is shown.
    pub fn drawn_by(&self, adapter: AdapterReport) {
        self.0.lock().showed = Some(Showed { frames: 0, adapter });
    }

    /// Records how many frames have been shown so far.
    pub fn frames_shown(&self, frames: u64) {
        if let Some(showed) = &mut self.0.lock().showed {
            showed.frames = frames;
        }
    }

    /// What the app has shown. `None` if the app never started.
    #[must_use]
    pub fn showed(&self) -> Option<Showed> {
        self.0.lock().showed.clone()
    }

    /// What `main` prints on standard output once the window has closed.
    ///
    /// With `--exit-after-frames` (`asked_to_exit_after`) and nothing
    /// wrong, that is [`Showed::line`]. Without it the app prints nothing.
    ///
    /// # Errors
    ///
    /// The reason the app stopped, if it recorded one: then nothing is
    /// printed on standard output. [`AppError::NoRenderState`] if the app
    /// never recorded an adapter, which a window that opened always does.
    /// [`AppError::ClosedEarly`] if the window closed before it had shown
    /// the frames that were asked for: a check that reads only the exit
    /// status must not take that for a full run.
    pub fn report(&self, asked_to_exit_after: Option<u64>) -> Result<Option<String>, AppError> {
        self.result()?;
        let Some(wanted) = asked_to_exit_after else {
            return Ok(None);
        };
        let showed = self.showed().ok_or(AppError::NoRenderState)?;
        if showed.frames < wanted {
            return Err(AppError::ClosedEarly {
                frames: showed.frames,
                wanted,
            });
        }
        Ok(Some(showed.line()))
    }
}

/// Writes `line` to `out` as one whole line. `main` hands it standard
/// output.
///
/// # Errors
///
/// [`AppError::ReportNotWritten`] if `out` will not take it, as when
/// standard output is a full disk or a pipe that nobody reads. The line is
/// what a check reads, so the program must not end as if it had been said.
/// One case is not seen: a standard output that was closed before the
/// program started takes every line and keeps none, and reports no error.
pub fn say(mut out: impl Write, line: &str) -> Result<(), AppError> {
    writeln!(out, "{line}")
        .and_then(|()| out.flush())
        .map_err(|error| AppError::ReportNotWritten(one_line(&error)))
}

#[cfg(test)]
mod tests {
    use kerf_render::{Backend, DeviceType};

    use super::*;

    /// A place to write that takes nothing.
    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("closed"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What is written is the line and one line break, and nothing else.
    #[test]
    fn a_line_is_written_whole_with_one_line_break() {
        let mut written = Vec::new();
        assert_eq!(say(&mut written, "kerf: showed 3 frames"), Ok(()));
        assert_eq!(written, b"kerf: showed 3 frames\n");
    }

    /// A line that cannot be written is an error, not a silence.
    #[test]
    fn a_line_that_cannot_be_written_is_an_error() {
        assert_eq!(
            say(Closed, "kerf: showed 3 frames"),
            Err(AppError::ReportNotWritten("closed".to_owned()))
        );
    }

    /// The software Vulkan driver, as it names itself.
    fn llvmpipe() -> AdapterReport {
        AdapterReport {
            name: "llvmpipe (LLVM 21.1.8, 256 bits)".to_owned(),
            backend: Backend::Vulkan,
            device_type: DeviceType::Cpu,
            driver: "llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)".to_owned(),
        }
    }

    #[test]
    fn the_first_reason_for_stopping_is_the_one_kept() {
        let outcome = Outcome::default();
        assert_eq!(outcome.result(), Ok(()));
        assert!(!outcome.failed());

        outcome.fail(AppError::DeviceLost("first".to_owned()));
        outcome.clone().fail(AppError::Gpu("second".to_owned()));
        assert!(outcome.failed());
        assert_eq!(
            outcome.result(),
            Err(AppError::DeviceLost("first".to_owned()))
        );
    }

    /// The line, letter for letter, with the adapter as `kerf_render` words
    /// it. A driver that gives no name for itself leaves that part out.
    #[test]
    fn the_line_says_how_many_frames_and_which_adapter() {
        let showed = Showed {
            frames: 31,
            adapter: llvmpipe(),
        };
        assert_eq!(
            showed.line(),
            "kerf: showed 31 frames, drawn by llvmpipe (LLVM 21.1.8, 256 bits), backend \
             Vulkan, type Cpu, driver llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)"
        );
        assert_eq!(
            showed.line(),
            format!("kerf: showed 31 frames, drawn by {}", showed.adapter),
            "the adapter is in kerf-render's own words"
        );

        let nameless = Showed {
            frames: 1,
            adapter: AdapterReport {
                name: "Some GPU".to_owned(),
                backend: Backend::Gl,
                device_type: DeviceType::IntegratedGpu,
                driver: String::new(),
            },
        };
        assert_eq!(
            nameless.line(),
            "kerf: showed 1 frames, drawn by Some GPU, backend Gl, type IntegratedGpu"
        );
    }

    /// A driver's name with a line break and a run of spaces in it still
    /// makes one line.
    #[test]
    fn the_line_is_one_line_whatever_the_driver_calls_itself() {
        let showed = Showed {
            frames: 5,
            adapter: AdapterReport {
                name: "Two\nLine   GPU".to_owned(),
                backend: Backend::Vulkan,
                device_type: DeviceType::DiscreteGpu,
                driver: "a driver\r\n1.2".to_owned(),
            },
        };
        assert_eq!(
            showed.line(),
            "kerf: showed 5 frames, drawn by Two Line GPU, backend Vulkan, type DiscreteGpu, \
             driver a driver 1.2"
        );
    }

    /// The app records its adapter once and then counts frames. Before it
    /// has started there is nothing to say.
    #[test]
    fn what_was_shown_is_the_adapter_and_the_latest_count() {
        let outcome = Outcome::default();
        assert_eq!(outcome.showed(), None);
        outcome.frames_shown(3);
        assert_eq!(outcome.showed(), None, "frames with no adapter are nothing");

        outcome.drawn_by(llvmpipe());
        let frames = |outcome: &Outcome| outcome.showed().map(|showed| showed.frames);
        assert_eq!(frames(&outcome), Some(0));
        outcome.clone().frames_shown(7);
        outcome.frames_shown(8);
        assert_eq!(
            outcome.showed(),
            Some(Showed {
                frames: 8,
                adapter: llvmpipe()
            })
        );
    }

    /// When the line is printed: with `--exit-after-frames` and nothing
    /// wrong, and not otherwise.
    #[test]
    fn the_line_is_printed_only_with_exit_after_frames_and_nothing_wrong() {
        let outcome = Outcome::default();
        outcome.drawn_by(llvmpipe());
        outcome.frames_shown(31);

        // Without the option: nothing, however the app ended.
        assert_eq!(outcome.report(None), Ok(None));
        // With it: the line.
        assert_eq!(
            outcome.report(Some(30)),
            Ok(Some(
                "kerf: showed 31 frames, drawn by llvmpipe (LLVM 21.1.8, 256 bits), backend \
                 Vulkan, type Cpu, driver llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)"
                    .to_owned()
            ))
        );

        // The window closed before its frames were up: an error, so that a
        // check which reads only the exit status does not take it for a
        // full run. Exactly as many frames as were asked for is enough.
        assert_eq!(
            outcome.report(Some(32)),
            Err(AppError::ClosedEarly {
                frames: 31,
                wanted: 32
            })
        );
        assert!(matches!(outcome.report(Some(31)), Ok(Some(_))));

        // Something went wrong: the reason, and no line.
        outcome.fail(AppError::DeviceLost("gone".to_owned()));
        assert_eq!(
            outcome.report(Some(30)),
            Err(AppError::DeviceLost("gone".to_owned()))
        );
        assert_eq!(
            outcome.report(None),
            Err(AppError::DeviceLost("gone".to_owned()))
        );
    }

    /// An app that never started has no adapter to name. That is an error,
    /// not a silent success with no line.
    #[test]
    fn with_no_adapter_recorded_there_is_no_line_and_no_success() {
        let outcome = Outcome::default();
        assert_eq!(outcome.report(None), Ok(None));
        assert_eq!(outcome.report(Some(30)), Err(AppError::NoRenderState));
    }
}

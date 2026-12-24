// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which graphics adapter drew a picture, in this crate's own words.

use std::fmt;

/// The graphics adapter that drew a picture.
///
/// A picture from a software driver and one from a GPU differ in a few
/// pixels, so whoever keeps or compares a picture needs to know which drew
/// it. These are this crate's own types, so that a caller can test them
/// without naming a GPU crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterReport {
    /// The adapter's name as its driver gives it, such as
    /// `llvmpipe (LLVM 21.1.8, 256 bits)`.
    pub name: String,
    /// The graphics interface the adapter is reached through.
    pub backend: Backend,
    /// Whether the adapter is a GPU or the processor.
    pub device_type: DeviceType,
    /// The driver's name and version as it gives them, such as
    /// `llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)`. Empty if it gives none.
    pub driver: String,
}

impl AdapterReport {
    /// True if the picture was drawn by a software Vulkan driver: no GPU was
    /// involved. This is what Kerf's reference pictures are drawn with.
    #[must_use]
    pub fn is_software_vulkan(&self) -> bool {
        self.backend == Backend::Vulkan && self.device_type == DeviceType::Cpu
    }
}

/// One line: `llvmpipe (LLVM 21.1.8, 256 bits), backend Vulkan, type Cpu,
/// driver llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)`.
impl fmt::Display for AdapterReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}, backend {:?}, type {:?}",
            self.name, self.backend, self.device_type
        )?;
        if !self.driver.is_empty() {
            write!(f, ", driver {}", self.driver)?;
        }
        Ok(())
    }
}

/// The graphics interface an adapter is reached through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Backend {
    /// Vulkan: Linux, and Windows where a Vulkan driver is installed.
    Vulkan,
    /// Metal: macOS.
    Metal,
    /// Direct3D 12: Windows.
    Dx12,
    /// OpenGL or OpenGL ES.
    Gl,
    /// Anything else the graphics library may report.
    Other,
}

/// Whether an adapter is a GPU or the processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceType {
    /// A software driver: the processor draws.
    Cpu,
    /// A GPU that shares the processor's memory.
    IntegratedGpu,
    /// A separate GPU.
    DiscreteGpu,
    /// A GPU offered by a virtual machine.
    VirtualGpu,
    /// The driver does not say.
    Other,
}

impl From<wgpu::Backend> for Backend {
    fn from(backend: wgpu::Backend) -> Self {
        match backend {
            wgpu::Backend::Vulkan => Self::Vulkan,
            wgpu::Backend::Metal => Self::Metal,
            wgpu::Backend::Dx12 => Self::Dx12,
            wgpu::Backend::Gl => Self::Gl,
            wgpu::Backend::Noop | wgpu::Backend::BrowserWebGpu => Self::Other,
        }
    }
}

impl From<wgpu::DeviceType> for DeviceType {
    fn from(device_type: wgpu::DeviceType) -> Self {
        match device_type {
            wgpu::DeviceType::Cpu => Self::Cpu,
            wgpu::DeviceType::IntegratedGpu => Self::IntegratedGpu,
            wgpu::DeviceType::DiscreteGpu => Self::DiscreteGpu,
            wgpu::DeviceType::VirtualGpu => Self::VirtualGpu,
            wgpu::DeviceType::Other => Self::Other,
        }
    }
}

impl From<&wgpu::AdapterInfo> for AdapterReport {
    fn from(info: &wgpu::AdapterInfo) -> Self {
        let driver = [info.driver.as_str(), info.driver_info.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            name: info.name.clone(),
            backend: info.backend.into(),
            device_type: info.device_type.into(),
            driver,
        }
    }
}

/// Chooses the adapter Kerf draws with from those a machine offers.
///
/// An adapter reached through Vulkan, Metal or Direct3D 12 always comes
/// before one reached through OpenGL, which is there for machines that have
/// nothing else. Among adapters on the same side of that line a separate
/// GPU comes first, then one that shares the processor's memory, then the
/// rest, and a software driver last; `WGPU_POWER_PREF=low` puts the shared
/// one first. Adapters that tie stay in the order they were offered in.
///
/// The graphics library's own choice looks at the kind of adapter only. On
/// a machine whose one Vulkan driver is a software driver it then picks the
/// GPU's OpenGL driver ahead of it, which this function does not.
///
/// [`crate::render_offscreen`] chooses with this function. The app is meant
/// to choose with it too, from the adapters that can show its window, so
/// that a picture comes from the same adapter in the window and on the
/// command line.
///
/// `None` if `offered` is empty.
#[must_use]
pub fn choose_adapter(offered: &[wgpu::Adapter]) -> Option<wgpu::Adapter> {
    let power = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance);
    choose(offered, power, |adapter| {
        let info = adapter.get_info();
        (info.backend, info.device_type)
    })
    .cloned()
}

/// [`choose_adapter`] for anything that can say which backend and what kind
/// of adapter it is, so that the order can be tested without a graphics
/// adapter.
fn choose<T>(
    offered: &[T],
    power: wgpu::PowerPreference,
    describe: impl Fn(&T) -> (wgpu::Backend, wgpu::DeviceType),
) -> Option<&T> {
    // `min_by_key` keeps the first of those that tie.
    offered.iter().min_by_key(|adapter| {
        let (backend, device_type) = describe(adapter);
        let behind_the_others = backend == wgpu::Backend::Gl;
        let kind = match (power, device_type) {
            // No preference: the order the adapters were offered in.
            (wgpu::PowerPreference::None, _) => 0,
            (wgpu::PowerPreference::LowPower, wgpu::DeviceType::IntegratedGpu)
            | (wgpu::PowerPreference::HighPerformance, wgpu::DeviceType::DiscreteGpu) => 1,
            (_, wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu) => 2,
            // A driver that does not say what it is may well be a GPU.
            (_, wgpu::DeviceType::Other) => 3,
            (_, wgpu::DeviceType::VirtualGpu) => 4,
            (_, wgpu::DeviceType::Cpu) => 5,
        };
        (behind_the_others, kind)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::Backend as B;
    use wgpu::DeviceType as T;
    use wgpu::PowerPreference as P;

    fn report(backend: Backend, device_type: DeviceType) -> AdapterReport {
        AdapterReport {
            name: "an adapter".to_owned(),
            backend,
            device_type,
            driver: String::new(),
        }
    }

    #[test]
    fn only_vulkan_on_the_processor_counts_as_software_vulkan() {
        assert!(report(Backend::Vulkan, DeviceType::Cpu).is_software_vulkan());
        // A GPU through Vulkan, and a software driver through another
        // interface (Windows' WARP is one), are both something else.
        assert!(!report(Backend::Vulkan, DeviceType::IntegratedGpu).is_software_vulkan());
        assert!(!report(Backend::Dx12, DeviceType::Cpu).is_software_vulkan());
        assert!(!report(Backend::Gl, DeviceType::Cpu).is_software_vulkan());
    }

    #[test]
    fn the_one_line_form_names_the_adapter_the_backend_and_the_type() {
        let mut adapter = report(Backend::Vulkan, DeviceType::Cpu);
        assert_eq!(adapter.to_string(), "an adapter, backend Vulkan, type Cpu");
        adapter.driver = "a driver, 1.2".to_owned();
        assert_eq!(
            adapter.to_string(),
            "an adapter, backend Vulkan, type Cpu, driver a driver, 1.2"
        );
    }

    fn chosen(offered: &[(B, T)], power: P) -> Option<(B, T)> {
        choose(offered, power, |adapter| *adapter).copied()
    }

    /// The case this order exists for, as seen on the machine it was
    /// written on with `VK_DRIVER_FILES` naming Mesa's software driver: the
    /// library offers the software Vulkan adapter and the GPU through
    /// OpenGL, and by itself picks OpenGL. Vulkan that works comes first.
    #[test]
    fn a_working_vulkan_adapter_comes_before_opengl() {
        let offered = [(B::Vulkan, T::Cpu), (B::Gl, T::IntegratedGpu)];
        for power in [P::HighPerformance, P::LowPower, P::None] {
            assert_eq!(chosen(&offered, power), Some((B::Vulkan, T::Cpu)));
        }
        // The same the other way round, and for the other two interfaces.
        let offered = [(B::Gl, T::DiscreteGpu), (B::Dx12, T::Cpu)];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Dx12, T::Cpu))
        );
        let offered = [(B::Gl, T::DiscreteGpu), (B::Metal, T::VirtualGpu)];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Metal, T::VirtualGpu))
        );
    }

    /// OpenGL is what a machine with nothing else draws with.
    #[test]
    fn opengl_is_chosen_when_there_is_nothing_else() {
        let offered = [(B::Gl, T::Cpu), (B::Gl, T::IntegratedGpu)];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Gl, T::IntegratedGpu))
        );
        assert_eq!(chosen(&[], P::HighPerformance), None);
    }

    /// A GPU comes before a software driver, and which GPU comes first
    /// follows the power preference. What this machine offers with nothing
    /// set: the GPU through Vulkan, the software Vulkan driver, and the GPU
    /// through OpenGL.
    #[test]
    fn among_the_first_three_interfaces_a_gpu_comes_first() {
        let offered = [
            (B::Vulkan, T::Cpu),
            (B::Vulkan, T::IntegratedGpu),
            (B::Gl, T::IntegratedGpu),
        ];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Vulkan, T::IntegratedGpu))
        );

        let offered = [(B::Vulkan, T::IntegratedGpu), (B::Dx12, T::DiscreteGpu)];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Dx12, T::DiscreteGpu))
        );
        assert_eq!(
            chosen(&offered, P::LowPower),
            Some((B::Vulkan, T::IntegratedGpu))
        );
        // With no preference, and between two that tie, the first offered.
        assert_eq!(
            chosen(&offered, P::None),
            Some((B::Vulkan, T::IntegratedGpu))
        );
        let offered = [(B::Dx12, T::DiscreteGpu), (B::Vulkan, T::DiscreteGpu)];
        assert_eq!(
            chosen(&offered, P::HighPerformance),
            Some((B::Dx12, T::DiscreteGpu))
        );
    }
}

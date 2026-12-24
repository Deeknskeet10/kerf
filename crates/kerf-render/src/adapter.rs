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

#[cfg(test)]
mod tests {
    use super::*;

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
}

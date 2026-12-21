//! Physical device enumeration and selection.
//!
//! This is the capability the Qt attempts never had: the application asks the
//! Vulkan loader for its physical devices and picks one by index, instead of
//! hoping the driver honours an environment variable.

use crate::error::RenderError;
use std::fmt;
use std::str::FromStr;
use wgpu::{Adapter, AdapterInfo, DeviceType};

/// Which physical device the application asks for.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum GpuPreference {
    /// Prefer a discrete GPU, then integrated, then software.
    #[default]
    Discrete,
    /// Prefer an integrated GPU, then discrete, then software.
    Integrated,
    /// Prefer a software adapter.
    Software,
    /// Exact adapter index from the enumeration.
    Index(usize),
}

impl FromStr for GpuPreference {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "discrete" => Ok(Self::Discrete),
            "integrated" => Ok(Self::Integrated),
            "software" => Ok(Self::Software),
            other => other
                .strip_prefix("index:")
                .and_then(|index| index.parse().ok())
                .map(Self::Index)
                .ok_or_else(|| {
                    format!(
                        "unknown GPU preference `{other}`; use discrete, integrated, software or index:N"
                    )
                }),
        }
    }
}

impl fmt::Display for GpuPreference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discrete => f.write_str("discrete"),
            Self::Integrated => f.write_str("integrated"),
            Self::Software => f.write_str("software"),
            Self::Index(index) => write!(f, "index:{index}"),
        }
    }
}

/// Explains a preference and a device type as a short human-readable label.
#[must_use]
pub fn device_type_label(device_type: DeviceType) -> &'static str {
    match device_type {
        DeviceType::DiscreteGpu => "discrete",
        DeviceType::IntegratedGpu => "integrated",
        DeviceType::VirtualGpu => "virtual",
        DeviceType::Cpu => "software",
        _ => "other",
    }
}

/// Describes one adapter in a single line, for logs and the About dialog.
#[must_use]
pub fn describe(index: usize, info: &AdapterInfo) -> String {
    format!(
        "#{index} {} [{:?}, {}, driver {}]",
        info.name,
        info.backend,
        device_type_label(info.device_type),
        if info.driver_info.is_empty() {
            info.driver.as_str()
        } else {
            info.driver_info.as_str()
        }
    )
}

/// One enumerated adapter.
#[derive(Clone, Debug)]
pub struct AdapterChoice {
    /// Position in the enumeration; this is what `--gpu index:N` selects.
    pub index: usize,
    /// Driver-reported properties.
    pub info: AdapterInfo,
}

impl AdapterChoice {
    /// Returns the single-line description.
    #[must_use]
    pub fn describe(&self) -> String {
        describe(self.index, &self.info)
    }
}

/// Pairs adapters with their enumeration index.
#[must_use]
pub fn adapter_pairs(adapters: &[Adapter]) -> Vec<AdapterChoice> {
    adapters
        .iter()
        .enumerate()
        .map(|(index, adapter)| AdapterChoice {
            index,
            info: adapter.get_info(),
        })
        .collect()
}

/// The backends wgpu is asked for, in preference order.
///
/// Windows offers Vulkan and DX12. Vulkan comes first because DX12 needs
/// `dxcompiler.dll` at runtime and a clean Windows install does not have it;
/// DX12 stays as the second choice for a machine whose graphics driver ships
/// its own Vulkan loader but no matching runtime. Linux and the BSDs ask for
/// Vulkan only: enabling GL makes Mesa initialise EGL and print driver noise
/// on every start. macOS has no Vulkan runtime, so it asks for Metal, which
/// wgpu ships through its Metal backend on Apple Silicon and Intel Macs.
#[must_use]
pub fn backends() -> wgpu::Backends {
    #[cfg(windows)]
    {
        wgpu::Backends::VULKAN | wgpu::Backends::DX12
    }
    #[cfg(target_os = "macos")]
    {
        wgpu::Backends::METAL
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        wgpu::Backends::VULKAN
    }
}

/// The sentence the window shows when no adapter of the platform backend exists.
#[must_use]
pub fn no_adapter_message(preference: GpuPreference) -> String {
    let backend_note = if cfg!(target_os = "macos") {
        "wgpu asked for Metal and found no adapter. This Mac needs a \
         Metal-capable GPU; a virtual machine without Metal passthrough \
         cannot open the window, while the headless commands still work."
    } else if cfg!(windows) {
        "wgpu asked for Vulkan first and DX12 second, and found none. \
         Install the graphics driver from the GPU vendor (NVIDIA, AMD or \
         Intel); that driver supplies the Vulkan runtime. A Microsoft \
         Basic Display Adapter or a remote desktop session supplies neither."
    } else {
        "wgpu asked for Vulkan and found no adapter. Install the graphics \
         driver from the GPU vendor (Intel, AMD or NVIDIA); that driver \
         supplies the Vulkan runtime. A remote desktop or software-only \
         display may not supply one."
    };
    format!("no usable GPU adapter: {backend_note} Preference: {preference}.")
}

/// Lower is better when two adapters otherwise rank alike.
#[must_use]
pub fn backend_rank(backend: wgpu::Backend) -> u8 {
    match backend {
        wgpu::Backend::Vulkan => 0,
        wgpu::Backend::Dx12 | wgpu::Backend::Metal => 1,
        _ => 2,
    }
}

/// Creates an instance and enumerates every adapter it can see.
///
/// Enumeration does not create a surface, so it works headless: this is what
/// `etcharion gpu-probe --list` uses.
#[must_use]
pub fn list_adapters() -> Vec<AdapterChoice> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends();
    let instance = wgpu::Instance::new(descriptor);
    let adapters = pollster::block_on(instance.enumerate_adapters(backends()));
    adapter_pairs(&adapters)
}

/// Selects an adapter index for a preference.
///
/// # Errors
///
/// Returns [`RenderError::IndexOutOfRange`] when an explicit index does not
/// exist, and [`RenderError::NoAdapter`] when nothing was enumerated.
pub fn select_index(adapters: &[Adapter], preference: GpuPreference) -> Result<usize, RenderError> {
    if let GpuPreference::Index(index) = preference {
        return if index < adapters.len() {
            Ok(index)
        } else {
            Err(RenderError::IndexOutOfRange {
                index,
                available: adapters.len(),
            })
        };
    }

    adapters
        .iter()
        .enumerate()
        .min_by_key(|(index, adapter)| {
            let info = adapter.get_info();
            (
                backend_rank(info.backend),
                preference.rank(info.device_type),
                *index,
            )
        })
        .map(|(index, _)| index)
        .ok_or(RenderError::NoAdapter(preference))
}

impl GpuPreference {
    /// Lower is better. Ties break on the enumeration index, so selection is
    /// deterministic across runs.
    #[must_use]
    pub fn rank(self, device_type: DeviceType) -> u8 {
        let order: [DeviceType; 5] = match self {
            Self::Discrete => [
                DeviceType::DiscreteGpu,
                DeviceType::IntegratedGpu,
                DeviceType::VirtualGpu,
                DeviceType::Cpu,
                DeviceType::Other,
            ],
            Self::Integrated => [
                DeviceType::IntegratedGpu,
                DeviceType::DiscreteGpu,
                DeviceType::VirtualGpu,
                DeviceType::Cpu,
                DeviceType::Other,
            ],
            Self::Software => [
                DeviceType::Cpu,
                DeviceType::IntegratedGpu,
                DeviceType::DiscreteGpu,
                DeviceType::VirtualGpu,
                DeviceType::Other,
            ],
            Self::Index(_) => return 0,
        };

        order
            .iter()
            .position(|candidate| *candidate == device_type)
            .unwrap_or(order.len()) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_through_text() {
        for (text, expected) in [
            ("discrete", GpuPreference::Discrete),
            ("integrated", GpuPreference::Integrated),
            ("software", GpuPreference::Software),
            ("index:2", GpuPreference::Index(2)),
        ] {
            assert_eq!(text.parse::<GpuPreference>().unwrap(), expected);
            assert_eq!(expected.to_string(), text);
        }
    }

    #[test]
    fn unknown_preferences_are_rejected() {
        assert!("nvidia".parse::<GpuPreference>().is_err());
        assert!("index:".parse::<GpuPreference>().is_err());
        assert!("index:x".parse::<GpuPreference>().is_err());
    }

    #[test]
    fn discrete_prefers_the_discrete_device() {
        assert!(
            GpuPreference::Discrete.rank(DeviceType::DiscreteGpu)
                < GpuPreference::Discrete.rank(DeviceType::IntegratedGpu)
        );
        assert!(
            GpuPreference::Discrete.rank(DeviceType::IntegratedGpu)
                < GpuPreference::Discrete.rank(DeviceType::Cpu)
        );
    }

    #[test]
    fn integrated_prefers_the_integrated_device() {
        assert!(
            GpuPreference::Integrated.rank(DeviceType::IntegratedGpu)
                < GpuPreference::Integrated.rank(DeviceType::DiscreteGpu)
        );
    }

    #[test]
    fn software_prefers_the_cpu_adapter() {
        assert!(
            GpuPreference::Software.rank(DeviceType::Cpu)
                < GpuPreference::Software.rank(DeviceType::DiscreteGpu)
        );
    }

    #[test]
    fn device_types_are_labelled() {
        assert_eq!(device_type_label(DeviceType::DiscreteGpu), "discrete");
        assert_eq!(device_type_label(DeviceType::Cpu), "software");
    }

    #[test]
    fn each_platform_asks_for_its_supported_backends() {
        let expected = if cfg!(windows) {
            wgpu::Backends::VULKAN | wgpu::Backends::DX12
        } else if cfg!(target_os = "macos") {
            wgpu::Backends::METAL
        } else {
            wgpu::Backends::VULKAN
        };
        assert_eq!(backends(), expected);
        assert!(backends().contains(wgpu::Backends::METAL) || !cfg!(target_os = "macos"));
    }

    #[test]
    fn the_no_adapter_message_names_the_preference_and_backend() {
        let message = no_adapter_message(GpuPreference::Discrete);
        assert!(message.contains("Preference: discrete"), "{message}");
        assert!(message.contains("GPU adapter"), "{message}");
    }
}

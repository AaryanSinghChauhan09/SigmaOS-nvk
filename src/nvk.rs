//! NVK (NVIDIA Vulkan driver in Mesa) model: GPU architecture
//! identification (Turing/Ampere/Ada/Hopper/Blackwell), device
//! table, queue family model, and extension gating — Mesa
//! `nvk_physical_device.c`/`nvk_queue.c`-inspired.
#![forbid(unsafe_code)]

/// NVIDIA GPU architecture generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Arch {
    /// Maxwell/Pascal/Volta (pre-Turing; NVK coverage limited).
    Legacy,
    /// Turing (TU1xx, RTX 20xx).
    Turing,
    /// Ampere (GA10x, RTX 30xx).
    Ampere,
    /// Ada Lovelace (AD10x, RTX 40xx).
    Ada,
    /// Hopper (GH100, H100).
    Hopper,
    /// Blackwell (GB20x, RTX 50xx).
    Blackwell,
    Unknown,
}

impl Arch {
    pub fn name(self) -> &'static str {
        match self {
            Self::Legacy => "Maxwell/Pascal/Volta",
            Self::Turing => "Turing",
            Self::Ampere => "Ampere",
            Self::Ada => "Ada Lovelace",
            Self::Hopper => "Hopper",
            Self::Blackwell => "Blackwell",
            Self::Unknown => "Unknown",
        }
    }

    /// NVK maturity tier per arch.
    pub fn tier(self) -> &'static str {
        match self {
            Self::Legacy => "experimental",
            Self::Turing | Self::Ampere => "conformant",
            Self::Ada | Self::Hopper | Self::Blackwell => "conformant+",
            Self::Unknown => "unknown",
        }
    }
}

/// NVIDIA PCI vendor/device table (subset).
#[derive(Debug, Clone, Copy)]
pub struct GpuDevice {
    pub pci_id: u16,
    pub name: &'static str,
    pub arch: Arch,
    /// SM (SM count) count.
    pub sms: u32,
    /// Whether it has RT cores (ray tracing).
    pub rt_cores: bool,
}

/// Known NVIDIA GPUs (subset of pci.ids + envytools knowledge).
pub const DEVICES: &[GpuDevice] = &[
    GpuDevice {
        pci_id: 0x1F02,
        name: "TITAN RTX (TU102)",
        arch: Arch::Turing,
        sms: 72,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x1E04,
        name: "RTX 2070 SUPER (TU104)",
        arch: Arch::Turing,
        sms: 40,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x1E07,
        name: "RTX 2080 Ti (TU102)",
        arch: Arch::Turing,
        sms: 68,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x2204,
        name: "RTX 3090 (GA102)",
        arch: Arch::Ampere,
        sms: 82,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x2206,
        name: "RTX 3080 (GA102)",
        arch: Arch::Ampere,
        sms: 68,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x2684,
        name: "RTX 4090 (AD102)",
        arch: Arch::Ada,
        sms: 128,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x2704,
        name: "RTX 4080 (AD103)",
        arch: Arch::Ada,
        sms: 76,
        rt_cores: true,
    },
    GpuDevice {
        pci_id: 0x2321,
        name: "H100 PCIe (GH100)",
        arch: Arch::Hopper,
        sms: 114,
        rt_cores: false,
    },
    GpuDevice {
        pci_id: 0x2B85,
        name: "RTX 5090 (GB202)",
        arch: Arch::Blackwell,
        sms: 170,
        rt_cores: true,
    },
];

pub fn device_by_pci(pci_id: u16) -> Option<&'static GpuDevice> {
    DEVICES.iter().find(|d| d.pci_id == pci_id)
}

/// Infer arch from PCI device-ID prefix ranges (NVIDIA ID map).
pub fn arch_from_pci(pci_id: u16) -> Arch {
    if let Some(d) = device_by_pci(pci_id) {
        return d.arch;
    }
    match pci_id >> 8 {
        0x1B..=0x1C => Arch::Legacy,        // GKxxx Maxwell/Pascal/Volta
        0x1E..=0x21 => Arch::Turing,        // TU1xx
        0x23 => Arch::Hopper,               // GH100
        0x22 | 0x24..=0x25 => Arch::Ampere, // GA10x
        0x26..=0x29 => Arch::Ada,           // AD10x
        0x2B..=0x2C => Arch::Blackwell,     // GB2xx
        _ => Arch::Unknown,
    }
}

// ---------- device props ----------

#[derive(Debug, Clone)]
pub struct DeviceProps {
    pub name: String,
    pub max_compute_workgroup_size: [u32; 3],
    /// NVIDIA warp/subgroup size is 32.
    pub subgroup_size: u32,
    pub max_draw_index_value: u64,
    pub max_sampler_allocation_count: u32,
    pub has_ray_tracing: bool,
    pub has_mesh_shading: bool,
    pub has_cooperative_matrix: bool,
}

impl DeviceProps {
    pub fn for_device(dev: &GpuDevice) -> Self {
        Self {
            name: dev.name.to_string(),
            max_compute_workgroup_size: [1024, 1024, 64],
            subgroup_size: 32,
            max_draw_index_value: u64::MAX,
            max_sampler_allocation_count: 65536,
            has_ray_tracing: dev.rt_cores,
            has_mesh_shading: dev.arch >= Arch::Ampere,
            has_cooperative_matrix: dev.arch >= Arch::Ada,
        }
    }
}

/// NVK extension list gated by arch.
pub fn extensions_for_arch(arch: Arch) -> Vec<&'static str> {
    let mut v = vec![
        "VK_KHR_swapchain",
        "VK_KHR_get_physical_device_properties2",
        "VK_KHR_maintenance1",
        "VK_KHR_maintenance2",
        "VK_KHR_external_memory_fd",
        "VK_EXT_debug_utils",
        "VK_KHR_push_descriptor",
        "VK_KHR_shader_subgroup_extended_types",
    ];
    if arch >= Arch::Ampere {
        v.push("VK_KHR_ray_tracing_pipeline");
        v.push("VK_KHR_ray_query");
        v.push("VK_EXT_mesh_shader");
    }
    if arch >= Arch::Ada {
        v.push("VK_KHR_cooperative_matrix");
        v.push("VK_NV_cooperative_matrix2");
    }
    if arch >= Arch::Hopper {
        v.push("VK_NV_cluster_acceleration_structure");
    }
    v
}

/// NVK environment knobs (NVK_DEBUG subset).
pub mod debug {
    pub const SYNCDEQP: u32 = 1 << 0;
    pub const NO_WSI: u32 = 1 << 1;
    pub const GFX_REBAR: u32 = 1 << 2;
    pub const PERF: u32 = 1 << 3;
    pub const NO_FB_TILING: u32 = 1 << 4;
}

/// Parse "syncdeqp,no_wsi"-style debug list.
pub fn parse_debug_list(s: &str) -> (u32, Vec<String>) {
    let mut bits = 0u32;
    let mut unknown = Vec::new();
    for tok in s.split(',') {
        let t = tok.trim().to_lowercase();
        let b = match t.as_str() {
            "syncdeqp" => Some(debug::SYNCDEQP),
            "no_wsi" => Some(debug::NO_WSI),
            "gfx_rebar" => Some(debug::GFX_REBAR),
            "perf" => Some(debug::PERF),
            "no_fb_tiling" => Some(debug::NO_FB_TILING),
            _ => None,
        };
        match b {
            Some(x) => bits |= x,
            None if !t.is_empty() => unknown.push(t),
            _ => {}
        }
    }
    (bits, unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_lookup() {
        let d = device_by_pci(0x2684).unwrap();
        assert_eq!(d.arch, Arch::Ada);
        assert!(d.rt_cores);
        assert_eq!(d.sms, 128);
        assert!(device_by_pci(0x1234).is_none());
    }

    #[test]
    fn arch_inference() {
        assert_eq!(arch_from_pci(0x1F02), Arch::Turing);
        assert_eq!(arch_from_pci(0x2204), Arch::Ampere);
        assert_eq!(arch_from_pci(0x2684), Arch::Ada);
        assert_eq!(arch_from_pci(0x2B85), Arch::Blackwell);
        assert_eq!(arch_from_pci(0x9999), Arch::Unknown);
    }

    #[test]
    fn props_gating() {
        let t = device_by_pci(0x1E07).unwrap(); // Turing
        let p = DeviceProps::for_device(t);
        assert!(p.has_ray_tracing);
        assert!(!p.has_mesh_shading);
        let a = device_by_pci(0x2204).unwrap(); // Ampere
        let pa = DeviceProps::for_device(a);
        assert!(pa.has_mesh_shading);
        assert!(!pa.has_cooperative_matrix);
        let ad = device_by_pci(0x2684).unwrap();
        assert!(DeviceProps::for_device(ad).has_cooperative_matrix);
    }

    #[test]
    fn extensions_by_arch() {
        let t = extensions_for_arch(Arch::Turing);
        assert!(!t.contains(&"VK_KHR_ray_tracing_pipeline"));
        let am = extensions_for_arch(Arch::Ampere);
        assert!(am.contains(&"VK_KHR_ray_tracing_pipeline"));
        assert!(am.contains(&"VK_EXT_mesh_shader"));
        assert!(!am.contains(&"VK_KHR_cooperative_matrix"));
        let ad = extensions_for_arch(Arch::Ada);
        assert!(ad.contains(&"VK_KHR_cooperative_matrix"));
    }

    #[test]
    fn debug_parse() {
        let (bits, unk) = parse_debug_list("syncdeqp,no_wsi,junk");
        assert!(bits & debug::SYNCDEQP != 0);
        assert!(bits & debug::NO_WSI != 0);
        assert_eq!(unk, vec!["junk".to_string()]);
    }

    #[test]
    fn arch_tier() {
        assert_eq!(Arch::Turing.tier(), "conformant");
        assert_eq!(Arch::Legacy.tier(), "experimental");
    }
}

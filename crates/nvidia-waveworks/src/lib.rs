//! WaveWorks 2.2 GPU bindings. The caller supplies simulation settings, allocates
//! the described resources and records the SDK's SPIR-V dispatches in order.

#[cfg_attr(not(nvidia_waveworks_native), path = "stub.rs")]
mod native;

pub use native::Library;

/// Whether this build includes the native WaveWorks library.
pub const AVAILABLE: bool = cfg!(nvidia_waveworks_native);

/// A pool entry is a structured buffer when `bytes` is nonzero, otherwise a
/// half-float image with the given extent and channel count.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Allocation {
    pub bytes: u32,
    pub width: u32,
    pub height: u32,
    pub channels: u32,
}

/// A resource in a descriptor range, with the SDK's SPIR-V register offset applied.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Binding {
    pub resource: ResourceType,
    pub binding: u32,
    pub index_in_pool: u16,
    pub base_array_slice: u16,
    pub array_slices: u16,
    pub base_mip_level: u16,
    pub mip_levels: u16,
    pub writable: bool,
}

/// One compute dispatch. These slices are valid only during the visitor call.
pub struct Dispatch<'a> {
    pub shader_file_name: &'a str,
    pub spirv: &'a [u8],
    pub constants: &'a [u8],
    pub groups: [u32; 3],
    pub bindings: &'a [Binding],
}

/// A local wave disturbance at a horizontal world-space position.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Disturbance {
    /// Horizontal coordinates in meters.
    pub position: [f32; 2],
    /// Vertical displacement in meters.
    pub displacement: f32,
    /// Velocity potential added to the local wave simulation.
    pub potential: f32,
}

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct FoamSettings {
    pub whitecaps_threshold: f32,
    pub generation_threshold: f32,
    pub generation_rate: f32,
    pub spread_speed: f32,
    pub retention_per_second: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum LocalQuality {
    Grid256,
    Grid512,
    Grid1024,
    Grid2048,
}

/// Mirrors `LocalWavesSimulationSettings`. Times are in seconds, distances in meters.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct LocalSettings {
    pub delta_time: f64,
    pub quality: LocalQuality,
    pub domain_center: [f32; 2],
    pub domain_size: f32,
    pub foam: FoamSettings,
    pub amplitude_multiplier: f32,
    pub lateral_multiplier: f32,
    pub readback_count: u32,
    pub readback_iterations: u32,
}

/// Dimensions of the output textures at the selected simulation quality.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Output {
    pub width: u32,
    pub height: u32,
    pub slices: u32,
    pub mip_levels: u32,
}

/// SDK resource identities in `WaveWorks_Descs.h` order. Pool entries also
/// carry an index in [`Binding::index_in_pool`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(u32)]
pub enum ResourceType {
    Gauss0,
    Gauss1,
    Gauss2,
    Gauss3,
    WindReadbackPositions,
    LocalReadbackPositions,
    WindDisplacements,
    WindGradients,
    WindMoments,
    LocalDisplacements,
    LocalGradients,
    WindReadbackResults,
    LocalReadbackResults,
    TransientPool,
    PermanentPool,
}

/// The SDK's pool requirements, initial noise data and SPIR-V binding indices.
pub struct Resources {
    pub permanent_pool: Box<[Allocation]>,
    pub transient_pool: Box<[Allocation]>,
    pub gauss: Box<[Box<[u8]>]>,
    pub wind: Option<Output>,
    pub local: Option<Output>,
    pub constants: u32,
    pub wrap_sampler: u32,
    pub clamp_sampler: u32,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SpectrumSettings {
    pub wind_direction: [f32; 2],
    pub wind_speed: f32,
    pub wind_distance_km: f32,
    pub wind_dependency: f32,
    pub spectrum_peaking: f32,
    pub small_waves_cutoff_length: f32,
    pub small_waves_cutoff_power: f32,
    pub amplitude_multiplier: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum WindQuality {
    Normal,
    High,
    Extreme,
}

/// Mirrors `WindWavesSimulationSettings`. Times are in seconds, period in meters.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WindSettings {
    pub global_time: f64,
    pub elapsed_time: f32,
    pub use_beaufort_scale: bool,
    pub base_spectrum: SpectrumSettings,
    pub swell_spectrum: SpectrumSettings,
    pub foam: FoamSettings,
    pub uv_warping_amplitude: f32,
    pub uv_warping_frequency: f32,
    pub quality: WindQuality,
    pub simulation_period: f32,
    pub lateral_multiplier: f32,
    pub readback_count: u32,
    pub readback_iterations: u32,
}

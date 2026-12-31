use {
    super::{
        Allocation, Binding, Dispatch, Disturbance, LocalQuality, LocalSettings, Output, Resources,
        WindQuality, WindSettings,
    },
    anyhow::{Result, ensure},
    std::{
        ffi::{CStr, c_char, c_void},
        mem::{MaybeUninit, size_of},
        ptr, slice,
    },
};

const _: () = {
    assert!(size_of::<WindSettings>() == 136);
    assert!(size_of::<LocalSettings>() == 64);
    assert!(size_of::<Disturbance>() == 16);
    assert!(size_of::<Binding>() == 20);
};

#[derive(Default)]
#[repr(C)]
struct Layout {
    permanent_count: u32,
    transient_count: u32,
    constants: u32,
    wrap_sampler: u32,
    clamp_sampler: u32,
    wind: Output,
    local: Output,
    gauss: [*const u8; 4],
    sizes: [u32; 4],
}

/// An exclusively owned GPU simulation library. The SDK retains CPU state only.
pub struct Library {
    handle: *mut c_void,
    wind: Option<WindQuality>,
    local: Option<LocalQuality>,
}

// SAFETY: the library has no thread affinity. Mutation requires exclusive
// access, and no borrowed SDK memory escapes the dispatch visitor.
unsafe impl Send for Library {}

impl Library {
    /// Creates the requested simulations and copies their resource descriptions.
    ///
    /// # Errors
    /// Fails for missing or invalid settings or if the SDK cannot allocate its state.
    pub fn create(
        wind: Option<&WindSettings>,
        local: Option<&LocalSettings>,
    ) -> Result<(Self, Resources)> {
        ensure!(
            wind.is_some() || local.is_some(),
            "missing waveworks simulation"
        );
        let mut handle = ptr::null_mut();
        let mut layout = Layout::default();
        // SAFETY: the SDK copies both settings, and the bridge destroys partial creations.
        let status = unsafe { ww_create(&raw mut handle, wind, local, &raw mut layout) };
        ensure!(
            status == 0 && !handle.is_null(),
            "creating waveworks: {status}"
        );
        let library = Self {
            handle,
            wind: wind.map(|s| s.quality),
            local: local.map(|s| s.quality),
        };
        let mut gauss = Vec::new();
        if wind.is_some() {
            for (data, size) in layout.gauss.into_iter().zip(layout.sizes) {
                ensure!(
                    !data.is_null() && size > 0,
                    "missing waveworks gaussian data"
                );
                // SAFETY: GetGaussData returned four byte ranges valid until the next SDK call.
                gauss.push(unsafe { slice::from_raw_parts(data, size as usize) }.into());
            }
        }
        let pool = |permanent, count| {
            (0..count)
                // SAFETY: the index is bounded by the count reported for this pool.
                .map(|index| unsafe { ww_pool(handle, permanent, index) })
                .collect()
        };
        Ok((
            library,
            Resources {
                permanent_pool: pool(true, layout.permanent_count),
                transient_pool: pool(false, layout.transient_count),
                gauss: gauss.into_boxed_slice(),
                wind: wind.map(|_| layout.wind),
                local: local.map(|_| layout.local),
                constants: layout.constants,
                wrap_sampler: layout.wrap_sampler,
                clamp_sampler: layout.clamp_sampler,
            },
        ))
    }

    /// Updates the wind simulation without changing its allocation.
    ///
    /// # Errors
    /// Fails for invalid settings, a missing simulation or a change in quality.
    pub fn set_wind(&mut self, settings: &WindSettings) -> Result<()> {
        ensure!(
            self.wind == Some(settings.quality),
            "waveworks wind quality mismatch"
        );
        // SAFETY: the SDK copies the repr(C) settings during the exclusive call.
        let status = unsafe { ww_set_wind(self.handle, settings) };
        ensure!(status == 0, "setting waveworks wind: {status}");
        Ok(())
    }

    /// Updates the local simulation without changing its allocation.
    ///
    /// # Errors
    /// Fails for invalid settings, a missing simulation or a change in quality.
    pub fn set_local(&mut self, settings: &LocalSettings) -> Result<()> {
        ensure!(
            self.local == Some(settings.quality),
            "waveworks local quality mismatch"
        );
        // SAFETY: the SDK copies the repr(C) settings during the exclusive call.
        let status = unsafe { ww_set_local(self.handle, settings) };
        ensure!(status == 0, "setting waveworks local waves: {status}");
        Ok(())
    }

    /// Clears queued disturbances and requests a local reset on the next dispatch.
    ///
    /// # Errors
    /// Fails if local waves are absent.
    pub fn reset_local(&mut self) -> Result<()> {
        // SAFETY: the live library is held exclusively.
        let status = unsafe { ww_reset_local(self.handle) };
        ensure!(status == 0, "resetting waveworks local waves: {status}");
        Ok(())
    }

    /// Adds world-space disturbances to the SDK's queue.
    ///
    /// # Errors
    /// Fails for invalid input, absent local waves or a full queue.
    pub fn add_disturbances(&mut self, disturbances: &[Disturbance]) -> Result<()> {
        let count = disturbances.len().try_into()?;
        // SAFETY: the SDK consumes exactly `count` repr(C) entries during this call.
        let status = unsafe { ww_add_disturbances(self.handle, disturbances.as_ptr(), count) };
        ensure!(status == 0, "adding waveworks disturbances: {status}");
        Ok(())
    }

    /// Advances the SDK and visits every SPIR-V dispatch in SDK order.
    ///
    /// # Errors
    /// Returns SDK, descriptor or visitor errors. A visitor error does not rewind the SDK.
    pub fn dispatches(&mut self, mut visit: impl FnMut(Dispatch<'_>) -> Result<()>) -> Result<()> {
        let mut passes = ptr::null();
        let mut count = 0;
        // SAFETY: both out parameters are writable and the library is held exclusively.
        let status = unsafe { ww_dispatches(self.handle, &raw mut passes, &raw mut count) };
        ensure!(
            status == 0 && (count == 0 || !passes.is_null()),
            "stepping waveworks: {status}"
        );
        for index in 0..count {
            let mut pass = MaybeUninit::<RawDispatch>::uninit();
            // SAFETY: ww_dispatch only reads the descriptions returned by this step.
            let status = unsafe { ww_dispatch(self.handle, passes, index, pass.as_mut_ptr()) };
            ensure!(status == 0, "reading waveworks dispatch {index}: {status}");
            // SAFETY: the bridge initializes the entire binding array and validates
            // each ResourceType before returning success.
            let pass = unsafe { pass.assume_init() };
            ensure!(
                !pass.shader_file_name.is_null()
                    && !pass.code.is_null()
                    && !pass.constants.is_null(),
                "missing waveworks shader data"
            );
            // SAFETY: the name and bytecode are embedded in the library. Constants
            // remain valid through this visitor, which cannot retain the slices.
            let dispatch = unsafe {
                Dispatch {
                    shader_file_name: CStr::from_ptr(pass.shader_file_name).to_str()?,
                    spirv: slice::from_raw_parts(pass.code, pass.code_size as usize),
                    constants: slice::from_raw_parts(pass.constants, pass.constant_size as usize),
                    groups: pass.groups,
                    bindings: &pass.resources[..pass.count as usize],
                }
            };
            visit(dispatch)?;
        }
        Ok(())
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: only a successful creation owns a handle; ownership is unique.
        unsafe { ww_destroy(self.handle) };
    }
}

#[repr(C)]
struct RawDispatch {
    shader_file_name: *const c_char,
    code: *const u8,
    constants: *const u8,
    code_size: u32,
    constant_size: u32,
    groups: [u32; 3],
    count: u32,
    resources: [Binding; 19],
}

unsafe extern "C" {
    fn ww_create(
        library: *mut *mut c_void,
        wind: Option<&WindSettings>,
        local: Option<&LocalSettings>,
        layout: *mut Layout,
    ) -> u32;
    fn ww_destroy(library: *mut c_void);
    fn ww_pool(library: *const c_void, permanent: bool, index: u32) -> Allocation;
    fn ww_set_wind(library: *mut c_void, settings: &WindSettings) -> u32;
    fn ww_set_local(library: *mut c_void, settings: &LocalSettings) -> u32;
    fn ww_reset_local(library: *mut c_void) -> u32;
    fn ww_add_disturbances(
        library: *mut c_void,
        disturbances: *const Disturbance,
        count: u32,
    ) -> u32;
    fn ww_dispatches(
        library: *mut c_void,
        dispatches: *mut *const c_void,
        dispatch_count: *mut u32,
    ) -> u32;
    fn ww_dispatch(
        library: *const c_void,
        dispatches: *const c_void,
        index: u32,
        out: *mut RawDispatch,
    ) -> u32;
}

#[cfg(test)]
mod tests {
    use {super::*, crate::ResourceType};

    #[test]
    fn local_only_dispatches_include_the_output_mips() -> Result<()> {
        let mut settings = LocalSettings {
            delta_time: 0.01,
            quality: LocalQuality::Grid512,
            domain_center: [0.0; 2],
            domain_size: 32.0,
            foam: Default::default(),
            amplitude_multiplier: 1.0,
            lateral_multiplier: 0.0,
            readback_count: 0,
            readback_iterations: 0,
        };
        let (mut library, resources) = Library::create(None, Some(&settings))?;
        assert!(resources.wind.is_none() && resources.gauss.is_empty());
        assert_eq!(resources.local.unwrap().width, 512);
        settings.quality = LocalQuality::Grid256;
        assert!(library.set_local(&settings).is_err());
        let mut found_mip = false;
        library.dispatches(|pass| {
            assert!(pass.spirv.starts_with(&0x0723_0203_u32.to_le_bytes()));
            for binding in pass.bindings {
                assert_ne!(binding.resource, ResourceType::LocalReadbackResults);
                if binding.resource == ResourceType::LocalDisplacements
                    && binding.writable
                    && binding.base_mip_level > 0
                {
                    found_mip = true;
                }
            }
            Ok(())
        })?;
        assert!(found_mip);
        Ok(())
    }
}

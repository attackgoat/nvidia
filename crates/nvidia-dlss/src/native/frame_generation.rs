#[cfg(feature = "vk-graph")]
use super::Instance;
use {
    super::{API_LOCK, Evaluator, EvaluatorInner, NativeContext, Ngx, check_result},
    crate::{DlssFgConfig, DlssFgResources, DlssRrFrameConstants},
    anyhow::Context as _,
    ash::vk::{self, Handle as _},
    std::{
        ffi::{CString, c_void},
        sync::{Arc, atomic::Ordering},
    },
};

/// One native Frame Generation feature and its parameter map. The shared NGX
/// context retains these until [`Self::release`] or NGX shutdown. Dropping this
/// evaluator does not release them, since only the caller knows when the GPU
/// no longer references the feature.
#[must_use]
pub struct DlssFgEvaluator {
    inner: Arc<EvaluatorInner>,
    config: DlssFgConfig,
    max_count: u32,
    active: bool,
}

impl DlssFgEvaluator {
    /// Records one intermediate frame between the previous and current real frames.
    /// A successful recording can still produce a real-frame copy; read the
    /// suppression buffer after the evaluation fence and host-read synchronization.
    ///
    /// Use unjittered camera matrices (row-major for row vectors) and supply the
    /// jitter offset in clip-space units. As for RR, `mvec_scale` converts stored
    /// vectors to guide-pixel displacement; use `[1.0, 1.0]` for pixel motion.
    /// This binding interprets a zero scale axis as unity. Set `reset` on first
    /// use and after any discontinuity.
    ///
    /// # Safety
    /// The command buffer must be recording on the context's device, outside
    /// a render pass. Creation and evaluations must execute in order on the
    /// same graphics-capable queue. Supply valid image handles, matching
    /// views, layouts and usages, and the required suppression buffer.
    /// Synchronize access to the resources; NGX does not supply the application's
    /// external barriers or layout transitions. Keep the feature, its context,
    /// and all resources alive until the GPU completes the work.
    ///
    /// # Errors
    /// Returns an error for invalid resource declarations, a released feature
    /// or context, or an NGX recording failure. Discard a failed recording;
    /// reset or recreate the feature before attempting interpolation again.
    pub unsafe fn evaluate(
        &mut self,
        command_buffer: vk::CommandBuffer,
        frame: &DlssRrFrameConstants,
        resources: &DlssFgResources,
    ) -> anyhow::Result<()> {
        // SAFETY: the caller supplies the same resources and synchronization for one output.
        unsafe { self.evaluate_sequence(command_buffer, frame, std::slice::from_ref(resources)) }
    }

    /// Records all intermediate frames for one real-frame pair in temporal order.
    /// Supply one entry per output, with identical inputs and distinct generated
    /// images and suppression buffers. Each entry gets its own one-based NGX index.
    /// On 310.9.16, later suppression flags can remain untouched when interpolation
    /// succeeds. Initialize the first flag to nonzero and later flags to zero.
    /// A nonzero first flag suppresses the group; also check each output's flag.
    ///
    /// # Safety
    /// The requirements of [`Self::evaluate`] apply to every entry. Keep all
    /// outputs separate and alive through command completion. Discard the entire
    /// recording and reset or recreate the feature if any evaluation fails.
    ///
    /// # Errors
    /// Returns an error for invalid resources, unsupported counts, or recording failure.
    pub unsafe fn evaluate_sequence(
        &mut self,
        command_buffer: vk::CommandBuffer,
        frame: &DlssRrFrameConstants,
        resources: &[DlssFgResources],
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.active,
            "ngx frame generation feature has been released"
        );
        anyhow::ensure!(
            command_buffer != vk::CommandBuffer::null(),
            "null vulkan command buffer"
        );
        anyhow::ensure!(
            frame.mvec_scale.iter().all(|scale| scale.is_finite()),
            "non-finite dlss frame generation motion scale"
        );
        let count = DlssFgResources::validate_sequence(resources, self.config, self.max_count)?;

        let _guard = API_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let context = self.inner.context.load(Ordering::SeqCst);
        anyhow::ensure!(!context.is_null(), "ngx evaluator has been shut down");

        let command_buffer = usize::try_from(command_buffer.as_raw())? as *mut c_void;
        for (index, output) in (1..=count).zip(resources) {
            check_result(unsafe {
                nvidia_dlss_ngx_fg_evaluate(context, command_buffer, frame, output, count, index)
            })
            .with_context(|| format!("recording ngx frame generation {index}/{count}"))?;
        }
        Ok(())
    }

    /// Releases the feature and its parameter map. The shared NGX context
    /// stays initialized for RR. Releasing again after success is a no-op.
    ///
    /// # Safety
    /// Wait for completion of every submission using the feature, including
    /// its creation commands. Reset or discard any unsubmitted command buffers
    /// that reference it; none may subsequently be submitted.
    ///
    /// # Errors
    /// Returns an error if NGX fails to release the feature or parameter map.
    /// A failed release can be retried with the same GPU completion guarantees.
    pub unsafe fn release(&mut self) -> anyhow::Result<()> {
        if !self.active {
            return Ok(());
        }

        let _guard = API_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let context = self.inner.context.load(Ordering::SeqCst);
        if !context.is_null() {
            check_result(unsafe { nvidia_dlss_ngx_fg_release(context) })
                .context("releasing ngx dlss frame generation")?;
        }

        self.active = false;
        Ok(())
    }
}

impl Evaluator {
    /// Queries `FrameGeneration.Available` on the initialized NGX device.
    /// Returns `false` if NGX reports the feature unavailable.
    ///
    /// # Errors
    /// Returns an error if the context has shut down or the query fails.
    pub fn frame_generation_available(&self) -> anyhow::Result<bool> {
        Ok(self.frame_generation_max_count()? != 0)
    }

    /// Maximum generated images per pair, excluding the real image. Zero means
    /// unavailable. FG-capable runtimes without a multi-frame limit return one.
    ///
    /// # Errors
    /// Returns an error if the runtime shut down or the base FG query failed.
    pub fn frame_generation_max_count(&self) -> anyhow::Result<u32> {
        let _guard = API_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let context = self.inner.context.load(Ordering::SeqCst);
        anyhow::ensure!(!context.is_null(), "ngx evaluator has been shut down");

        let mut count = 0;
        check_result(unsafe { nvidia_dlss_ngx_fg_max_count(context, &raw mut count) })
            .context("querying ngx dlss frame generation capability")?;
        Ok(count)
    }

    /// Creates the feature synchronously and records any initialization commands.
    /// One Frame Generation feature can be active in the shared NGX context.
    ///
    /// # Safety
    /// The instance and device must enable the requirements returned by FG
    /// discovery. The command buffer must be recording outside a render pass on
    /// the NGX device. Submit creation on the same graphics-capable queue before
    /// evaluations (or in the same command buffer). Follow
    /// [`DlssFgEvaluator::release`] before destroying or replacing the feature.
    ///
    /// # Errors
    /// Returns an error for invalid configuration, unavailable capability,
    /// an active feature, or an SDK allocation/creation failure.
    /// Discard the command buffer if creation fails.
    pub unsafe fn create_frame_generation(
        &self,
        command_buffer: vk::CommandBuffer,
        config: DlssFgConfig,
    ) -> anyhow::Result<DlssFgEvaluator> {
        anyhow::ensure!(
            command_buffer != vk::CommandBuffer::null(),
            "null vulkan command buffer"
        );
        config.validate()?;

        let _guard = API_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let context = self.inner.context.load(Ordering::SeqCst);
        anyhow::ensure!(!context.is_null(), "ngx evaluator has been shut down");
        let mut max_count = 0;
        check_result(unsafe {
            nvidia_dlss_ngx_fg_create(
                context,
                usize::try_from(command_buffer.as_raw())? as *mut c_void,
                &raw const config,
                &raw mut max_count,
            )
        })
        .context("creating ngx dlss frame generation")?;

        Ok(DlssFgEvaluator {
            inner: Arc::clone(&self.inner),
            config,
            max_count,
            active: true,
        })
    }
}

impl Ngx {
    /// Queries Frame Generation extension requirements before instance creation.
    ///
    /// # Errors
    /// Returns an error if discovery fails.
    pub fn frame_generation_instance_extensions(&self) -> anyhow::Result<Vec<CString>> {
        Self::query_instance_extensions(&self.info, true)
            .context("querying ngx dlss frame generation instance extensions")
    }

    /// Queries Frame Generation device requirements for the selected adapter.
    ///
    /// # Safety
    /// The physical device must have been enumerated from the live instance.
    ///
    /// # Errors
    /// Returns an error if the adapter does not support the feature or discovery fails.
    #[cfg(feature = "vk-graph")]
    pub unsafe fn frame_generation_device_extensions(
        &self,
        instance: &Instance,
        physical_device: vk::PhysicalDevice,
    ) -> anyhow::Result<Vec<CString>> {
        unsafe { self.frame_generation_device_extensions_raw(instance.handle(), physical_device) }
    }

    /// Queries Frame Generation device requirements for the selected adapter.
    ///
    /// # Safety
    /// The physical device must have been enumerated from the live instance;
    /// the Vulkan loader that created it must remain loaded.
    ///
    /// # Errors
    /// Returns an error if the adapter does not support the feature or discovery fails.
    pub unsafe fn frame_generation_device_extensions_raw(
        &self,
        instance: vk::Instance,
        physical_device: vk::PhysicalDevice,
    ) -> anyhow::Result<Vec<CString>> {
        unsafe { self.query_device_extensions(instance, physical_device, true) }
            .context("querying ngx dlss frame generation device extensions")
    }
}

unsafe extern "C" {
    fn nvidia_dlss_ngx_fg_max_count(context: *mut NativeContext, count: *mut u32) -> i32;
    fn nvidia_dlss_ngx_fg_create(
        context: *mut NativeContext,
        command_buffer: *mut c_void,
        config: *const DlssFgConfig,
        max_count: *mut u32,
    ) -> i32;
    fn nvidia_dlss_ngx_fg_evaluate(
        context: *mut NativeContext,
        command_buffer: *mut c_void,
        frame: *const DlssRrFrameConstants,
        resources: *const DlssFgResources,
        count: u32,
        index: u32,
    ) -> i32;
    fn nvidia_dlss_ngx_fg_release(context: *mut NativeContext) -> i32;
}

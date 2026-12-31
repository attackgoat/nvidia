use {
    super::{Dispatch, Disturbance, LocalSettings, Resources, WindSettings},
    anyhow::{Result, bail},
};

/// This build has no native WaveWorks backend.
pub enum Library {}

impl Library {
    /// # Errors
    /// Always returns an error because the native backend is unavailable.
    pub fn create(
        _: Option<&WindSettings>,
        _: Option<&LocalSettings>,
    ) -> Result<(Self, Resources)> {
        bail!("native waveworks is unavailable on this build")
    }

    pub fn set_wind(&mut self, _: &WindSettings) -> Result<()> {
        match *self {}
    }

    pub fn set_local(&mut self, _: &LocalSettings) -> Result<()> {
        match *self {}
    }

    pub fn reset_local(&mut self) -> Result<()> {
        match *self {}
    }

    pub fn add_disturbances(&mut self, _: &[Disturbance]) -> Result<()> {
        match *self {}
    }

    pub fn dispatches(&mut self, _: impl FnMut(Dispatch<'_>) -> Result<()>) -> Result<()> {
        match *self {}
    }
}

use crate::{ScanProfile, ScanTarget, ScanTargetError};
use std::num::NonZeroUsize;

impl ScanTarget {
    /// Freezes the scan settings for this edit after the source has been selected.
    ///
    /// An insertion keeps the entire batch and all its areas.
    /// A rescan takes one face and uses the selected one-based area, if supplied.
    /// A named group on the original page takes precedence over the scan profile.
    /// The caller's profile is unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error for an ambiguous or missing area, an area specified for
    /// insertion or a duplex source used for a single-page replacement.
    pub fn prepare(
        &self,
        profile: &ScanProfile,
        region: Option<NonZeroUsize>,
    ) -> Result<ScanProfile, ScanTargetError> {
        let mut capture = profile.clone();
        let count = capture.regions.len();
        if !self.is_rescan() {
            if region.is_some() {
                return Err(ScanTargetError::UnexpectedRegion);
            }
            return Ok(capture);
        }
        match region {
            Some(number) => {
                let area = *capture
                    .regions
                    .get(number.get() - 1)
                    .ok_or(ScanTargetError::Region { count })?;
                capture.regions = vec![area];
            }
            None if count > 1 => return Err(ScanTargetError::Region { count }),
            None => {}
        }
        if let Some(request) = &mut capture.request {
            match request.feeder_duplex {
                Some(true) => return Err(ScanTargetError::Duplex),
                Some(false) => request.page_limit = Some(1),
                None => {}
            }
        }
        if let Some(name) = self.original_group() {
            name.clone_into(&mut capture.group);
        }
        Ok(capture)
    }
}

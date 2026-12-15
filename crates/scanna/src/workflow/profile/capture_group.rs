//! Distinguish an assignment from an explicit removal on a previously grouped source.

use super::ScanProfile;
use crate::GroupName;

/// How a profile treats group names when it frames a new page.
///
/// This choice does not grant permission to embed names in exported TIFF files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureGroup<'a> {
    /// Retain the individual names supplied by a local document.
    #[default]
    FromSource,
    /// Remove any incoming names, including on an already grouped TIFF.
    Ungrouped,
    /// Assign one name to every side and crop.
    Named(GroupName<'a>),
}

impl ScanProfile {
    /// Returns the assignment for incoming pages before processing and filing.
    pub fn capture_group(&self) -> CaptureGroup<'_> {
        if self.group.is_empty() {
            CaptureGroup::FromSource
        } else {
            GroupName::new(&self.group).map_or(CaptureGroup::Ungrouped, CaptureGroup::Named)
        }
    }

    /// Changes the assignment without altering the input file or earlier captures.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{CaptureGroup, ScanProfile};
    ///
    /// let mut profile = ScanProfile::default();
    /// assert_eq!(profile.capture_group(), CaptureGroup::FromSource);
    /// profile.set_capture_group(CaptureGroup::Ungrouped);
    /// assert_eq!(profile.capture_group(), CaptureGroup::Ungrouped);
    /// ```
    pub fn set_capture_group(&mut self, choice: CaptureGroup<'_>) {
        // Preserve the profile format understood by earlier readers. An empty field
        // skips assignment. Nonempty whitespace calls Page::set_group with a blank name.
        let group = match choice {
            CaptureGroup::FromSource => "",
            CaptureGroup::Ungrouped => " ",
            CaptureGroup::Named(name) => name.as_str(),
        };
        group.clone_into(&mut self.group);
    }
}

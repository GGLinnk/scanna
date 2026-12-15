mod capture_group;
pub use capture_group::CaptureGroup;

use super::OutputPlan;
use crate::{Cleanup, DocumentError, ExportFormat, Page, PaperFormat, ScanRequest};
use serde::{Deserialize, Serialize};

/// Reusable acquisition, framing, processing and output choices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScanProfile {
    /// Driver settings, absent for device-independent image processing.
    pub request: Option<ScanRequest>,
    /// Physical output sheet and default centered scan frame.
    pub paper: PaperFormat,
    /// Normalized left, top, right and bottom edges in capture order.
    pub regions: Vec<[f32; 4]>,
    /// Stored group field. Use [Self::set_capture_group] to preserve, remove or assign names.
    pub group: String,
    /// Zero waits for a manual trigger between flatbed captures.
    pub interval_seconds: u32,
    /// Corrections applied after splitting into individual pages.
    pub cleanup: Cleanup,
    /// Default encoder for this profile.
    pub format: ExportFormat,
    /// Text recognition and image compression preferences.
    #[serde(alias = "encoding")]
    pub export: crate::ExportSettings,
    /// Optional model for document fields in folder templates.
    pub naming_model: Option<super::NamingModel>,
    /// Destination and file naming preferences.
    pub output: OutputPlan,
    /// Group boundaries, additional encoders and page limits for folder output.
    pub batch: super::BatchOptions,
}

impl ScanProfile {
    /// Checks every persisted setting before a profile can be applied.
    pub fn valid(&self) -> bool {
        self.paper.millimeters().is_none_or(|sides| {
            sides
                .into_iter()
                .all(|side| side.is_finite() && side > 0. && side <= PaperFormat::MAX_CUSTOM_MM)
        }) && self
            .regions
            .iter()
            .all(|r| r.iter().all(|p| (0.0..=1.0).contains(p)) && r[0] < r[2] && r[1] < r[3])
            && self.cleanup.valid()
            && self.request.as_ref().is_none_or(|r| {
                !r.preview
                    && r.valid_limit()
                    && r.resolution.is_none_or(|dpi| dpi > 0)
                    && r.area.is_none_or(crate::ScanArea::valid)
            })
            && self
                .batch
                .contact_sheet
                .is_none_or(crate::ContactSheet::valid)
            && self.export.valid()
            && self
                .naming_model
                .as_ref()
                .is_none_or(super::NamingModel::valid)
            && self.output.valid()
    }

    /// Converts one physical scan into ordered logical pages without changing the source.
    ///
    /// Areas on an individual page override the profile's default regions.
    pub fn frame(&self, mut page: Page) -> Result<Vec<Page>, DocumentError> {
        if page.dpi().is_none() {
            page.set_dpi(
                self.request
                    .as_ref()
                    .and_then(|r| r.resolution)
                    .map(|dpi| [dpi as f32; 2]),
            );
        }
        page.set_paper_format(self.paper);
        match self.capture_group() {
            CaptureGroup::FromSource => {}
            CaptureGroup::Ungrouped => page.set_group(""),
            CaptureGroup::Named(name) => page.set_group(name.as_str()),
        }
        if !page.areas().0.is_empty() {
            return Ok(page.output_views().to_vec());
        }
        if !self.regions.is_empty() {
            return page.regions(&self.regions);
        }
        if self.paper != PaperFormat::Original {
            page.set_crop(
                self.paper
                    .centered_crop(page.uncropped_dimensions(), page.dpi()),
            );
        }
        Ok(vec![page])
    }

    /// Frames a batch while keeping the original captures available on failure.
    pub fn frame_batch(&self, pages: &[Page]) -> Result<Vec<Page>, DocumentError> {
        let mut output = Vec::new();
        for page in pages {
            output.extend(self.frame(page.clone())?);
        }
        Ok(output)
    }

    /// Processes a batch in source order, preserving region order within each sheet.
    pub fn process(&self, pages: Vec<Page>) -> Result<Vec<Page>, DocumentError> {
        let mut result = Vec::new();
        self.process_into(pages, &mut result)?;
        Ok(result)
    }

    /// Appends each finished region to the caller's collection in scan order.
    ///
    /// A later failure leaves prior results available for recovery.
    /// No source pixels outside a successfully processed view are appended.
    ///
    /// # Errors
    ///
    /// Invalid profiles and recognition setup fail before appending any pages.
    /// Framing or cleanup can fail after earlier pages have been appended.
    pub fn process_into(
        &self,
        pages: Vec<Page>,
        result: &mut Vec<Page>,
    ) -> Result<(), DocumentError> {
        let append = self.prepare_processing()?;
        for page in pages {
            append(page, result)?;
        }
        Ok(())
    }

    /// Prepares framing and cleanup once for an incoming stream of physical pages.
    ///
    /// Each call appends completed regions in order, preserving earlier output on error.
    /// Use with [Self::acquire_with_pages] to release the unprocessed source after each call.
    ///
    /// # Errors
    ///
    /// Invalid settings or unavailable recognition models prevent preparation.
    /// The returned function reports framing and cleanup errors for the current page.
    pub fn prepare_processing(
        &self,
    ) -> Result<impl Fn(Page, &mut Vec<Page>) -> Result<(), DocumentError> + '_, DocumentError>
    {
        if !self.valid() {
            return Err(DocumentError::InvalidProcessing);
        }
        let apply = self.cleanup.prepare_with(&self.export.recognition)?;
        Ok(move |page, result: &mut Vec<Page>| {
            for view in self.frame(page)? {
                if let Some(cleaned) = apply(&view)? {
                    result.push(cleaned);
                }
            }
            Ok(())
        })
    }
}

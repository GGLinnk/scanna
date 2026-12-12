use super::{arguments::PlacementArgs, import};
use anyhow::{Result, bail, ensure};
use scanna::{Document, Page, ScanProfile, ScanTarget};
use std::num::NonZeroUsize;

pub(super) struct ScanEdit {
    document: Document,
    target: ScanTarget,
    region: Option<NonZeroUsize>,
}

impl ScanEdit {
    pub(super) fn open(args: PlacementArgs) -> Result<Option<Self>> {
        if args.document.is_empty() {
            return Ok(None);
        }
        let mut document = Document::default();
        document.append(import(args.document)?);
        let target = match (args.insert_after, args.rescan_page) {
            (Some(number), None) => ScanTarget::insert_after(&document, number)?,
            (None, Some(number)) => ScanTarget::rescan(&document, number)?,
            _ => bail!("Choose either --insert-after or --rescan-page with --document"),
        };
        Ok(Some(Self {
            document,
            target,
            region: args.rescan_region,
        }))
    }

    pub(super) fn check(&self, series: u32, faces: Option<u32>, single_output: bool) -> Result<()> {
        if self.target.is_rescan() {
            ensure!(
                series == 1 && faces.is_none_or(|n| n == 1),
                "A rescan requires one capture and one face"
            );
        }
        if single_output && (!self.target.is_rescan() || self.document.pages().len() > 1) {
            bail!("Choose a multipage format or an output folder for the edited document");
        }
        Ok(())
    }

    pub(super) fn prepare(&self, profile: &ScanProfile) -> Result<ScanProfile> {
        Ok(self.target.prepare(profile, self.region)?)
    }

    pub(super) fn assemble(&self, pages: &[Page]) -> Result<Vec<Page>> {
        // Each separate feeder job starts from the same input document.
        let mut document = self.document.clone();
        self.target.apply(&mut document, pages)?;
        Ok(document.collect_pages(None))
    }
}

//! Identify backs before filtering, then remove them after all input positions are resolved.

use anyhow::{Result, ensure};
use scanna::{Page, PageSelection, ScanProfile};
use std::{collections::HashSet, path::PathBuf};

pub(super) fn check_cleanup(profile: &ScanProfile) -> Result<()> {
    ensure!(
        !profile.cleanup.skip_blank,
        "Use --skip-blank=false to keep blank fronts when skipping only blank backs"
    );
    Ok(())
}

pub(super) struct BlankBacks(HashSet<PathBuf>);

impl BlankBacks {
    pub(super) fn identify(
        pages: &mut [Page],
        whole: bool,
        pairs: Option<PageSelection>,
    ) -> Result<Self> {
        let selection = match pairs {
            Some(pairs) => pairs,
            None if whole => PageSelection::all(pages)?,
            None => return Ok(Self(HashSet::new())),
        };
        // Keep inferred fronts recognizable if the filtered stack is saved as TIFF.
        selection.record_sides(pages)?;
        // Each imported face has its own snapshot, even for repeated input filenames.
        let sources = selection
            .blank_backs(pages)?
            .map(|index| pages[index].snapshot_path().to_owned())
            .collect();
        Ok(Self(sources))
    }

    pub(super) fn remove(self, pages: &mut Vec<Page>) -> Result<()> {
        if !self.0.is_empty() {
            pages.retain(|page| !self.0.contains(page.snapshot_path()));
            ensure!(
                !pages.is_empty(),
                "Only blank backs remain in the selection"
            );
        }
        Ok(())
    }
}

//! Attach ordered crops before any input page is filtered or moved.

use anyhow::{Result, ensure};
use scanna::{AreaIndex, Page, PageNumber};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct PageRegion {
    page: PageNumber,
    edges: [f32; 4],
}

impl std::str::FromStr for PageRegion {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (page, bounds) = value
            .split_once('=')
            .ok_or("Use PAGE=left,top,right,bottom")?;
        Ok(Self {
            page: page
                .parse()
                .map_err(|_| "Use a positive input page number")?,
            edges: super::region(bounds)?,
        })
    }
}

impl PageRegion {
    pub(in crate::cli) fn apply(areas: &[Self], pages: &mut [Page]) -> Result<()> {
        let mut frames = BTreeMap::<usize, Vec<_>>::new();
        for area in areas {
            let index = area.page.index();
            ensure!(
                index < pages.len(),
                "No input page {} for --page-region",
                index + 1
            );
            frames.entry(index).or_default().push(area.edges);
        }
        for (index, bounds) in frames {
            pages[index].set_areas(&bounds, AreaIndex::default())?;
        }
        Ok(())
    }
}

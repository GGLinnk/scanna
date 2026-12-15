//! Emit one full-resolution distribution per selected crop in document order.

use super::{arguments::HistogramArgs, import_views, select_views};
use anyhow::{Context, Result};
use scanna::{ImageHistogram, Page, ScanProfile};
use serde::Serialize;
use std::io::{BufWriter, Write};

#[derive(Serialize)]
struct Record<'a> {
    page: usize,
    area: usize,
    group: Option<&'a str>,
    #[serde(flatten)]
    histogram: ImageHistogram,
}

pub(super) fn write(args: HistogramArgs) -> Result<()> {
    let mut pages = import_views(
        args.images,
        false,
        None,
        &args.page_rotate,
        &args.page_region,
    )?;
    super::arguments::assign_input_groups(
        &mut pages,
        &args.input_group,
        &args.page_group,
        &args.group_like,
    )?;
    select_views(
        &mut pages,
        args.select_pages,
        args.select_side,
        args.select_group,
    )?;
    let profile = ScanProfile {
        regions: if args.book_spread {
            Page::BOOK_SPREAD.to_vec()
        } else {
            args.region
        },
        ..Default::default()
    };
    let mut output = BufWriter::new(std::io::stdout().lock());
    for (index, source) in pages.into_iter().enumerate() {
        let page = index + 1;
        for (number, mut crop) in profile.frame(source)?.into_iter().enumerate() {
            let area = number + 1;
            args.rotate.apply(&mut crop);
            let record = Record {
                page,
                area,
                group: crop.group(),
                histogram: crop
                    .histogram()
                    .with_context(|| format!("Cannot measure page {page}, area {area}"))?,
            };
            serde_json::to_writer(&mut output, &record)?;
            writeln!(output)?;
        }
    }
    output.flush()?;
    Ok(())
}

//! Exchange editable OCR readings without trusting word coordinates from a file.

use anyhow::{Context, Result, ensure};
use scanna::{AreaIndex, ExportFormat, LocalOcr, Page, PageNumber, ScanProfile, TextRevision};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

pub(super) fn write(reader: &LocalOcr, pages: &[Page]) -> Result<()> {
    let mut output = std::io::stdout().lock();
    for (index, page) in pages.iter().flat_map(Page::output_views).enumerate() {
        let reading = reader.review(page)?;
        let record =
            reading.revision(PageNumber::from_index(index).context("Too many output pages")?)?;
        serde_json::to_writer(&mut output, &record)?;
        writeln!(output)?;
    }
    Ok(())
}

pub(super) fn apply(
    path: &Path,
    output: Option<&Path>,
    profile: &ScanProfile,
    pages: &mut [Page],
) -> Result<()> {
    ensure!(
        matches!(
            profile.format,
            ExportFormat::Text | ExportFormat::SearchablePdf
        ),
        "Use --ocr-edits with text output or a searchable PDF (--ocr)"
    );
    let file = std::fs::File::open(path)
        .with_context(|| format!("Cannot open the corrections at {}", path.display()))?;
    if let Some(destination) = output
        && destination.try_exists()?
    {
        ensure!(
            path.canonicalize()? != destination.canonicalize()?,
            "Keep the corrections file separate from the destination"
        );
    }
    let engine = profile.export.recognition.engine()?;
    let mut lines = BufReader::new(file).lines();
    for (index, page) in pages.iter_mut().enumerate() {
        let number = index + 1;
        let line = lines
            .next()
            .transpose()?
            .with_context(|| format!("Missing corrections for page {number}"))?;
        let record: TextRevision =
            serde_json::from_str(line.strip_prefix('\u{feff}').unwrap_or(&line))
                .with_context(|| format!("Invalid correction record for page {number}"))?;
        let mut reading = engine.review(page)?;
        ensure!(
            record.matches(
                PageNumber::from_index(index).context("Too many output pages")?,
                &reading
            )?,
            "Page {number} changed. Run read --review again."
        );
        reading
            .apply(page, AreaIndex::default(), &record.text)
            .with_context(|| format!("Cannot apply corrections to page {number}"))?;
    }
    ensure!(
        lines.next().transpose()?.is_none(),
        "More correction records than output pages"
    );
    Ok(())
}

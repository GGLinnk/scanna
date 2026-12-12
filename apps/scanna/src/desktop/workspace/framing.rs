use crate::document::{Page, PaperFormat};

use super::{ScanPanel, Workspace};

fn centered_crop(format: PaperFormat, dimensions: [u32; 2], dpi: Option<[f32; 2]>) -> [f32; 4] {
    if dimensions.contains(&0) {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let fractions = format.frame_fraction(dimensions, dpi);
    let [width, height] = std::array::from_fn(|axis| {
        let pixel = (1.0 / dimensions[axis] as f32).max(f32::EPSILON);
        fractions[axis].clamp(pixel, 1.0)
    });
    let left = (1.0 - width) / 2.0;
    let top = (1.0 - height) / 2.0;
    [left, top, left + width, top + height]
}

impl ScanPanel {
    pub(super) fn frame_overview(&mut self) {
        if !self.manual_crop {
            self.crop = centered_crop(
                self.paper_format,
                self.preview_dimensions,
                self.preview_dpi.map(|value| [value; 2]),
            );
        }
    }

    pub(super) fn frame_page(&self, page: &mut Page, dpi: Option<f32>) {
        if page.dpi().is_none() {
            page.set_dpi(dpi.map(|value| [value; 2]));
        }
        let (paper_format, crop) = self.capture_framing();
        page.set_paper_format(paper_format);
        let crop = crop.unwrap_or_else(|| {
            centered_crop(paper_format, page.uncropped_dimensions(), page.dpi())
        });
        page.set_crop(crop);
    }
}

impl Workspace {
    pub(in crate::desktop) fn show_scanner_preview(&mut self, show: bool) {
        if self.show_scan_preview != show {
            self.show_scan_preview = show;
            self.canvas.reset();
        }
        if !show {
            self.scanner.refresh_at = None;
        }
    }

    pub(in crate::desktop) fn paper_format(&self) -> PaperFormat {
        if !self.show_scan_preview
            && let Some(page) = self.document.page()
        {
            page.paper_format()
        } else {
            self.scanner.paper_format
        }
    }

    pub(in crate::desktop) fn set_paper_format(&mut self, format: PaperFormat) {
        if !self.show_scan_preview
            && let Some(page) = self.document.page_mut()
        {
            let crop = centered_crop(format, page.uncropped_dimensions(), page.dpi());
            page.set_paper_format(format);
            page.set_crop(crop);
            self.thumbnails.remove(page.snapshot_path());
            self.dirty = true;
        } else {
            self.scanner.paper_format = format;
            self.scanner.manual_crop = false;
            self.scanner.frame_overview();
        }
    }

    pub(in crate::desktop) fn set_crop(&mut self, crop: [f32; 4]) {
        if !self.show_scan_preview
            && let Some(page) = self.document.page_mut()
        {
            if page.set_crop(crop) {
                self.thumbnails.remove(page.snapshot_path());
                self.dirty = true;
            }
        } else {
            self.scanner.crop = crop;
            self.scanner.manual_crop = true;
        }
    }
}

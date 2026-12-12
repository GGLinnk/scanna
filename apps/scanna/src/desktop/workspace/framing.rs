use crate::document::PaperFormat;

use super::{ScanPanel, Workspace};

impl ScanPanel {
    pub(super) fn frame_overview(&mut self) {
        if !self.manual_crop {
            self.crop = self.paper_format.centered_crop(
                self.preview_dimensions,
                self.preview_dpi.map(|value| [value; 2]),
            );
        }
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
        if !self.show_scan_preview && self.document.page().is_some() {
            self.checkpoint();
        }
        if !self.show_scan_preview
            && let Some(page) = self.document.page_mut()
        {
            let crop = format.centered_crop(page.uncropped_dimensions(), page.dpi());
            page.set_paper_format(format);
            page.set_crop(crop);
            self.thumbnails.clear();
            self.dirty = true;
        } else {
            self.scanner.paper_format = format;
            self.scanner.use_regions(Vec::new(), 0);
        }
    }

    pub(in crate::desktop) fn set_crop(&mut self, crop: [f32; 4]) {
        if !self.show_scan_preview
            && let Some(region) = self.edits.page_regions.get_mut(self.edits.page_region)
        {
            *region = crop;
            return;
        }
        if !self.show_scan_preview && !self.edits.cropping && self.document.page().is_some() {
            self.checkpoint();
            self.edits.cropping = true;
        }
        if !self.show_scan_preview
            && let Some(page) = self.document.page_mut()
        {
            if page.set_crop(crop) {
                self.thumbnails.clear();
                self.dirty = true;
            }
        } else {
            if let Some(active) = self.scanner.options.regions.get_mut(self.scanner.region) {
                *active = crop;
            }
            self.scanner.crop = crop;
            self.scanner.manual_crop = true;
        }
    }
}

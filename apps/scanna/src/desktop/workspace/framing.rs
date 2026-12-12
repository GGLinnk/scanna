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
            page.set_paper_format(format);
            if self.edits.page_regions.is_empty() {
                let crop = format.centered_crop(page.uncropped_dimensions(), page.dpi());
                page.set_crop(crop);
            }
            self.thumbnails.clear();
            self.dirty = true;
        } else {
            self.scanner.paper_format = format;
            if self.scanner.options.regions.is_empty() {
                self.scanner.use_regions(Vec::new(), 0);
            }
        }
    }

    pub(in crate::desktop) fn can_frame_areas(&self) -> bool {
        if self.worker.is_some() {
            return false;
        }
        if self.show_scan_preview || self.document.page().is_none() {
            self.scanner.cancel.is_none()
                && self.scanner.series_pages().is_none()
                && self.scanner.preview_texture().is_some()
        } else {
            self.preview.is_some()
        }
    }

    pub(in crate::desktop) fn set_areas(
        &mut self,
        scan: bool,
        regions: Vec<[f32; 4]>,
        selected: usize,
    ) {
        if scan {
            self.scanner.use_regions(regions, selected);
        } else {
            if self.edits.page_regions != regions {
                self.checkpoint_areas();
            }
            self.edits.page_region = selected.min(regions.len().saturating_sub(1));
            self.edits.page_regions = regions;
        }
        self.edits.cropping = false;
        self.canvas.reset();
    }

    pub(in crate::desktop) fn frame_book(&mut self) {
        if !self.can_frame_areas() {
            return;
        }
        let scan = self.show_scan_preview || self.document.page().is_none();
        self.set_areas(scan, scanna::Page::BOOK_SPREAD.to_vec(), 0);
        self.status = super::Status::message(if scan {
            "Book spread ready. Each scan uses both areas."
        } else {
            "Book spread ready. Adjust the areas and choose Split."
        });
    }

    pub(in crate::desktop) fn can_split_areas(&self) -> bool {
        self.can_frame_areas()
            && !self.show_scan_preview
            && self.document.page().is_some()
            && !self.edits.page_regions.is_empty()
    }

    pub(in crate::desktop) fn split_areas(&mut self, ctx: &eframe::egui::Context) {
        if !self.can_split_areas() {
            return;
        }
        let (Some(index), Some(page)) = (self.document.selection(), self.document.page()) else {
            return;
        };
        let pages = match page.regions(&self.edits.page_regions) {
            Ok(pages) => pages,
            Err(error) => {
                self.status = super::Status::failure("Check the numbered crop areas.", &error);
                return;
            }
        };
        let count = pages.len();
        self.checkpoint();
        self.document.remove();
        self.document.insert(index, pages);
        self.changed(ctx);
        self.status = super::Status::success(if count == 1 {
            "Crop applied.".into()
        } else {
            format!("Page split into {count} pages.")
        });
    }

    pub(in crate::desktop) fn set_crop(&mut self, crop: [f32; 4]) {
        if !self.show_scan_preview && self.edits.page_region < self.edits.page_regions.len() {
            if !self.edits.cropping {
                self.checkpoint_areas();
                self.edits.cropping = true;
            }
            self.edits.page_regions[self.edits.page_region] = crop;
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

use crate::document::PaperFormat;
use scanna::{AreaIndex, Page, PageNumber};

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
            if page.areas().0.is_empty() {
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
            self.scanner.transfer.is_none()
                && self.scanner.series_pages().is_none()
                && self.scanner.preview_texture().is_some()
        } else {
            self.preview.is_some()
        }
    }

    pub(in crate::desktop) fn page_areas(&self) -> (&[[f32; 4]], usize) {
        let (areas, active) = self.document.page().map(Page::areas).unwrap_or_default();
        (areas, active.0)
    }

    fn edit_areas(&mut self, regions: &[[f32; 4]], active: usize, drag: bool) {
        let changed = self.page_areas().0 != regions;
        let checkpoint = (changed && !(drag && self.edits.cropping)).then(|| self.document.clone());
        let Some(page) = self.document.page_mut() else {
            return;
        };
        if let Err(error) = page.set_areas(regions, AreaIndex(active)) {
            self.status = super::Status::failure("Check the numbered crop areas.", &error);
            return;
        }
        if let Some(original) = checkpoint {
            self.remember(original);
        }
        if changed {
            self.dirty = true;
            if let Some(series) = &mut self.scanner.series {
                series.recount(self.document.pages());
            }
        }
        self.edits.cropping = drag;
    }

    pub(in crate::desktop) fn activate_area(&mut self, index: usize) {
        if let Some(page) = self.document.page_mut() {
            page.select_area(AreaIndex(index));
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
            self.edit_areas(&regions, selected, false);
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
            "Export includes both areas. Split to edit each page separately."
        });
    }

    pub(in crate::desktop) fn can_split_areas(&self) -> bool {
        self.can_frame_areas() && !self.show_scan_preview && !self.page_areas().0.is_empty()
    }

    pub(in crate::desktop) fn split_areas(&mut self, ctx: &eframe::egui::Context) {
        if !self.can_split_areas() {
            return;
        }
        let (Some(number), Some(page)) = (
            self.document.selection().and_then(PageNumber::from_index),
            self.document.page(),
        ) else {
            return;
        };
        let pages = page.output_views().to_vec();
        let count = pages.len();
        self.checkpoint();
        self.document.replace_pages(number, pages);
        self.changed(ctx);
        self.status = super::Status::success(if count == 1 {
            "Crop applied.".into()
        } else {
            format!("Page split into {count} pages.")
        });
    }

    pub(in crate::desktop) fn set_crop(&mut self, crop: [f32; 4]) {
        let (regions, selected) = self.page_areas();
        if !self.show_scan_preview && !regions.is_empty() {
            let mut bounds = regions.to_vec();
            bounds[selected] = crop;
            self.edit_areas(&bounds, selected, true);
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

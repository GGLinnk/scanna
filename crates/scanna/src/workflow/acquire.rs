//! Overlap local OCR with transfer without making a driver wait for the reader.

use super::ScanProfile;
use crate::{
    Acquisition, DuplexBack, ExportFormat, OcrProvider, Page, ScanPreview, ScannerError, scanner,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
};

impl ScanProfile {
    /// Transfers one batch while a bounded worker reads eligible feeder pages.
    ///
    /// The result contains the original physical captures.
    /// Call [Self::process] to apply the profile before export.
    /// The transfer thread skips speculative work whenever the reader is busy.
    /// A later export reads any missing text and reports recognition errors.
    ///
    /// # Errors
    ///
    /// A missing request or an unavailable device prevents acquisition.
    /// Inspect [Acquisition::issue] and [Acquisition::batch] for partial results.
    pub fn acquire(
        &self,
        cancel: Arc<AtomicBool>,
        preview: ScanPreview,
    ) -> Result<Acquisition, ScannerError> {
        self.acquire_with_back_side(DuplexBack::default(), cancel, preview)
    }

    /// Streams the same physical pages as [Self::acquire_with_back_side] to the caller.
    ///
    /// The caller owns each page after any back-side correction and before profile framing.
    /// Recognition can hold a bounded number of snapshots while it finishes.
    /// The returned status contains no page collection.
    ///
    /// # Errors
    ///
    /// Request, callback and device failures follow [scanner::acquire_with_pages].
    pub fn acquire_with_pages(
        &self,
        back: DuplexBack,
        cancel: Arc<AtomicBool>,
        preview: ScanPreview,
        on_page: impl FnMut(usize, Page),
    ) -> Result<crate::StreamedAcquisition, ScannerError> {
        let profile = self.clone();
        scanner::transfer_pages(cancel, preview, on_page, move |stop, events| {
            profile.acquire_with_back_side(back, stop, events)
        })
    }

    /// Transfers a batch and applies a fixed back-side orientation on a duplex feeder.
    ///
    /// The returned snapshots and [ScanPreview::on_page] share the same orientation.
    /// Live bands show what the driver receives before a physical side completes.
    /// Apply [Self::process] once to the returned pages for framing and cleanup.
    /// Each acquisition begins with a front, including repeated feeder jobs.
    ///
    /// # Errors
    ///
    /// Returns [ScannerError::SourceMissing] for a missing request or a correction
    /// requested on a preview, flatbed or simplex source.
    /// Transfer failures follow [Self::acquire].
    pub fn acquire_with_back_side(
        &self,
        back: DuplexBack,
        cancel: Arc<AtomicBool>,
        mut preview: ScanPreview,
    ) -> Result<Acquisition, ScannerError> {
        let request = self.request.clone().ok_or(ScannerError::SourceMissing)?;
        if back != DuplexBack::AsScanned && (request.preview || request.feeder_duplex != Some(true))
        {
            return Err(ScannerError::SourceMissing);
        }
        preview.duplex_back = Some(back);
        if request.preview || request.feeder_duplex.is_none() || !self.read_during_transfer() {
            return scanner::acquire(request, cancel, preview);
        }

        // A single queued snapshot bounds memory and avoids an OCR backlog on large stacks.
        let (sender, pages) = mpsc::sync_channel(1);
        std::thread::scope(|scope| {
            let stop = cancel.clone();
            let reader = std::thread::Builder::new()
                .name("scanna-feeder-ocr".into())
                .spawn_scoped(scope, move || self.read_incoming(pages, &stop));
            let Ok(reader) = reader else {
                return scanner::acquire(request, cancel, preview);
            };
            // A driver retaining the callback after the transfer cannot keep the reader alive.
            let queue = Arc::new(sender);
            let producer = Arc::downgrade(&queue);
            let preview = preview.observe(move |page| {
                if let Some(sender) = producer.upgrade() {
                    let _ = sender.try_send(page.clone());
                }
            });
            let result = scanner::acquire(request, cancel, preview);
            drop(queue);
            // A failed speculative read must never discard completed captures.
            let _ = reader.join();
            result
        })
    }

    fn read_during_transfer(&self) -> bool {
        let needs_text =
            |format| matches!(format, ExportFormat::Text | ExportFormat::SearchablePdf);
        self.cleanup.preserves_pixels()
            && self.export.recognition.provider != OcrProvider::Tesseract
            && (self.cleanup.auto_orient
                || needs_text(self.format)
                || self.batch.copies.iter().copied().any(needs_text))
    }

    fn read_incoming(&self, pages: Receiver<Page>, cancel: &AtomicBool) {
        let engine = std::cell::OnceCell::new();
        for page in pages {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(reader) = engine.get_or_init(|| self.export.recognition.engine()) else {
                return;
            };
            let Ok(views) = self.frame(page) else {
                continue;
            };
            for view in views {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                if let Ok(Some(page)) = self.cleanup.apply_pixels(&view) {
                    let _ = reader.read(&page);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cleanup, Scanner};

    #[test]
    fn prefetch_requires_reusable_text_and_unchanged_pixels() {
        let mut profile = ScanProfile::default();
        assert!(!profile.read_during_transfer());
        profile.batch.copies.push(ExportFormat::Text);
        assert!(profile.read_during_transfer());
        profile.cleanup.deskew = true;
        assert!(!profile.read_during_transfer());
        profile.cleanup = Cleanup {
            skip_blank: true,
            ..Cleanup::default()
        };
        assert!(profile.read_during_transfer());
        profile.export.recognition.provider = OcrProvider::Tesseract;
        assert!(!profile.read_during_transfer());
    }

    #[test]
    fn a_completed_feeder_page_reuses_text_without_replacing_preview_callbacks() {
        let device = Scanner::sample();
        let source = scanner::sources(&device).unwrap().remove(1);
        let mut request = source.request(&device, source.defaults(), false).unwrap();
        request.page_limit = Some(1);
        let profile = ScanProfile {
            request: Some(request),
            format: ExportFormat::SearchablePdf,
            regions: vec![[0., 0., 1., 0.8]],
            ..ScanProfile::default()
        };
        let (send, receive) = mpsc::channel();
        let preview = ScanPreview::new(|_| {}).on_page(move |p| send.send(p.clone()).unwrap());
        let result = profile.acquire(Arc::default(), preview).unwrap();
        let physical = receive.try_recv().unwrap();
        assert!(physical.same_view(&result.batch.pages[0]));
        let settings = &profile.export.recognition;
        assert!(physical.cached_text(settings).is_none());
        let pages = profile.process(result.batch.pages).unwrap();
        assert!(
            pages[0]
                .cached_text(settings)
                .unwrap()
                .text()
                .contains("Scanna")
        );
        let mut redacted = pages[0].clone();
        assert!(redacted.set_crop([0.75, 0.1, 0.98, 0.66]));
        assert!(redacted.cached_text(settings).is_none());
        assert!(
            !settings
                .engine()
                .unwrap()
                .read(&redacted)
                .unwrap()
                .text()
                .contains("Scanna")
        );
    }
}

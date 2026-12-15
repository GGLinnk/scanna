mod defaults;
pub(super) use defaults::VISIBLE_SIDES;
mod operation;
mod outcome;
mod review;
pub(super) mod snapshot;
#[cfg(test)]
mod tests;

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, TryRecvError},
};

use crate::scanner::{Acquisition, ScanFrame, ScanPreview};
use eframe::egui;

pub(super) use operation::Operation;
pub(super) use outcome::{AdjustmentResult, Outcome};

pub(super) struct Worker {
    label: &'static str,
    result: Option<Receiver<Outcome>>,
    incoming: Receiver<scanna::Page>,
    pub(super) recent: std::collections::BTreeMap<usize, egui::TextureHandle>,
    pub(super) review: scanna::ScanReview,
    pub(super) side_texture: Option<egui::TextureHandle>,
    pub(super) side_canvas: super::layout::CanvasView,
    scan_preview: Arc<Mutex<Option<ScanFrame>>>,
}

impl Worker {
    fn channel(label: &'static str) -> (Self, mpsc::Sender<Outcome>, mpsc::Sender<scanna::Page>) {
        let (sender, result) = mpsc::channel();
        let (pages, incoming) = mpsc::channel();
        let worker = Self {
            label,
            result: Some(result),
            scan_preview: Arc::default(),
            incoming,
            recent: Default::default(),
            review: Default::default(),
            side_texture: None,
            side_canvas: Default::default(),
        };
        (worker, sender, pages)
    }

    pub(super) fn start(operation: Operation, ctx: &egui::Context) -> std::io::Result<Self> {
        let (worker, sender, _) = Self::channel(operation.label());
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("scanna-document".into())
            .spawn(move || {
                let _ = sender.send(operation.run());
                ctx.request_repaint();
            })?;
        Ok(worker)
    }

    pub(super) fn scan(
        profile: scanna::ScanProfile,
        back: scanna::DuplexBack,
        copies: Option<&scanna::PageCopies>,
        ctx: &egui::Context,
    ) -> Result<(Self, scanna::ScanHandle), scanna::ScannerError> {
        let preview = profile
            .request
            .as_ref()
            .is_some_and(|request| request.preview);
        let label = if preview {
            "Scanning preview"
        } else {
            "Scanning"
        };
        let (worker, sender, pages) = Self::channel(label);
        let mailbox = Arc::clone(&worker.scan_preview);
        let redraw = ctx.clone();
        let mut events = ScanPreview::new(move |image| {
            *mailbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(image);
            redraw.request_repaint_of(egui::ViewportId::ROOT);
        });
        // Only confirmed captures can be recovered if the desktop loses its result channel.
        if !preview {
            let refresh = ctx.clone();
            events = events.on_page(move |page| {
                if pages.send(page.clone()).is_ok() {
                    refresh.request_repaint_of(egui::ViewportId::ROOT);
                }
            });
        }
        let writer = if let Some(copies) = copies.filter(|_| !preview) {
            let (observed, writer) = copies
                .attach(&profile, events)
                .map_err(scanna::ScannerError::Start)?;
            events = observed;
            Some(writer)
        } else {
            None
        };
        let ctx = ctx.clone();
        let transfer = scanna::ScanHandle::start_profile_with_back_side(
            profile,
            back,
            events,
            move |result| {
                let copies = writer.map(scanna::PageCopyTask::finish);
                let _ = sender.send(Outcome::Scanned {
                    preview,
                    result,
                    copies,
                });
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            },
        )?;
        Ok((worker, transfer))
    }

    pub(super) fn received(&self) -> usize {
        self.review.sides().len()
    }

    /// Takes the newest scan frame, discarding frames superseded before the UI could draw them.
    pub(super) fn take_scan_preview(&self) -> Option<ScanFrame> {
        self.scan_preview
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    pub(super) fn label(&self) -> &'static str {
        self.label
    }

    pub(super) fn poll(&mut self) -> Option<Outcome> {
        let outcome = match self.result.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                // A page may arrive between the last thumbnail refresh and disconnection.
                self.review.extend(self.incoming.try_iter());
                if self.review.sides().is_empty() {
                    Outcome::Interrupted
                } else {
                    Outcome::Scanned {
                        preview: false,
                        copies: None,
                        result: Acquisition::interrupted(
                            std::mem::take(&mut self.review).into_sides(),
                            false,
                        ),
                    }
                }
            }
        };
        self.result = None;
        self.review = Default::default();
        self.side_texture = None;
        self.recent.clear();
        Some(outcome)
    }
}

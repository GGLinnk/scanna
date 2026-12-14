mod defaults;
mod operation;
mod outcome;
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
    pub(super) recent: std::collections::VecDeque<egui::TextureHandle>,
    completed: Vec<scanna::Page>,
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
            completed: Vec::new(),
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
        let label = if copies.is_some() && !preview {
            "Scanning with page copies"
        } else {
            label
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
        self.completed.len()
    }

    /// Retains completed snapshots while bounding the number of GPU textures.
    pub(super) fn receive_pages(&mut self, ctx: &egui::Context) {
        const LIMIT: usize = 4;
        for page in self.incoming.try_iter() {
            if self.recent.len() >= LIMIT {
                self.recent.pop_front();
            }
            self.recent.push_back(super::theme::texture(
                ctx,
                "incoming-page",
                &page.thumbnail(),
            ));
            self.completed.push(page);
        }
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
                self.completed.extend(self.incoming.try_iter());
                if self.completed.is_empty() {
                    Outcome::Interrupted
                } else {
                    Outcome::Scanned {
                        preview: false,
                        copies: None,
                        result: Acquisition::interrupted(
                            std::mem::take(&mut self.completed),
                            false,
                        ),
                    }
                }
            }
        };
        self.result = None;
        self.completed.clear();
        Some(outcome)
    }
}

mod operation;
mod outcome;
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
    pub(super) fn start(operation: Operation, ctx: &egui::Context) -> std::io::Result<Self> {
        let label = operation.label();
        let (sender, result) = mpsc::channel();
        let scan_preview = Arc::<Mutex<Option<ScanFrame>>>::default();
        let mailbox = scan_preview.clone();
        let (pages, incoming) = mpsc::channel();
        let refresh = ctx.clone();
        let redraw = ctx.clone();
        let preview = ScanPreview::new(move |image| {
            *mailbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(image);
            redraw.request_repaint();
        });
        // A bed preview must never enter the document, even on a lost result channel.
        let preview = if matches!(&operation, Operation::Scan { profile, .. }
            if profile.request.as_ref().is_some_and(|request| !request.preview))
        {
            preview.on_page(move |page| {
                if pages.send(page.clone()).is_ok() {
                    refresh.request_repaint_of(egui::ViewportId::ROOT);
                }
            })
        } else {
            preview
        };
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("scanna-document".into())
            .spawn(move || {
                let _ = sender.send(operation.run(preview));
                ctx.request_repaint();
            })?;
        Ok(Self {
            label,
            result: Some(result),
            scan_preview,
            incoming,
            recent: Default::default(),
            completed: Vec::new(),
        })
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

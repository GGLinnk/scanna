mod operation;
mod outcome;

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, TryRecvError},
};

use crate::scanner::{ScanFrame, ScanPreview};
use eframe::egui;

pub(super) use operation::Operation;
pub(super) use outcome::{AdjustmentResult, Outcome};

pub(super) struct Worker {
    label: &'static str,
    result: Receiver<Outcome>,
    incoming: Receiver<scanna::Page>,
    pub(super) recent: std::collections::VecDeque<egui::TextureHandle>,
    pub(super) received: usize,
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
        })
        .on_page(move |page| {
            if pages.send(page.clone()).is_ok() {
                refresh.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("scanna-document".into())
            .spawn(move || {
                let _ = sender.send(operation.run(preview));
                ctx.request_repaint();
            })?;
        Ok(Self {
            label,
            result,
            scan_preview,
            incoming,
            recent: Default::default(),
            received: 0,
        })
    }

    /// Keeps the most recent thumbnails while a feeder transfer is in progress.
    pub(super) fn receive_pages(&mut self, ctx: &egui::Context) {
        const LIMIT: usize = 4;
        for page in self.incoming.try_iter() {
            self.received += 1;
            if self.recent.len() >= LIMIT {
                self.recent.pop_front();
            }
            self.recent.push_back(super::theme::texture(
                ctx,
                "incoming-page",
                &page.thumbnail(),
            ));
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

    pub(super) fn poll(&self) -> Option<Outcome> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Outcome::Interrupted),
        }
    }
}

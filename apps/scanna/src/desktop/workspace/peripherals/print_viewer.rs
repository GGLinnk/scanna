//! Keep one print image in memory and decode at most one snapshot at a time.

mod defaults;

use crate::desktop::theme;
use eframe::egui;
use scanna::{DocumentError, Page, PageSelection};
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Decoded = Result<image::RgbaImage, DocumentError>;
type Preview = Result<egui::TextureHandle, String>;

#[derive(Default)]
pub(in crate::desktop) struct PrintViewer {
    pub(in crate::desktop) index: usize,
    pub(in crate::desktop) preview_only: bool,
    pub(in crate::desktop) offset: f32,
    selection: Option<PageSelection>,
    loading: Option<(Page, Receiver<Decoded>)>,
    shown: Option<(Page, Preview)>,
}

impl PrintViewer {
    pub(in crate::desktop) fn select(&mut self, selection: Option<PageSelection>, count: usize) {
        if selection != self.selection {
            self.selection = selection;
            self.index = 0;
            self.offset = 0.;
            self.shown = None;
        }
        self.index = self.index.min(count.saturating_sub(1));
    }

    pub(in crate::desktop) fn ready(&self, page: &Page) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|(loaded, image)| loaded.same_view(page) && image.is_ok())
    }

    pub(in crate::desktop) fn image(
        &mut self,
        page: &Page,
        ctx: &egui::Context,
    ) -> Option<&Preview> {
        if self
            .shown
            .as_ref()
            .is_some_and(|(loaded, _)| !loaded.same_view(page))
        {
            self.shown = None;
        }
        if let Some((loaded, reader)) = &self.loading {
            let result = match reader.try_recv() {
                Ok(result) => result.map_err(|error| error.to_string()),
                Err(TryRecvError::Disconnected) => Err("The print preview worker stopped.".into()),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(defaults::POLL);
                    return None;
                }
            };
            // A new selection can have the same count, name and dimensions as the last one.
            if loaded.same_view(page) {
                let image = result.map(|pixels| theme::texture(ctx, "print-view", &pixels));
                self.shown = Some((loaded.clone(), image));
            }
            self.loading = None;
        }
        if self.shown.is_none() {
            let snapshot = page.clone();
            let (send, receive) = mpsc::sync_channel(1);
            let repaint = ctx.clone();
            let window = ctx.viewport_id();
            let start = std::thread::Builder::new()
                .name("scanna-print-preview".into())
                .spawn(move || {
                    let result = snapshot.output_preview(defaults::PREVIEW_EDGE);
                    if send.send(result).is_ok() {
                        repaint.request_repaint_of(window);
                    }
                });
            match start {
                Ok(_) => {
                    self.loading = Some((page.clone(), receive));
                    ctx.request_repaint_after(defaults::POLL);
                }
                Err(error) => self.shown = Some((page.clone(), Err(error.to_string()))),
            }
        }
        self.shown.as_ref().map(|(_, image)| image)
    }
}

#[cfg(test)]
mod tests;

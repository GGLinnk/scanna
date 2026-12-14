//! Keep one print image in memory and decode at most one snapshot at a time.

mod defaults;

use crate::desktop::{theme, worker::snapshot};
use eframe::egui;
use scanna::{Page, PageSelection};

type Preview = Result<egui::TextureHandle, String>;

#[derive(Default)]
pub(in crate::desktop) struct PrintViewer {
    pub(in crate::desktop) index: usize,
    pub(in crate::desktop) preview_only: bool,
    pub(in crate::desktop) offset: f32,
    selection: Option<PageSelection>,
    loading: snapshot::Pending<image::RgbaImage>,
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
        if self.shown.is_none() {
            let result = snapshot::read(&mut self.loading, page, ctx, "print preview", |source| {
                source.output_preview(defaults::PREVIEW_EDGE)
            })?;
            let image = result.map(|pixels| theme::texture(ctx, "print-view", &pixels));
            self.shown = Some((page.clone(), image));
        }
        self.shown.as_ref().map(|(_, image)| image)
    }
}

#[cfg(test)]
mod tests;

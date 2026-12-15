//! Keep the transfer's original snapshots independent of the four visible textures.

use super::{Worker, defaults::VISIBLE_SIDES};
use crate::desktop::theme;
use eframe::egui;
use scanna::PageNumber;

impl Worker {
    pub(in crate::desktop) fn receive_pages(&mut self, ctx: &egui::Context) {
        let count = self.received();
        self.review.extend(self.incoming.try_iter());
        if self.received() != count {
            self.update_strip(ctx);
        }
    }

    pub(in crate::desktop) fn inspect(&mut self, side: Option<PageNumber>, ctx: &egui::Context) {
        if self.review.selection() == side || !self.review.select(side) {
            return;
        }
        self.side_canvas.reset();
        self.side_texture = side.map(|number| {
            let page = &self.review.sides()[number.index()];
            ctx.load_texture(
                "inspected-side",
                theme::display_image(&page.display_preview()),
                egui::TextureOptions::LINEAR,
            )
        });
        self.update_strip(ctx);
        ctx.request_repaint();
    }

    fn update_strip(&mut self, ctx: &egui::Context) {
        // Keep the selected tile still on arrival. Only scrolling past an edge moves this window.
        let Some(position) = self.review.position().map(PageNumber::index) else {
            return;
        };
        let start = if self.review.selection().is_none() {
            self.received().saturating_sub(VISIBLE_SIDES)
        } else {
            let previous = self.recent.first_key_value().map_or(0, |(&index, _)| index);
            previous.clamp((position + 1).saturating_sub(VISIBLE_SIDES), position)
        };
        let visible = start..(start + VISIBLE_SIDES).min(self.received());
        self.recent.retain(|number, _| visible.contains(number));
        for index in visible {
            self.recent.entry(index).or_insert_with(|| {
                theme::texture(
                    ctx,
                    "incoming-page",
                    &self.review.sides()[index].thumbnail(),
                )
            });
        }
    }
}

//! eframe supplies the root adapter. Each immediate tool needs its own AT-SPI tree.

mod callbacks;
#[cfg(test)]
mod tests;

use super::Windows;
use callbacks::Callbacks;
use eframe::egui::{self, ViewportId, accesskit, mutex::Mutex};
use std::sync::{Arc, Weak};

pub(in crate::desktop) fn connect(ctx: &egui::Context) -> Arc<egui::Context> {
    let context = Arc::new(ctx.clone());
    ctx.plugin::<Windows>().lock().children = Children {
        context: Arc::downgrade(&context),
        ..Children::default()
    };
    context
}

struct Window {
    adapter: accesskit_unix::Adapter,
    events: Arc<Mutex<Vec<egui::Event>>>,
}

impl Window {
    fn new(context: Weak<egui::Context>) -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        let callbacks = Callbacks {
            context,
            events: Arc::downgrade(&events),
        };
        Self {
            adapter: accesskit_unix::Adapter::new(callbacks.clone(), callbacks.clone(), callbacks),
            events,
        }
    }
}

#[derive(Default)]
pub(super) struct Children {
    pub(super) finished: ViewportId,
    context: Weak<egui::Context>,
    windows: egui::ViewportIdMap<Window>,
}

impl Children {
    pub(super) fn receive(&self, input: &mut egui::RawInput) {
        if let Some(window) = self.windows.get(&input.viewport_id) {
            input.events.append(&mut window.events.lock());
        }
    }

    pub(super) fn publish(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let id = self.finished;
        if id == ViewportId::ROOT {
            // Only the outer pass has seen every sibling, including windows opened late in the frame.
            self.windows.retain(|id, _| {
                output.platform_output.accesskit_update.is_some()
                    && output.viewport_output.contains_key(id)
            });
            return;
        }

        let Some(tree) = output.platform_output.accesskit_update.take() else {
            return;
        };
        let window = self
            .windows
            .entry(id)
            .or_insert_with(|| Window::new(self.context.clone()));
        let (focus, bounds) = ctx.input_for(id, |input| {
            let viewport = input.viewport();
            let scale = input.pixels_per_point();
            let bounds = viewport
                .outer_rect
                .zip(viewport.inner_rect)
                .map(|(outer, inner)| (physical(outer, scale), physical(inner, scale)));
            (input.focused, bounds)
        });
        if let Some((outer, inner)) = bounds {
            window.adapter.set_root_window_bounds(outer, inner);
        }
        window.adapter.update_window_focus_state(focus);
        window.adapter.update_if_active(|| tree);
    }
}

fn physical(rect: egui::Rect, scale: f32) -> accesskit::Rect {
    accesskit::Rect::new(
        (rect.left() * scale).into(),
        (rect.top() * scale).into(),
        (rect.right() * scale).into(),
        (rect.bottom() * scale).into(),
    )
}

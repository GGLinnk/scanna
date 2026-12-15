//! Follow the focused page and its active crop in a nonblocking histogram window.

mod channel;
mod chart;
mod controls;
mod defaults;
#[cfg(test)]
mod tests;

use super::{auxiliary, focus};
use crate::desktop::{Workspace, theme, worker::snapshot};
use controls::Controls;
use defaults::{SIZE, TITLE};
use eframe::egui::{self, Align, Layout};
use scanna::{ImageHistogram, Page};

#[derive(Default)]
pub(in crate::desktop) struct HistogramWindow {
    visible: bool,
    controls: Controls,
    loading: snapshot::Pending<ImageHistogram>,
    shown: Option<(Page, Result<ImageHistogram, String>)>,
}

impl Workspace {
    pub(super) fn open_histogram(&mut self, ctx: &egui::Context) {
        if self.histogram.visible {
            focus(ctx, TITLE);
        }
        self.histogram.visible = true;
    }

    /// Returns the measured pixels only while the histogram matches the focused crop.
    pub fn image_histogram(&self) -> Option<&ImageHistogram> {
        let page = self.document.page()?.active_view();
        let (shown, result) = self.histogram.shown.as_ref()?;
        if self.histogram.visible && shown.same_view(page) {
            result.as_ref().ok()
        } else {
            None
        }
    }
}

impl HistogramWindow {
    fn clear(&mut self) {
        self.shown = None;
        snapshot::discard_finished(&mut self.loading);
    }

    fn content(&mut self, ui: &mut egui::Ui, index: usize, source: &Page, dragging: bool) {
        let page = source.active_view();
        if self
            .shown
            .as_ref()
            .is_some_and(|(loaded, _)| !loaded.same_view(page))
        {
            self.shown = None;
        }
        if !dragging
            && self.shown.is_none()
            && let Some(result) = snapshot::read(
                &mut self.loading,
                page,
                ui.ctx(),
                "histogram",
                Page::histogram,
            )
        {
            self.controls.level = None;
            self.shown = Some((page.clone(), result));
        }
        theme::action_row(ui, |ui| {
            ui.heading(format!("Page {}", index + 1));
            let (areas, active) = source.areas();
            if !areas.is_empty() {
                ui.add_space(theme::ITEM_SPACE);
                ui.label(theme::muted(format!(
                    "Area {} of {}",
                    active.0 + 1,
                    areas.len()
                )));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let [width, height] = page.dimensions();
                if let Some((_, Ok(image))) = &self.shown {
                    ui.label(theme::muted(format!("{}-bit", image.depth)));
                    ui.add_space(theme::ITEM_SPACE);
                }
                ui.label(theme::muted(format!("{width} × {height} px")));
            });
        });
        if dragging {
            ui.label("Release the crop to update the histogram.");
            return;
        }
        match &self.shown {
            Some((_, Ok(image))) => self.controls.draw(ui, image),
            Some((_, Err(message))) => {
                theme::feedback(ui, "", Some(&format!("Cannot read this crop. {message}")));
                if ui
                    .add(theme::quiet(theme::cue(ui, "Retry", egui::Key::R)))
                    .clicked()
                    || super::alt_shortcut(ui, egui::Key::R)
                {
                    self.shown = None;
                    ui.ctx().request_repaint();
                }
            }
            None => {
                ui.label("Measuring pixels…");
            }
        }
    }
}

pub(super) fn draw(workspace: &mut Workspace, parent: &egui::Ui) {
    let viewer = &mut workspace.histogram;
    if !viewer.visible {
        viewer.clear();
        return;
    }
    let close = auxiliary(parent, TITLE, SIZE, |ui| {
        if let Some((index, page)) = workspace
            .document
            .selection()
            .zip(workspace.document.page())
        {
            viewer.content(ui, index, page, workspace.canvas.dragging_crop());
        } else {
            viewer.clear();
            ui.heading("No page selected");
            ui.label("Scan or import a page to see its histogram.");
        }
    });
    if close {
        viewer.visible = false;
        viewer.clear();
    }
}

mod analysis;
pub(in crate::desktop) use analysis::{Analysis, Models};
mod auxiliary;
mod protection;
pub(in crate::desktop) use protection::Protection;
mod files;
use auxiliary::auxiliary;
pub(in crate::desktop) use auxiliary::focus;
pub(in crate::desktop) use files::{FileMode, FilePicker};
mod chrome;
mod menu;
mod pages;
pub(in crate::desktop) use menu::{MenuState, handle_menu};
mod peripherals;
pub(in crate::desktop) use peripherals::PRINT_WINDOW;
mod preview;
#[cfg(test)]
mod tests;
mod tools;

use eframe::egui;

use super::{Workspace, theme};

pub(super) use preview::CanvasView;

const SCANNER_WIDTH: f32 = 268.0;
const COMPACT_SCANNER_WIDTH: f32 = 252.0;
const MAX_SCANNER_WIDTH: f32 = 380.0;
const MIN_PREVIEW_WIDTH: f32 = 600.0;
const COMPACT_WINDOW_WIDTH: f32 = 1000.0;
const TITLE_HEIGHT: f32 = 38.;
const HEADER_MARGIN: i8 = 7;
const STRIP_MARGIN: i8 = 8;
const STATUS_MARGIN: i8 = 4;
const MIN_TOOL_WIDTH: f32 = 500.;
const MIN_TOOL_HEIGHT: f32 = 370.;

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let active = workspace.worker.is_none();
    egui::Panel::top("title-bar")
        .show_separator_line(false)
        .exact_size(TITLE_HEIGHT)
        .frame(egui::Frame::new().fill(theme::palette(ui.ctx()).title))
        .show(ui, |ui| {
            ui.set_height(TITLE_HEIGHT);
            menu::draw(workspace, ui);
        });
    egui::Panel::top("toolbar")
        .frame(theme::bar(ui.ctx(), HEADER_MARGIN))
        .show(ui, |ui| chrome::toolbar(workspace, ui, active));
    egui::Panel::bottom("status")
        .show_separator_line(false)
        .frame(theme::bar(ui.ctx(), STATUS_MARGIN).fill(theme::palette(ui.ctx()).title))
        .show(ui, |ui| chrome::status(workspace, ui));
    let scanner_width = if ui.available_width() < COMPACT_WINDOW_WIDTH {
        COMPACT_SCANNER_WIDTH
    } else {
        SCANNER_WIDTH
    };
    let max_width =
        (ui.available_width() - MIN_PREVIEW_WIDTH).clamp(COMPACT_SCANNER_WIDTH, MAX_SCANNER_WIDTH);
    egui::Panel::left("scan-controls")
        .default_size(scanner_width)
        .size_range(COMPACT_SCANNER_WIDTH..=max_width)
        .frame(theme::panel(ui.ctx()))
        .show(ui, |ui| peripherals::scan::draw(workspace, ui));
    egui::Panel::bottom("document-pages")
        .show_separator_line(false)
        .frame(theme::bar(ui.ctx(), STRIP_MARGIN))
        .show(ui, |ui| pages::draw(workspace, ui, active));
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::palette(ui.ctx()).background)
                .inner_margin(theme::PADDING),
        )
        .show(ui, |ui| preview::draw(workspace, ui, active));
    chrome::dialogs(workspace, ui);
    tools::dialogs(workspace, ui);
    protection::draw(workspace, ui);
    analysis::draw(workspace, ui);
    peripherals::draw(workspace, ui);
    workspace.poll_files(ui);
}

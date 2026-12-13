//! Choose the direction of the marked pages without moving a crop or changing the scan bed.

use crate::desktop::{Workspace, theme, workspace::SelectionOrientation};
use eframe::egui;
use scanna::PageOrientation::{Landscape, Portrait};

pub(super) fn show(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    ui.add_space(f32::from(theme::PADDING));
    let current = match workspace.selected_orientation() {
        SelectionOrientation::Uniform(direction) => Some(direction),
        SelectionOrientation::Mixed => None,
        SelectionOrientation::Square => {
            ui.label(theme::muted("Square"))
                .on_hover_text("Use Rotate left or Rotate right to turn square pages.");
            return;
        }
    };
    let mut choice = current;
    ui.add_enabled_ui(active, |ui| {
        ui.spacing_mut().item_spacing.x = f32::from(theme::PADDING);
        ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
        let targets = [Portrait, Landscape];
        let controls = targets.map(|target| {
            ui.radio_value(&mut choice, Some(target), target.label())
                .on_hover_text("Turn only pages of the opposite orientation. The active area decides how to turn a page with several areas.")
                .on_disabled_hover_text("Wait for the current operation to finish.")
        });
        if let Some(index) = super::super::radio_navigation(ui, &controls) {
            choice = Some(targets[index]);
        }
        if current.is_none() {
            ui.label(theme::muted("Mixed"));
        }
    });
    if let Some(target) = choice
        && Some(target) != current
    {
        workspace.orient_pages(target, ui.ctx());
    }
}

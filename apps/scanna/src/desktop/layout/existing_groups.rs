//! Choose a name without applying the pending page or series edit.

use super::{EXISTING_GROUP_ROWS, alt_shortcut};
use crate::desktop::{theme, workspace::Status};
use eframe::egui::{self, Key, Popup, ScrollArea};
use scanna::Document;

pub(super) fn pick<'a>(
    ui: &mut egui::Ui,
    document: &'a Document,
    current: Option<&str>,
    field: &egui::Response,
) -> Option<&'a str> {
    if !document.pages().iter().any(|page| page.group().is_some()) {
        return None;
    }
    let frame = egui::Frame::popup(ui.style());
    let width = ui.available_width() - frame.total_margin().sum().x;
    let label = "Existing groups";
    let key = "Alt+G";
    let button = ui.add(
        theme::quiet(label)
            .shortcut_text(key)
            .min_size(egui::vec2(0., theme::CONTROL_HEIGHT)),
    );
    let id = Popup::default_response_id(&button);
    let shortcut = alt_shortcut(ui, Key::G);
    if shortcut {
        Popup::open_id(ui.ctx(), id);
    }
    let opening = shortcut || button.clicked();
    let mut choice = None;
    Popup::menu(&button)
        .gap(theme::ACTION_PADDING)
        .frame(frame)
        .accessible_name("Document groups")
        .show(|ui| {
            theme::menu_list(ui);
            ui.set_width(width);
            let groups = document.group_counts();
            let initial = groups
                .iter()
                .position(|(name, _)| Some(*name) == current)
                .unwrap_or_default();
            let gap = theme::ACTION_PADDING / 2.;
            ui.spacing_mut().item_spacing.y = gap;
            ScrollArea::vertical()
                .max_height(EXISTING_GROUP_ROWS * (theme::CONTROL_HEIGHT + gap) - gap)
                .show(ui, |ui| {
                    for (index, (name, count)) in groups.into_iter().enumerate() {
                        let quantity = Status::quantity(count, "page");
                        let row = ui
                            .push_id(name, |ui| {
                                let entry = egui::Button::selectable(Some(name) == current, name)
                                    .shortcut_text(quantity.as_str())
                                    .truncate();
                                ui.add_sized([ui.available_width(), theme::CONTROL_HEIGHT], entry)
                                    .on_hover_text(name)
                            })
                            .inner;
                        ui.ctx().accesskit_node_builder(row.id, |node| {
                            node.set_label(name);
                            node.set_description(quantity);
                        });
                        if opening && index == initial {
                            row.request_focus();
                        }
                        if row.gained_focus() {
                            row.scroll_to_me(Some(egui::Align::Center));
                        }
                        if row.clicked() {
                            choice = Some(name);
                            ui.close();
                        }
                    }
                });
        });
    let expanded = Popup::is_id_open(ui.ctx(), id);
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(label);
        node.set_keyboard_shortcut(key);
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(expanded);
    });
    if choice.is_some() && field.enabled() {
        field.request_focus();
    }
    choice
}

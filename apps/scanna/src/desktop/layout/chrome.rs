mod saved;
#[cfg(test)]
mod tests;

use crate::desktop::theme::Icon;
use eframe::egui::{self, Align, Layout, RichText};

use crate::{
    desktop::{Workspace, theme, workspace::Status},
    document::ExportFormat,
    printer,
};

use super::defaults::{
    COMPACT_WINDOW_WIDTH, DETAILS_SIZE, DETAILS_TITLE, FILE_REPORT_SIZE, QUICK_FORMATS,
    STATUS_ICON_SIZE, STATUS_SPINNER_SIZE,
};

pub(super) fn toolbar(w: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    theme::action_row(ui, |ui| {
        let has_pages = w.document.page().is_some();
        let wide = ui.available_width() >= COMPACT_WINDOW_WIDTH;
        let action = |ui: &mut egui::Ui, enabled: bool, title: &str, tip: &str| {
            let control = match title {
                "Import images" => theme::tool(Icon::Open, title),
                "Print" => theme::tool(Icon::Print, title),
                "Read text" => theme::tool(Icon::Text, title),
                _ => theme::quiet(title),
            };
            ui.add_enabled(enabled, control)
                .on_hover_text(tip)
                .clicked()
        };
        if action(ui, active, "Import images", &shortcut(egui::Key::O)) {
            w.open_files(super::FileMode::Import, ui.ctx());
        }
        if action(
            ui,
            active && has_pages && printer::AVAILABLE,
            "Print",
            &shortcut(egui::Key::P),
        ) {
            w.open_printer(ui.ctx());
        }
        theme::separate_tools(ui);
        if action(
            ui,
            active && !w.edits.history.is_empty(),
            "Undo",
            &shortcut(egui::Key::Z),
        ) {
            w.undo(ui.ctx());
        }
        let redo = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::Z,
        );
        if action(
            ui,
            active && !w.edits.future.is_empty(),
            "Redo",
            &ui.ctx().format_shortcut(&redo),
        ) {
            w.redo(ui.ctx());
        }
        if wide {
            theme::separate_tools(ui);
            if action(
                ui,
                w.can_open_reading(),
                "Read text",
                if w.edits.reading.is_some() {
                    "Return to the recognized text"
                } else {
                    "Recognize the selection locally"
                },
            ) {
                w.recognize(ui.ctx());
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(active && has_pages, theme::primary(ui, "Export"))
                .on_hover_text(format!(
                    "Export {} ({})",
                    if w.edits.marked.is_empty() {
                        "document"
                    } else {
                        "selection"
                    },
                    shortcut(egui::Key::S)
                ))
                .on_disabled_hover_text("Scan or import a page to export it.")
                .clicked()
            {
                w.open_export(ui.ctx());
            }
            ui.add_enabled_ui(active, |ui| {
                ui.spacing_mut().item_spacing.x = if wide {
                    theme::SECTION_SPACE
                } else {
                    theme::ITEM_SPACE
                };
                let extra = !QUICK_FORMATS.contains(&w.export_format);
                let label = if extra {
                    w.export_format.label()
                } else {
                    "More"
                };
                ui.menu_button(label, |ui| {
                    theme::menu_list(ui);
                    for format in ExportFormat::ALL
                        .into_iter()
                        .filter(|f| !QUICK_FORMATS.contains(f))
                    {
                        if ui
                            .selectable_value(&mut w.export_format, format, format.label())
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
                for format in QUICK_FORMATS.into_iter().rev() {
                    if theme::tab(ui, w.export_format == format, format.label()).clicked() {
                        w.export_format = format;
                    }
                }
            });
            ui.label(theme::muted("File format"));
        });
    });
}

pub(super) fn shortcut(key: egui::Key) -> String {
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key)
        .format(&egui::ModifierNames::NAMES, cfg!(target_os = "macos"))
}

pub(super) fn status(workspace: &mut Workspace, ui: &mut egui::Ui) {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    let blocked = scanna::stuck_driver_threads();
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let blocked = 0;
    status_row(workspace, ui, blocked);
}

fn status_row(workspace: &mut Workspace, ui: &mut egui::Ui, blocked: usize) {
    ui.horizontal(|ui| {
        ui.set_height(theme::FIELD_HEIGHT);
        driver_notice(ui, blocked);
        if let Some(worker) = &workspace.worker {
            ui.add(egui::Spinner::new().size(STATUS_SPINNER_SIZE));
            let count = workspace.active_page_copies().map(<[_]>::len);
            let mut progress = workspace.active_scan().map_or_else(
                || worker.label().to_owned(),
                |scan| Status::scan_progress(scan, worker.label()),
            );
            if let Some(count) = count {
                let copies = match count {
                    1 => "1 copy saved".to_owned(),
                    total => format!("{total} copies saved"),
                };
                progress.push_str(&format!("  ·  {copies}"));
            }
            status_message(ui, &progress, ui.visuals().text_color());
            if count.is_some() {
                ui.add_space(f32::from(theme::PADDING));
                if details_link(ui, "View copies") {
                    open_details(workspace, ui.ctx());
                }
            }
            return;
        }
        let lookup_failed = workspace.scanner.status.has_report()
            && workspace.scanner.sources.is_empty()
            && !workspace.scanner_busy()
            && workspace.series().is_none();
        if lookup_failed
            && blocked == 0
            && workspace.scanner.selected_device().is_some()
            && ui
                .link("Reload scan sources")
                .on_hover_text("Check this scanner again without starting a scan.")
                .clicked()
        {
            workspace.refresh_sources(ui.ctx());
        }
        if workspace.status.has_report()
            && details_link(
                ui,
                if workspace.status.success {
                    "Saved files"
                } else {
                    "Details"
                },
            )
        {
            open_details(workspace, ui.ctx());
        }
        if workspace.edits.removed && ui.link("Undo removal").clicked() {
            workspace.undo(ui.ctx());
        }
        let tint = if workspace.status.success {
            theme::palette(ui.ctx()).success
        } else if !workspace.status.details.is_empty() {
            theme::palette(ui.ctx()).error
        } else {
            theme::palette(ui.ctx()).muted
        };
        if workspace.status.success {
            let (rect, _) =
                ui.allocate_exact_size(egui::Vec2::splat(STATUS_ICON_SIZE), egui::Sense::hover());
            Icon::Done.paint(ui, rect, tint);
        } else if !workspace.status.details.is_empty() {
            let report = &workspace.status;
            let explanation = if report.guidance.is_empty() {
                report.text.clone()
            } else {
                format!("{}\n{}", report.text, report.guidance)
            };
            theme::info(ui, Some(&explanation));
        }
        let message = if !workspace.status.text.is_empty() {
            &workspace.status.text
        } else if blocked > 0 {
            "Wait for the driver before retrying."
        } else if let Some(worker) = &workspace.scanner_worker {
            worker.label()
        } else if lookup_failed {
            "Press F5 to refresh all scanners."
        } else if workspace.scanner.needs_source_choice() {
            "Waiting for source selection"
        } else {
            "Ready"
        };
        status_message(ui, message, tint);
    });
}

fn details_link(ui: &mut egui::Ui, label: &str) -> bool {
    let shortcut = ui
        .ctx()
        .format_shortcut(&super::defaults::details_shortcut());
    ui.link(label)
        .on_hover_text(format!("View operation details ({shortcut})"))
        .clicked()
}

fn driver_notice(ui: &mut egui::Ui, count: usize) {
    if count == 0 {
        return;
    }
    let scope = egui::UiBuilder::new().scope_id(egui::Id::unique("blocked-scanner-drivers"));
    ui.scope_builder(scope, |ui| {
        let message = Status::quantity(count, "stalled scanner request");
        let label = ui.label(theme::emphasis(&message));
        announce(ui, label.id, &message);
        theme::info(
            ui,
            Some("Wait for the driver to return before retrying. You can still save your pages."),
        );
    });
    theme::separate_sections(ui);
    // An abandoned call cannot invoke an application callback on return.
    ui.ctx()
        .request_repaint_after(super::defaults::DRIVER_STATUS_REFRESH);
}

fn announce(ui: &egui::Ui, id: egui::Id, message: &str) {
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_live_atomic();
        node.clear_value();
        node.set_label(message);
    });
}

fn status_message(ui: &mut egui::Ui, message: &str, tint: egui::Color32) {
    // Keep the live region stable as the spinner, error link and undo action come and go.
    let scope = egui::UiBuilder::new().scope_id(egui::Id::unique("operation-status"));
    ui.scope_builder(scope, |ui| {
        let label = egui::Label::new(RichText::new(message).color(tint));
        let response = ui.add(label.truncate());
        announce(ui, response.id, message);
        response.on_hover_text(message);
    });
}

pub(super) fn scanner_details(workspace: &mut Workspace, ctx: &egui::Context) {
    if workspace.operation_details.is_some() {
        super::focus(ctx, DETAILS_TITLE);
    }
    workspace.scanner.follow_report(None);
    workspace.selected_export = 0;
    workspace.operation_details = Some(workspace.scanner.status.clone());
}

pub(super) fn open_details(workspace: &mut Workspace, ctx: &egui::Context) {
    if workspace.operation_details.is_some() {
        super::focus(ctx, DETAILS_TITLE);
    }
    if workspace.follow_active_copies() {
        return;
    }
    let report = if workspace.status.has_report() {
        Some(&workspace.status)
    } else if workspace.operation_details.is_none() {
        workspace.last_export.as_ref()
    } else {
        None
    };
    if let Some(report) = report {
        if workspace
            .operation_details
            .as_ref()
            .is_none_or(|old| !std::sync::Arc::ptr_eq(&old.files, &report.files))
        {
            workspace.selected_export = 0;
        }
        workspace.scanner.follow_report(Some(report));
        workspace.operation_details = Some(report.clone());
    }
}

fn details(ui: &mut egui::Ui, status: &Status, selected: &mut usize) {
    egui::ScrollArea::vertical()
        .id_salt((&status.text, status.files.first(), status.files.last()))
        .show(ui, |ui| {
            if status.success {
                ui.heading(status.saved_title.unwrap_or("Export complete"));
            } else {
                ui.heading(&status.text);
            }
            if !status.guidance.is_empty() {
                ui.add(egui::Label::new(status.guidance).wrap().selectable(true));
            }
            if let Some(path) = &status.destination {
                theme::separate_sections(ui);
                ui.label(theme::emphasis("Not saved").color(theme::palette(ui.ctx()).error));
                saved::path_label(ui, path);
            }
            if !status.files.is_empty() {
                theme::separate_sections(ui);
                saved::show(ui, &status.files, selected);
            }
            if !status.details.is_empty() {
                theme::separate_sections(ui);
                ui.label(theme::emphasis("Technical details"));
                for detail in &status.details {
                    ui.add(egui::Label::new(detail).selectable(true).wrap());
                    theme::separate_sections(ui);
                }
            }
        });
}

pub(super) fn dialogs(workspace: &mut Workspace, ui: &mut egui::Ui) {
    if let Some(report) = &workspace.operation_details {
        let active = workspace.scanner.followed_copies();
        let size = if active.is_some() || report.files.len() > 1 || report.saved_title.is_some() {
            FILE_REPORT_SIZE
        } else {
            DETAILS_SIZE
        };
        if super::auxiliary(ui, DETAILS_TITLE, size, |ui| {
            if let Some(files) = active {
                saved::during_capture(ui, files, &mut workspace.selected_export);
            } else {
                details(ui, report, &mut workspace.selected_export);
            }
        }) {
            workspace.scanner.follow_report(None);
            workspace.operation_details = None;
        }
    }
    if workspace.document.pages().is_empty() {
        workspace.close_dialog = false;
    }
    if workspace.close_dialog
        && super::auxiliary(
            ui,
            "Close document",
            super::defaults::CLOSE_DOCUMENT_SIZE,
            |ui| {
                ui.heading("Close without exporting?");
                ui.label("The current pages and edits will be discarded.");
                ui.add_space(super::defaults::CLOSE_ACTION_GAP);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(theme::primary(ui, "Keep editing")).clicked() {
                        workspace.close_dialog = false;
                    }
                    if ui
                        .add_enabled(
                            workspace.worker.is_none(),
                            theme::quiet("Discard and close"),
                        )
                        .clicked()
                    {
                        workspace.close(ui.ctx());
                    }
                });
            },
        )
    {
        workspace.close_dialog = false;
    }
}

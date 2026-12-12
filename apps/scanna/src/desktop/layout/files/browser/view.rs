use super::super::{Workspace, copies, review::Review};
use super::{Browser, Conflict, FileMode, Selection};
use crate::desktop::{layout, theme};
use eframe::egui::{self, Key, Modifiers, RichText};
use std::path::PathBuf;

impl Browser {
    fn navigation(&mut self, ui: &mut egui::Ui, mode: &FileMode, enter: &mut bool) {
        let shortcut = |mods, key| ui.ctx().input_mut(|i| i.consume_key(mods, key));
        let focus_address = shortcut(Modifiers::COMMAND, Key::L);
        let focus_search = shortcut(Modifiers::COMMAND, Key::F);
        let up = shortcut(Modifiers::ALT, Key::ArrowUp);
        if shortcut(Modifiers::NONE, Key::F5) && self.ready {
            self.load(self.directory.clone(), false, ui.ctx());
        }
        let mut next = None;
        ui.horizontal(|ui| {
            if let Some(places) = directories::UserDirs::new() {
                ui.menu_button("Places", |ui| {
                    theme::menu_list(ui);
                    for (label, path) in [
                        ("Home", Some(places.home_dir())),
                        ("Desktop", places.desktop_dir()),
                        ("Documents", places.document_dir()),
                        ("Downloads", places.download_dir()),
                        ("Pictures", places.picture_dir()),
                    ] {
                        if let Some(path) = path
                            && ui.button(label).clicked()
                        {
                            next = Some(path.to_owned());
                            ui.close();
                        }
                    }
                });
            }
            if (ui
                .add(theme::quiet("↑"))
                .on_hover_text("Parent folder (Alt+Up)")
                .clicked()
                || up)
                && let Some(path) = self.directory.parent()
            {
                next = Some(path.to_owned());
            }
            let navigation = theme::button_width(ui, "Go") + theme::button_width(ui, "Refresh");
            let location = ui.add(
                theme::field(&mut self.address)
                    .desired_width((ui.available_width() - navigation).max(theme::FIELD_HEIGHT))
                    .hint_text("Folder path"),
            );
            if focus_address {
                location.request_focus();
            }
            let typed = (location.has_focus() || location.lost_focus()) && *enter;
            if ui.add(theme::quiet("Go")).clicked() || typed {
                *enter = false;
                let path = PathBuf::from(self.address.trim());
                next = Some(if path.is_absolute() {
                    path
                } else {
                    self.directory.join(path)
                });
            }
            if ui.add(theme::quiet("Refresh")).clicked() {
                next = Some(self.directory.clone());
            }
        });
        if let Some(next) = next {
            self.load(next, false, ui.ctx());
        }
        ui.add_space(theme::ITEM_SPACE);
        ui.horizontal(|ui| {
            let filters = theme::button_width(ui, "New folder")
                + theme::label_width(ui, "Show hidden")
                + ui.spacing().icon_width
                + ui.spacing().icon_spacing
                + ui.spacing().item_spacing.x;
            let search = ui.add(
                theme::field(&mut self.search)
                    .desired_width((ui.available_width() - filters).max(theme::FIELD_HEIGHT))
                    .hint_text("Filter by name"),
            );
            if focus_search {
                search.request_focus();
            }
            let hidden = ui.checkbox(&mut self.hidden, "Show hidden").changed();
            if hidden || search.changed() {
                self.filter(mode);
            }
            if ui
                .add_enabled(self.ready, theme::quiet("New folder"))
                .clicked()
            {
                self.creating = Some(String::new());
                self.conflict = None;
                self.message.clear();
            }
        });
    }

    fn rows(&mut self, ui: &mut egui::Ui, mode: &FileMode, height: f32, submit: &mut bool) {
        let mut open = None;
        let mut scroll = false;
        let mods = ui.input(|i| i.modifiers);
        if !ui.ctx().egui_wants_keyboard_input() && !self.visible.is_empty() {
            if matches!(mode, FileMode::Import)
                && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A))
            {
                self.selection = self
                    .visible
                    .iter()
                    .filter(|i| !self.entries[**i].directory)
                    .copied()
                    .collect();
                self.current = None;
            }
            let down = ui.input(|i| i.key_pressed(Key::ArrowDown));
            let home = ui.input(|i| i.key_pressed(Key::Home));
            if home || ui.input(|i| i.key_pressed(Key::End)) {
                self.select(if home { 0 } else { self.visible.len() - 1 }, mods, mode);
                scroll = true;
            } else if down || ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                let row = self.current.map_or(0, |row| {
                    if down {
                        (row + 1).min(self.visible.len() - 1)
                    } else {
                        row.saturating_sub(1)
                    }
                });
                self.select(row, mods, mode);
                scroll = true;
            }
        }
        let row_height = theme::FIELD_HEIGHT;
        let mut area = egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .id_salt(&self.directory);
        if scroll && let Some(row) = self.current {
            area = area.vertical_scroll_offset(layout::centered_row_offset(
                row,
                self.visible.len(),
                height,
                ui.spacing().item_spacing.y,
            ));
        }
        if self.pending.is_some() || self.visible.is_empty() {
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                ui.set_min_height(height);
                if self.pending.is_some() {
                    ui.spinner();
                } else {
                    ui.label(theme::muted("No matching items"));
                }
            });
            return;
        }
        area.show_rows(ui, row_height, self.visible.len(), |ui, range| {
            for row in range {
                let index = self.visible[row];
                let entry = &self.entries[index];
                let detail = if entry.directory {
                    "Folder".to_owned()
                } else {
                    format!("{} KiB", entry.size.div_ceil(1024))
                };
                let selected = self.selection.contains(&index);
                let label = if entry.directory {
                    RichText::new(format!("▸   {}", entry.name))
                        .color(theme::palette(ui.ctx()).accent)
                } else {
                    RichText::new(&entry.name)
                };
                let item = egui::Button::new(label)
                    .frame_when_inactive(selected)
                    .selected(selected)
                    .shortcut_text(detail)
                    .truncate();
                let response = ui
                    .add_sized([ui.available_width(), row_height], item)
                    .on_hover_text(&entry.name);
                if response.clicked() {
                    self.select(row, mods, mode);
                }
                if response.double_clicked() {
                    open = self.folder();
                    *submit = open.is_none();
                }
            }
        });
        if let Some(folder) = open {
            self.load(folder, false, ui.ctx());
        }
    }

    pub(in crate::desktop::layout::files) fn show(
        &mut self,
        ui: &mut egui::Ui,
        mode: &mut FileMode,
        active: bool,
        workspace: &Workspace,
    ) -> Option<Selection> {
        self.poll(mode);
        let review = mode.review(workspace);
        if review != Review::Current {
            self.keep_groups = false;
            self.conflict = None;
            self.message.clear();
        }
        let mut enter = ui.input(|i| i.key_pressed(Key::Enter));
        self.navigation(ui, mode, &mut enter);
        theme::separate_sections(ui);
        let groups =
            self.creating.is_none() && review == Review::Current && mode.tiff_pages().is_some();
        let copies = self.creating.is_none() && matches!(mode, FileMode::Copies(_));
        let extra_rows = u8::from(groups)
            + u8::from(self.conflict.is_some())
            + u8::from(copies) * copies::OPTION_ROWS;
        let extra_height =
            f32::from(extra_rows) * (theme::CONTROL_HEIGHT + ui.spacing().item_spacing.y);
        let height = (ui.available_height()
            - extra_height
            - theme::CONTROL_HEIGHT
            - theme::FIELD_HEIGHT
            - theme::PADDING as f32 * 2.)
            .max(theme::FIELD_HEIGHT);
        self.rows(ui, mode, height, &mut enter);
        theme::separate_sections(ui);
        if let Some(name) = &mut self.creating {
            ui.horizontal(|ui| {
                let label = ui.label("New folder");
                ui.add(theme::field(name).desired_width(f32::INFINITY))
                    .labelled_by(label.id);
            });
        } else {
            match mode {
                FileMode::Export(format, pages, ..) => {
                    ui.horizontal(|ui| {
                        let label = ui.label("File name");
                        let count = pages.len();
                        let unit = if count == 1 { "page" } else { "pages" };
                        let summary = format!("{}  ·  {count} {unit}", format.label());
                        let width = ui.available_width()
                            - theme::label_width(ui, &summary)
                            - ui.spacing().item_spacing.x
                            - theme::SECTION_SPACE;
                        let name = ui
                            .add_sized(
                                [width.max(theme::FIELD_HEIGHT), theme::FIELD_HEIGHT],
                                theme::field(&mut self.name).desired_width(f32::INFINITY),
                            )
                            .labelled_by(label.id);
                        ui.add_space(theme::SECTION_SPACE);
                        ui.label(theme::muted(summary));
                        if name.changed() {
                            self.current = None;
                            self.selection.clear();
                            self.message.clear();
                            self.conflict = None;
                        }
                    });
                }
                FileMode::Authorities => {
                    ui.label(theme::muted("Select a trusted JSON list with HTTPS origins, PEM filenames and SHA-256 digests."));
                }
                FileMode::Calibration => {
                    ui.label(theme::muted(
                        "Choose a JSON matrix or a measured RGB target.",
                    ));
                }
                FileMode::Reader => {
                    ui.label(theme::muted("Choose an installed Tesseract executable."));
                }
                FileMode::Program => {
                    ui.label(theme::muted(
                        "Choose a trusted executable for saved documents.",
                    ));
                }
                FileMode::Model(_) => {
                    ui.label(theme::muted("Select one trusted ONNX model."));
                }
                FileMode::Source => {
                    ui.label(theme::muted("Reread this image or TIFF for each scan."));
                }
                FileMode::Import => {
                    ui.label(theme::muted(format!(
                        "{} selected   ·   Shift-click for a range",
                        self.selection.len()
                    )));
                }
                FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..) => {
                    let path = self.folder().unwrap_or_else(|| self.directory.clone());
                    if let FileMode::Copies(draft) = mode {
                        ui.horizontal(|ui| {
                            ui.label("Folder");
                            let folder = path.display().to_string();
                            ui.add(egui::Label::new(theme::muted(&folder)).truncate())
                                .on_hover_text(folder);
                        });
                        let popup = layout::popup_open(ui.ctx());
                        draft.show(ui);
                        enter = enter
                            && !popup
                            && !layout::popup_open(ui.ctx())
                            && ui.input_mut(|input| {
                                input.consume_key(Modifiers::COMMAND, Key::Enter)
                            });
                    } else {
                        ui.add(
                            egui::Label::new(theme::muted(path.display().to_string())).truncate(),
                        );
                    }
                }
            }
        }
        if groups {
            theme::action_row(ui, |ui| {
                let shortcut = ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::G));
                let check = ui.checkbox(&mut self.keep_groups, "Include group names in TIFF")
                    .on_hover_text("Anyone with the TIFF can read these names. This choice applies to this export only.");
                ui.label(theme::muted("Alt+G"));
                const NOTICE: &str = "Anyone with the file can read them.";
                let notice = if ui.available_width()
                    >= theme::label_width(ui, NOTICE) + theme::SECTION_SPACE
                {
                    NOTICE
                } else {
                    "Public in the file."
                };
                ui.add_space(theme::SECTION_SPACE);
                ui.label(theme::muted(notice));
                if shortcut && !check.changed() {
                    self.keep_groups = !self.keep_groups;
                }
                if shortcut || check.changed() {
                    enter = false;
                    self.conflict = None;
                    self.message.clear();
                }
            });
        }
        let label = if self.creating.is_some() {
            "Create folder"
        } else if self.folder().is_some()
            && !matches!(
                mode,
                FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..)
            )
        {
            "Open folder"
        } else {
            match mode {
                FileMode::Source
                | FileMode::Import
                | FileMode::Model(_)
                | FileMode::Program
                | FileMode::Reader
                | FileMode::Calibration
                | FileMode::Authorities => "Open",
                FileMode::Export(..) => "Save",
                FileMode::Copies(draft) => draft.action(),
                FileMode::Folder | FileMode::Batch(..) => "Choose folder",
            }
        };
        let enabled = active && review == Review::Current && self.can_submit(mode);
        let mut update = false;
        let mut chosen = None;
        if let Some(conflict) = &mut self.conflict {
            conflict.poll();
            conflict.notice(ui);
            enter = false;
        }
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
            |ui| {
                ui.set_height(theme::CONTROL_HEIGHT);
                if review == Review::Changed {
                    let shortcut = layout::alt_shortcut(ui, Key::U);
                    let (action, help) = if copies {
                        (
                            "Review settings",
                            "Use the updated scanner settings (Alt+U)",
                        )
                    } else {
                        (
                            "Update pages",
                            "Use the current selection and crops (Alt+U)",
                        )
                    };
                    update = ui
                        .add_enabled(active, theme::primary(ui, action))
                        .on_hover_text(help)
                        .clicked()
                        || (active && shortcut);
                } else if self.conflict.is_some() {
                    // A focused Save must never become Replace when a key repeats.
                    chosen = ui
                        .push_id("file-conflict", |ui| {
                            Conflict::actions(&mut self.conflict, ui, enabled)
                        })
                        .inner;
                } else if ui.add_enabled(enabled, theme::primary(ui, label)).clicked() {
                    enter = true;
                }
                if copies && review == Review::Current {
                    let shortcut = egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter);
                    ui.label(theme::muted(ui.ctx().format_shortcut(&shortcut)));
                    ui.add_space(theme::SECTION_SPACE);
                }
                if ui.add(theme::quiet("Cancel")).clicked() {
                    if self.creating.take().is_none() && self.conflict.take().is_none() {
                        self.cancelled = true;
                    }
                    self.message.clear();
                    chosen = None;
                    enter = false;
                }
                let guidance = match review {
                    Review::Current => None,
                    Review::Changed if copies => Some("Scanner settings changed. Alt+U"),
                    Review::Changed => Some("Pages changed. Press Alt+U to update."),
                    Review::Empty => Some("Add pages in the main window to save."),
                    Review::NeedsFolder => {
                        Some("Multiple images need a folder. Cancel and reopen Export.")
                    }
                };
                if let Some(message) = guidance {
                    ui.label(message);
                } else if !self.message.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.message).color(theme::palette(ui.ctx()).error),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.message);
                }
            },
        );
        if update && !self.cancelled {
            mode.update_pages(workspace);
        }
        if (enter || chosen.is_some()) && active && review == Review::Current && !self.cancelled {
            let result = if let Some(target) = chosen {
                (vec![target.path().to_owned()], Some(target))
            } else {
                self.submit(mode, ui.ctx())?
            };
            if let Some(pages) = mode.tiff_pages() {
                for page in pages {
                    page.include_group_in_tiff(self.keep_groups);
                }
            }
            Some(result)
        } else {
            None
        }
    }
}

use super::super::{Workspace, copies, review::Review};
use super::{Browser, Conflict, FileMode, FolderState, Selection};
use crate::desktop::{layout, theme};
use eframe::egui::{self, Key, Modifiers, RichText};

impl Browser {
    fn navigation(&mut self, ui: &mut egui::Ui, mode: &FileMode, enter: &mut bool) {
        let available = ui.is_enabled() && !layout::popup_open(ui.ctx());
        let shortcut = |mods, key| available && ui.ctx().input_mut(|i| i.consume_key(mods, key));
        let focus_address =
            shortcut(Modifiers::COMMAND, Key::L) || shortcut(Modifiers::ALT, Key::D);
        let focus_search = shortcut(Modifiers::COMMAND, Key::F);
        let up = shortcut(Modifiers::ALT, Key::ArrowUp);
        let mut open = shortcut(Modifiers::NONE, Key::F5);
        let create = shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
        let mut next = None;
        ui.horizontal(|ui| {
            let places = self.places.get().and_then(Option::as_ref);
            ui.add_enabled_ui(places.is_some(), |ui| {
                ui.menu_button("Places", |ui| {
                    let Some(places) = places else {
                        return;
                    };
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
            });
            let address = self.requested_directory();
            let parent = address.as_deref().and_then(std::path::Path::parent);
            if (ui
                .add_enabled(parent.is_some(), theme::quiet("↑"))
                .on_hover_text("Parent folder")
                .clicked()
                || up)
                && let Some(path) = parent
            {
                next = Some(path.to_owned());
            }
            let navigation = theme::button_width(ui, "Go")
                + theme::button_width(ui, "Refresh")
                + theme::FIELD_HEIGHT
                + ui.spacing().item_spacing.x;
            let location = ui.add(
                theme::field(&mut self.address)
                    .desired_width((ui.available_width() - navigation).max(theme::FIELD_HEIGHT))
                    .hint_text("Folder path"),
            );
            if location.changed() {
                self.edit_address();
            }
            ui.ctx().accesskit_node_builder(location.id, |node| {
                node.set_label("Folder path");
                if let Some(error) = self.folder_state.issue() {
                    node.set_invalid(egui::accesskit::Invalid::True);
                    node.set_description(error);
                }
            });
            if focus_address {
                layout::focus_text(ui, location.id, 0..self.address.chars().count());
            }
            theme::info(ui, self.folder_state.issue());
            let typed = (location.has_focus() || location.lost_focus()) && *enter;
            open |= ui.add(theme::quiet("Go")).clicked() || typed;
            open |= ui.add(theme::quiet("Refresh")).clicked();
        });
        if let Some(next) = next {
            *enter = false;
            self.load(next, ui.ctx());
        } else if open {
            *enter = false;
            self.open_directory(self.requested_directory(), ui.ctx());
        }
        ui.add_space(theme::ITEM_SPACE);
        ui.horizontal(|ui| {
            let filters = theme::button_width(ui, "New folder")
                + theme::label_width(ui, "Show hidden")
                + ui.spacing().icon_width
                + ui.spacing().icon_spacing
                + ui.spacing().item_spacing.x;
            let search = ui.add_enabled(
                self.folder_state.ready(),
                theme::field(&mut self.search)
                    .desired_width((ui.available_width() - filters).max(theme::FIELD_HEIGHT))
                    .hint_text("Filter by name"),
            );
            if focus_search && self.folder_state.ready() {
                search.request_focus();
            }
            let hidden = ui
                .add_enabled(
                    self.folder_state.ready(),
                    egui::Checkbox::new(&mut self.hidden, "Show hidden"),
                )
                .changed();
            if hidden || search.changed() {
                self.filter(mode);
            }
            let can_create = self.folder_state.ready() && self.creating.is_none();
            if ui
                .add_enabled(can_create, theme::quiet("New folder"))
                .clicked()
                || (can_create && create)
            {
                self.creating = Some(String::new());
                self.clear_selection();
                *enter = false;
                self.message.clear();
            }
        });
    }

    fn rows(&mut self, ui: &mut egui::Ui, mode: &FileMode, height: f32, submit: &mut bool) {
        let mut open = None;
        let mut scroll = false;
        let mods = ui.input(|i| i.modifiers);
        if self.folder_state.ready()
            && self.creating.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && !self.visible.is_empty()
        {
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
        if !self.folder_state.ready() || self.visible.is_empty() {
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                ui.set_min_height(height);
                match self.folder_state {
                    FolderState::Opening(_) | FolderState::Creating(_) => {
                        ui.spinner();
                    }
                    FolderState::Editing => {
                        ui.label(theme::muted("Press Enter or choose Go to open the folder."));
                    }
                    FolderState::Unavailable(_) => {
                        ui.label(theme::muted("Check the path or choose another folder."));
                    }
                    FolderState::Ready => {
                        let hint = if self.search.trim().is_empty() {
                            "No visible items in this folder."
                        } else {
                            "No matching items."
                        };
                        ui.label(theme::muted(hint));
                    }
                }
            });
            return;
        }
        area.show_rows(ui, row_height, self.visible.len(), |ui, range| {
            if self.creating.is_some() {
                ui.disable();
            }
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
            self.load(folder, ui.ctx());
        }
    }

    pub(in crate::desktop::layout::files) fn show(
        &mut self,
        ui: &mut egui::Ui,
        mode: &mut FileMode,
        active: bool,
        workspace: &Workspace,
    ) -> Option<Selection> {
        let was_creating = matches!(self.folder_state, FolderState::Creating(_));
        self.poll(mode);
        let focus_new_folder = self.creating.is_none() || was_creating;
        let review = mode.review(workspace);
        if review != Review::Current {
            self.keep_groups = false;
            if let FileMode::Copies(draft) = mode {
                draft.keep_groups = false;
            }
            self.conflict = None;
            self.message.clear();
        }
        let mut enter = !layout::popup_open(ui.ctx()) && ui.input(|i| i.key_pressed(Key::Enter));
        let creating = matches!(self.folder_state, FolderState::Creating(_));
        ui.add_enabled_ui(!creating, |ui| self.navigation(ui, mode, &mut enter));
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
                let editor = ui
                    .add_enabled(
                        !creating,
                        theme::field(name).desired_width(
                            (ui.available_width()
                                - theme::FIELD_HEIGHT
                                - ui.spacing().item_spacing.x)
                                .max(theme::FIELD_HEIGHT),
                        ),
                    )
                    .labelled_by(label.id);
                if focus_new_folder && !creating {
                    layout::focus_text(ui, editor.id, 0..name.chars().count());
                }
                if editor.changed() {
                    self.message.clear();
                }
                let invalid = !name.is_empty() && !super::listing::simple_name(name);
                let error = if invalid {
                    Some("Enter a folder name without a path.")
                } else {
                    (!self.message.is_empty()).then_some(self.message.as_str())
                };
                theme::info(ui, error);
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
                    let folder = if self.folder_state.ready() {
                        self.folder()
                            .as_ref()
                            .unwrap_or(&self.directory)
                            .display()
                            .to_string()
                    } else {
                        "No folder selected".to_owned()
                    };
                    if let FileMode::Copies(draft) = mode {
                        ui.horizontal(|ui| {
                            ui.label("Folder");
                            ui.add(egui::Label::new(theme::muted(&folder)).truncate())
                                .on_hover_text(folder);
                        });
                        let confirm = enter
                            && !layout::popup_open(ui.ctx())
                            && ui.input_mut(|input| {
                                input.consume_key(Modifiers::COMMAND, Key::Enter)
                            });
                        let changed = draft.show(ui, review == Review::Current);
                        enter = confirm && !changed && !layout::popup_open(ui.ctx());
                    } else {
                        ui.add(egui::Label::new(theme::muted(folder)).truncate());
                    }
                }
            }
        }
        if groups {
            theme::action_row(ui, |ui| {
                let changed = super::super::group_option(
                    ui,
                    &mut self.keep_groups,
                    "Include group names in TIFF",
                    "Anyone with the TIFF can read these names. This choice applies to this export only.",
                );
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
                if changed {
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
                        ("Update settings", "Use the updated scanner settings")
                    } else {
                        ("Update pages", "Use the current selection and crops")
                    };
                    update = ui
                        .add_enabled(active, theme::primary_cue(ui, action, Key::U))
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
                if ui.add_enabled(!creating, theme::quiet("Cancel")).clicked() {
                    if self.creating.take().is_none() && self.conflict.take().is_none() {
                        self.cancelled = true;
                    }
                    self.message.clear();
                    chosen = None;
                    enter = false;
                }
                let guidance = match review {
                    Review::Current => None,
                    Review::Changed if copies => Some("Scanner settings changed."),
                    Review::Changed => Some("Pages changed."),
                    Review::Empty => Some("Add pages in the main window to save."),
                    Review::NeedsFolder => {
                        Some("Multiple images need a folder. Cancel and reopen Export.")
                    }
                };
                let issue = guidance.or_else(|| {
                    (self.creating.is_none() && !self.message.is_empty())
                        .then_some(self.message.as_str())
                });
                theme::info(ui, issue);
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

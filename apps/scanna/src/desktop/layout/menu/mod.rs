mod command;
#[cfg(test)]
mod interaction;
pub(super) mod window;

use crate::desktop::{Workspace, theme};
use command::Command::{self, *};
use eframe::egui::{self, Key, Modifiers};

type Entry = (&'static str, Key, Command);
mod defaults;
#[cfg(test)]
pub(super) use defaults::CONTROL_WIDTH;
use defaults::{
    COMPACT_MENU_ROW_GAP, MENU_ACCELERATOR_GAP, MENU_INSET, MENU_ROW_GAP, MENU_TEXT_PADDING,
    MENU_WIDTH, MENUS,
};

#[derive(Default)]
pub(in crate::desktop) struct MenuState {
    alt_down: bool,
    alt_used: bool,
    focus: Option<usize>,
    open: bool,
    row: usize,
}

impl MenuState {
    pub(in crate::desktop) fn active(&self) -> bool {
        self.focus.is_some()
    }
    fn close(&mut self) {
        self.focus = None;
        self.open = false;
        self.row = 0;
    }
    fn show(&mut self, index: usize) {
        self.focus = Some(index);
        self.open = true;
        self.row = 0;
    }
}

pub(in crate::desktop) fn handle_menu(w: &mut Workspace, ctx: &egui::Context) -> bool {
    if !ctx.input(|i| i.focused) {
        w.menu = MenuState::default();
        return false;
    }
    let alt = ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.command);
    let menu = &mut w.menu;
    if alt && !menu.alt_down {
        menu.alt_used = false;
    }
    if !alt && menu.alt_down && !menu.alt_used {
        if menu.active() {
            menu.close();
        } else {
            menu.focus = Some(0);
        }
    }
    menu.alt_down = alt;
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F10)) {
        if menu.active() {
            menu.close();
        } else {
            menu.focus = Some(0);
        }
        return true;
    }
    let event = ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key,
                modifiers,
                pressed: true,
                repeat,
                ..
            } if !repeat
                || (!menu.active()
                    && modifiers.matches_exact(Modifiers::SHIFT)
                    && matches!(key, Key::ArrowLeft | Key::ArrowRight)) =>
            {
                Some((*key, *modifiers))
            }
            _ => None,
        })
    });
    let Some((key, mods)) = event else {
        return menu.active();
    };
    // egui releases text focus before menu routing. Keep that Escape local
    // to the page field even while waiting for the next feeder batch.
    if !menu.active() && key == Key::Escape && mods.is_none() && w.edits.navigation.dismissed(ctx) {
        consume(ctx, key);
        return true;
    }
    let mut command = None;
    if (mods.alt && !mods.ctrl && !mods.command) || (menu.active() && !menu.open) {
        menu.alt_used = true;
        if let Some(index) = MENUS.iter().position(|(_, letter, _)| *letter == key) {
            menu.show(index);
            select_enabled(w, false);
            consume(ctx, key);
            return true;
        }
    }
    let was_active = menu.active();
    if let Some(index) = menu.focus {
        let entries = MENUS[index].2;
        match key {
            Key::Escape | Key::Tab => menu.close(),
            Key::ArrowLeft | Key::ArrowRight => {
                let offset = if key == Key::ArrowLeft {
                    MENUS.len() - 1
                } else {
                    1
                };
                menu.focus = Some((index + offset) % MENUS.len());
                menu.row = 0;
            }
            Key::ArrowUp | Key::ArrowDown => {
                if !menu.open {
                    menu.show(index);
                    if key == Key::ArrowUp {
                        menu.row = entries.len() - 1;
                    }
                } else {
                    let step = if key == Key::ArrowDown {
                        1
                    } else {
                        entries.len() - 1
                    };
                    menu.row = (menu.row + step) % entries.len();
                }
            }
            Key::Home => menu.row = 0,
            Key::End => menu.row = entries.len() - 1,
            Key::Enter | Key::Space if !menu.open => menu.show(index),
            Key::Enter | Key::Space => command = Some(entries[menu.row].2),
            _ => {
                command = entries
                    .iter()
                    .find(|(_, letter, _)| *letter == key)
                    .or_else(|| {
                        // Keep the original Page mnemonics for commands now under Tools.
                        if MENUS[index].1 != Key::P {
                            return None;
                        }
                        MENUS
                            .iter()
                            .find(|menu| menu.1 == Key::T)?
                            .2
                            .iter()
                            .find(|entry| entry.1 == key)
                    })
                    .map(|entry| entry.2)
            }
        }
        consume(ctx, key);
        if matches!(
            key,
            Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::Enter
                | Key::Space
        ) && command.is_none()
        {
            select_enabled(w, matches!(key, Key::ArrowUp | Key::End));
            return true;
        }
    } else if !crate::desktop::layout::popup_open(ctx)
        && (!ctx.egui_wants_keyboard_input()
            || key == Key::F6
            || mods.command
                && !matches!(key, Key::ArrowLeft | Key::ArrowRight)
                && (!matches!(key, Key::A | Key::Z | Key::Home | Key::End)
                    || !ctx.text_edit_focused()))
    {
        command = MENUS
            .iter()
            .flat_map(|m| m.2)
            .map(|item| item.2)
            .find(|action| {
                action
                    .shortcut()
                    .is_some_and(|s| s.logical_key == key && mods.matches_exact(s.modifiers))
            });
    }
    if let Some(action) = command {
        if menu.active() && !action.enabled(w) {
            return true;
        }
        w.menu.close();
        consume(ctx, key);
        action.run(w, ctx);
        return true;
    }
    was_active || menu.active()
}

fn select_enabled(w: &mut Workspace, reverse: bool) {
    if let Some(index) = w.menu.focus {
        let items = MENUS[index].2;
        let step = if reverse { items.len() - 1 } else { 1 };
        for _ in 0..items.len() {
            if items[w.menu.row].2.enabled(w) {
                return;
            }
            w.menu.row = (w.menu.row + step) % items.len();
        }
    }
}

fn consume(ctx: &egui::Context, key: Key) {
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            !matches!(e,egui::Event::Key{key:k,pressed:true,..} if *k==key)
                && !matches!(e, egui::Event::Text(_))
        })
    });
}

fn mnemonic(ui: &egui::Ui, label: &str, key: Key, visible: bool) -> egui::text::LayoutJob {
    let mut text = egui::text::LayoutJob::default();
    let mut found = false;
    for ch in label.chars() {
        let mark = visible && !found && key.name().eq_ignore_ascii_case(&ch.to_string());
        found |= mark;
        let format = egui::TextFormat {
            font_id: egui::TextStyle::Button.resolve(ui.style()),
            color: if ui.is_enabled() {
                theme::palette(ui.ctx()).text
            } else {
                theme::palette(ui.ctx()).muted
            },
            underline: if mark {
                egui::Stroke::new(1.0, theme::palette(ui.ctx()).accent)
            } else {
                egui::Stroke::NONE
            },
            ..Default::default()
        };
        text.append(&ch.to_string(), 0., format);
    }
    text
}

fn menu_width(ui: &egui::Ui, entries: &[Entry]) -> f32 {
    entries
        .iter()
        .fold(MENU_WIDTH, |width, &(label, _, action)| {
            let shortcut = action
                .shortcut()
                .map(|keys| ui.ctx().format_shortcut(&keys))
                .unwrap_or_default();
            let columns = theme::label_width(ui, label) + theme::label_width(ui, &shortcut);
            width.max(columns + MENU_ACCELERATOR_GAP + 2. * MENU_TEXT_PADDING)
        })
}

pub(super) fn draw(w: &mut Workspace, ui: &mut egui::Ui) {
    let mut action = None;
    let mut inside = false;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        ui.add_space(10.);
        super::preview::scanner_mark(ui, 24.);
        ui.add_space(4.);
        ui.label(theme::emphasis("Scanna").heading());
        ui.add_space(16.);
        ui.spacing_mut().button_padding.x = MENU_TEXT_PADDING;
        ui.spacing_mut().item_spacing.x = theme::ITEM_SPACE;
        for (index, &(label, key, items)) in MENUS.iter().enumerate() {
            let selected = w.menu.focus == Some(index);
            let name = mnemonic(ui, label, key, w.menu.active() || w.menu.alt_down);
            let anchor = ui.add(
                egui::Button::new(name)
                    .frame_when_inactive(selected)
                    .selected(selected),
            );
            inside |= anchor.contains_pointer();
            if anchor.clicked() {
                if selected && w.menu.open {
                    w.menu.close();
                } else {
                    w.menu.show(index);
                    select_enabled(w, false);
                }
            } else if anchor.hovered()
                && w.menu.open
                && !selected
                && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
            {
                w.menu.show(index);
                select_enabled(w, false);
            }
            if w.menu.focus != Some(index) || !w.menu.open {
                continue;
            }
            let popup = egui::Area::new(anchor.id.with("pull-down"))
                .order(egui::Order::Foreground)
                .fixed_pos(anchor.rect.left_bottom())
                .movable(false)
                .fade_in(false)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).inner_margin(MENU_INSET).show(ui, |ui| {
                        ui.set_width(menu_width(ui, items));
                        ui.spacing_mut().button_padding.x = MENU_TEXT_PADDING;
                        let height = ui.ctx().viewport_rect().height();
                        let compact_page = height < defaults::PAGE_MENU_MIN_HEIGHT
                            && items.iter().any(|entry| entry.2 == HalfTurn);
                        let tight = compact_page && height < defaults::PAGE_MENU_TIGHT_HEIGHT
                            || height < defaults::SCAN_MENU_MIN_HEIGHT && items.iter().any(|entry| entry.2 == ScanArea);
                        ui.spacing_mut().item_spacing.y = if tight {
                            0.
                        } else if height < super::ROOMY_HEIGHT {
                            COMPACT_MENU_ROW_GAP
                        } else {
                            MENU_ROW_GAP
                        };
                        for (row, &(title, access, command)) in items.iter().enumerate() {
                            if matches!(
                                command,
                                Export
                                    | Print
                                    | Profiles
                                    | SelectAll
                                    | Group
                                    | Refresh
                                    | Remove
                                    | Book
                                    | Earlier
                                    | Insert
                                    | Read
                                    | GoToPage
                                    | Details
                                    | Appearance(egui::ThemePreference::System)
                            ) {
                                if tight && compact_page {
                                    theme::group_boundary(ui, defaults::PAGE_GROUP_PADDING);
                                } else if tight || compact_page {
                                    theme::group_boundary(ui, theme::ITEM_SPACE);
                                } else {
                                    theme::separate_groups(ui);
                                }
                            }
                            let enabled = command.enabled(w);
                            let response = ui
                                .add_enabled_ui(enabled, |ui| {
                                    let area_label;
                                    let keep_backs = command == RotateBacks && w.duplex_back() == scanna::DuplexBack::Rotate180;
                                    let keep_blanks = command == SkipBlankBacks && w.skips_blank_backs();
                                    let title = if command == Timer && w.scanner.timer_paused() {
                                        "Resume timer"
                                    } else if keep_backs {
                                        "Keep original backs"
                                    } else if keep_blanks {
                                        "Keep blank backs"
                                    } else if command == Rescan && w.scanner.options.regions.len() > 1 {
                                        area_label = format!("Rescan area {}", w.scanner.region + 1);
                                        &area_label
                                    } else {
                                        title
                                    };
                                    let title = mnemonic(ui, title, access, true);
                                    let mut button = egui::Button::new(title)
                                        .frame_when_inactive(w.menu.row == row && enabled)
                                        .selected(w.menu.row == row && enabled)
                                        .min_size(egui::vec2(
                                            ui.available_width(),
                                            theme::CONTROL_HEIGHT,
                                        ));
                                    if let Appearance(preference) = command
                                        && ui
                                            .ctx()
                                            .options(|opts| opts.theme_preference == preference)
                                    {
                                        button = button.shortcut_text("✓");
                                    }
                                    if let Some(shortcut) = command.shortcut() {
                                        button = button.shortcut_text(
                                            ui.ctx()
                                                .format_shortcut(&shortcut)
                                                .replace("Comma", ","),
                                        );
                                    }
                                    let response = ui.add(button);
                                    if command == SaveToProfile && !w.scanner.options.output.can_save() {
                                        response.on_disabled_hover_text("In Profiles and devices, choose an output folder and a valid filename.")
                                    } else if command == ScanArea {
                                        response.on_hover_text("Set the physical area before scanning or previewing.")
                                            .on_disabled_hover_text("Select a scanner and finish the active operation first.")
                                    } else if command == Histogram {
                                        response.on_hover_text("Inspect the active crop on the focused page at full resolution.")
                                            .on_disabled_hover_text("Choose a page after the current operation finishes.")
                                    } else if command == HalfTurn {
                                        response.on_hover_text("Rotate every marked page, or the current page if none are marked.")
                                            .on_disabled_hover_text("Choose a page after the current operation finishes.")
                                    } else if let Orient(target) = command {
                                        let hint = format!("Turn only mismatched pages to {}. Squares stay unchanged.", target.label().to_lowercase());
                                        response.on_hover_text(hint).on_disabled_hover_text("Select a page of the opposite orientation after the current operation finishes.")
                                    } else if command == SelectedBacks {
                                        response.on_hover_text("Turn marked backs. If no sides are recorded, pair marked pages front first.")
                                            .on_disabled_hover_text("Select a recorded back or a front and back pair.")
                                    } else if command == SelectBlankBacks {
                                        let hint = if w.edits.marked.is_empty() {
                                            "Review blank backs in the whole document. Without recorded sides, page 1 is a front."
                                        } else {
                                            "Review marked blank backs. Without recorded sides, the first marked page is a front."
                                        };
                                        response.on_hover_text(hint)
                                            .on_disabled_hover_text("Include a recorded back or a front and back pair.")
                                    } else if command == SkipBlankBacks {
                                        let hint = if keep_blanks {
                                            "Keep blank backs on future scans."
                                        } else {
                                            super::SKIP_BACKS_HINT
                                        };
                                        let unavailable = if w.series().is_some() || w.scanner_busy() {
                                            "Wait for the scan or series to finish."
                                        } else if w.scanner.options.cleanup.skip_blank {
                                            super::ALL_BLANKS_HINT
                                        } else {
                                            "Choose a duplex feeder to skip blank backs."
                                        };
                                        response.on_hover_text(hint).on_disabled_hover_text(unavailable)
                                    } else if command == RotateBacks {
                                        let hint = if keep_backs {
                                            "Keep the scanner's orientation for future backs. Pages already scanned stay as they are."
                                        } else {
                                            super::BACK_SIDE_HINT
                                        };
                                        let unavailable = if w.series().is_some() || w.scanner_busy() {
                                            "Wait for the scan or series to finish before changing the back orientation."
                                        } else {
                                            "Choose a duplex feeder to change the back orientation."
                                        };
                                        response.on_hover_text(hint).on_disabled_hover_text(unavailable)
                                    } else if command == Rescan {
                                        response.on_hover_text("Replace the current page with one scan. Keep its group.")
                                            .on_disabled_hover_text("Select a page and a flatbed or one-sided feeder outside a series.")
                                    } else if command == Book {
                                        response.on_hover_text("Prepare left and right areas on the current page or scanner bed.")
                                    } else if command == Split {
                                        response.on_hover_text("Replace the current page with its numbered areas.")
                                            .on_disabled_hover_text("Frame areas on a document page first.")
                                    } else if command == Insert {
                                        response.on_hover_text("Insert the retained pages and areas after the current page.")
                                    } else {
                                        response
                                    }
                                })
                                .inner;
                            if response.hovered()
                                && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
                            {
                                w.menu.row = row;
                            }
                            if response.clicked() {
                                action = Some(command);
                            }
                        }
                    })
                });
            inside |= popup.response.contains_pointer();
        }
        ui.spacing_mut().item_spacing.x = 2.;
        let caption = w
            .document
            .page()
            .map(|page| format!("{}{}", if w.dirty { "•  " } else { "" }, page.name()));
        if window::controls(ui, caption) {
            w.request_close(ui.ctx());
        }
    });
    if action.is_some() || (!inside && ui.input(|i| i.pointer.any_pressed())) {
        w.menu.close();
    }
    if let Some(action) = action {
        action.run(w, ui.ctx());
    }
    window::resize(ui);
}

#[cfg(test)]
mod tests;

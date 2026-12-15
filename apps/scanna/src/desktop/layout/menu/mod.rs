mod command;
#[cfg(test)]
mod interaction;
mod sections;
pub(super) mod window;

use crate::desktop::{Workspace, theme};
use command::Command::{self, *};
use eframe::egui::{self, Key, Modifiers, class::HasClasses};

type Entry = (&'static str, Key, Command);
mod defaults;
#[cfg(test)]
pub(super) use defaults::CONTROL_WIDTH;
use defaults::*;
use sections::Sections;

#[derive(Default)]
pub(in crate::desktop) struct MenuState {
    alt_down: bool,
    alt_used: bool,
    keyboard: bool,
    focus: Option<usize>,
    open: bool,
    row: usize,
}

impl MenuState {
    pub(in crate::desktop) fn active(&self) -> bool {
        self.focus.is_some()
    }
    fn close(&mut self) {
        self.keyboard = false;
        self.focus = None;
        self.open = false;
        self.row = 0;
    }
    fn show(&mut self, index: usize) {
        self.keyboard = true;
        self.open_at(index);
    }
    fn point_at(&mut self, index: usize) {
        self.keyboard = false;
        self.open_at(index);
    }
    fn open_at(&mut self, index: usize) {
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
            menu.keyboard = true;
            menu.focus = Some(0);
        }
    }
    menu.alt_down = alt;
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F10)) {
        if menu.active() {
            menu.close();
        } else {
            menu.keyboard = true;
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
    if !menu.active()
        && key == Key::Escape
        && mods.is_none()
        && !super::popup_open(ctx)
        && theme::dismiss_info(ctx)
    {
        return true;
    }
    // egui releases text focus before menu routing. Keep that Escape local
    // to the page field even while waiting for the next feeder batch.
    if !menu.active() && key == Key::Escape && mods.is_none() && w.edits.navigation.dismissed(ctx) {
        consume(ctx, key);
        return true;
    }
    let mut command = None;
    let access = mods.matches_exact(Modifiers::ALT);
    if access || (menu.active() && !menu.open && mods.is_none()) {
        menu.alt_used = true;
        if let Some(index) = MENUS.iter().position(|(_, letter, _)| *letter == key) {
            menu.show(index);
            select_enabled(w, false);
            consume(ctx, key);
            return true;
        }
    }
    let was_active = menu.active();
    if was_active {
        consume(ctx, key);
    }
    // In File, S saves to the profile while Ctrl+S asks for an export destination.
    let navigate = mods.is_none() || access || matches!(key, Key::Escape | Key::Tab);
    if let Some(index) = menu.focus
        && navigate
    {
        menu.keyboard = true;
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
                        // Keep the original Page and Scan access keys for commands now under Tools.
                        let origin = MENUS[index].1;
                        MENUS
                            .iter()
                            .find(|menu| menu.1 == Key::T)?
                            .2
                            .iter()
                            .find(|entry| {
                                let previous = match entry.2 {
                                    ImageSource | Sample => Key::S,
                                    _ => Key::P,
                                };
                                entry.1 == key && origin == previous
                            })
                    })
                    .map(|entry| entry.2)
            }
        }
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
    } else if was_active
        || !crate::desktop::layout::popup_open(ctx)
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
        if !was_active {
            consume(ctx, key);
        }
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

// A parked pointer must not look like a second selection while moving with the arrow keys.
fn highlight<'a>(
    ui: &egui::Ui,
    button: egui::Button<'a>,
    keyboard: bool,
    selected: bool,
) -> egui::Button<'a> {
    let mut button = button.frame_when_inactive(selected);
    button.set_class(egui::Button::CLASS_SELECTED, selected);
    if keyboard && !selected {
        let mut stroke = ui.visuals().widgets.hovered.bg_stroke;
        stroke.color = egui::Color32::TRANSPARENT;
        button = button.fill(egui::Color32::TRANSPARENT).stroke(stroke);
    }
    button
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
            width.max(columns + MENU_ACCELERATOR_GAP + MENU_TEXT_PADDING + MENU_TEXT_PADDING)
        })
}

pub(super) fn draw(w: &mut Workspace, ui: &mut egui::Ui) {
    let mut action = None;
    let mut inside = false;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = TITLE_ITEM_GAP;
        ui.add_space(BRAND_INSET);
        super::preview::scanner_mark(ui, BRAND_MARK_SIZE);
        ui.add_space(BRAND_MARK_GAP);
        ui.label(theme::emphasis(crate::desktop::APPLICATION_NAME).heading());
        ui.add_space(BRAND_MENU_GAP);
        ui.spacing_mut().button_padding.x = TITLE_TEXT_PADDING;
        ui.spacing_mut().item_spacing.x = theme::ITEM_SPACE;
        for (index, &(label, key, items)) in MENUS.iter().enumerate() {
            let selected = w.menu.focus == Some(index);
            let name = theme::mnemonic(ui, label, key, w.menu.keyboard || w.menu.alt_down);
            let anchor = ui.add(highlight(ui, egui::Button::new(name).selected(selected), w.menu.keyboard, selected));
            inside |= anchor.contains_pointer();
            if anchor.clicked() {
                if selected && w.menu.open {
                    w.menu.close();
                } else {
                    w.menu.point_at(index);
                    select_enabled(w, false);
                }
            } else if anchor.hovered()
                && w.menu.open
                && !selected
                && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
            {
                w.menu.point_at(index);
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
                    let frame = egui::Frame::popup(ui.style()).inner_margin(MENU_INSET);
                    let height = ui.ctx().viewport_rect().bottom() - anchor.rect.bottom()
                        - frame.total_margin().sum().y - theme::ACTION_PADDING;
                    let sections = Sections::fit(items, height);
                    frame.show(ui, |ui| {
                        ui.set_width(SECTION_WIDTH + SECTION_GAP + menu_width(ui, items));
                        sections.backgrounds(ui, items);
                        ui.spacing_mut().button_padding.x = MENU_TEXT_PADDING;
                        ui.spacing_mut().item_spacing.y = 0.;
                        if !ui.visuals().dark_mode {
                            ui.visuals_mut().disabled_alpha = LIGHT_UNAVAILABLE_OPACITY;
                        }
                        let font = egui::TextStyle::Body.resolve(ui.style());
                        ui.style_mut().text_styles.insert(egui::TextStyle::Button, font);
                        for (row, &(title, access, command)) in items.iter().enumerate() {
                            let enabled = command.enabled(w);
                            let response = sections.row(ui, row, command, |ui, height| {
                                ui.add_enabled_ui(enabled, |ui| {
                                    let area_label;
                                    let keep_backs = command == RotateBacks && w.duplex_back() == scanna::DuplexBack::Rotate180;
                                    let keep_blanks = command == SkipBlankBacks && w.skips_blank_backs();
                                    let title = if command == Finish && w.series().is_some() {
                                        w.series_finish_label()
                                    } else if command == Timer && w.scanner.timer_paused() {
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
                                    let title = if w.worker.as_ref().is_some_and(|worker| worker.received() > 0) {
                                        match command {
                                            Bed => "Live scanner",
                                            GoToPage => "Go to side",
                                            FirstPage => "First side",
                                            Previous => "Previous side",
                                            Next => "Next side",
                                            LastPage => "Last side",
                                            _ => title,
                                        }
                                    } else {
                                        title
                                    };
                                    let title = theme::mnemonic(ui, title, access, w.menu.keyboard || w.menu.alt_down);
                                    let selected = w.menu.keyboard && w.menu.row == row && enabled;
                                    let mut button = egui::Button::new(title)
                                        .min_size(egui::vec2(
                                            ui.available_width(),
                                            height,
                                        ));
                                    // Only the theme is a persistent choice. Keyboard focus is transient.
                                    if let Appearance(preference) = command {
                                        let current = ui.ctx().options(|opts| opts.theme_preference == preference);
                                        button = button.selected(current);
                                        if current {
                                            button = button.shortcut_text("✓");
                                        }
                                    }
                                    button = highlight(ui, button, w.menu.keyboard, selected);
                                    if enabled && let Some(shortcut) = command.shortcut() {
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
                                .inner
                            });
                            if response.hovered()
                                && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
                            {
                                w.menu.keyboard = false;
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
        ui.spacing_mut().item_spacing.x = TITLE_ITEM_GAP;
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

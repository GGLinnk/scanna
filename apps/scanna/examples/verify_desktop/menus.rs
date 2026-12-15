//! Exercise all pull-downs on a two-page document using events local to the test process.

use super::{EXPORT, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, ViewportId};

pub(super) const FIRST_STEP: usize = 7;
const PAGE_ANCHOR: egui::Pos2 = egui::pos2(332., 19.);
const CAPTURES: [&str; 6] = [
    "file-menu",
    "edit-menu",
    "scan-menu",
    "page-menu",
    "tools-menu",
    "view-menu",
];
const FIRST_KEYBOARD_CAPTURE: usize = 5;
const STEPS_PER_MENU: usize = 2;
const AFTER_MENUS: usize = FIRST_KEYBOARD_CAPTURE + CAPTURES.len() * STEPS_PER_MENU;

impl Scenario {
    pub(super) fn check_menus(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let step = self.step - FIRST_STEP;
        match step {
            0 | 1 => {
                input.events.push(Event::PointerMoved(PAGE_ANCHOR));
                input.events.push(Event::PointerButton {
                    pos: PAGE_ANCHOR,
                    button: PointerButton::Primary,
                    pressed: step == 0,
                    modifiers: Modifiers::NONE,
                });
            }
            2 => self.capture(ctx, "pointer-page-menu", ViewportId::ROOT),
            3 => self.send_main(input, Modifiers::NONE, Key::Escape),
            4 => self.send_main(input, Modifiers::ALT, Key::F),
            AFTER_MENUS.. => match step - AFTER_MENUS {
                0 => {
                    ensure!(
                        self.workspace.document().selection() == Some(0),
                        "The first page mnemonic failed after crossing all six menus"
                    );
                    self.send_main(input, Modifiers::ALT, Key::P);
                }
                1 => self.capture(ctx, "first-page-menu", ViewportId::ROOT),
                2 => self.send_main(input, Modifiers::NONE, Key::Escape),
                3 => self.send_main(input, Modifiers::ALT, Key::F),
                4 => self.send_main(input, command, Key::S),
                5 => {
                    check_center(input, EXPORT)?;
                    self.capture(ctx, "shortcut-export", ViewportId::from_hash_of(EXPORT));
                }
                6 => self.send_to(EXPORT, Modifiers::NONE, Key::Escape),
                7 => {
                    ensure!(
                        !input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(EXPORT)),
                        "The export chooser stayed open after Escape"
                    );
                    return self.finish_captures();
                }
                _ => anyhow::bail!("Unexpected export shortcut step"),
            },
            _ => {
                let offset = step - FIRST_KEYBOARD_CAPTURE;
                let index = offset / STEPS_PER_MENU;
                if offset.is_multiple_of(STEPS_PER_MENU)
                    && let Some(name) = CAPTURES.get(index)
                {
                    self.capture(ctx, name, ViewportId::ROOT);
                } else if index + 1 < CAPTURES.len() {
                    self.send_main(input, Modifiers::NONE, Key::ArrowRight);
                } else {
                    self.send_main(input, Modifiers::NONE, Key::I);
                }
            }
        }
        self.step += 1;
        Ok(false)
    }
}

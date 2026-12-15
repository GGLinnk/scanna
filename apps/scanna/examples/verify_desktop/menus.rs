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
                    std::fs::create_dir(self.fixture.path().join("Receipts/Existing"))?;
                    self.send_main(input, command, Key::S);
                }
                8 => {
                    check_center(input, EXPORT)?;
                    self.send_to(EXPORT, command, Key::L);
                }
                9 => self.enter_text(EXPORT, "Missing"),
                10 => self.capture(ctx, "edited-address", ViewportId::from_hash_of(EXPORT)),
                11 | 13 | 20 | 24 | 27 | 29 => self.send_to(EXPORT, Modifiers::NONE, Key::Enter),
                12 => self.capture(ctx, "unavailable-address", ViewportId::from_hash_of(EXPORT)),
                14 => {
                    check_center(input, EXPORT)?;
                    ensure!(
                        !self.fixture.path().join("Scanna.pdf").exists(),
                        "The previous folder received a file"
                    );
                    let target = egui::pos2(604., 69.);
                    *self.child_key.lock().unwrap() = Some((
                        ViewportId::from_hash_of(EXPORT),
                        Event::PointerMoved(target),
                    ));
                }
                15 => self.capture(ctx, "folder-explanation", ViewportId::from_hash_of(EXPORT)),
                16 => self.send_to(EXPORT, Modifiers::NONE, Key::Escape),
                17 => {
                    check_center(input, EXPORT)?;
                    self.capture(ctx, "folder-dismissed", ViewportId::from_hash_of(EXPORT));
                    *self.child_key.lock().unwrap() =
                        Some((ViewportId::from_hash_of(EXPORT), Event::PointerGone));
                }
                18 => self.send_to(EXPORT, Modifiers::ALT, Key::D),
                19 => self.enter_text(EXPORT, "Receipts"),
                21 => self.capture(ctx, "corrected-address", ViewportId::from_hash_of(EXPORT)),
                22 => self.send_to(EXPORT, command | Modifiers::SHIFT, Key::N),
                23 => self.enter_text(EXPORT, "Existing"),
                25 => self.capture(ctx, "existing-folder", ViewportId::from_hash_of(EXPORT)),
                26 => self.enter_text(EXPORT, "Sorted"),
                28 => {
                    check_center(input, EXPORT)?;
                    ensure!(
                        self.fixture.path().join("Receipts/Sorted").is_dir(),
                        "Folder correction failed"
                    );
                    self.capture(ctx, "created-folder", ViewportId::from_hash_of(EXPORT));
                }
                30 => {
                    let root = self.fixture.path();
                    for directory in [
                        root.to_owned(),
                        root.join("Receipts"),
                        root.join("Receipts/Existing"),
                    ] {
                        ensure!(
                            !directory.join("Scanna.pdf").exists(),
                            "Saved to the wrong folder"
                        );
                    }
                    ensure!(
                        !root.join("Missing").exists(),
                        "Created a missing address during navigation"
                    );
                    let path = root.join("Receipts/Sorted/Scanna.pdf");
                    ensure!(
                        lopdf::Document::load(&path)?.get_pages().len() == 2,
                        "Incomplete export"
                    );
                    std::fs::copy(path, self.output.join("sorted.pdf"))?;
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

//! Compare the output draft, corrections and profile preview in one isolated window.

use super::{PROFILES, Scenario, check_center};
use anyhow::Result;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, ViewportId};

const FOLDER_ISSUE: egui::Pos2 = egui::pos2(569., 230.);
const AUTOMATIC: egui::Pos2 = egui::pos2(23., 191.);

impl Scenario {
    pub(super) fn check_filing(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let window = ViewportId::from_hash_of(PROFILES);
        if self.step > 3 {
            check_center(input, PROFILES)?;
        }
        match self.step {
            3 => self.send_main(input, command, Key::Comma),
            4 | 12 | 22 => self.send_to(PROFILES, Modifiers::ALT, Key::N),
            5 | 14 | 23 => self.send_to(PROFILES, command, Key::A),
            6 => self.enter_text(PROFILES, "Dossier/Scan {counter:02}"),
            7 => self.capture(ctx, "template-ready", window),
            8..=10 => self.send_to(PROFILES, Modifiers::SHIFT, Key::Tab),
            11 => self.send_to(PROFILES, Modifiers::NONE, Key::Space),
            13 => self.capture(ctx, "folder-required", window),
            15 => self.enter_text(PROFILES, "Dossier/Scan {counter:13}"),
            16 => self.capture(ctx, "template-invalid", window),
            17 => self.send_to(PROFILES, Modifiers::NONE, Key::Tab),
            18 => self.capture(ctx, "template-help", window),
            19 | 32 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            20 => self.capture(ctx, "template-dismissed", window),
            21 => self.send_to(PROFILES, Modifiers::SHIFT, Key::Tab),
            24 => self.send_to(PROFILES, Modifiers::ALT, Key::F),
            25 => self.capture(ctx, "fields", window),
            26 => self.send_to(PROFILES, Modifiers::NONE, Key::Enter),
            27 => self.capture(ctx, "group-field", window),
            28 => self.enter_text(PROFILES, "/Été {counter:02}"),
            29 => self.capture(ctx, "template-corrected", window),
            31 => self.capture(ctx, "folder-help", window),
            30 | 33..=36 => {
                let event = match self.step {
                    30 => Event::PointerMoved(FOLDER_ISSUE),
                    33 => Event::PointerGone,
                    34 => Event::PointerMoved(AUTOMATIC),
                    _ => Event::PointerButton {
                        pos: AUTOMATIC,
                        button: PointerButton::Primary,
                        pressed: self.step == 35,
                        modifiers: Modifiers::NONE,
                    },
                };
                *self.child_key.lock().unwrap() = Some((window, event));
            }
            37 => self.capture(ctx, "filing-ready", window),
            38 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected filing step"),
        }
        self.step += 1;
        Ok(false)
    }
}

//! Inspect reader choices on the isolated display with viewport-local key events.

use super::{PROFILES, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};

impl Scenario {
    pub(super) fn check_languages(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let profile = ViewportId::from_hash_of(PROFILES);
        match self.step {
            3 => self.send_main(input, command, Key::Comma),
            4 => {
                check_center(input, PROFILES)?;
                self.send_to(PROFILES, Modifiers::ALT, Key::R);
            }
            5 => self.capture(ctx, "reader", profile),
            6 => self.send_to(PROFILES, Modifiers::NONE, Key::Space),
            7 => {
                let transition =
                    std::time::Duration::from_secs_f32(ctx.global_style().animation_time);
                if let Some(delay) = transition.checked_sub(self.started.elapsed()) {
                    ctx.request_repaint_after(delay);
                    return Ok(false);
                }
                self.capture(ctx, "reader-list", profile);
            }
            8 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            9 => {
                ensure!(
                    input.viewports.contains_key(&profile),
                    "Escape closed the window with the picker open"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::A);
            }
            10 => self.send_to(PROFILES, Modifiers::ALT, Key::L),
            11 => self.capture(ctx, "language", profile),
            12 => self.send_to(PROFILES, Modifiers::ALT, Key::B),
            13 => self.capture(ctx, "bundled", profile),
            14 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            15 => {
                ensure!(
                    !input.viewports.contains_key(&profile),
                    "The profile window stayed open"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected reader step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

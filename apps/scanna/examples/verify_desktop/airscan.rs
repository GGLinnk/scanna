//! Check a single four-face response using the existing capture controls.

use super::{Scenario, service};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};

impl Scenario {
    pub(super) fn check_airscan(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        match self.step {
            3 => ensure!(
                self.workspace.configure_feeder_series("duplex-2", 0, None),
                "Missing grayscale duplex mode"
            ),
            4 => self.send_main(input, command | Modifiers::SHIFT, Key::U),
            5 => {
                ensure!(
                    self.workspace.duplex_back() == scanna::DuplexBack::Rotate180,
                    "Back rotation shortcut failed"
                );
                self.capture(ctx, "airscan-gray", ViewportId::ROOT);
            }
            6 => self.send_main(input, command, Key::N),
            7 => {
                service::check(self.workspace.document().pages());
                self.capture(ctx, "airscan-pages", ViewportId::ROOT);
            }
            8 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected AirScan step"),
        }
        self.step += 1;
        Ok(false)
    }
}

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
                self.workspace.configure_feeder_series("duplex-3", 0, None),
                "Missing 16-bit grayscale duplex mode"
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
                service::check(self.workspace.document().pages(), 16);
                self.capture(ctx, "airscan-pages", ViewportId::ROOT);
            }
            8 => self.send_main(input, Modifiers::NONE, Key::PageDown),
            9 => {
                ensure!(
                    self.workspace.document().selection() == Some(1),
                    "Expected the first back"
                );
                self.send_main(input, Modifiers::ALT, Key::P);
            }
            10 => self.capture(ctx, "page-turn-menu", ViewportId::ROOT),
            11 => self.send_main(input, Modifiers::NONE, Key::O),
            12 | 15 => {
                let pages = self.workspace.document().pages();
                let mut expected = pages.to_vec();
                expected[1].rotate_half_turn();
                service::check(&expected, 16);
                if self.step == 12 {
                    self.capture(ctx, "back-turned", ViewportId::ROOT);
                }
            }
            13 | 16 | 19 => self.send_main(input, command, Key::Z),
            14 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::Num2);
            }
            17 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::R);
            }
            18 => {
                let pages = self.workspace.document().pages();
                let [width, height] = pages[0].dimensions();
                ensure!(
                    pages[1].dimensions() == [height, width],
                    "Expected a portrait back"
                );
                self.capture(ctx, "mixed-orientation", ViewportId::ROOT);
            }
            20 => {
                service::check(self.workspace.document().pages(), 16);
                ensure!(
                    self.workspace.document().selection() == Some(1),
                    "Undo moved the focus"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected AirScan step"),
        }
        self.step += 1;
        Ok(false)
    }
}

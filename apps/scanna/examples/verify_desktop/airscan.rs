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
            3 => {
                ensure!(
                    self.workspace.configure_feeder_series("duplex-2", 0, None),
                    "Missing original duplex mode"
                );
                ensure!(
                    self.workspace.refresh_sources(ctx),
                    "Source refresh did not start"
                );
            }
            4 => {
                ensure!(
                    !self
                        .workspace
                        .set_duplex_back(scanna::DuplexBack::Rotate180),
                    "Changed resolution left a feeder selected"
                );
                self.capture(ctx, "source-unavailable", ViewportId::ROOT);
            }
            5 => self.send_main(input, command, Key::N),
            6 => ensure!(
                self.workspace.configure_feeder_series("duplex-3", 0, None),
                "Missing 16-bit grayscale duplex mode"
            ),
            7 => self.send_main(input, command | Modifiers::SHIFT, Key::U),
            8 => {
                ensure!(
                    self.workspace.duplex_back() == scanna::DuplexBack::Rotate180,
                    "Back rotation shortcut failed"
                );
                self.capture(ctx, "airscan-gray", ViewportId::ROOT);
            }
            9 => self.send_main(input, command, Key::N),
            10 => {
                service::check(self.workspace.document().pages(), 16);
                self.capture(ctx, "airscan-pages", ViewportId::ROOT);
            }
            11 => self.send_main(input, Modifiers::NONE, Key::PageDown),
            12 => {
                ensure!(
                    self.workspace.document().selection() == Some(1),
                    "Expected the first back"
                );
                self.send_main(input, Modifiers::ALT, Key::P);
            }
            13 => self.capture(ctx, "page-turn-menu", ViewportId::ROOT),
            14 => self.send_main(input, Modifiers::NONE, Key::O),
            15 | 18 => {
                let pages = self.workspace.document().pages();
                let mut expected = pages.to_vec();
                expected[1].rotate_half_turn();
                service::check(&expected, 16);
                if self.step == 15 {
                    self.capture(ctx, "back-turned", ViewportId::ROOT);
                }
            }
            16 | 19 | 22 => self.send_main(input, command, Key::Z),
            17 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::Num2);
            }
            20 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::R);
            }
            21 => {
                let pages = self.workspace.document().pages();
                let [width, height] = pages[0].dimensions();
                ensure!(
                    pages[1].dimensions() == [height, width],
                    "Expected a portrait back"
                );
                self.capture(ctx, "mixed-orientation", ViewportId::ROOT);
            }
            23 => {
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

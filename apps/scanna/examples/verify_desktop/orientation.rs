//! Check mixed directions and undo in a two-page series, then reopen the portrait PDF.

use super::{EXPORT, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use scanna::PageOrientation::{Landscape, Portrait};

impl Scenario {
    pub(super) fn check_orientation(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let pages = self.workspace.document().pages();
        ensure!(pages.len() == 2, "Lost a page of the series");
        let directions = [pages[0].orientation(), pages[1].orientation()];
        let mixed = [Some(Landscape), Some(Portrait)];
        match self.step {
            7 => self.send_main(input, command, Key::R),
            8 => self.send_main(input, command, Key::A),
            9 => {
                ensure!(
                    directions == mixed,
                    "Unexpected series order {directions:?}"
                );
                self.capture(ctx, "mixed", ViewportId::ROOT);
            }
            10 => self.send_main(input, Modifiers::ALT, Key::P),
            11 => self.capture(ctx, "menu", ViewportId::ROOT),
            12 => self.send_main(input, Modifiers::NONE, Key::U),
            13 => {
                ensure!(
                    directions == [Some(Portrait); 2],
                    "Portrait mnemonic failed"
                );
                self.capture(ctx, "portrait", ViewportId::ROOT);
            }
            14 | 17 => self.send_main(input, command, Key::Z),
            15 | 18 => {
                ensure!(directions == mixed, "One undo did not recover the series");
                let key = if self.step == 15 {
                    Key::Num2
                } else {
                    Key::Num1
                };
                self.send_main(input, command | Modifiers::SHIFT, key);
            }
            16 => {
                ensure!(
                    directions == [Some(Landscape); 2],
                    "Landscape shortcut failed"
                );
                ensure!(
                    pages[0].preview() == pages[1].preview(),
                    "Returning to landscape inverted a sample page"
                );
                self.capture(ctx, "landscape", ViewportId::ROOT);
            }
            19 => {
                ensure!(
                    pages.iter().all(|page| page.dimensions() == [820, 1320]),
                    "Wrong portrait dimensions"
                );
                self.send_main(input, command, Key::S);
            }
            20 => {
                check_center(input, EXPORT)?;
                self.send_to(EXPORT, Modifiers::NONE, Key::Enter);
            }
            21 => {
                let pdf = self.fixture.path().join("Scanna.pdf");
                ensure!(
                    lopdf::Document::load(&pdf)?.get_pages().len() == 2,
                    "Incomplete PDF"
                );
                std::fs::copy(pdf, self.output.join("portrait.pdf"))?;
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected orientation step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

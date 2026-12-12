//! Exercise the physical area editor without contacting the operator's scanners.

use super::{Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};

const WINDOW: &str = "Scan area";

impl Scenario {
    pub(super) fn check_scan_area(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let area = ViewportId::from_hash_of(WINDOW);
        let root = ViewportId::ROOT;
        match self.step {
            3 => self.send_main(input, Modifiers::ALT, Key::S),
            4 => self.capture(ctx, "scan-menu", root),
            5 => self.send_main(input, Modifiers::NONE, Key::E),
            6 => {
                check_center(input, WINDOW)?;
                self.capture(ctx, "full-bed", area);
            }
            7..=10 => self.send_to(WINDOW, Modifiers::NONE, Key::ArrowDown),
            11 => self.capture(ctx, "outside-bed", area),
            12 => self.send_to(WINDOW, Modifiers::ALT, Key::L),
            13 => self.capture(ctx, "landscape", area),
            14 => self.send_to(WINDOW, Modifiers::NONE, Key::Enter),
            15 => {
                ensure!(
                    !input.viewports.contains_key(&area),
                    "Sheet was not applied"
                );
                self.capture(ctx, "capture-area", root);
            }
            16 => self.send_main(input, command | Modifiers::SHIFT, Key::C),
            17 => {
                check_center(input, WINDOW)?;
                self.send_to(WINDOW, Modifiers::NONE, Key::Home);
            }
            18 => self.send_to(WINDOW, Modifiers::NONE, Key::Escape),
            19 => {
                ensure!(
                    !input.viewports.contains_key(&area),
                    "Cancel did not close the editor"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::N);
            }
            20 => {
                ensure!(
                    self.workspace.series_pages() == Some(1),
                    "First page missing"
                );
                self.capture(ctx, "area-series", root);
            }
            21 => self.send_main(input, Modifiers::NONE, Key::Enter),
            22 => self.send_main(input, command, Key::Enter),
            23 => {
                let pages = self.workspace.document().pages();
                ensure!(
                    self.workspace.series().is_none() && pages.len() == 2,
                    "Incomplete series"
                );
                for page in pages {
                    ensure!(
                        page.dimensions() == [874, 620],
                        "Unexpected sheet size {:?}",
                        page.dimensions()
                    );
                    ensure!(page.dpi() == Some([150., 150.]), "Physical scale changed");
                }
                self.capture(ctx, "area-pages", root);
            }
            24 => self.send_main(input, command | Modifiers::SHIFT, Key::C),
            25 => {
                check_center(input, WINDOW)?;
                self.send_to(WINDOW, Modifiers::ALT, Key::H);
            }
            26 => self.capture(ctx, "max-height", area),
            27 => self.send_to(WINDOW, command, Key::Enter),
            28 => self.send_main(input, command, Key::N),
            29 => {
                let pages = self.workspace.document().pages();
                ensure!(
                    pages.len() == 3 && pages[2].dimensions() == [874, 820],
                    "Maximum height did not reach the bottom edge"
                );
                self.capture(ctx, "strip", root);
            }
            30 => self.send_main(input, command | Modifiers::SHIFT, Key::C),
            31 => {
                check_center(input, WINDOW)?;
                self.send_to(WINDOW, Modifiers::ALT, Key::W);
            }
            32 => self.capture(ctx, "both-edges", area),
            33 => self.send_to(WINDOW, Modifiers::ALT, Key::H),
            34 => self.capture(ctx, "max-width", area),
            35 => self.send_to(WINDOW, Modifiers::NONE, Key::Escape),
            36 => ensure!(
                self.workspace.configure_feeder_series("duplex", 0, None),
                "Missing sample feeder"
            ),
            37 => self.capture(ctx, "duplex-area", root),
            38 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected scan area step"),
        }
        self.step += 1;
        Ok(false)
    }
}

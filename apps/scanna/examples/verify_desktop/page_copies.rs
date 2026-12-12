//! Verify a separate file is readable at each pause and the next scan is independent.

use super::{Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use std::fs;

const COPIES: &str = "Scan with page copies";
const DETAILS: &str = "Operation details";

impl Scenario {
    pub(super) fn check_page_copies(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let root = self.fixture.path();
        let folder = root.join("Scan 0002");
        let copies = ViewportId::from_hash_of(COPIES);
        ensure!(
            fs::read(root.join("Scan 0001"))? == b"keep",
            "Existing name changed"
        );
        match self.step {
            3 => self.send_main(input, Modifiers::ALT, Key::F),
            4 => self.capture(ctx, "menu", ViewportId::ROOT),
            5 => self.send_main(input, Modifiers::NONE, Key::C),
            6 => {
                check_center(input, COPIES)?;
                self.send_to(COPIES, Modifiers::ALT, Key::I);
            }
            7 => self.send_to(COPIES, Modifiers::ALT, Key::S),
            8 => self.capture(ctx, "copies", copies),
            9 => self.send_to(COPIES, Modifiers::NONE, Key::Enter),
            10 => {
                ensure!(
                    self.workspace.document().pages().is_empty()
                        && input.viewports.contains_key(&copies)
                        && !folder.exists(),
                    "Enter alone started a scan"
                );
                self.send_to(COPIES, command, Key::Enter);
            }
            11 | 12 => {
                let count = self.step - 10;
                ensure!(
                    self.workspace.series_pages() == Some(count),
                    "Missing series page {count}"
                );
                let path = folder.join(format!("Page {count:04}.tiff"));
                ensure!(
                    self.workspace
                        .saved_files()
                        .iter()
                        .cloned()
                        .eq((1..=count).map(|index| folder.join(format!("Page {index:04}.tiff")))),
                    "Incomplete list of page copies"
                );
                ensure!(
                    image::image_dimensions(&path)? == (1320, 820),
                    "Unexpected TIFF size"
                );
                ensure!(fs::read_dir(&folder)?.count() == count, "Wrong copy count");
                self.send_main(
                    input,
                    if count == 1 { Modifiers::NONE } else { command },
                    Key::Enter,
                );
            }
            13 => {
                ensure!(
                    self.workspace.series_pages().is_none(),
                    "Series did not end"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::D);
            }
            14 => {
                check_center(input, DETAILS)?;
                self.capture(ctx, "saved", ViewportId::from_hash_of(DETAILS));
            }
            15 => self.send_to(DETAILS, Modifiers::NONE, Key::Escape),
            16 => self.send_main(input, command, Key::N),
            17 => {
                ensure!(
                    self.workspace.document().pages().len() == 3,
                    "Missing ordinary scan"
                );
                ensure!(
                    fs::read_dir(&folder)?.count() == 2 && !root.join("Scan 0003").exists(),
                    "A later scan saved more copies"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::Y);
            }
            18 => {
                check_center(input, COPIES)?;
                self.send_to(COPIES, Modifiers::NONE, Key::Escape);
            }
            19 => {
                ensure!(
                    !input.viewports.contains_key(&copies),
                    "Copy window stayed open"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected page copy step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

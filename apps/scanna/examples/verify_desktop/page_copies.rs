//! Verify a separate file is readable at each pause and the next scan is independent.

use super::{NEXT_GROUP, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use std::fs;

const COPIES: &str = "Scan with page copies";
const GROUP: &str = "Café, Lyon";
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
            8 => self.capture(ctx, "private", copies),
            9 => self.send_to(COPIES, Modifiers::ALT, Key::G),
            10 => self.capture(ctx, "copies", copies),
            11 => self.send_to(COPIES, Modifiers::NONE, Key::Enter),
            12 => {
                ensure!(
                    self.workspace.document().pages().is_empty()
                        && input.viewports.contains_key(&copies)
                        && !folder.exists(),
                    "Enter alone started a scan"
                );
                self.send_to(COPIES, command, Key::Enter);
            }
            13 | 17 => {
                let count = if self.step == 13 { 1 } else { 2 };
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
                let input_copy = scanna::ImportBatch::from_paths(vec![path]);
                let expected = (count == 2).then_some(GROUP);
                ensure!(
                    input_copy.failures.is_empty()
                        && input_copy.pages.len() == 1
                        && input_copy.pages[0].group() == expected
                        && input_copy.pages[0].tiff_group().is_none(),
                    "Wrong group for copy {count}"
                );
                if count == 1 {
                    self.send_main(input, command | Modifiers::SHIFT, Key::J);
                } else {
                    self.send_main(input, command, Key::Enter);
                }
            }
            14 => {
                check_center(input, NEXT_GROUP)?;
                self.enter_text(NEXT_GROUP, GROUP);
            }
            15 => self.send_to(NEXT_GROUP, Modifiers::ALT, Key::A),
            16 => {
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(NEXT_GROUP)),
                    "Group window stayed open"
                );
                self.send_main(input, Modifiers::NONE, Key::Enter);
            }
            18 => {
                ensure!(
                    self.workspace.series_pages().is_none(),
                    "Series did not end"
                );
                let pages = self.workspace.document().pages();
                ensure!(
                    pages
                        .iter()
                        .map(scanna::Page::group)
                        .eq([None, Some(GROUP)])
                        && pages.iter().all(|page| page.tiff_group().is_none()),
                    "Copy settings changed the document"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::D);
            }
            19 => {
                check_center(input, DETAILS)?;
                self.capture(ctx, "saved", ViewportId::from_hash_of(DETAILS));
            }
            20 => self.send_to(DETAILS, Modifiers::NONE, Key::Escape),
            21 => self.send_main(input, command, Key::N),
            22 => {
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
            23 => {
                check_center(input, COPIES)?;
                self.send_to(COPIES, Modifiers::NONE, Key::Escape);
            }
            24 => {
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

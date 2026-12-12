//! Run grouped filing through the native windows, without input from the host desktop.

use super::{NEXT_GROUP, OUTPUT, PROFILES, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use std::{fs, path::Path};

const DETAILS: &str = "Operation details";
const ORIGINAL: &str = "Scanna/Scan 01.pdf";
const FIRST: &str = "Scanna/Scan 02.pdf";
const SECOND: &str = "Travel/Scan 01.pdf";
const THIRD: &str = "South/Scan 01.pdf";

pub(super) fn prepare(folder: &Path) -> Result<()> {
    fs::create_dir(folder.join("Scanna"))?;
    fs::write(folder.join(ORIGINAL), b"keep")?;
    fs::write(folder.join("South"), b"blocked")?;
    Ok(())
}

impl Scenario {
    fn verify_report(&self, folder: &Path, names: &[&str]) -> Result<()> {
        let paths = self.workspace.saved_files();
        ensure!(
            paths
                == names
                    .iter()
                    .map(|name| folder.join(name))
                    .collect::<Vec<_>>(),
            "Unexpected files in the report {paths:?}, expected {names:?} under {folder:?}"
        );
        for path in paths {
            let document = lopdf::Document::load(path)?;
            ensure!(document.get_pages().len() == 1, "Group boundaries changed");
        }
        Ok(())
    }

    pub(super) fn check_batch_report(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let shift = command | Modifiers::SHIFT;
        let details = ViewportId::from_hash_of(DETAILS);
        let root = self.fixture.path();
        let retry = root.join("Receipts");
        match self.step {
            4 | 9 => {
                let count = if self.step == 4 { 1 } else { 2 };
                ensure!(
                    self.workspace.series_pages() == Some(count),
                    "Missing series page"
                );
                self.send_main(input, shift, Key::J);
            }
            5 | 10 => {
                check_center(input, NEXT_GROUP)?;
                self.send_to(NEXT_GROUP, command, Key::A);
            }
            6 => self.enter_text(NEXT_GROUP, "Travel"),
            11 => self.enter_text(NEXT_GROUP, "South"),
            7 | 12 => self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Enter),
            8 | 13 => self.send_main(input, Modifiers::NONE, Key::Enter),
            14 => self.send_main(input, command, Key::Enter),
            15 | 30 => {
                ensure!(
                    self.workspace
                        .document()
                        .pages()
                        .iter()
                        .map(scanna::Page::group)
                        .eq([None, Some("Travel"), Some("South")]),
                    "The group edit changed earlier pages"
                );
                if self.step == 30 {
                    self.workspace.set_file_directory(retry);
                }
                self.send_main(input, command, Key::Comma);
            }
            16 | 31 => {
                check_center(input, PROFILES)?;
                self.send_to(PROFILES, Modifiers::ALT, Key::O);
            }
            17 | 32 => {
                check_center(input, OUTPUT)?;
                self.send_to(OUTPUT, Modifiers::NONE, Key::Enter);
            }
            18 => self.send_to(PROFILES, Modifiers::ALT, Key::N),
            19 => self.send_to(PROFILES, command, Key::A),
            20 => self.enter_text(PROFILES, "{group}/Scan {counter:02}"),
            21 => self.send_to(PROFILES, Modifiers::ALT, Key::G),
            22 => self.capture(ctx, "filing", ViewportId::from_hash_of(PROFILES)),
            23 | 33 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            24 | 34 => self.send_main(input, shift, Key::F),
            25 | 35 => {
                if self.step == 25 {
                    self.verify_report(root, &[FIRST, SECOND])?;
                } else {
                    self.verify_report(&retry, &[ORIGINAL, SECOND, THIRD])?;
                }
                ensure!(
                    fs::read(root.join(ORIGINAL))? == b"keep",
                    "Collision overwrote an original"
                );
                ensure!(
                    fs::read(root.join("South"))? == b"blocked",
                    "The blocking file changed"
                );
                self.send_main(input, shift, Key::D);
            }
            26 | 36 => {
                check_center(input, DETAILS)?;
                let name = if self.step == 26 {
                    "partial"
                } else {
                    "success"
                };
                self.capture(ctx, name, details);
            }
            27 => self.send_to(DETAILS, Modifiers::NONE, Key::ArrowDown),
            28 => self.capture(ctx, "selected", details),
            29 | 37 => self.send_to(DETAILS, Modifiers::NONE, Key::Escape),
            38 => {
                ensure!(
                    !input.viewports.contains_key(&details),
                    "The report stayed open"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected batch report step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

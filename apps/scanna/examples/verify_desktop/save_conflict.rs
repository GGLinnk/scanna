//! Protect the original through repeated input and edits from another writer.

use super::{EXPORT, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use std::{fs, path::Path};

const ORIGINAL: &str = "Scanna.pdf";
const PREVIOUS: &str = "Scanna (2).pdf";
const COPY: &str = "Scanna (3).pdf";
const DETAILS: &str = "Operation details";

pub(super) fn prepare(folder: &Path) -> Result<()> {
    fs::write(folder.join(ORIGINAL), b"before")?;
    fs::write(folder.join(PREVIOUS), b"second")?;
    Ok(())
}

impl Scenario {
    pub(super) fn check_save_conflict(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let root = self.fixture.path();
        let original = root.join(ORIGINAL);
        let copy = root.join(COPY);
        let export = ViewportId::from_hash_of(EXPORT);
        ensure!(
            fs::read(root.join(PREVIOUS))? == b"second",
            "A numbered file changed"
        );
        ensure!(
            self.workspace.document().pages().len() == 2,
            "Lost a completed scan"
        );
        match self.step {
            7 | 17 => self.send_main(input, command, Key::S),
            8 | 12 | 18 => {
                check_center(input, EXPORT)?;
                self.send_to(EXPORT, Modifiers::NONE, Key::Enter);
            }
            9 => {
                self.capture(ctx, "conflict", export);
                self.send_to(EXPORT, Modifiers::NONE, Key::Enter);
            }
            10 => {
                ensure!(
                    input.viewports.contains_key(&export) && !copy.exists(),
                    "Repeated Enter committed a file"
                );
                self.send_to(EXPORT, Modifiers::ALT, Key::K);
            }
            11 => {
                ensure!(
                    fs::read(&original)? == b"before",
                    "The copy overwrote the original"
                );
                ensure!(
                    self.workspace.saved_files() == std::slice::from_ref(&copy),
                    "Wrong copy path"
                );
                ensure!(
                    lopdf::Document::load(&copy)?.get_pages().len() == 2,
                    "Incomplete copy"
                );
                self.send_main(input, command, Key::S);
            }
            13 => {
                fs::write(&original, b"edited")?;
                self.send_to(EXPORT, Modifiers::ALT, Key::R);
            }
            14 => {
                ensure!(
                    !input.viewports.contains_key(&export),
                    "The save did not run"
                );
                ensure!(
                    fs::read(&original)? == b"edited",
                    "A concurrent edit was overwritten"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::D);
            }
            15 => {
                check_center(input, DETAILS)?;
                self.capture(ctx, "changed", ViewportId::from_hash_of(DETAILS));
            }
            16 => self.send_to(DETAILS, Modifiers::NONE, Key::Escape),
            19 => self.send_to(EXPORT, Modifiers::ALT, Key::R),
            20 => {
                ensure!(
                    self.workspace.saved_files() == std::slice::from_ref(&original),
                    "Wrong replacement path"
                );
                ensure!(
                    lopdf::Document::load(&original)?.get_pages().len() == 2,
                    "Incomplete replacement"
                );
                ensure!(
                    lopdf::Document::load(copy)?.get_pages().len() == 2,
                    "The copy changed"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected file conflict step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

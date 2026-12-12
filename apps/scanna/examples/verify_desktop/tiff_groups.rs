//! Drive only the grouped TIFF workflow on the verifier's isolated display.

use super::{EXPORT, FixtureDrop, GROUP, Scenario, check_center};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Event, Key, Modifiers, ViewportId};
use std::sync::Arc;

const LABEL_ID: &str = "verification-tiff-center";
const GROUP_NAME: &str = "Café, June & July";

pub(super) struct Tab;

impl egui::plugin::Plugin for Tab {
    fn debug_name(&self) -> &'static str {
        "TIFF format tab"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if ctx.viewport_id() != ViewportId::ROOT {
            return;
        }
        let center = output.shapes.iter().find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let rect = text.visual_bounding_rect();
            (text.galley.text() == "TIFF" && shape.clip_rect.contains_rect(rect))
                .then(|| rect.center())
        });
        if let Some(point) = center {
            ctx.data_mut(|data| data.insert_temp(egui::Id::unique(LABEL_ID), point));
        }
    }
}

impl Scenario {
    pub(super) fn check_tiff_groups(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let export = ViewportId::from_hash_of(EXPORT);
        let shared = self.fixture.path().join("Scanna.tiff");
        let folder = self.fixture.path().join("Receipts");
        let plain = folder.join("Scanna.tiff");
        match self.step {
            7 | 8 => {
                let pos = ctx
                    .data(|data| data.get_temp(egui::Id::unique(LABEL_ID)))
                    .context("Missing TIFF format tab")?;
                input.events.push(Event::PointerMoved(pos));
                input.events.push(Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: self.step == 7,
                    modifiers: Modifiers::NONE,
                });
            }
            9 => self.send_main(input, command, Key::A),
            10 => self.send_main(input, command, Key::G),
            11 => {
                check_center(input, GROUP)?;
                self.enter_text(GROUP, GROUP_NAME);
            }
            12 => self.send_to(GROUP, Modifiers::NONE, Key::Enter),
            13 => {
                ensure!(
                    self.workspace.document().group_counts() == [(GROUP_NAME, 2)],
                    "Group missing from the source"
                );
                self.send_main(input, command, Key::S);
            }
            14 => {
                check_center(input, EXPORT)?;
                self.capture(ctx, "tiff-private", export);
            }
            15 => self.send_to(EXPORT, Modifiers::ALT, Key::G),
            16 => self.capture(ctx, "tiff-shared", export),
            17 | 20 => self.send_to(EXPORT, Modifiers::NONE, Key::Enter),
            18 => {
                ensure!(shared.is_file(), "Missing TIFF with group names");
                self.workspace.set_file_directory(folder);
                self.send_main(input, command, Key::S);
            }
            19 => {
                check_center(input, EXPORT)?;
                self.capture(ctx, "tiff-reopened", export);
            }
            21 => {
                ensure!(plain.is_file(), "Missing private TIFF");
                for file in [shared, plain] {
                    input.dropped_files.push(Arc::new(FixtureDrop(file)));
                }
            }
            22 => {
                let pages = self.workspace.document().pages();
                ensure!(
                    pages.len() == 6
                        && pages[..4].iter().all(|p| p.group() == Some(GROUP_NAME))
                        && pages[4..].iter().all(|p| p.group().is_none())
                        && pages.iter().all(|p| p.tiff_group().is_none()),
                    "Unexpected group or sharing choice after reopening both TIFFs"
                );
                self.capture(ctx, "tiff-imported", ViewportId::ROOT);
            }
            23 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected TIFF step"),
        }
        self.step += 1;
        Ok(false)
    }
}

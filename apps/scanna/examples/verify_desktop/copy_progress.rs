//! Keep the scanner connection open until the user can inspect all four committed files.

use super::{Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};

const COPIES: &str = "Scan with page copies";
const DETAILS: &str = "Operation details";
const SIDES: usize = 4;
const REVIEW: std::ops::RangeInclusive<usize> = 7..=30;

impl Scenario {
    pub(super) fn inspecting_copies(&self) -> bool {
        self.copy_gate.is_some()
            && REVIEW.contains(&self.step)
            && self
                .workspace
                .active_page_copies()
                .is_some_and(|files| files.len() == SIDES)
    }

    pub(super) fn check_copy_progress(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let details = ViewportId::from_hash_of(DETAILS);
        let folder = self.fixture.path().join("Scan 0001");
        let paths = || (1..=SIDES).map(|index| folder.join(format!("Page {index:04}.tiff")));
        match self.step {
            3 => {
                ensure!(
                    self.workspace.configure_feeder_series("duplex-2", 0, None),
                    "Missing grayscale duplex mode"
                );
                ensure!(
                    self.workspace
                        .set_duplex_back(scanna::DuplexBack::Rotate180),
                    "Missing duplex back rotation"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::Y);
            }
            4 => {
                check_center(input, COPIES)?;
                self.send_to(COPIES, Modifiers::ALT, Key::I);
            }
            5 => self.send_to(COPIES, Modifiers::ALT, Key::S),
            6 => self.send_to(COPIES, command, Key::Enter),
            7 => {
                ensure!(
                    self.workspace
                        .active_scan()
                        .is_some_and(|scan| !scan.is_done() && scan.received() == SIDES)
                        && self.workspace.document().pages().is_empty(),
                    "Expected the feeder to stay open without adding pages yet"
                );
                ensure!(
                    self.workspace
                        .active_page_copies()
                        .is_some_and(|files| files.iter().cloned().eq(paths())),
                    "Missing live copies"
                );
                for path in paths() {
                    ensure!(
                        image::image_dimensions(path)? == (1320, 820),
                        "Unexpected TIFF size"
                    );
                }
                self.capture(ctx, "receiving", ViewportId::ROOT);
            }
            8 => self.send_main(input, command, Key::Home),
            9 => {
                ensure!(
                    self.workspace.reviewed_side() == scanna::PageNumber::new(1),
                    "First side missing"
                );
                self.capture(ctx, "first", ViewportId::ROOT);
            }
            10 => self.send_main(input, Modifiers::NONE, Key::PageDown),
            11 => {
                ensure!(
                    self.workspace.reviewed_side() == scanna::PageNumber::new(2),
                    "Back missing"
                );
                self.capture(ctx, "back", ViewportId::ROOT);
            }
            12 => self.send_main(input, command, Key::End),
            13 => {
                ensure!(
                    self.workspace.reviewed_side() == scanna::PageNumber::new(SIDES),
                    "Last side missing"
                );
                self.send_main(input, command, Key::B);
            }
            14 => {
                ensure!(
                    self.workspace.reviewed_side().is_none(),
                    "Expected live return"
                );
                ensure!(
                    self.workspace.document().pages().is_empty(),
                    "Review inserted pending pages"
                );
                self.capture(ctx, "live-return", ViewportId::ROOT);
            }
            15 => ensure!(
                self.workspace
                    .active_scan()
                    .is_some_and(|handle| !handle.is_done()),
                "Review ended the transfer"
            ),
            16 => self.send_main(input, Modifiers::NONE, Key::F6),
            17 => input
                .events
                .push(egui::Event::Text((SIDES + 1).to_string())),
            18 => self.send_main(input, Modifiers::NONE, Key::Enter),
            19 => self.send_main(input, Modifiers::NONE, Key::Tab),
            20 => self.capture(ctx, "side-explanation", ViewportId::ROOT),
            21 => self.send_main(input, Modifiers::NONE, Key::Escape),
            22 => {
                ensure!(
                    self.workspace.active_scan().is_some_and(|handle| !handle.cancellation_requested() && !handle.is_done()),
                    "Dismissing the explanation interrupted the scan"
                );
                ensure!(
                    self.workspace.reviewed_side().is_none(),
                    "The invalid side changed the live preview"
                );
                self.capture(ctx, "side-dismissed", ViewportId::ROOT);
            }
            23 => self.send_main(input, Modifiers::NONE, Key::Tab),
            24 => self.send_main(input, command, Key::Enter),
            25 => {
                ensure!(
                    self.workspace.series().is_some_and(|session| {
                        session.finish_requested() && session.batches() == Some(0)
                    }),
                    "The pending batch was dropped or counted early"
                );
                ensure!(
                    self.workspace
                        .active_scan()
                        .is_some_and(|scan| { !scan.cancellation_requested() && !scan.is_done() }),
                    "Finishing canceled the active transfer"
                );
                self.capture(ctx, "finishing", ViewportId::ROOT);
            }
            26 => self.send_main(input, command | Modifiers::SHIFT, Key::D),
            27 => {
                check_center(input, DETAILS)?;
                self.capture(ctx, "live", details);
            }
            28 => self.send_to(DETAILS, Modifiers::NONE, Key::End),
            29 => self.capture(ctx, "selected", details),
            30 => self.copy_gate.as_ref().unwrap().send(())?,
            31 => {
                ensure!(
                    self.workspace.series().is_none()
                        && self.workspace.active_page_copies().is_none()
                        && self.workspace.saved_files().iter().cloned().eq(paths())
                        && self.workspace.document().pages().len() == SIDES,
                    "Saved files and received sides disagree"
                );
                ensure!(
                    input.viewports.contains_key(&details),
                    "The live report closed"
                );
                super::service::check(self.workspace.document().pages(), 8);
                self.capture(ctx, "final", details);
            }
            32 => self.send_to(DETAILS, Modifiers::NONE, Key::Escape),
            33 => {
                ensure!(
                    !input.viewports.contains_key(&details),
                    "The report stayed open"
                );
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected transfer step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

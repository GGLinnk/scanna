//! Capture an existing TIFF four times and change only future page names.

use super::{GROUP, NEXT_GROUP, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use scanna::{CaptureGroup, ExportFormat, Page, Scanner};
use std::path::Path;

const FIRST: &str = "Orders";
const SECOND: &str = "April";
const SHARED: &str = "Café, Lyon";

pub(super) fn source(root: &Path) -> Result<Scanner> {
    let path = root.join("Receipts.tiff");
    let original = Page::from_encoded(
        include_bytes!("../../../../crates/scanna/assets/sample.png"),
        "Receipts".into(),
    )?;
    let pages = [FIRST, SECOND].map(|group| {
        let mut page = original.clone();
        page.set_group(group);
        page.include_group_in_tiff(true);
        page
    });
    ExportFormat::Tiff.write_new(&pages, &path)?;
    Ok(Scanner::from_file(&path)?)
}

impl Scenario {
    pub(super) fn check_file_groups(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let group = ViewportId::from_hash_of(NEXT_GROUP);
        let document = self.workspace.document();
        let pages = document.pages();
        match self.step {
            3 => {
                ensure!(
                    self.workspace
                        .configure_flatbed_series(60, std::num::NonZeroU32::new(4)),
                    "File source unavailable"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::N);
            }
            4 | 10 | 16 => {
                ensure!(
                    pages.iter().all(|p| p.tiff_group().is_none()),
                    "Imported disclosure choice"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::J);
            }
            5 | 11 | 17 => {
                check_center(input, NEXT_GROUP)?;
                ensure!(
                    self.workspace.series().is_some_and(|s| s.paused()),
                    "Timer still running"
                );
                if self.step == 11 {
                    self.enter_text(NEXT_GROUP, SHARED);
                } else if self.step == 17 {
                    self.send_to(NEXT_GROUP, Modifiers::ALT, Key::G);
                } else {
                    self.send_to(NEXT_GROUP, Modifiers::ALT, Key::F);
                }
            }
            6 => self.capture(ctx, "ungrouped", group),
            7 | 13 | 22 => self.send_to(NEXT_GROUP, Modifiers::ALT, Key::A),
            8 | 14 | 23 => {
                let series = self.workspace.series().expect("Series ended early");
                ensure!(
                    !input.viewports.contains_key(&group) && series.paused(),
                    "Apply did not keep timer paused"
                );
                let expected = match self.step {
                    8 => CaptureGroup::Ungrouped,
                    14 => CaptureGroup::Named(scanna::GroupName::new(SHARED).unwrap()),
                    _ => CaptureGroup::FromSource,
                };
                ensure!(
                    series.profile().capture_group() == expected,
                    "Wrong group after step {}",
                    self.step
                );
                if self.step == 23 {
                    self.capture(ctx, "source-summary", ViewportId::ROOT);
                }
            }
            9 | 15 | 24 => self.send_main(input, Modifiers::NONE, Key::Enter),
            12 => self.capture(ctx, "named", group),
            18 => self.capture(ctx, "future-groups", group),
            19 => self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Escape),
            20 => {
                ensure!(
                    input.viewports.contains_key(&group)
                        && self
                            .workspace
                            .series()
                            .is_some_and(|s| s.paused() && s.profile().group == SHARED),
                    "Dismissing the group list changed the pending edit"
                );
                self.send_to(NEXT_GROUP, Modifiers::ALT, Key::F);
            }
            21 => self.capture(ctx, "from-file", group),
            25 => {
                ensure!(
                    self.workspace.series().is_none(),
                    "Series did not end after four captures"
                );
                ensure!(
                    pages.iter().map(Page::group).eq([
                        Some(FIRST),
                        Some(SECOND),
                        None,
                        None,
                        Some(SHARED),
                        Some(SHARED),
                        Some(FIRST),
                        Some(SECOND),
                    ]),
                    "Earlier names changed or source names were lost"
                );
                self.capture(ctx, "finished", ViewportId::ROOT);
            }
            26 => self.send_main(input, command, Key::A),
            27 => self.send_main(input, command, Key::G),
            28 => {
                check_center(input, GROUP)?;
                self.capture(ctx, "group-pages", ViewportId::from_hash_of(GROUP));
            }
            29 => self.send_to(GROUP, Modifiers::ALT, Key::G),
            30 | 31 => self.send_to(GROUP, Modifiers::NONE, Key::ArrowDown),
            32 => self.capture(ctx, "existing", ViewportId::from_hash_of(GROUP)),
            33 | 35 => self.send_to(GROUP, Modifiers::NONE, Key::Enter),
            34 => {
                ensure!(
                    document.group_counts() == [(FIRST, 2), (SECOND, 2), (SHARED, 2)],
                    "Picking a name changed the pages before confirmation"
                );
                self.capture(ctx, "chosen", ViewportId::from_hash_of(GROUP));
            }
            36 => {
                ensure!(
                    document.group_counts() == [(SHARED, 8)]
                        && !input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(GROUP)),
                    "Confirmation did not apply the existing group"
                );
                self.send_main(input, command, Key::Z);
            }
            37 => {
                ensure!(
                    document.group_counts() == [(FIRST, 2), (SECOND, 2), (SHARED, 2)]
                        && pages[2..4].iter().all(|page| page.group().is_none()),
                    "Undo did not restore the original groups"
                );
                self.capture(ctx, "restored", ViewportId::ROOT);
            }
            38 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected file group step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

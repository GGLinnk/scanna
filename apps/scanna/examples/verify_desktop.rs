//! Exercises real native viewports with scripted, process-local egui events.
#![forbid(unsafe_code)]

#[path = "verify_desktop/airscan.rs"]
mod airscan;
#[path = "verify_desktop/batch_report.rs"]
mod batch_report;
#[path = "verify_desktop/copy_progress.rs"]
mod copy_progress;
#[path = "verify_desktop/file_groups.rs"]
mod file_groups;
#[path = "verify_desktop/filing.rs"]
mod filing;
#[path = "verify_desktop/histogram.rs"]
mod histogram;
#[cfg(target_os = "linux")]
#[path = "verify_desktop/linux.rs"]
mod linux;
#[path = "verify_desktop/menus.rs"]
mod menus;
#[path = "verify_desktop/orientation.rs"]
mod orientation;
#[path = "verify_desktop/page_copies.rs"]
mod page_copies;
#[path = "verify_desktop/recognition.rs"]
mod recognition;
#[path = "verify_desktop/save_conflict.rs"]
mod save_conflict;
#[path = "verify_desktop/scan_area.rs"]
mod scan_area;
#[path = "../tests/fixtures/airscan.rs"]
mod service;
#[path = "verify_desktop/tiff_groups.rs"]
mod tiff_groups;
#[cfg(windows)]
#[path = "verify_desktop/windows.rs"]
mod windows;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand, ViewportId};
use scanna_app::desktop::{MIN_WINDOW_SIZE, WINDOW_SIZE, Workspace};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(90);
const SETTLE_FRAMES: usize = 4;
const ANALYZE: &str = "Analyze page";
const MODEL: &str = "Open ONNX model";
const PROFILES: &str = "Profiles and devices";
const GROUP: &str = "Group pages";
const NEXT_GROUP: &str = "Group for next scans";
const FINDER: &str = "Select group";
const RECEIPTS: &str = "Receipts for October 2026";
const SELECT: &str = "Select pages";
const MOVE: &str = "Move pages";
const PRINT: &str = "Print document";
const READING: &str = "Recognized text";
const SEARCHABLE: &str = "Export searchable PDF";
const TEXT_EXPORT: &str = "Export text";
const CONFIRM: &str = "Close document";
const SECRET: &str = "scanna-synthetic-test";
const SECURE_BATCH: &str = "Save protected PDFs";
const SECURE: &str = "Save protected PDF";
const PROTECT: &str = "Password-protected PDF";
const EXPORT: &str = "Export document";
const IMPORT: &str = "Import images";
const AUTHORITIES: &str = "Open AirScan authority list";
const CALIBRATION: &str = "Open scanner color profile";
const FILE_SOURCE: &str = "Choose scanner image";
const READER: &str = "Choose OCR program";
const PROGRAM: &str = "Choose post-save program";
const OUTPUT: &str = "Profile output folder";
type ChildKey = Arc<Mutex<Option<(ViewportId, Event)>>>;

/// Discards host input before egui computes focus, shortcuts and pointer state.
struct ScriptedChildren(ChildKey);

impl egui::plugin::Plugin for ScriptedChildren {
    fn debug_name(&self) -> &'static str {
        "scripted child input"
    }

    fn input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id == ViewportId::ROOT {
            return;
        }
        input.events.clear();
        input.dropped_files.clear();
        input.hovered_files.clear();
        input.focused = true;
        let mut pending = self.0.lock().unwrap();
        let Some((_, event)) = pending.take_if(|(id, _)| *id == input.viewport_id) else {
            return;
        };
        if let Event::Key { key, modifiers, .. } = event {
            input.events.push(Event::ModifiersChanged(modifiers));
            input.events.push(event);
            input.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers,
            });
            input.events.push(Event::ModifiersChanged(Modifiers::NONE));
        } else {
            input.events.push(event);
        }
    }
}

#[test]
fn child_input_discards_unscripted_edits_without_stealing_another_windows_event() {
    use egui::plugin::Plugin;

    let ctx = egui::Context::default();
    let group = ViewportId::from_hash_of(GROUP);
    let mut script = ScriptedChildren(Arc::new(Mutex::new(Some((
        group,
        Event::Text(RECEIPTS.into()),
    )))));
    let mut input = egui::RawInput {
        viewport_id: ViewportId::from_hash_of(SELECT),
        events: vec![Event::Text("unexpected".into())],
        ..Default::default()
    };
    script.input_hook(&ctx, &mut input);
    assert!(input.events.is_empty());
    input.viewport_id = group;
    input.events.push(Event::Key {
        key: Key::Backspace,
        physical_key: None,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    script.input_hook(&ctx, &mut input);
    assert_eq!(input.events, [Event::Text(RECEIPTS.into())]);
    script.input_hook(&ctx, &mut input);
    assert!(input.events.is_empty());
}

#[derive(Parser)]
struct Arguments {
    /// Use a private Windows desktop, a headless Linux display or a dedicated macOS session.
    #[arg(long, required = true)]
    isolated_desktop: bool,
    /// Output folder for images of the synthetic session.
    output: PathBuf,
    /// Limit verification to the series and TIFF group sharing workflow.
    #[arg(long)]
    tiff_groups: bool,
    /// Check only a private loopback AirScan feeder and its two setting profiles.
    #[arg(long, conflicts_with = "tiff_groups")]
    airscan: bool,
    /// Limit verification to the physical size editor and a two-page series.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan"])]
    scan_area: bool,
    /// Inspect the local reader menu and the system language diagnostic.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area"])]
    ocr_languages: bool,
    /// File a series by group, inspect a partial export and retry in a fresh directory.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages"])]
    batch_report: bool,
    /// Keep a numbered copy, reject an intervening edit and replace a reviewed file.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report"])]
    save_conflict: bool,
    /// Save a TIFF at each manual pause and verify the next scan is independent.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict"])]
    page_copies: bool,
    /// Orient a mixed series in both directions, undo each turn and save a portrait PDF.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies"])]
    page_orientation: bool,
    /// Compare the red channel across both crops of a 16-bit spread.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies", "page_orientation"])]
    histogram: bool,
    /// Change the treatment of existing TIFF groups during a timed series.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies", "page_orientation", "histogram"])]
    file_groups: bool,
    /// Open the six menus by keyboard and compare the Page menu after a pointer click.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies", "page_orientation", "histogram", "file_groups"])]
    menus: bool,
    /// Read image copies and inspect the live report before the feeder closes.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies", "page_orientation", "histogram", "file_groups", "menus"])]
    copy_progress: bool,
    /// Edit a filename and resolve independent folder and template warnings.
    #[arg(long, conflicts_with_all = ["tiff_groups", "airscan", "scan_area", "ocr_languages", "batch_report", "save_conflict", "page_copies", "page_orientation", "histogram", "file_groups", "menus", "copy_progress"])]
    filing: bool,
    /// Use the smallest supported window.
    #[arg(long)]
    compact: bool,
}

#[test]
fn a_destination_alone_cannot_start_a_native_scenario() {
    assert!(Arguments::try_parse_from(["verify_desktop", "frames"]).is_err());
    let args =
        Arguments::try_parse_from(["verify_desktop", "--isolated-desktop", "frames"]).unwrap();
    assert!(args.isolated_desktop);
}

#[derive(Debug)]
struct FixtureDrop(PathBuf);

impl egui::DroppedFile for FixtureDrop {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> std::result::Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

struct Scenario {
    workspace: Workspace,
    output: PathBuf,
    fixture: tempfile::TempDir,
    started: Instant,
    step: usize,
    source_step: usize,
    print_step: usize,
    book_step: usize,
    reading_step: usize,
    correction_step: usize,
    delivery_frames: usize,
    correction: String,
    protection_parent: Option<egui::Pos2>,
    original: Option<PathBuf>,
    ordered_pages: Vec<PathBuf>,
    compact: bool,
    tiff_groups: bool,
    batch_report: bool,
    save_conflict: bool,
    page_copies: bool,
    page_orientation: bool,
    histogram: bool,
    file_groups: bool,
    menus: bool,
    copy_gate: Option<Sender<()>>,
    airscan: bool,
    scan_area: bool,
    ocr_languages: bool,
    filing: bool,
    child_key: ChildKey,
    idle: usize,
    released: Option<Key>,
    captures: Vec<(String, Receiver<image::ImageResult<()>>)>,
    done: Sender<Result<()>>,
    finished: bool,
}

/// Checks the index stripes on each sample face, including the first after a group change.
fn check_duplex_backs(pages: &[scanna::Page], turned: bool) -> Result<()> {
    ensure!(pages.len() == 8, "Unexpected number of duplex faces");
    for (index, page) in pages.iter().enumerate() {
        let image = page.render()?.into_rgb8();
        let side = index % 4;
        let rotated = turned && side % 2 == 1;
        ensure!(
            image.dimensions() == (1320, 820) && page.group() == (index >= 4).then_some(RECEIPTS),
            "Face {} changed size or group",
            index + 1
        );
        for stripe in 0..4 {
            let x = 140 + 96 * stripe;
            let marker = |x, y| image.get_pixel(x, y).0 == [22, 102, 168];
            let present = stripe as usize <= side;
            ensure!(
                marker(x, 666) == (present && !rotated)
                    && marker(1319 - x, 153) == (present && rotated),
                "Face {} has the wrong index or orientation",
                index + 1
            );
        }
    }
    Ok(())
}

fn check_mixed_feeder(pages: &[scanna::Page]) -> Result<()> {
    use scanna::SheetSide::{Back, Front};
    ensure!(
        pages.len() == 6
            && pages
                .iter()
                .filter_map(scanna::Page::sheet_side)
                .eq([Front, Front, Back, Front, Front, Back]),
        "Retained sides changed after a document edit"
    );
    ensure!(
        pages.iter().map(|page| page.name()).eq([
            "Sheet 1 · Front",
            "Sheet 2 · Front",
            "Sheet 2 · Back",
            "Sheet 3 · Front",
            "Sheet 4 · Front",
            "Sheet 4 · Back",
        ]) && pages
            .iter()
            .map(scanna::Page::source_is_blank)
            .eq([false, true, false, true, false, false]),
        "Duplex filtering changed the fronts or removed a printed back"
    );
    Ok(())
}

fn check_center(input: &egui::RawInput, title: &str) -> Result<()> {
    let owner = if matches!(title, OUTPUT | PROGRAM | READER | CALIBRATION | AUTHORITIES) {
        ViewportId::from_hash_of(PROFILES)
    } else if title == MODEL {
        ViewportId::from_hash_of(ANALYZE)
    } else {
        ViewportId::ROOT
    };
    ensure!(
        input
            .viewports
            .contains_key(&ViewportId::from_hash_of(title)),
        "Missing {title} window"
    );
    compare_center(input, title, screen_center(input, owner))
}

fn screen_center(input: &egui::RawInput, id: ViewportId) -> Option<egui::Pos2> {
    let info = input.viewports.get(&id)?;
    Some(info.outer_rect.or(info.inner_rect)?.center() * info.native_pixels_per_point.unwrap_or(1.))
}
fn compare_center(input: &egui::RawInput, title: &str, parent: Option<egui::Pos2>) -> Result<()> {
    ensure!(
        input
            .viewports
            .contains_key(&ViewportId::from_hash_of(title)),
        "Missing {title} window"
    );
    let child = screen_center(input, ViewportId::from_hash_of(title));
    if let (Some(a), Some(b)) = (parent, child) {
        println!("{title} center compared to parent {a:?} {b:?}");
        ensure!(
            a.distance(b) <= 2.,
            "{title} is offset by {:.1} pixels",
            a.distance(b)
        );
    } else {
        ensure!(!cfg!(windows), "Native window bounds missing for {title}");
        println!("Window positions unavailable for {title}");
    }
    Ok(())
}

impl Scenario {
    fn send_to(&self, title: &str, mods: Modifiers, key: Key) {
        *self.child_key.lock().unwrap() = Some((
            ViewportId::from_hash_of(title),
            Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: mods,
            },
        ));
    }

    fn enter_text(&self, window: &str, value: &str) {
        *self.child_key.lock().unwrap() =
            Some((ViewportId::from_hash_of(window), Event::Text(value.into())));
    }

    fn fill_test_password(&self) {
        *self.child_key.lock().unwrap() = Some((
            ViewportId::from_hash_of(PROTECT),
            Event::Text(SECRET.into()),
        ));
    }

    fn finish_captures(&mut self) -> Result<bool> {
        for (name, capture) in self.captures.drain(..) {
            capture
                .recv_timeout(Duration::from_secs(3))
                .with_context(|| format!("Missing native frame {name}"))??;
        }
        Ok(true)
    }

    fn capture(&mut self, ctx: &egui::Context, name: &str, window: ViewportId) {
        let path = self.output.join(format!("{name}.png"));
        let (sender, receiver) = mpsc::channel();
        self.captures.push((name.to_owned(), receiver));
        ctx.send_viewport_cmd_to(
            window,
            ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                let rgba: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                let saved = image::save_buffer(
                    path,
                    &rgba,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                );
                let _ = sender.send(saved);
            })),
        );
    }

    fn send_main(&mut self, input: &mut egui::RawInput, modifiers: Modifiers, key: Key) {
        input.events.push(Event::ModifiersChanged(modifiers));
        input.events.push(Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        });
        self.released = Some(key);
    }

    fn check_book(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let pages = self.workspace.document().pages();
        let folder = self.fixture.path().join("Receipts");
        let destination = folder.join("Scanna.pdf");
        match self.book_step {
            0 => {
                self.workspace.set_file_directory(folder);
                self.send_main(input, command, Key::S);
            }
            1 => {
                check_center(input, EXPORT)?;
                self.send_main(input, command | Modifiers::SHIFT, Key::B);
            }
            2 => self.capture(ctx, "book-areas", ViewportId::ROOT),
            3 => self.send_to(EXPORT, Modifiers::NONE, Key::Enter),
            4 => {
                ensure!(
                    !destination.exists(),
                    "A stale destination saved the uncropped image"
                );
                self.send_main(input, Modifiers::NONE, Key::PageUp);
            }
            5 => {
                ensure!(
                    self.workspace.document().selection() == Some(0),
                    "Cannot leave framed page"
                );
                ensure!(
                    self.workspace.document().output_views().count() == 3,
                    "Navigation lost the crops"
                );
                self.capture(ctx, "book-away", ViewportId::ROOT);
            }
            6 => self.send_main(input, Modifiers::NONE, Key::PageDown),
            7 => self.send_main(input, Modifiers::ALT, Key::P),
            8 => self.send_main(input, Modifiers::NONE, Key::N),
            9 => self.send_main(input, command, Key::R),
            10 => {
                ensure!(pages[1].dimensions() == [820, 1320], "Book turn failed");
                ensure!(
                    pages[1].areas().1 == scanna::AreaIndex(1),
                    "Active area changed"
                );
                self.capture(ctx, "book-turned", ViewportId::ROOT);
            }
            11 => self.capture(ctx, "export-changed", ViewportId::from_hash_of(EXPORT)),
            12 => self.send_to(EXPORT, Modifiers::ALT, Key::U),
            13 => {
                ensure!(
                    !destination.exists(),
                    "Refreshing crops also submitted the file"
                );
                self.capture(ctx, "export-updated", ViewportId::from_hash_of(EXPORT));
            }
            14 => self.send_to(EXPORT, Modifiers::NONE, Key::Enter),
            15 => {
                let pdf = lopdf::Document::load(&destination)?;
                ensure!(pdf.get_pages().len() == 3, "Export ignored the framed page");
                std::fs::copy(&destination, self.output.join("book-before-split.pdf"))?;
                self.workspace
                    .set_file_directory(self.fixture.path().to_owned());
                println!(
                    "Verified three output pages after navigating and updating an open export"
                );
            }
            16 | 19 => {
                ensure!(pages.len() == 2, "Wrong page count before splitting");
                self.send_main(input, command | Modifiers::SHIFT, Key::X);
            }
            17 | 20 => {
                ensure!(pages.len() == 3, "The numbered crops were lost");
                ensure!(pages[0].dimensions() == [1320, 820], "Another page changed");
                ensure!(
                    pages[1..].iter().all(|p| p.dimensions() == [820, 660]),
                    "Incorrect book areas"
                );
                if self.book_step == 17 {
                    self.capture(ctx, "book-split", ViewportId::ROOT);
                } else {
                    self.send_main(input, command, Key::Z);
                }
            }
            18 | 21 | 22 => self.send_main(input, command, Key::Z),
            23 => {
                ensure!(
                    pages.len() == 2 && pages.iter().all(|p| p.dimensions() == [1320, 820]),
                    "Book undo failed"
                );
                println!(
                    "Verified book areas through rotation, splitting, undo and a second split"
                );
                self.send_main(input, Modifiers::ALT, Key::T);
            }
            24 => self.capture(ctx, "tools-menu", ViewportId::ROOT),
            25 => self.send_main(input, Modifiers::NONE, Key::Escape),
            26 => return Ok(true),
            _ => anyhow::bail!("Unexpected book step"),
        }
        self.book_step += 1;
        Ok(false)
    }

    fn check_corrections(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let id = ViewportId::from_hash_of(READING);
        let pdf_path = self.fixture.path().join("Scanna searchable.pdf");
        let text_path = self.fixture.path().join("Scanna.txt");
        let (_, text) = self
            .workspace
            .recognized_page()
            .context("No reading to correct")?;
        let corrected = self
            .workspace
            .document()
            .output_views()
            .filter(|view| view.corrected_text().is_some())
            .count();
        match self.correction_step {
            0 => {
                self.correction = text.replace("42871", "90210");
                ensure!(self.correction.contains("90210"), "Missing source number");
                self.send_to(READING, Modifiers::ALT, Key::E);
            }
            1 | 6 => self.send_to(READING, command, Key::A),
            2 => self.enter_text(READING, "Wrong layout"),
            3 => self.send_to(READING, Modifiers::ALT, Key::A),
            4 => {
                ensure!(
                    text == "Wrong layout" && corrected == 0,
                    "Invalid draft changed the document"
                );
                self.capture(ctx, "ocr-invalid", id);
            }
            5 => self.send_to(READING, Modifiers::ALT, Key::E),
            7 => self.enter_text(
                READING,
                &self.correction.replace("The quick brown fox", "Two words"),
            ),
            8 => self.send_to(READING, Modifiers::ALT, Key::A),
            9 => {
                ensure!(
                    corrected == 0 && text.contains("Two words") && text.contains("90210"),
                    "An incompatible line changed the document or discarded the draft"
                );
                self.capture(ctx, "ocr-line-error", id);
            }
            10 => self.send_to(READING, Modifiers::ALT, Key::L),
            11 => {
                ensure!(text == self.correction, "Reset changed another line");
                self.capture(ctx, "ocr-line-reset", id);
            }
            12 => {
                ensure!(
                    text == self.correction,
                    "Correction did not reach the editor"
                );
                self.workspace
                    .set_file_directory(self.fixture.path().to_owned());
                self.send_main(input, Modifiers::ALT, Key::F);
            }
            13 => self.capture(ctx, "ocr-file-menu", ViewportId::ROOT),
            14 => self.send_main(input, Modifiers::NONE, Key::B),
            15 => {
                check_center(input, SEARCHABLE)?;
                self.send_to(READING, Modifiers::ALT, Key::A);
            }
            16 => {
                ensure!(
                    corrected == 1,
                    "The correction did not stay on the first output"
                );
                self.capture(ctx, "ocr-applied", id);
            }
            17 => self.send_to(SEARCHABLE, Modifiers::NONE, Key::Enter),
            18 => {
                ensure!(!pdf_path.exists(), "A stale destination saved old text");
                self.send_to(SEARCHABLE, Modifiers::ALT, Key::U);
            }
            19 => self.send_to(SEARCHABLE, Modifiers::NONE, Key::Enter),
            20 => {
                let pdf = lopdf::Document::load(&pdf_path).context("No corrected PDF")?;
                let first = pdf.extract_text(&[1])?;
                ensure!(
                    pdf.get_pages().len() == 6
                        && first.contains("90210")
                        && !first.contains("42871"),
                    "Unexpected corrected PDF text {first}"
                );
                ensure!(
                    !pdf.extract_text(&[2, 3, 4, 5, 6])?.contains("90210"),
                    "A second page received the correction"
                );
                std::fs::copy(&pdf_path, self.output.join("ocr-corrected.pdf"))?;
                self.send_main(input, Modifiers::ALT, Key::F);
            }
            21 => self.send_main(input, Modifiers::NONE, Key::T),
            22 => {
                check_center(input, TEXT_EXPORT)?;
                self.send_to(TEXT_EXPORT, Modifiers::NONE, Key::Enter);
            }
            23 => {
                let exported = std::fs::read_to_string(&text_path)?;
                ensure!(
                    exported.split('\x0c').count() == 6
                        && exported.starts_with(&self.correction)
                        && exported.matches("90210").count() == 1,
                    "Unexpected corrected text"
                );
                std::fs::copy(&text_path, self.output.join("ocr-corrected.txt"))?;
                self.send_to(READING, Modifiers::ALT, Key::O);
            }
            24 => {
                ensure!(
                    corrected == 0 && text.contains("42871"),
                    "Automatic recognition not restored"
                );
                self.send_main(input, command, Key::Z);
            }
            25 => {
                ensure!(corrected == 1, "Undo did not recover the correction");
                self.send_main(input, command, Key::Z);
            }
            26 => {
                ensure!(
                    corrected == 0 && self.workspace.document().output_views().count() == 6,
                    "Undo crossed the page edit"
                );
                println!(
                    "Reopened corrected six-page PDF and text exports and verified restoration and undo"
                );
                self.correction = text.replace("42871", "42 871");
                self.send_to(READING, Modifiers::ALT, Key::E);
            }
            27 => self.send_to(READING, command, Key::A),
            28 => self.enter_text(READING, &self.correction),
            29 => self.send_to(READING, Modifiers::ALT, Key::A),
            30 => {
                let first = self
                    .workspace
                    .document()
                    .output_views()
                    .next()
                    .and_then(|view| view.corrected_text())
                    .context("The corrected number is missing")?;
                ensure!(
                    corrected == 1 && text.contains("42 871") && first.text() == text,
                    "Spacing correction did not reach the document"
                );
                self.capture(ctx, "ocr-spaced", id);
            }
            31 => self.send_main(input, command, Key::Z),
            32 => {
                ensure!(
                    corrected == 0 && self.workspace.document().output_views().count() == 6,
                    "Spacing undo changed the page layout"
                );
                println!("Verified line recovery, spacing corrections and undo on a rotated page");
                return Ok(true);
            }
            _ => anyhow::bail!("Unexpected correction step"),
        }
        self.correction_step += 1;
        Ok(false)
    }

    fn check_reading(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let id = ViewportId::from_hash_of(READING);
        if self.reading_step == 22 && !self.check_corrections(ctx, input, command)? {
            return Ok(false);
        }
        let view = self.workspace.recognized_page();
        let Some((number, text)) = view else {
            match self.reading_step {
                9 => self.send_main(input, command, Key::A),
                10 => self.send_main(input, Modifiers::NONE, Key::Delete),
                11 => {
                    ensure!(
                        self.workspace.document().pages().is_empty(),
                        "The selection still has pages"
                    );
                    self.send_main(input, command | Modifiers::SHIFT, Key::T);
                }
                28 => self.send_main(input, command, Key::Z),
                29 => {
                    ensure!(
                        self.workspace.document().output_views().count() == 5,
                        "Undo lost a source"
                    );
                    println!("Verified reading navigation, correction, refresh and crop undo");
                    return Ok(true);
                }
                _ => anyhow::bail!("Missing reading at step {}", self.reading_step),
            }
            self.reading_step += 1;
            return Ok(false);
        };
        let page = number.index();
        match self.reading_step {
            0 => {
                check_center(input, READING)?;
                ensure!(page == 0 && text.contains("Scanna"), "Missing first page");
                self.capture(ctx, "ocr", id);
            }
            1 => self.send_to(READING, Modifiers::ALT, Key::E),
            2 => self.send_to(READING, command, Key::A),
            3 => self.enter_text(READING, "Corrected first page"),
            4 => {
                ensure!(text == "Corrected first page", "Text correction was lost");
                self.send_to(READING, Modifiers::ALT, Key::ArrowRight);
            }
            5 => {
                ensure!(page == 1 && !text.contains("Corrected"), "Page mix-up");
                self.send_to(READING, Modifiers::ALT, Key::ArrowLeft);
            }
            6 => {
                ensure!(
                    page == 0 && text.contains("Corrected"),
                    "Page edit lost on return"
                );
                self.send_main(input, command | Modifiers::SHIFT, Key::B);
            }
            7 => {
                ensure!(
                    self.workspace.document().output_views().count() == 6,
                    "Missing spread"
                );
                self.capture(ctx, "ocr-changed", id);
            }
            8 => self.send_to(READING, Modifiers::NONE, Key::Escape),
            12 => {
                check_center(input, READING)?;
                ensure!(text == "Corrected first page", "Missing edited reading");
                self.capture(ctx, "ocr-empty", id);
                self.send_to(READING, Modifiers::ALT, Key::U);
            }
            13 => {
                ensure!(text == "Corrected first page", "Empty refresh lost edits");
                self.send_main(input, command, Key::Z);
            }
            14 => {
                ensure!(
                    self.workspace.document().output_views().count() == 6,
                    "Undo did not restore the spread"
                );
                println!("Reopened edited text without source pages and restored the document");
                self.send_main(input, command, Key::D);
            }
            15 => self.send_main(input, command | Modifiers::SHIFT, Key::T),
            16 => {
                ensure!(text.contains("Corrected"), "Repeated command erased edits");
                self.send_to(READING, Modifiers::ALT, Key::U);
            }
            17 => self.capture(ctx, "ocr-replace", id),
            18 => self.send_to(READING, Modifiers::ALT, Key::K),
            19 => {
                ensure!(text.contains("Corrected"), "Keep edits failed");
                self.send_to(READING, Modifiers::ALT, Key::U);
            }
            20 => self.send_to(READING, Modifiers::ALT, Key::R),
            21 => {
                ensure!(
                    !text.contains("Corrected"),
                    "The new reading did not replace edits"
                );
                self.capture(ctx, "ocr-refreshed", id);
            }
            22..=26 => self.send_to(READING, Modifiers::ALT, Key::ArrowRight),
            27 => {
                ensure!(page == 5, "The sixth output page is unreachable");
                self.send_to(READING, Modifiers::NONE, Key::Escape);
            }
            _ => anyhow::bail!("Unexpected reading step"),
        }
        self.reading_step += 1;
        Ok(false)
    }

    fn check_print(
        &mut self,
        ctx: &egui::Context,
        input: &egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let window = ViewportId::from_hash_of(PRINT);
        let count = self.workspace.print_page_count();
        if count.is_some_and(|count| count > 0) && !self.workspace.print_preview_ready() {
            return Ok(false);
        }
        let source = self
            .workspace
            .print_preview_page()
            .map(|view| view.source.index());
        match self.print_step {
            0 => {
                check_center(input, PRINT)?;
                ensure!(count == Some(5), "Unexpected initial print count {count:?}");
                self.capture(ctx, "print", window);
            }
            1 => self.send_to(PRINT, Modifiers::ALT, Key::R),
            2 => self.enter_text(PRINT, "1, 6"),
            3 => {
                ensure!(
                    count == Some(0) && source.is_none() && !self.workspace.print_preview_ready(),
                    "An invalid range kept the previous preview"
                );
                self.capture(ctx, "print-range-error", window);
            }
            4 => self.send_to(PRINT, command, Key::A),
            5 => self.enter_text(PRINT, "5, 1, 3-5"),
            6 => {
                ensure!(count == Some(4), "Wrong print range count {count:?}");
                self.capture(ctx, "print-range", window);
            }
            7 => self.send_to(PRINT, Modifiers::ALT, Key::ArrowRight),
            8 => {
                let page = self
                    .workspace
                    .print_preview_page()
                    .context("Range preview unavailable")?;
                ensure!(
                    page.source.index() == 2,
                    "Range preview included the omitted second page"
                );
                self.capture(ctx, "print-next", window);
            }
            9 => self.send_to(PRINT, Modifiers::ALT, Key::V),
            10 => {
                ensure!(
                    source == Some(2),
                    "Enlarging the preview changed its source"
                );
                self.capture(ctx, "print-enlarged", window);
            }
            11 => self.send_to(PRINT, Modifiers::NONE, Key::PageDown),
            12 => self.capture(ctx, "print-scrolled", window),
            13 => self.send_to(PRINT, Modifiers::NONE, Key::PageUp),
            14 => self.send_to(PRINT, Modifiers::ALT, Key::ArrowLeft),
            15 => {
                ensure!(
                    source == Some(0),
                    "Previous page did not return to the first source"
                );
                self.send_to(PRINT, Modifiers::ALT, Key::C);
            }
            16 => {
                ensure!(
                    count == Some(1) && source == self.workspace.document().selection(),
                    "Current page preview differs from the main page"
                );
                self.capture(ctx, "print-current", window);
            }
            17 => self.send_to(PRINT, Modifiers::ALT, Key::A),
            18 => {
                ensure!(
                    count == Some(5) && source == Some(0),
                    "All did not restore the full document"
                );
                self.send_to(PRINT, Modifiers::ALT, Key::G);
            }
            19 => {
                ensure!(count == Some(2), "Wrong Book print count {count:?}");
                ensure!(
                    self.workspace
                        .print_preview_page()
                        .is_some_and(|view| view.page.group() == Some("Book")),
                    "Group preview included another group"
                );
                self.capture(ctx, "print-group", window);
            }
            20 => {
                ensure!(
                    self.workspace.document().pages().len() == 5,
                    "Print changed the document"
                );
                println!(
                    "Verified live print preview, range navigation, enlargement and current source"
                );
                println!(
                    "Verified print ranges, invalid input and a two-page group without submission"
                );
                return Ok(true);
            }
            _ => anyhow::bail!("Unexpected print step"),
        }
        self.print_step += 1;
        Ok(false)
    }

    fn advance(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) -> Result<bool> {
        ensure!(
            self.started.elapsed() < TIMEOUT,
            "Desktop check timed out at step {}",
            self.step
        );
        // All input belongs to this isolated workspace. Never forward events to other apps.
        input.events.clear();
        input.dropped_files.clear();
        input.hovered_files.clear();
        input.focused = true;
        if let Some(key) = self.released.take() {
            input.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            input.events.push(Event::ModifiersChanged(Modifiers::NONE));
            return Ok(false);
        }
        if self.workspace.busy() && !self.inspecting_copies() {
            self.idle = 0;
            return Ok(false);
        }
        self.idle += 1;
        if self.idle < SETTLE_FRAMES {
            return Ok(false);
        }
        self.idle = 0;
        let command = Modifiers::COMMAND
            | if cfg!(target_os = "macos") {
                Modifiers::MAC_CMD
            } else {
                Modifiers::CTRL
            };
        if self.copy_gate.is_some() && self.step >= 3 {
            return self.check_copy_progress(ctx, input, command);
        }
        if self.menus && self.step >= menus::FIRST_STEP {
            return self.check_menus(ctx, input, command);
        }
        if self.batch_report && self.step >= 4 {
            return self.check_batch_report(ctx, input, command);
        }
        if self.page_copies && self.step >= 3 {
            return self.check_page_copies(ctx, input, command);
        }
        if self.filing && self.step >= 3 {
            return self.check_filing(ctx, input, command);
        }
        if self.ocr_languages && self.step >= 3 {
            return self.check_languages(ctx, input, command);
        }
        if self.scan_area && self.step >= 3 {
            return self.check_scan_area(ctx, input, command);
        }
        if self.airscan && self.step >= 3 {
            return self.check_airscan(ctx, input, command);
        }
        if self.file_groups && self.step >= 3 {
            return self.check_file_groups(ctx, input, command);
        }
        if self.histogram && self.step >= 3 {
            return self.check_histogram(ctx, input, command);
        }
        if self.page_orientation && self.step >= 7 {
            return self.check_orientation(ctx, input, command);
        }
        if self.save_conflict && self.step >= 7 {
            return self.check_save_conflict(ctx, input, command);
        }
        if self.tiff_groups && self.step >= 7 {
            return self.check_tiff_groups(ctx, input, command);
        }
        let root = ViewportId::ROOT;
        let pages = self.workspace.document().pages();
        let action = match self.step {
            0 => Some((Modifiers::ALT, Key::V)),
            1 => Some((Modifiers::NONE, if self.compact { Key::L } else { Key::D })),
            2 => {
                let expected = if self.compact {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                };
                ensure!(ctx.theme() == expected, "Appearance mnemonic failed");
                self.capture(ctx, "start", root);
                None
            }
            3 => Some((command | Modifiers::SHIFT, Key::N)),
            4 => {
                ensure!(
                    self.workspace.series_pages() == Some(1)
                        && self.workspace.active_scan().is_none()
                        && self.delivery_frames == SETTLE_FRAMES,
                    "First capture or transfer progress missing"
                );
                Some((Modifiers::NONE, Key::Enter))
            }
            5 => {
                ensure!(
                    self.workspace.series_pages() == Some(2),
                    "Enter did not capture exactly one extra page"
                );
                Some((command, Key::Enter))
            }
            6 => {
                ensure!(
                    self.workspace.series_pages().is_none() && pages.len() == 2,
                    "Series did not finish"
                );
                self.capture(ctx, "workspace", root);
                None
            }
            7 => {
                if !self.check_book(ctx, input, command)? {
                    return Ok(false);
                }
                Some((Modifiers::ALT, Key::P))
            }
            8 => {
                self.capture(ctx, "page-menu", root);
                None
            }
            9 => Some((Modifiers::NONE, Key::R)),
            10 => {
                ensure!(pages[1].dimensions() == [820, 1320], "Page mnemonic failed");
                Some((command, Key::Comma))
            }
            11 => {
                let profile = ViewportId::from_hash_of(PROFILES);
                ensure!(
                    input.viewports.contains_key(&profile),
                    "Missing profile window"
                );
                check_center(input, PROFILES)?;
                self.capture(ctx, "profiles", profile);
                if let Some(bounds) = input.viewports[&profile].outer_rect {
                    ctx.send_viewport_cmd_to(
                        profile,
                        ViewportCommand::OuterPosition(bounds.min + egui::vec2(48., 24.)),
                    );
                }
                Some((command, Key::A))
            }
            12 => Some((command, Key::G)),
            13 => {
                for title in [GROUP, PROFILES] {
                    ensure!(
                        input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(title)),
                        "Missing {title} window"
                    );
                }
                check_center(input, GROUP)?;
                if let (Some(profile), Some(parent)) = (
                    input.viewports[&ViewportId::from_hash_of(PROFILES)].outer_rect,
                    input.viewports[&root].outer_rect,
                ) {
                    ensure!(
                        profile.center().distance(parent.center()) > 20.,
                        "User position was overridden"
                    );
                }
                self.capture(ctx, "group", ViewportId::from_hash_of(GROUP));
                *self.child_key.lock().unwrap() =
                    Some((ViewportId::from_hash_of(GROUP), Event::Text("Book".into())));
                None
            }
            14 => {
                self.send_to(GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            15 => {
                ensure!(
                    pages.iter().all(|page| page.group() == Some("Book")),
                    "Group assignment failed"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::O);
                None
            }
            16 => {
                check_center(input, OUTPUT)?;
                self.capture(ctx, "output-folder", ViewportId::from_hash_of(OUTPUT));
                Some((command, Key::E))
            }
            17 => {
                self.capture(ctx, "adjustments", root);
                self.send_to(OUTPUT, Modifiers::NONE, Key::Enter);
                None
            }
            18 => {
                self.send_to(PROFILES, Modifiers::ALT, Key::P);
                None
            }
            19 => {
                check_center(input, PROGRAM)?;
                self.capture(ctx, "choose-program", ViewportId::from_hash_of(PROGRAM));
                None
            }
            20 => {
                self.send_to(PROGRAM, Modifiers::NONE, Key::Escape);
                None
            }
            21 => {
                self.send_to(PROFILES, Modifiers::ALT, Key::T);
                None
            }
            22 => {
                check_center(input, READER)?;
                self.capture(ctx, "choose-reader", ViewportId::from_hash_of(READER));
                self.capture(ctx, "recognition", ViewportId::from_hash_of(PROFILES));
                None
            }
            23 => {
                self.send_to(READER, Modifiers::NONE, Key::Escape);
                None
            }
            24 => {
                self.send_to(PROFILES, Modifiers::ALT, Key::C);
                None
            }
            25 => {
                check_center(input, CALIBRATION)?;
                self.capture(ctx, "color-profile", ViewportId::from_hash_of(CALIBRATION));
                self.capture(ctx, "devices", ViewportId::from_hash_of(PROFILES));
                None
            }
            26 => {
                self.send_to(CALIBRATION, Modifiers::NONE, Key::Escape);
                None
            }
            27 => {
                self.send_to(PROFILES, Modifiers::ALT, Key::H);
                None
            }
            28 => {
                check_center(input, AUTHORITIES)?;
                self.capture(
                    ctx,
                    "airscan-authorities",
                    ViewportId::from_hash_of(AUTHORITIES),
                );
                None
            }
            29 => {
                self.send_to(AUTHORITIES, Modifiers::NONE, Key::Escape);
                None
            }
            30 => Some((command | Modifiers::SHIFT, Key::O)),
            31 => {
                check_center(input, FILE_SOURCE)?;
                self.capture(ctx, "image-source", ViewportId::from_hash_of(FILE_SOURCE));
                self.send_to(FILE_SOURCE, Modifiers::NONE, Key::End);
                None
            }
            32 => {
                self.send_to(FILE_SOURCE, Modifiers::NONE, Key::Enter);
                None
            }
            33 => Some((command, Key::N)),
            34 => {
                ensure!(
                    pages.len() == 3 && pages[2].name().contains("Page 2"),
                    "Local image source failed"
                );
                Some((command, Key::Z))
            }
            35 => Some((command, Key::O)),
            36 => {
                check_center(input, IMPORT)?;
                self.capture(ctx, "open", ViewportId::from_hash_of(IMPORT));
                Some((command, Key::R))
            }
            37 => {
                ensure!(
                    pages[1].dimensions() == [1320, 820],
                    "A file window blocked the document"
                );
                self.send_to(IMPORT, command, Key::A);
                Some((command, Key::R))
            }
            38 => {
                self.send_to(IMPORT, Modifiers::NONE, Key::Enter);
                None
            }
            39 => {
                ensure!(pages.len() == 5, "Three test images did not import");
                Some((command, Key::A))
            }
            40 => Some((command, Key::S)),
            41 => {
                check_center(input, EXPORT)?;
                self.capture(ctx, "export", ViewportId::from_hash_of(EXPORT));
                Some((command | Modifiers::SHIFT, Key::S))
            }
            42 => {
                check_center(input, PROTECT)?;
                self.capture(ctx, "protection", ViewportId::from_hash_of(PROTECT));
                let id = ViewportId::from_hash_of(PROTECT);
                if let Some(bounds) = input.viewports[&id].outer_rect {
                    ctx.send_viewport_cmd_to(
                        id,
                        ViewportCommand::OuterPosition(bounds.min + egui::vec2(36., -24.)),
                    );
                }
                None
            }
            43 => {
                self.fill_test_password();
                None
            }
            44 => {
                self.send_to(PROTECT, Modifiers::NONE, Key::Enter);
                None
            }
            45 => {
                self.fill_test_password();
                None
            }
            46 => {
                self.protection_parent = screen_center(input, ViewportId::from_hash_of(PROTECT));
                self.send_to(PROTECT, Modifiers::NONE, Key::Enter);
                None
            }
            47 => {
                compare_center(input, SECURE, self.protection_parent)?;
                ensure!(
                    input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(EXPORT)),
                    "Protected export replaced the other file window"
                );
                self.capture(ctx, "save-protected", ViewportId::from_hash_of(SECURE));
                None
            }
            48 => {
                self.send_to(SECURE, Modifiers::NONE, Key::Enter);
                None
            }
            49 => {
                let bytes = std::fs::read(self.fixture.path().join("Scanna protected.pdf"))?;
                ensure!(
                    lopdf::Document::load_mem(&bytes)?.is_encrypted(),
                    "Protection lost"
                );
                let doc = lopdf::Document::load_mem_with_options(
                    &bytes,
                    lopdf::LoadOptions::with_password(SECRET),
                )?;
                ensure!(doc.get_pages().len() == 5, "Protected file lost a page");
                println!("Reopened password-protected five-page export");
                self.send_to(EXPORT, Modifiers::NONE, Key::Enter);
                None
            }
            50 => {
                let path = self.fixture.path().join("Scanna.pdf");
                let bytes = std::fs::read(&path).context("The export window did not save a PDF")?;
                ensure!(
                    bytes.starts_with(b"%PDF-")
                        && lopdf::Document::load(&path)?.get_pages().len() == 5,
                    "Incomplete exported PDF"
                );
                println!("Reopened five-page export ({} bytes)", bytes.len());
                Some((command | Modifiers::SHIFT, Key::S))
            }
            51 => {
                check_center(input, PROTECT)?;
                self.send_to(PROTECT, Modifiers::ALT, Key::G);
                None
            }
            52 => {
                self.capture(ctx, "protect-groups", ViewportId::from_hash_of(PROTECT));
                self.fill_test_password();
                None
            }
            53 => {
                self.send_to(PROTECT, Modifiers::NONE, Key::Enter);
                None
            }
            54 => {
                self.fill_test_password();
                None
            }
            55 => {
                self.protection_parent = screen_center(input, ViewportId::from_hash_of(PROTECT));
                self.send_to(PROTECT, Modifiers::NONE, Key::Enter);
                None
            }
            56 => {
                compare_center(input, SECURE_BATCH, self.protection_parent)?;
                self.capture(ctx, "save-groups", ViewportId::from_hash_of(SECURE_BATCH));
                None
            }
            57 => {
                self.send_to(SECURE_BATCH, Modifiers::NONE, Key::Enter);
                None
            }
            58 => {
                let mut counts = Vec::new();
                for file in std::fs::read_dir(self.fixture.path())? {
                    let path = file?.path();
                    if path.extension().is_none_or(|ext| ext != "pdf")
                        || path
                            .file_stem()
                            .is_some_and(|stem| stem.to_string_lossy().starts_with("Scanna"))
                    {
                        continue;
                    }
                    let data = std::fs::read(path)?;
                    ensure!(
                        lopdf::Document::load_mem(&data)?.is_encrypted(),
                        "A group was saved in cleartext"
                    );
                    let pdf = lopdf::Document::load_mem_with_options(
                        &data,
                        lopdf::LoadOptions::with_password(SECRET),
                    )?;
                    counts.push(pdf.get_pages().len());
                }
                counts.sort_unstable();
                ensure!(
                    counts == [2, 3],
                    "Incorrect protected group sizes {counts:?}"
                );
                println!("Verified encrypted groups with two and three pages");
                Some((command, Key::R))
            }
            59 => Some((command, Key::A)),
            60 => Some((command | Modifiers::SHIFT, Key::I)),
            61 => {
                check_center(input, ANALYZE)?;
                let id = ViewportId::from_hash_of(ANALYZE);
                if let Some(bounds) = input.viewports[&id].outer_rect {
                    ctx.send_viewport_cmd_to(
                        id,
                        ViewportCommand::OuterPosition(bounds.min + egui::vec2(-40., 16.)),
                    );
                }
                None
            }
            62 => {
                self.send_to(ANALYZE, Modifiers::ALT, Key::O);
                None
            }
            63 => {
                check_center(input, MODEL)?;
                self.send_to(MODEL, Modifiers::NONE, Key::End);
                None
            }
            64 => {
                self.send_to(MODEL, Modifiers::NONE, Key::Enter);
                None
            }
            65 => {
                self.send_to(ANALYZE, command, Key::Enter);
                None
            }
            66 => {
                let result: serde_json::Value =
                    serde_json::from_str(self.workspace.analysis_result())
                        .context("Missing or invalid model output")?;
                ensure!(
                    result[0]["values"]
                        .as_array()
                        .is_some_and(|values| !values.is_empty()),
                    "Empty model output"
                );
                self.capture(ctx, "analysis", ViewportId::from_hash_of(ANALYZE));
                Some((command, Key::D))
            }
            67 => Some((command | Modifiers::SHIFT, Key::T)),
            68 => {
                if !self.check_reading(ctx, input, command)? {
                    return Ok(false);
                }
                Some((command | Modifiers::SHIFT, Key::G))
            }
            69 => {
                check_center(input, "Export to folder")?;
                self.send_to("Export to folder", Modifiers::NONE, Key::Escape);
                Some((Modifiers::ALT, Key::F))
            }
            70 => {
                self.capture(ctx, "file-menu", root);
                None
            }
            71 => Some((Modifiers::NONE, Key::S)),
            72 => {
                let mut saved = 0;
                let mut groups = Vec::new();
                for entry in std::fs::read_dir(self.fixture.path())? {
                    let path = entry?.path();
                    if path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with("Scan ") && name.ends_with(".pdf"))
                    {
                        let pdf = lopdf::Document::load(&path)?;
                        if pdf.is_encrypted() {
                            let bytes = std::fs::read(path)?;
                            let group = lopdf::Document::load_mem_with_options(
                                &bytes,
                                lopdf::LoadOptions::with_password(SECRET),
                            )?;
                            groups.push(group.get_pages().len());
                            continue;
                        }
                        ensure!(pdf.get_pages().len() == 5, "Direct export lost a page");
                        saved += 1;
                    }
                }
                ensure!(
                    saved == 1,
                    "The profile folder did not receive a direct export"
                );
                groups.sort_unstable();
                ensure!(groups == [2, 3], "Filing replaced a protected group");
                println!("Reopened direct five-page profile export");
                self.capture(ctx, "filed", root);
                None
            }
            73 => Some((command, Key::P)),
            74 => {
                if !self.check_print(ctx, input, command)? {
                    return Ok(false);
                }
                None
            }
            75 => {
                self.send_to(PRINT, Modifiers::NONE, Key::Escape);
                Some((command, Key::R))
            }
            76 => {
                ensure!(
                    self.workspace.print_page_count().is_none(),
                    "Print stayed open"
                );
                input.dropped_files.push(Arc::new(FixtureDrop(
                    self.fixture.path().join("not-present.png"),
                )));
                None
            }
            77 => Some((command | Modifiers::SHIFT, Key::D)),
            78 => {
                check_center(input, "Operation details")?;
                self.capture(
                    ctx,
                    "details",
                    ViewportId::from_hash_of("Operation details"),
                );
                Some((command, Key::A))
            }
            79 => Some((command, Key::Q)),
            80 => {
                ensure!(
                    input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(CONFIRM)),
                    "Close protection failed"
                );
                check_center(input, CONFIRM)?;
                ensure!(pages.len() == 5, "Pages lost while closing");
                self.capture(ctx, "close", ViewportId::from_hash_of(CONFIRM));
                None
            }
            81 => Some((Modifiers::NONE, Key::Delete)),
            82 => {
                ensure!(
                    pages.is_empty(),
                    "Selection could not be removed with tools open"
                );
                self.workspace = Workspace::sample(ctx);
                None
            }
            83 => {
                ensure!(
                    self.workspace
                        .configure_flatbed_series(4, std::num::NonZeroU32::new(3)),
                    "Timed flatbed controls unavailable"
                );
                Some((command | Modifiers::SHIFT, Key::N))
            }
            84 => {
                ensure!(pages.len() == 1, "Timed series did not start");
                Some((command | Modifiers::SHIFT, Key::L))
            }
            85 => {
                ensure!(
                    self.workspace
                        .series()
                        .is_some_and(scanna::ScanSeries::paused),
                    "The accelerator did not pause the timer"
                );
                self.capture(ctx, "series-paused", root);
                None
            }
            86 => Some((Modifiers::NONE, Key::Enter)),
            87 => {
                ensure!(
                    self.workspace
                        .series()
                        .is_some_and(|s| s.paused() && s.captures() == 2),
                    "Manual advance must keep the timer paused"
                );
                Some((Modifiers::ALT, Key::S))
            }
            88 => {
                self.capture(ctx, "series-menu", root);
                None
            }
            89 => Some((Modifiers::NONE, Key::T)),
            90 => {
                ensure!(
                    self.workspace.series().is_some_and(|s| !s.paused()),
                    "The menu mnemonic did not resume the timer"
                );
                self.capture(ctx, "series-running", root);
                None
            }
            91 => {
                if self.workspace.series().is_some() {
                    return Ok(false);
                }
                ensure!(pages.len() == 3, "The timed series missed its stop count");
                println!("Completed three scans with a pause, a manual step and a timed resume");
                Some((command | Modifiers::SHIFT, Key::A))
            }
            92 => {
                check_center(input, SELECT)?;
                self.capture(ctx, "selection", ViewportId::from_hash_of(SELECT));
                None
            }
            93 => {
                self.enter_text(SELECT, "1,4");
                None
            }
            94 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            95 => {
                ensure!(
                    input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(SELECT)),
                    "An invalid page list closed the window"
                );
                self.capture(ctx, "selection-error", ViewportId::from_hash_of(SELECT));
                None
            }
            96 => {
                self.send_to(SELECT, command, Key::A);
                None
            }
            97 => {
                self.enter_text(SELECT, "3, 1, 3");
                None
            }
            98 => {
                self.capture(ctx, "selection-valid", ViewportId::from_hash_of(SELECT));
                None
            }
            99 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            100 => {
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(SELECT)),
                    "A corrected page list did not submit"
                );
                ensure!(
                    self.workspace.document().selection() == Some(0),
                    "Expected focus on the first marked page"
                );
                self.capture(ctx, "selected-pages", root);
                None
            }
            101 => {
                self.ordered_pages = pages
                    .iter()
                    .map(|page| page.snapshot_path().to_owned())
                    .collect();
                ensure!(
                    self.ordered_pages.len() == 3,
                    "Expected three scans before moving pages"
                );
                Some((command, Key::ArrowRight))
            }
            102 => {
                self.ordered_pages.swap(0, 1);
                ensure!(
                    self.workspace.document().selection() == Some(1)
                        && pages
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages),
                    "Moving pages 1 and 3 did not produce the order 2, 1, 3"
                );
                self.capture(ctx, "moved-pages", root);
                None
            }
            103 => Some((command, Key::Z)),
            104 => {
                self.ordered_pages.swap(0, 1);
                ensure!(
                    self.workspace.document().selection() == Some(0)
                        && pages
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages),
                    "Undo did not restore all three scans and the original focus"
                );
                println!("Verified moving a page selection and restoring the original order");
                Some((command | Modifiers::SHIFT, Key::M))
            }
            105 => {
                check_center(input, MOVE)?;
                self.enter_text(MOVE, "2");
                None
            }
            106 => {
                self.capture(ctx, "move-before", ViewportId::from_hash_of(MOVE));
                None
            }
            107 => {
                self.send_to(MOVE, Modifiers::ALT, Key::A);
                None
            }
            108 => {
                self.capture(ctx, "move-after", ViewportId::from_hash_of(MOVE));
                None
            }
            109 => {
                self.send_to(MOVE, Modifiers::NONE, Key::Enter);
                None
            }
            110 => {
                self.ordered_pages.swap(0, 1);
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(MOVE))
                        && self.workspace.document().selection() == Some(1)
                        && pages
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages),
                    "Placing pages 1 and 3 after page 2 did not match the preview"
                );
                Some((command, Key::Z))
            }
            111 => {
                self.ordered_pages.swap(0, 1);
                ensure!(
                    self.workspace.document().selection() == Some(0)
                        && pages
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages),
                    "Undo did not reverse the page placement"
                );
                println!("Verified the destination window and keyboard placement after page 2");
                Some((Modifiers::ALT, Key::E))
            }
            112 => {
                self.capture(ctx, "edit-menu", root);
                None
            }
            113 => Some((Modifiers::NONE, Key::P)),
            114 => {
                check_center(input, SELECT)?;
                self.enter_text(SELECT, "2");
                None
            }
            115 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Escape);
                None
            }
            116 => {
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(SELECT)),
                    "Escape left the selector open"
                );
                Some((Modifiers::NONE, Key::Delete))
            }
            117 => {
                ensure!(
                    pages.len() == 1,
                    "The original selection did not survive cancellation"
                );
                Some((command, Key::Z))
            }
            118 => {
                ensure!(
                    pages.len() == 3,
                    "Undo did not restore the page selection edit"
                );
                println!("Verified page ranges, cancellation and undo");
                Some((command, Key::G))
            }
            119 => {
                check_center(input, GROUP)?;
                *self.child_key.lock().unwrap() = Some((
                    ViewportId::from_hash_of(GROUP),
                    Event::Text(RECEIPTS.into()),
                ));
                None
            }
            120 => Some((command, Key::A)),
            121 => {
                self.send_to(GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            122 => {
                ensure!(
                    pages.iter().all(|page| page.group().is_none())
                        && input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(GROUP)),
                    "A pending group was applied to a different selection"
                );
                self.capture(ctx, "group-changed", ViewportId::from_hash_of(GROUP));
                None
            }
            123 => {
                self.send_to(GROUP, Modifiers::ALT, Key::U);
                None
            }
            124 => {
                self.capture(ctx, "group-updated", ViewportId::from_hash_of(GROUP));
                None
            }
            125 => {
                self.send_to(GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            126 => {
                ensure!(
                    pages.len() == 3 && pages.iter().all(|page| page.group() == Some(RECEIPTS)),
                    "The reviewed group lost its name or pages"
                );
                ensure!(
                    self.workspace.document().selection() == Some(0),
                    "Expected focus on the first scan"
                );
                Some((command | Modifiers::SHIFT, Key::K))
            }
            127 => {
                ensure!(
                    pages.len() == 3
                        && pages[0].snapshot_path() != self.ordered_pages[0]
                        && pages.iter().all(|page| page.group() == Some(RECEIPTS))
                        && pages[1..]
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages[1..]),
                    "Rescan changed a neighbor, lost the original group or kept the old snapshot"
                );
                self.capture(ctx, "rescanned-page", root);
                None
            }
            128 => Some((command, Key::Z)),
            129 => {
                ensure!(
                    pages
                        .iter()
                        .map(|page| page.snapshot_path())
                        .eq(&self.ordered_pages),
                    "One undo did not restore the original scan"
                );
                Some((Modifiers::ALT, Key::P))
            }
            130 => {
                self.capture(ctx, "insert-menu", root);
                None
            }
            131 => Some((Modifiers::NONE, Key::I)),
            132 => {
                ensure!(
                    pages.len() == 4
                        && self.workspace.document().selection() == Some(1)
                        && pages[0].snapshot_path() == self.ordered_pages[0]
                        && pages[2..]
                            .iter()
                            .map(|page| page.snapshot_path())
                            .eq(&self.ordered_pages[1..]),
                    "Insertion did not preserve the three neighboring scans"
                );
                self.capture(ctx, "inserted-page", root);
                None
            }
            133 => Some((command, Key::Z)),
            134 => {
                ensure!(
                    pages
                        .iter()
                        .map(|page| page.snapshot_path())
                        .eq(&self.ordered_pages)
                        && pages.iter().all(|page| page.group() == Some(RECEIPTS)),
                    "Undo did not restore the original group after insertion"
                );
                println!("Verified rescan, insertion and undo on three grouped scans");
                Some((command, Key::D))
            }
            135 => Some((Modifiers::SHIFT, Key::ArrowRight)),
            136 => Some((Modifiers::ALT, Key::E)),
            137 => {
                self.capture(ctx, "range-menu", root);
                None
            }
            138 => Some((Modifiers::NONE, Key::F)),
            139 => {
                ensure!(
                    self.workspace.document().selection() == Some(2),
                    "Extending the range did not reach page 3"
                );
                Some((Modifiers::SHIFT, Key::ArrowLeft))
            }
            140 => {
                self.capture(ctx, "range-reversed", root);
                None
            }
            141 => Some((Modifiers::NONE, Key::Delete)),
            142 => {
                ensure!(
                    pages.len() == 1 && pages[0].snapshot_path() == self.ordered_pages[2],
                    "The reversed range should contain exactly pages 1 and 2"
                );
                Some((command, Key::Z))
            }
            143 => {
                ensure!(pages.len() == 3, "Undo lost a page in the reversed range");
                Some((command, Key::J))
            }
            144 => {
                check_center(input, FINDER)?;
                *self.child_key.lock().unwrap() = Some((
                    ViewportId::from_hash_of(FINDER),
                    Event::Text("octOBER".into()),
                ));
                None
            }
            145 => {
                self.capture(ctx, "group-finder", ViewportId::from_hash_of(FINDER));
                None
            }
            146 => {
                self.send_to(FINDER, Modifiers::NONE, Key::Enter);
                None
            }
            147 => {
                ensure!(
                    self.workspace.document().selection() == Some(0)
                        && !input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(FINDER)),
                    "The group finder did not select the first matching page"
                );
                Some((Modifiers::ALT, Key::E))
            }
            148 => Some((Modifiers::NONE, Key::N)),
            149 => {
                ensure!(
                    pages.iter().all(|page| page.group().is_none()),
                    "Ungroup missed a selected page"
                );
                Some((command, Key::Z))
            }
            150 => {
                ensure!(
                    pages.iter().all(|page| page.group() == Some(RECEIPTS)),
                    "Undo did not restore all group names"
                );
                println!("Verified keyboard range reversal, group filtering and ungrouping");
                Some((command, Key::Z))
            }
            151 => {
                ensure!(
                    pages.len() == 3 && pages.iter().all(|page| page.group().is_none()),
                    "Grouping was not a single undo step"
                );
                println!("Verified a changed group selection, explicit update and undo");
                let path = self.fixture.path().join("Grayscale ramp.png");
                let ramp = image::ImageBuffer::from_fn(256, 256, |x, y| {
                    image::Luma([(x + y * 256) as u16])
                });
                ramp.save(&path)?;
                input.dropped_files.push(Arc::new(FixtureDrop(path)));
                None
            }
            152 => {
                let page = self
                    .workspace
                    .document()
                    .page()
                    .context("Missing imported scan")?;
                ensure!(
                    pages.len() == 4 && page.bits_per_channel() == 16,
                    "Import lost the high-depth page"
                );
                self.original = Some(page.snapshot_path().to_owned());
                Some((command | Modifiers::SHIFT, Key::E))
            }
            153 => None,
            154 => Some((Modifiers::NONE, Key::Enter)),
            155 => None,
            156 => {
                self.capture(ctx, "tone-curve", root);
                None
            }
            157 => Some((command | Modifiers::SHIFT, Key::Enter)),
            158 => {
                let page = self
                    .workspace
                    .document()
                    .page()
                    .context("Missing adjusted page")?;
                ensure!(
                    self.original.as_deref() != Some(page.snapshot_path()),
                    "The tone curve was not applied"
                );
                let image = page.render()?;
                let gray = image
                    .as_luma16()
                    .context("Correction lost the channel depth")?;
                ensure!(
                    gray.dimensions() == (256, 256)
                        && gray.as_raw().iter().copied().eq(0..=u16::MAX),
                    "The neutral curve changed the grayscale ramp"
                );
                Some((command, Key::E))
            }
            159 => Some((command, Key::Z)),
            160 => {
                let page = self
                    .workspace
                    .document()
                    .page()
                    .context("Missing original scan")?;
                ensure!(
                    self.original.as_deref() == Some(page.snapshot_path()),
                    "Undo did not restore the original 16-bit page"
                );
                println!("Verified all 65,536 gray values after keyboard curve editing and undo");
                self.workspace = Workspace::sample(ctx);
                None
            }
            161 => {
                ensure!(
                    self.workspace
                        .configure_flatbed_series(60, std::num::NonZeroU32::new(3)),
                    "Timed editing session unavailable"
                );
                Some((command | Modifiers::SHIFT, Key::N))
            }
            162 => Some((command | Modifiers::SHIFT, Key::L)),
            163 => Some((Modifiers::NONE, Key::Enter)),
            164 => {
                ensure!(
                    self.workspace.series_pages() == Some(2),
                    "Missing the second page"
                );
                Some((Modifiers::NONE, Key::Delete))
            }
            165 => {
                ensure!(
                    pages.len() == 1
                        && self.workspace.series().is_some_and(|s| {
                            s.paused() && s.captures() == 2 && s.completed() == 1
                        }),
                    "Removing a page changed the timer or the physical scan count"
                );
                self.capture(ctx, "series-edited", root);
                None
            }
            166 => Some((command, Key::Z)),
            167 => {
                ensure!(
                    self.workspace.series_pages() == Some(2) && pages.len() == 2,
                    "Undo did not restore both pages in the series"
                );
                Some((command | Modifiers::SHIFT, Key::Z))
            }
            168 => {
                ensure!(
                    self.workspace
                        .series()
                        .is_some_and(|s| { s.paused() && s.captures() == 2 && s.completed() == 1 }),
                    "Redo changed the scan count or resumed the countdown"
                );
                Some((command, Key::Enter))
            }
            169 => {
                ensure!(
                    self.workspace.series().is_none() && pages.len() == 1,
                    "Finishing a paused series changed the document"
                );
                self.capture(ctx, "series-finished", root);
                None
            }
            170 => {
                println!("Verified two scans and one retained page after removal, undo and redo");
                self.workspace = Workspace::sample(ctx);
                None
            }
            171 => {
                ensure!(
                    self.workspace
                        .configure_flatbed_series(60, std::num::NonZeroU32::new(4)),
                    "Unable to prepare a grouped series"
                );
                Some((command | Modifiers::SHIFT, Key::N))
            }
            172 => {
                ensure!(
                    pages.len() == 1 && pages[0].group().is_none(),
                    "Unexpected first group"
                );
                Some((Modifiers::ALT, Key::S))
            }
            173 => {
                self.capture(ctx, "series-group-menu", root);
                None
            }
            174 => Some((Modifiers::NONE, Key::G)),
            175 => {
                check_center(input, NEXT_GROUP)?;
                ensure!(
                    self.workspace.series().is_some_and(|s| s.paused()),
                    "Group editing left the timer running"
                );
                self.enter_text(NEXT_GROUP, RECEIPTS);
                None
            }
            176 => {
                self.capture(
                    ctx,
                    "series-group-name",
                    ViewportId::from_hash_of(NEXT_GROUP),
                );
                None
            }
            177 => {
                self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            178 => {
                ensure!(
                    pages.len() == 1
                        && pages[0].group().is_none()
                        && self
                            .workspace
                            .series()
                            .is_some_and(|s| s.paused() && s.profile().group == RECEIPTS),
                    "The group edit advanced the series or changed an existing page"
                );
                Some((Modifiers::NONE, Key::Enter))
            }
            179 => {
                ensure!(
                    pages.len() == 2 && pages[1].group() == Some(RECEIPTS),
                    "Next page missed its group"
                );
                self.capture(ctx, "series-group-assigned", root);
                None
            }
            180 => Some((command | Modifiers::SHIFT, Key::J)),
            181 => {
                check_center(input, NEXT_GROUP)?;
                self.send_to(NEXT_GROUP, command, Key::A);
                None
            }
            182 => {
                self.enter_text(NEXT_GROUP, "Discard this change");
                None
            }
            183 => {
                self.capture(
                    ctx,
                    "series-group-cancel",
                    ViewportId::from_hash_of(NEXT_GROUP),
                );
                None
            }
            184 => {
                self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Escape);
                None
            }
            185 => {
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(NEXT_GROUP))
                        && self
                            .workspace
                            .series()
                            .is_some_and(|s| s.paused() && s.profile().group == RECEIPTS),
                    "Cancel altered the group or resumed capture"
                );
                Some((Modifiers::NONE, Key::Enter))
            }
            186 => Some((command | Modifiers::SHIFT, Key::J)),
            187 => {
                check_center(input, NEXT_GROUP)?;
                self.send_to(NEXT_GROUP, command, Key::A);
                None
            }
            188 => {
                self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Backspace);
                None
            }
            189 => {
                self.capture(
                    ctx,
                    "series-group-clear",
                    ViewportId::from_hash_of(NEXT_GROUP),
                );
                None
            }
            190 => {
                self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            191 => {
                ensure!(
                    self.workspace
                        .series()
                        .is_some_and(|s| s.paused() && s.group().is_none()),
                    "Group did not clear"
                );
                Some((Modifiers::NONE, Key::Enter))
            }
            192 => {
                ensure!(
                    self.workspace.series().is_none()
                        && pages.iter().map(|p| p.group()).eq([
                            None,
                            Some(RECEIPTS),
                            Some(RECEIPTS),
                            None
                        ]),
                    "Series order changed across group edits"
                );
                self.capture(ctx, "series-group-finished", root);
                println!(
                    "Verified changing, canceling and clearing a group between four flatbed scans"
                );
                None
            }
            193 => {
                self.workspace = Workspace::sample(ctx);
                None
            }
            194 => {
                ensure!(
                    self.workspace.configure_feeder_series(
                        "duplex",
                        60,
                        std::num::NonZeroU32::new(2)
                    ),
                    "Unable to select the sample duplex feeder"
                );
                Some((command | Modifiers::SHIFT, Key::U))
            }
            195 => {
                ensure!(
                    self.workspace.duplex_back() == scanna::DuplexBack::Rotate180,
                    "The shortcut did not enable duplex correction"
                );
                self.capture(ctx, "feeder-settings", root);
                None
            }
            196 => Some((command | Modifiers::SHIFT, Key::N)),
            197 => {
                ensure!(
                    pages.len() == 4 && pages.iter().all(|page| page.group().is_none()),
                    "Unexpected first duplex batch"
                );
                Some((command | Modifiers::SHIFT, Key::J))
            }
            198 => {
                check_center(input, NEXT_GROUP)?;
                self.enter_text(NEXT_GROUP, RECEIPTS);
                None
            }
            199 => {
                self.send_to(NEXT_GROUP, Modifiers::NONE, Key::Enter);
                None
            }
            200 => {
                ensure!(
                    self.workspace
                        .series()
                        .is_some_and(|s| s.batches() == Some(1)
                            && s.paused()
                            && s.profile().group == RECEIPTS),
                    "Editing a group advanced the feeder or changed its timer"
                );
                self.capture(ctx, "feeder-group", root);
                None
            }
            201 => Some((Modifiers::NONE, Key::Enter)),
            202 => {
                ensure!(
                    self.workspace.series().is_none() && pages.len() == 8,
                    "Duplex series did not finish in two batches"
                );
                for (batch, group) in pages.as_chunks::<4>().0.iter().zip([None, Some(RECEIPTS)]) {
                    ensure!(
                        batch.iter().all(|page| page.group() == group)
                            && batch.iter().map(|page| page.name()).eq([
                                "Sheet 1 · Front",
                                "Sheet 1 · Back",
                                "Sheet 2 · Front",
                                "Sheet 2 · Back"
                            ]),
                        "Duplex batch lost its group or face order"
                    );
                }
                check_duplex_backs(pages, true)?;
                self.capture(ctx, "feeder-finished", root);
                println!("Verified the order and groups of eight sides in two duplex batches");
                None
            }
            203 => Some((Modifiers::ALT, Key::S)),
            204 => {
                self.capture(ctx, "feeder-back-menu", root);
                None
            }
            205 => Some((Modifiers::NONE, Key::B)),
            206 => {
                ensure!(
                    self.workspace.duplex_back() == scanna::DuplexBack::AsScanned,
                    "The Scan menu did not turn off correction"
                );
                check_duplex_backs(pages, true)?;
                Some((command, Key::A))
            }
            207 => Some((Modifiers::ALT, Key::P)),
            208 => {
                self.capture(ctx, "selected-backs-menu", root);
                None
            }
            209 => Some((Modifiers::NONE, Key::K)),
            210 => {
                check_duplex_backs(pages, false)?;
                self.capture(ctx, "selected-backs-turned", root);
                None
            }
            211 => Some((command, Key::Z)),
            212 => {
                check_duplex_backs(pages, true)?;
                self.capture(ctx, "selected-backs-undo", root);
                None
            }
            213 => Some((command, Key::U)),
            214 => {
                check_duplex_backs(pages, false)?;
                println!("Verified duplex pixels, selection, menu commands, undo and shortcuts");
                None
            }
            215 => {
                self.workspace = Workspace::sample(ctx);
                None
            }
            216 => {
                ensure!(
                    self.workspace.configure_feeder_series(
                        "duplex-mixed",
                        60,
                        std::num::NonZeroU32::new(2)
                    ),
                    "Unable to select the mixed duplex sample"
                );
                Some((Modifiers::ALT, Key::S))
            }
            217 => {
                self.capture(ctx, "blank-back-menu", root);
                None
            }
            218 => Some((Modifiers::NONE, Key::K)),
            219 => {
                ensure!(
                    self.workspace.skips_blank_backs(),
                    "Skip blank backs did not turn on"
                );
                self.capture(ctx, "blank-back-settings", root);
                None
            }
            220 => Some((command | Modifiers::SHIFT, Key::N)),
            221 => {
                check_mixed_feeder(pages)?;
                ensure!(
                    self.workspace.series_pages() == Some(6),
                    "Incorrect retained count"
                );
                self.capture(ctx, "blank-back-series", root);
                None
            }
            222 => Some((command, Key::Enter)),
            223 => Some((command, Key::Z)),
            224 => {
                ensure!(
                    pages.len() == 8 && self.workspace.series().is_none(),
                    "Undo lost blank backs"
                );
                Some((Modifiers::ALT, Key::T))
            }
            225 => {
                self.capture(ctx, "blank-back-review-menu", root);
                None
            }
            226 => Some((Modifiers::NONE, Key::K)),
            227 => {
                ensure!(
                    pages.len() == 8 && self.workspace.document().selection() == Some(1),
                    "Blank back review must select the first match without removing any pages"
                );
                self.capture(ctx, "blank-back-selection", root);
                None
            }
            228 => Some((Modifiers::NONE, Key::Delete)),
            229 => {
                check_mixed_feeder(pages)?;
                Some((command, Key::Z))
            }
            230 => {
                ensure!(
                    pages.len() == 8,
                    "Deleting reviewed sides could not be undone"
                );
                Some((command | Modifiers::SHIFT, Key::H))
            }
            231 => {
                ensure!(
                    !self.workspace.skips_blank_backs(),
                    "The shortcut did not disable filtering"
                );
                Some((command, Key::A))
            }
            232 => Some((command, Key::K)),
            233 => Some((Modifiers::NONE, Key::Delete)),
            234 => {
                check_mixed_feeder(pages)?;
                self.capture(ctx, "blank-back-result", root);
                println!("Verified blank backs, retained fronts, review, undo and shortcuts");
                None
            }
            235 => Some((command | Modifiers::SHIFT, Key::H)),
            236..=239 => {
                let (height, frame) = if self.step <= 237 {
                    (720., "feeder-medium")
                } else {
                    (756., "feeder-heading")
                };
                if matches!(self.step, 236 | 238) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                        ctx.viewport_rect().width(),
                        height,
                    )));
                } else {
                    ensure!(
                        (ctx.viewport_rect().height() - height).abs() <= 1.,
                        "The compositor did not resize the workspace to {height} points"
                    );
                    ensure!(
                        self.workspace.skips_blank_backs(),
                        "Lost the duplex choice on resize"
                    );
                    check_mixed_feeder(pages)?;
                    self.capture(ctx, frame, root);
                }
                None
            }
            240 => Some((command, Key::K)),
            241 => {
                check_mixed_feeder(pages)?;
                self.capture(ctx, "repeat-review", root);
                Some((command | Modifiers::SHIFT, Key::A))
            }
            242 => {
                check_center(input, SELECT)?;
                self.send_to(SELECT, Modifiers::ALT, Key::B);
                None
            }
            243 => {
                self.capture(ctx, "sheet-backs", ViewportId::from_hash_of(SELECT));
                None
            }
            244 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            245 => {
                ensure!(
                    self.workspace.document().selection() == Some(2)
                        && !input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(SELECT)),
                    "The first retained back is page 3"
                );
                self.capture(ctx, "backs-marked", root);
                None
            }
            246 => Some((command, Key::U)),
            247 => {
                check_mixed_feeder(pages)?;
                for (index, page) in pages.iter().enumerate() {
                    let image = page.render()?.into_rgb8();
                    let marker = |x, y| image.get_pixel(x, y).0 == [22, 102, 168];
                    ensure!(
                        marker(140, 666) == matches!(index, 0 | 4)
                            && marker(1179, 153) == matches!(index, 2 | 5),
                        "Unexpected orientation on retained page {}",
                        index + 1
                    );
                }
                Some((command, Key::Z))
            }
            248 => Some((command | Modifiers::SHIFT, Key::A)),
            249 => {
                check_center(input, SELECT)?;
                self.send_to(SELECT, Modifiers::ALT, Key::F);
                None
            }
            250 => {
                self.capture(ctx, "sheet-fronts", ViewportId::from_hash_of(SELECT));
                None
            }
            251 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            252 => Some((Modifiers::NONE, Key::Delete)),
            253 => {
                ensure!(
                    pages.len() == 2
                        && pages
                            .iter()
                            .all(|page| page.sheet_side() == Some(scanna::SheetSide::Back)
                                && !page.source_is_blank()),
                    "Removing the fronts did not leave exactly two printed backs"
                );
                self.capture(ctx, "fronts-removed", root);
                None
            }
            254 => Some((command, Key::Z)),
            255 => {
                check_mixed_feeder(pages)?;
                println!("Verified recorded sides, selection, rotation and undo after filtering");
                None
            }
            256 => {
                self.workspace = Workspace::sample(ctx);
                None
            }
            257 | 258 => Some((command, Key::N)),
            259 => {
                ensure!(
                    pages.len() == 2 && pages.iter().all(|page| page.sheet_side().is_none()),
                    "Two flatbed scans must start without side information"
                );
                Some((command | Modifiers::SHIFT, Key::A))
            }
            260 => {
                check_center(input, SELECT)?;
                self.enter_text(SELECT, "1");
                None
            }
            261 => {
                self.send_to(SELECT, Modifiers::ALT, Key::B);
                None
            }
            262 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            263 => {
                ensure!(
                    input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(SELECT))
                        && pages.iter().all(|page| page.sheet_side().is_none()),
                    "An empty side selection changed the document"
                );
                self.capture(ctx, "sheet-no-match", ViewportId::from_hash_of(SELECT));
                None
            }
            264 => {
                self.send_to(SELECT, command, Key::A);
                None
            }
            265 => {
                self.enter_text(SELECT, "1-2");
                None
            }
            266 => {
                self.capture(ctx, "sheet-pair", ViewportId::from_hash_of(SELECT));
                None
            }
            267 => {
                self.send_to(SELECT, Modifiers::NONE, Key::Enter);
                None
            }
            268 => {
                use scanna::SheetSide::{Back, Front};
                ensure!(
                    pages
                        .iter()
                        .filter_map(scanna::Page::sheet_side)
                        .eq([Front, Back])
                        && self.workspace.document().selection() == Some(1),
                    "Pairing did not identify and select the second scan"
                );
                Some((command, Key::Z))
            }
            269 => {
                ensure!(
                    pages.len() == 2 && pages.iter().all(|page| page.sheet_side().is_none()),
                    "Undo did not restore the unpaired scans"
                );
                println!("Verified manual pairing, empty range recovery and undo");
                None
            }
            270 => return self.finish_captures(),
            _ => anyhow::bail!("Unexpected desktop step"),
        };
        if let Some((modifiers, key)) = action {
            self.send_main(input, modifiers, key);
        }
        self.started = Instant::now();
        self.step += 1;
        Ok(false)
    }
}

impl eframe::App for Scenario {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.finished || input.viewport_id != ViewportId::ROOT {
            return;
        }
        let result = self.advance(ctx, input);
        if matches!(result, Ok(false)) {
            return;
        }
        self.finished = true;
        let _ = self.done.send(result.map(|_| ()));
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.finished {
            // Hold the first report until the renderer has captured the transfer and its handoff.
            if self.step == 4
                && self.delivery_frames < SETTLE_FRAMES
                && let Some(scan) = self.workspace.active_scan()
            {
                if scan.is_done() {
                    self.delivery_frames += 1;
                    if self.delivery_frames == 1 {
                        self.capture(ctx, "scan-received", ViewportId::ROOT);
                    } else if self.delivery_frames == SETTLE_FRAMES {
                        self.capture(ctx, "scan-handoff", ViewportId::ROOT);
                    }
                }
            } else {
                self.workspace.logic(ctx, frame);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(25));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.finished {
            self.workspace.ui(ui, frame);
        }
    }
}

fn main() -> Result<()> {
    let args = Arguments::parse();
    ensure!(args.isolated_desktop, "A private display is required");
    #[cfg(target_os = "linux")]
    linux::verify().context("Refusing to open windows without a confirmed headless display")?;
    let fixture = tempfile::tempdir()?;
    #[cfg(windows)]
    let _desktop = windows::isolate(&fixture)?;
    #[cfg(windows)]
    println!("Verified a private Windows desktop before starting the event loop.");
    std::fs::create_dir_all(&args.output)?;
    std::fs::create_dir(fixture.path().join("Receipts"))?;
    if args.page_copies {
        std::fs::write(fixture.path().join("Scan 0001"), b"keep")?;
    }
    if args.save_conflict {
        save_conflict::prepare(fixture.path())?;
    }
    if args.batch_report {
        batch_report::prepare(fixture.path())?;
    }
    std::fs::write(
        fixture.path().join("Detector.onnx"),
        include_bytes!("../../../crates/scanna/assets/ocr/text-detection.onnx"),
    )?;
    for name in ["Cover.png", "Page 1.png", "Page 2.png"] {
        std::fs::write(
            fixture.path().join(name),
            include_bytes!("../../../crates/scanna/assets/sample.png"),
        )?;
    }
    let (done, result) = mpsc::channel();
    let size = if args.compact {
        MIN_WINDOW_SIZE
    } else {
        WINDOW_SIZE
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size(MIN_WINDOW_SIZE)
            .with_decorations(false)
            .with_active(false)
            .with_drag_and_drop(false),
        persist_window: false,
        ..Default::default()
    };
    let mut copy_gate = None;
    let (scanner, server) = if args.copy_progress {
        let (endpoint, server, release) = service::paused();
        copy_gate = Some(release);
        (scanna::Scanner::airscan(&endpoint)?, Some(server))
    } else if args.airscan {
        let (endpoint, server) = service::start(Some(16), true);
        (scanna::Scanner::airscan(&endpoint)?, Some(server))
    } else if args.file_groups {
        (file_groups::source(fixture.path())?, None)
    } else {
        (scanna::Scanner::sample(), None)
    };
    eframe::run_native(
        "Scanna verification",
        options,
        Box::new(move |creation| {
            if let Some(renderer) = &creation.wgpu_render_state {
                let adapter = renderer.adapter.get_info();
                println!(
                    "Verification renderer {:?} on {}",
                    adapter.backend, adapter.name
                );
                renderer.device.set_device_lost_callback(|reason, message| {
                    eprintln!("Verification graphics device lost ({reason:?}): {message}");
                });
            }
            let child_key: ChildKey = Arc::default();
            creation
                .egui_ctx
                .add_plugin(ScriptedChildren(child_key.clone()));
            if args.tiff_groups {
                creation.egui_ctx.add_plugin(tiff_groups::Tab);
            }
            let mut workspace = Workspace::for_scanner(&creation.egui_ctx, scanner);
            workspace.set_file_directory(fixture.path().to_owned());
            Ok(Box::new(Scenario {
                workspace,
                child_key,
                fixture,
                output: args.output,
                started: Instant::now(),
                step: 0,
                source_step: 0,
                print_step: 0,
                book_step: 0,
                reading_step: 0,
                correction_step: 0,
                delivery_frames: 0,
                correction: String::new(),
                protection_parent: None,
                original: None,
                ordered_pages: Vec::new(),
                compact: args.compact,
                tiff_groups: args.tiff_groups,
                batch_report: args.batch_report,
                save_conflict: args.save_conflict,
                page_copies: args.page_copies,
                page_orientation: args.page_orientation,
                histogram: args.histogram,
                file_groups: args.file_groups,
                menus: args.menus,
                copy_gate,
                airscan: args.airscan,
                scan_area: args.scan_area,
                ocr_languages: args.ocr_languages,
                filing: args.filing,
                idle: 0,
                released: None,
                captures: Vec::new(),
                done,
                finished: false,
            }))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
        .recv()
        .context("Scanna closed before completing the desktop check")??;
    if let Some(server) = server {
        server
            .join()
            .map_err(|_| anyhow::anyhow!("The loopback scanner rejected the request"))?;
    }
    Ok(())
}

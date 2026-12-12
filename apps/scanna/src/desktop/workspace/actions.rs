use std::path::PathBuf;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use crate::document::{ExportFormat, ImportBatch};

use super::{Operation, Status, Worker, Workspace, status::describe_error};
use crate::desktop::worker::Outcome;

const SCAN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const IMPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const EXPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const PRINT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::P);
const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "pbm", "pgm", "ppm", "pam",
];

impl Workspace {
    pub(in crate::desktop) fn choose_images(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title("Import images")
            .add_filter("Images", IMAGE_EXTENSIONS)
            .pick_files()
        {
            self.start(Operation::Import(paths), ctx);
        }
    }

    pub(in crate::desktop) fn export(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        let pages = if self.export_format.is_multipage() {
            self.document.pages().to_vec()
        } else {
            self.document.page().cloned().into_iter().collect()
        };
        if pages.is_empty() {
            return;
        }
        let format = self.export_format;
        let extension = format.extension();
        let dialog = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title("Export document")
            .set_file_name(format!("Scanna.{extension}"));
        let dialog = if format == ExportFormat::Jpeg {
            dialog.add_filter(format.label(), &["jpg", "jpeg"])
        } else if format == ExportFormat::Tiff {
            dialog.add_filter(format.label(), &["tif", "tiff"])
        } else {
            dialog.add_filter(format.label(), &[extension])
        };
        if let Some(destination) = dialog.save_file() {
            self.start(
                Operation::Export {
                    format,
                    pages,
                    destination,
                },
                ctx,
            );
        }
    }

    pub(in crate::desktop) fn take_series_enter(ctx: &egui::Context) -> bool {
        if ctx.egui_wants_keyboard_input() || ctx.any_popup_open() {
            return false;
        }
        ctx.input_mut(|input| {
            let previous = input.events.len();
            input.events.retain(|event| {
                !matches!(event,
                    egui::Event::Key {
                        key: Key::Enter, pressed: true, repeat: false, modifiers, ..
                    } if modifiers.is_none()
                )
            });
            input.events.len() != previous
        })
    }

    pub(super) fn handle_inputs(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let paths: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if self.scanner.series_pages().is_some() && Self::take_series_enter(ctx) {
            self.run_scan(false, ctx);
            return;
        }
        if !paths.is_empty() {
            self.start(Operation::Import(paths), ctx);
            return;
        }
        if ctx.input_mut(|input| input.consume_shortcut(&IMPORT)) {
            self.choose_images(frame, ctx);
        } else if ctx.input_mut(|input| input.consume_shortcut(&SCAN)) {
            self.show_scanner_preview(true);
            if self.scanner.sources.is_empty() {
                self.refresh_scanners(ctx);
            } else {
                self.run_scan(false, ctx);
            }
        } else if ctx.input_mut(|input| input.consume_shortcut(&EXPORT)) {
            self.export(frame, ctx);
        } else if ctx.input_mut(|input| input.consume_shortcut(&PRINT)) {
            self.open_printer(ctx);
        } else if ctx.input_mut(|input| input.consume_shortcut(&UNDO)) {
            self.undo_remove(ctx);
        }
    }

    pub(super) fn start(&mut self, operation: Operation, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        self.status = Status::default();
        match Worker::start(operation, ctx) {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => self.status = Status::failure("Could not start the operation.", &error),
        }
    }

    pub(super) fn finish(&mut self, outcome: Outcome, ctx: &egui::Context) {
        match outcome {
            Outcome::Imported(batch) => self.add_batch(batch, ctx),
            Outcome::Scanners(result) => self.found_scanners(result, ctx),
            Outcome::Sources(result) => self.found_sources(result),
            Outcome::Scanned { preview, result } => self.finished_scan(preview, result, ctx),
            Outcome::Printers(result) => self.found_printers(result),
            Outcome::Printed(result) => self.finished_print(result),
            Outcome::Exported(Ok(path)) => {
                if self.export_format.is_multipage() || self.document.pages().len() == 1 {
                    self.dirty = false;
                }
                self.status = Status::success(format!("Saved {}", path.display()));
            }
            Outcome::Exported(Err(error)) => {
                self.status = Status::failure("Export failed.", &error)
            }
            Outcome::Interrupted => {
                self.scanner.cancel = None;
                self.scanner.live_preview = None;
                let _ = self.scanner.end_series();
                self.status = Status::message("The operation was interrupted. Try again.")
            }
        }
    }

    pub(super) fn add_batch(&mut self, batch: ImportBatch, ctx: &egui::Context) {
        let added = batch.pages.len();
        let failed = batch.failures.len();
        if added > 0 {
            self.document.append(batch.pages);
            self.dirty = true;
            self.show_scanner_preview(false);
            self.canvas.reset();
            self.refresh_preview(ctx);
        }
        let page_label = if added == 1 { "page" } else { "pages" };
        self.status = if failed == 0 {
            Status::success(format!("Added {added} {page_label}."))
        } else {
            Status {
                text: format!("Added {added} {page_label}. {failed} image(s) could not be opened."),
                details: batch
                    .failures
                    .into_iter()
                    .map(|(path, error)| format!("{}\n{}", path.display(), describe_error(&error)))
                    .collect(),
                success: false,
            }
        };
    }

    pub(in crate::desktop) fn select(&mut self, index: usize, ctx: &egui::Context) {
        self.show_scanner_preview(false);
        if self.document.selection() != Some(index) {
            self.document.select(index);
            self.canvas.reset();
            self.refresh_preview(ctx);
        }
    }

    pub(in crate::desktop) fn rotate(&mut self, clockwise: bool, ctx: &egui::Context) {
        self.show_scanner_preview(false);
        if let Some(page) = self.document.page() {
            self.thumbnails.remove(page.snapshot_path());
        }
        self.document.rotate(clockwise);
        self.dirty = true;
        self.refresh_preview(ctx);
    }

    pub(in crate::desktop) fn move_page(&mut self, offset: isize) {
        let previous = self.document.selection();
        self.document.move_page(offset);
        self.dirty |= self.document.selection() != previous;
    }

    pub(in crate::desktop) fn remove(&mut self, ctx: &egui::Context) {
        if let Some(removed) = self.document.remove() {
            self.thumbnails.remove(removed.1.snapshot_path());
            self.removed_page = Some(removed);
            self.show_scanner_preview(self.document.pages().is_empty());
            self.canvas.reset();
            self.dirty = true;
            self.status = Status::message("Page removed.");
            self.refresh_preview(ctx);
        }
    }

    pub(in crate::desktop) fn undo_remove(&mut self, ctx: &egui::Context) {
        if let Some((index, page)) = self.removed_page.take() {
            self.document.restore(index, page);
            self.show_scanner_preview(false);
            self.canvas.reset();
            self.dirty = true;
            self.status = Status::message("Page restored.");
            self.refresh_preview(ctx);
        }
    }

    pub(in crate::desktop) fn close(&mut self, ctx: &egui::Context) {
        self.close_dialog = false;
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn refresh_preview(&mut self, ctx: &egui::Context) {
        self.preview = self.document.page().map(|page| {
            let image = page.uncropped_preview();
            super::theme::texture(ctx, "page-preview", &image)
        });
    }
}

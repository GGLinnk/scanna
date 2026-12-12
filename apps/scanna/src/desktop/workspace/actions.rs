use std::path::PathBuf;

use eframe::egui::{self, Key};

use crate::document::{ExportFormat, ImportBatch};

use super::{Operation, Status, Worker, Workspace, status::describe_error};
use crate::desktop::worker::Outcome;

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "pbm", "pgm", "ppm", "pam",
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
        let pages = if self.export_format.is_multipage() || !self.edits.marked.is_empty() {
            self.output_pages()
        } else {
            self.document.page().cloned().into_iter().collect()
        };
        if pages.is_empty() {
            return;
        }
        let format = self.export_format;
        if !format.is_multipage() && pages.len() > 1 {
            if let Some(folder) = rfd::FileDialog::new()
                .set_parent(frame)
                .set_title("Export numbered images")
                .pick_folder()
            {
                let mut plan = self.scanner.options.output.clone();
                plan.directory = folder;
                self.start(
                    Operation::BatchExport {
                        plan,
                        format,
                        pages,
                    },
                    ctx,
                );
            }
            return;
        }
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
        if let Some(mut destination) = dialog.save_file() {
            if destination.extension().is_none() {
                destination.set_extension(extension);
            }
            if ExportFormat::from_path(&destination)
                .ok()
                .is_none_or(|value| value.extension() != extension)
            {
                self.status =
                    Status::message(format!("Choose a .{extension} filename for this export."));
                return;
            }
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

    pub(super) fn handle_inputs(&mut self, ctx: &egui::Context) {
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
        }
    }

    pub(in crate::desktop) fn start(&mut self, operation: Operation, ctx: &egui::Context) {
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
            Outcome::Adjusted(result) => self.finish_adjustments(result, ctx),
            Outcome::Recognized(result) => match result {
                Ok(text) => {
                    self.edits.text = Some(text);
                    self.status = Status::success("Recognition finished.");
                }
                Err(error) => self.status = Status::failure("Recognition failed.", &error),
            },
            Outcome::Network(result) => self.found_network(result),
            Outcome::BatchExport(result) => match result {
                Ok(paths) => {
                    self.status = Status::success(format!(
                        "Saved {} file(s) in {}",
                        paths.len(),
                        paths
                            .first()
                            .and_then(|p| p.parent())
                            .unwrap_or(std::path::Path::new("."))
                            .display()
                    ))
                }
                Err(error) => self.status = Status::failure("Batch export failed.", &error),
            },
            Outcome::Imported(batch) => self.add_batch(batch, ctx),
            Outcome::Scanners(result) => self.found_scanners(result, ctx),
            Outcome::Sources(result) => self.found_sources(result),
            Outcome::Scanned { preview, result } => self.finished_scan(preview, result, ctx),
            Outcome::Printers(result) => self.found_printers(result),
            Outcome::Printed(result) => self.finished_print(result),
            Outcome::Exported(Ok(path)) => {
                if (self.export_format.is_multipage()
                    && self.export_format != ExportFormat::Text
                    && self.edits.marked.is_empty())
                    || (self.document.pages().len() == 1
                        && self.export_format != ExportFormat::Text)
                {
                    self.dirty = false;
                }
                self.status = Status::success(format!("Saved {}", path.display()));
            }
            Outcome::Exported(Err(error)) => {
                self.status = Status::failure("Export failed.", &error)
            }
            Outcome::Interrupted => {
                self.edits.after_scan = false;
                self.edits.placement = super::Placement::Append;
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
            self.checkpoint();
            self.document.append(batch.pages);
            self.edits.marked.clear();
            self.edits.page_regions.clear();
            self.edits.scroll_to_page = true;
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
        self.edits.marked.clear();
        self.show_scanner_preview(false);
        if self.document.selection() != Some(index) {
            self.document.select(index);
            self.edits.page_regions.clear();
            self.edits.scroll_to_page = true;
            self.canvas.reset();
            self.refresh_preview(ctx);
        }
    }

    pub(in crate::desktop) fn close(&mut self, ctx: &egui::Context) {
        self.close_dialog = false;
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub(super) fn refresh_preview(&mut self, ctx: &egui::Context) {
        self.preview = self.document.page().map(|page| {
            let image = page.uncropped_preview();
            super::theme::texture(ctx, "page-preview", &image)
        });
    }
}

use std::path::PathBuf;

use eframe::egui::{self, Key};

use crate::document::ImportBatch;

use super::{Operation, Status, Worker, Workspace, status::describe_error};
use crate::desktop::worker::Outcome;

impl Workspace {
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

    fn mark_exported(&mut self, saved: Option<Vec<scanna::Page>>) {
        let mut current = self.document.output_views();
        if let Some(pages) = saved
            && pages
                .iter()
                .all(|page| current.next().is_some_and(|view| view.same_view(page)))
            && current.next().is_none()
        {
            self.dirty = false;
            self.close_dialog = false;
        }
    }

    pub(super) fn finish(&mut self, outcome: Outcome, ctx: &egui::Context) {
        match outcome {
            Outcome::OcrPack(result, installing) => {
                match result {
                    Ok(pack) => {
                        self.scanner.options.export.recognition = pack.settings();
                        self.preferences.message =
                            "Recognition models verified. Save the profile to retain this pair."
                                .into();
                        self.status = Status::success("Recognition models ready.");
                    }
                    Err(error) => {
                        self.preferences.message = format!("{error:#}");
                        self.status =
                            Status::failure("Cannot use these recognition models.", error.as_ref());
                    }
                }
                if installing {
                    self.analysis.result = self.preferences.message.clone();
                }
            }
            Outcome::Authorities(result) => match result {
                Ok(()) => {
                    self.preferences.message =
                        "AirScan authority list loaded for this session.".into();
                    self.status = Status::success("AirScan authorities ready.");
                }
                Err(error) => {
                    self.preferences.message = describe_error(&error);
                    self.status = Status::failure("Cannot use these AirScan authorities.", &error);
                }
            },
            Outcome::ColorProfile(result) => match result {
                Ok(transform) => {
                    self.scanner.options.cleanup.color_profile = Some(transform);
                    self.preferences.message =
                        "Loaded color correction. Save the profile to retain it.".into();
                    self.status = Status::success("Scanner color correction ready.");
                }
                Err(error) => {
                    self.preferences.message = describe_error(&error);
                    self.status = Status::failure("Cannot use this scanner color profile.", &error);
                }
            },
            Outcome::Adjusted(result) => self.finish_adjustments(result, ctx),
            Outcome::Maintenance(id, action, result) => {
                self.preferences.maintenance = None;
                self.preferences.message = match result {
                    Ok(list) => {
                        if let Some(operation) = action {
                            format!("{} finished.", operation.label())
                        } else {
                            let message = if list.is_empty() {
                                "No supported maintenance actions on this device."
                            } else {
                                "Only actions reported by this device are listed."
                            };
                            self.preferences.maintenance = Some((id, list));
                            message.into()
                        }
                    }
                    Err(error) => describe_error(&error),
                };
            }
            Outcome::Models(server, result) => match result {
                Ok(list) => {
                    self.preferences.message = format!("{} models available.", list.len());
                    self.preferences.models = Some((server, list));
                }
                Err(error) => {
                    self.preferences.models = None;
                    self.preferences.message = describe_error(&error);
                    self.status = Status::failure("Cannot reach local models.", &error);
                }
            },
            Outcome::Analyzed(result) => match result {
                Ok(data) => {
                    self.analysis.result = data;
                    self.status = Status::success("Analysis complete.");
                }
                Err(error) => {
                    self.analysis.result = format!("{error:#}");
                    self.status = Status::failure("Analysis failed.", error.as_ref());
                }
            },
            Outcome::Recognized(result) => match result {
                Ok(reading) => {
                    let closed = self
                        .edits
                        .reading
                        .as_ref()
                        .is_some_and(|previous| !previous.visible);
                    self.edits.reading = (!closed).then_some(reading);
                    self.status = Status::success("Recognition finished.");
                }
                Err(error) => {
                    self.reading_failed();
                    self.status = Status::failure("Recognition failed.", &error);
                }
            },
            Outcome::Network(result) => self.found_network(result),
            Outcome::BatchExport(result) => match result {
                Ok((paths, saved)) => {
                    self.mark_exported(saved);
                    if let [path] = paths.as_slice() {
                        self.status = Status::success(format!("Saved {}", path.display()));
                        return;
                    }
                    self.status = Status::success(format!(
                        "Saved {} in {}",
                        Status::quantity(paths.len(), "file"),
                        paths
                            .first()
                            .and_then(|p| p.parent())
                            .unwrap_or(std::path::Path::new("."))
                            .display()
                    ))
                }
                Err(error) => {
                    if self.scanner.feeder_batches().is_some() {
                        self.scanner.end_series();
                    }
                    self.status = Status::export_failure(
                        if matches!(error, scanna::DocumentError::AfterSave { .. }) {
                            "File saved. The post-save program failed and the batch stopped."
                        } else {
                            "Batch export failed."
                        },
                        &error,
                        self.document.pages().len(),
                    );
                }
            },
            Outcome::Imported(batch) => self.add_batch(batch, ctx),
            Outcome::Scanners(result) => self.found_scanners(result, ctx),
            Outcome::Sources(result) => self.found_sources(result),
            Outcome::Scanned { preview, result } => self.finished_scan(preview, result, ctx),
            Outcome::Printers(result) => self.found_printers(result),
            Outcome::Printed(result) => self.finished_print(result),
            Outcome::Exported(Ok((path, saved))) => {
                self.mark_exported(saved);
                self.status = Status::success(format!("Saved {}", path.display()));
            }
            Outcome::Exported(Err(error)) => {
                self.status = Status::export_failure(
                    if matches!(error, scanna::DocumentError::AfterSave { .. }) {
                        "File saved. The post-save program failed."
                    } else {
                        "Export failed."
                    },
                    &error,
                    self.document.pages().len(),
                )
            }
            Outcome::Interrupted => {
                self.reading_failed();
                self.edits.after_scan = false;
                self.scanner.cancel = None;
                self.scanner.live_preview = None;
                let _ = self.scanner.end_series();
                self.status = Status::message("The operation was interrupted. Try again.");
                self.interrupt_placement(ctx);
            }
        }
    }

    pub(super) fn add_batch(&mut self, batch: ImportBatch, ctx: &egui::Context) {
        let added = batch.pages.len();
        let failed = batch.failures.len();
        if added > 0 {
            self.checkpoint();
            self.document.append(batch.pages);
            self.clear_selection();
            self.edits.cropping = false;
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
                text: match (added, failed) {
                    (0, 1) => "Could not open the image.".into(),
                    (0, _) => format!("Could not open {failed} images."),
                    _ => format!(
                        "Added {added} {page_label}. {} could not be opened.",
                        Status::quantity(failed, "image")
                    ),
                },
                guidance: "Check the file location, read access and image format.",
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
        self.clear_selection();
        self.show_scanner_preview(false);
        if self.document.selection() != Some(index) {
            self.document.select(index);
            self.edits.cropping = false;
            self.edits.scroll_to_page = true;
            self.canvas.reset();
            self.refresh_preview(ctx);
        }
    }

    pub(in crate::desktop) fn close(&mut self, ctx: &egui::Context) {
        self.close_dialog = false;
        self.allow_close = true;
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }

    pub(super) fn refresh_preview(&mut self, ctx: &egui::Context) {
        self.preview = self.document.page().map(|page| {
            let image = page.uncropped_preview();
            super::theme::texture(ctx, "page-preview", &image)
        });
    }
}

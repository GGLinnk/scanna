use crate::desktop::{Workspace, worker::Operation, workspace::Status};
use eframe::egui;
use rfd::AsyncFileDialog;
use scanna::{ExportFormat, OutputPlan, Page};
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
};

const PICKER_POLL: Duration = Duration::from_millis(80);
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "pbm", "pgm", "ppm", "pam",
];

pub(in crate::desktop) enum FileMode {
    Import,
    Folder,
    Export(ExportFormat, Vec<Page>, Option<zeroize::Zeroizing<String>>),
    Batch(ExportFormat, Vec<Page>, OutputPlan),
}

pub(in crate::desktop) struct FilePicker {
    mode: FileMode,
    result: Pin<Box<dyn Future<Output = Vec<PathBuf>>>>,
}

impl Workspace {
    pub(in crate::desktop) fn open_export(&mut self, ctx: &egui::Context) {
        let format = self.export_format;
        let pages = if format.is_multipage() || !self.edits.marked.is_empty() {
            self.output_pages()
        } else {
            self.document.page().cloned().into_iter().collect()
        };
        if pages.is_empty() {
            return;
        }
        let mode = if !format.is_multipage() && pages.len() > 1 {
            FileMode::Batch(format, pages, self.scanner.options.output.clone())
        } else {
            FileMode::Export(format, pages, None)
        };
        self.open_files(mode, ctx);
    }

    pub(in crate::desktop) fn open_files(&mut self, mode: FileMode, ctx: &egui::Context) {
        if self.files.is_some() {
            self.status = Status::message("A file picker is already open.");
            return;
        }
        // Keep the OS picker separate from the document worker and its cancellation state.
        let mut picker = AsyncFileDialog::new();
        if let Some(path) = &self.last_folder {
            picker = picker.set_directory(path);
        }
        let result: Pin<Box<dyn Future<Output = Vec<PathBuf>>>> = match &mode {
            FileMode::Import => {
                let task = picker
                    .set_title("Import images")
                    .add_filter("Images", IMAGE_EXTENSIONS)
                    .pick_files();
                Box::pin(async move {
                    task.await
                        .unwrap_or_default()
                        .into_iter()
                        .map(|f| f.path().to_owned())
                        .collect()
                })
            }
            FileMode::Folder | FileMode::Batch(..) => {
                let label = if matches!(&mode, FileMode::Folder) {
                    "Automatic output folder"
                } else {
                    "Export numbered images"
                };
                let task = picker.set_title(label).pick_folder();
                Box::pin(async move {
                    task.await
                        .into_iter()
                        .map(|f| f.path().to_owned())
                        .collect()
                })
            }
            FileMode::Export(format, pages, _) => {
                let extension = format.extension();
                let extensions = match format {
                    ExportFormat::Jpeg => vec!["jpg", "jpeg"],
                    ExportFormat::Tiff => vec!["tif", "tiff"],
                    _ => vec![extension],
                };
                let task = picker
                    .set_title(format!(
                        "Export {} · {} page(s)",
                        format.label(),
                        pages.len()
                    ))
                    .set_file_name(format!("Scanna.{extension}"))
                    .add_filter(format.label(), &extensions)
                    .save_file();
                Box::pin(async move {
                    task.await
                        .into_iter()
                        .map(|f| f.path().to_owned())
                        .collect()
                })
            }
        };
        self.files = Some(FilePicker { mode, result });
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    pub(super) fn poll_files(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        let Some(mut pending) = self.files.take() else {
            return;
        };
        match pending
            .result
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Pending => {
                self.files = Some(pending);
                ctx.request_repaint_after(PICKER_POLL);
            }
            Poll::Ready(paths) => self.accept_files(pending.mode, paths, ctx),
        }
    }

    fn accept_files(&mut self, mode: FileMode, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let Some(mut path) = paths.first().cloned() else {
            return;
        };
        self.last_folder = match mode {
            FileMode::Folder | FileMode::Batch(..) => Some(path.clone()),
            _ => path.parent().map(|dir| dir.to_owned()),
        };
        let operation = match mode {
            FileMode::Import => Operation::Import(paths),
            FileMode::Folder => {
                self.scanner.options.output.directory = path;
                self.preferences.visible = true;
                return;
            }
            FileMode::Batch(format, pages, mut plan) => {
                plan.directory = path;
                Operation::BatchExport {
                    plan,
                    format,
                    pages,
                }
            }
            FileMode::Export(format, pages, password) => {
                let extension = format.extension();
                if path.extension().is_none() {
                    path.set_extension(extension);
                    if path.exists() {
                        self.status = Status::message(
                            "The completed filename already exists. Select it explicitly to replace it.",
                        );
                        return;
                    }
                }
                if ExportFormat::from_path(&path)
                    .ok()
                    .is_none_or(|value| value.extension() != extension)
                {
                    self.status =
                        Status::message(format!("Choose a .{extension} filename for this export."));
                    return;
                }
                Operation::Export {
                    format,
                    pages,
                    destination: path,
                    password,
                }
            }
        };
        self.start(operation, ctx);
    }
}

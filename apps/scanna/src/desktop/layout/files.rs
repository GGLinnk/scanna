//! Non-blocking, parent-centered file windows for import, export and output profiles.

mod browser;
mod listing;

use super::{auxiliary::owned, focus};
use crate::desktop::{Workspace, worker::Operation, workspace::Status};
use browser::Browser;
use eframe::egui;
use scanna::{ExportFormat, Page, ScanProfile};
use std::path::PathBuf;

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "jxl", "bmp", "tif", "tiff", "gif", "pbm", "pgm", "ppm", "pam",
];

pub(in crate::desktop) enum FileMode {
    Import,
    Source,
    Program,
    Reader,
    Calibration,
    Model(super::analysis::ModelFile),
    Folder,
    Export(
        ExportFormat,
        Vec<Page>,
        Option<zeroize::Zeroizing<String>>,
        scanna::ExportSettings,
    ),
    Batch(Vec<Page>, Box<ScanProfile>, String),
}

impl FileMode {
    fn title(&self) -> &'static str {
        match self {
            Self::Calibration => "Open scanner color profile",
            Self::Reader => "Choose OCR program",
            Self::Program => "Choose post-save program",
            Self::Model(_) => "Open ONNX model",
            Self::Source => "Choose scanner image",
            Self::Import => "Import images",
            Self::Folder => "Automatic output folder",
            Self::Batch(..) => "Export to folder",
            Self::Export(..) => "Export document",
        }
    }
}

pub(in crate::desktop) struct FilePicker {
    mode: FileMode,
    owner: egui::ViewportInfo,
    browser: Browser,
}

impl Workspace {
    pub(in crate::desktop) fn open_export(&mut self, ctx: &egui::Context) {
        let format = self.export_format;
        let settings = &self.scanner.options.batch;
        let batch = settings.per_group || settings.max_pages > 0 || !settings.copies.is_empty();
        let pages = if batch || format.is_multipage() || !self.edits.marked.is_empty() {
            self.output_pages()
        } else {
            self.document.page().cloned().into_iter().collect()
        };
        if pages.is_empty() {
            return;
        }
        let mode = if batch || (!format.is_multipage() && pages.len() > 1) {
            self.batch_mode(pages, false)
        } else {
            FileMode::Export(format, pages, None, self.scanner.options.export.clone())
        };
        self.open_files(mode, ctx);
    }

    fn batch_mode(&self, pages: Vec<Page>, group: bool) -> FileMode {
        let mut profile = self.scanner.profile();
        profile.format = self.export_format;
        profile.batch.per_group |= group;
        let name = self
            .preferences
            .store
            .active
            .clone()
            .unwrap_or_else(|| "Default".into());
        FileMode::Batch(pages, Box::new(profile), name)
    }

    pub(super) fn export_groups(&mut self, ctx: &egui::Context) {
        let pages = self.output_pages();
        if !pages.is_empty() {
            self.open_files(self.batch_mode(pages, true), ctx);
        }
    }

    pub(in crate::desktop) fn open_files(&mut self, mode: FileMode, ctx: &egui::Context) {
        self.open_owned(mode, ctx, ctx.input(|i| i.viewport().clone()));
    }

    pub(super) fn open_owned(
        &mut self,
        mode: FileMode,
        ctx: &egui::Context,
        owner: egui::ViewportInfo,
    ) {
        if let Some(pending) = &self.files {
            focus(ctx, pending.mode.title());
            self.status = Status::message("A file window is already open.");
            return;
        }
        let folder = self
            .last_folder
            .clone()
            .or_else(|| {
                let places = directories::UserDirs::new()?;
                Some(
                    places
                        .document_dir()
                        .unwrap_or(places.home_dir())
                        .to_owned(),
                )
            })
            .unwrap_or_else(|| ".".into());
        let browser = Browser::new(folder, &mode, ctx);
        self.files = Some(FilePicker {
            mode,
            owner,
            browser,
        });
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    pub(super) fn poll_files(&mut self, parent: &egui::Ui) {
        let Some(mut pending) = self.files.take() else {
            return;
        };
        let mut result = None;
        let close = owned(
            parent,
            pending.mode.title(),
            [760., 494.],
            &pending.owner,
            |ui| {
                result = pending
                    .browser
                    .show(ui, &pending.mode, self.worker.is_none());
            },
        );
        if close || pending.browser.cancelled {
            return;
        }
        if let Some((paths, replace)) = result {
            self.accept_files(pending.mode, paths, replace, parent.ctx());
        } else {
            self.files = Some(pending);
        }
    }

    fn accept_files(
        &mut self,
        mode: FileMode,
        paths: Vec<PathBuf>,
        replace: bool,
        ctx: &egui::Context,
    ) {
        let Some(path) = paths.first().cloned() else {
            return;
        };
        self.last_folder = match mode {
            FileMode::Folder | FileMode::Batch(..) => Some(path.clone()),
            _ => path.parent().map(|dir| dir.to_owned()),
        };
        let operation = match mode {
            FileMode::Calibration => Operation::ColorProfile(path),
            FileMode::Reader => {
                let reader = &mut self.scanner.options.export.recognition;
                if reader.provider != scanna::OcrProvider::Tesseract {
                    reader.language.clear();
                }
                reader.tesseract = path;
                reader.provider = scanna::OcrProvider::Tesseract;
                self.preferences.visible = true;
                return;
            }
            FileMode::Program => {
                self.scanner.options.export.after_save = Some(path);
                self.preferences.visible = true;
                return;
            }
            FileMode::Model(target) => {
                self.select_model(target, path);
                return;
            }
            FileMode::Source => {
                match scanna::Scanner::from_file(&path) {
                    Ok(device) => self.choose_virtual(device, ctx),
                    Err(error) => {
                        self.status = Status::failure("Cannot use this image source.", &error)
                    }
                }
                return;
            }
            FileMode::Import => Operation::Import(paths),
            FileMode::Folder => {
                self.scanner.options.output.directory = path;
                self.preferences.visible = true;
                return;
            }
            FileMode::Batch(pages, mut profile, name) => {
                profile.output.directory = path;
                Operation::BatchExport {
                    profile,
                    name,
                    pages,
                }
            }
            FileMode::Export(format, pages, password, encoding) => Operation::Export {
                encoding,
                format,
                pages,
                destination: path,
                password,
                replace,
            },
        };
        self.start(operation, ctx);
    }
}

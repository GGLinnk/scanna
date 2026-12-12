//! Non-blocking, parent-centered file windows for import, export and output profiles.

mod browser;
mod listing;

use super::{auxiliary::owned, focus};
use crate::desktop::{Workspace, worker::Operation, workspace::Status};
use browser::Browser;
use eframe::egui;
use scanna::{ExportFormat, OutputPlan, Page};
use std::path::PathBuf;

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "pbm", "pgm", "ppm", "pam",
];

pub(in crate::desktop) enum FileMode {
    Import,
    Folder,
    Export(ExportFormat, Vec<Page>, Option<zeroize::Zeroizing<String>>),
    Batch(ExportFormat, Vec<Page>, OutputPlan),
}

impl FileMode {
    fn title(&self) -> &'static str {
        match self {
            Self::Import => "Import images",
            Self::Folder => "Automatic output folder",
            Self::Batch(..) => "Export numbered images",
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

            FileMode::Export(format, pages, password) => Operation::Export {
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

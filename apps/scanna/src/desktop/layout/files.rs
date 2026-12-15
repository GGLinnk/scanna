//! Non-blocking, parent-centered file windows for import, export and output profiles.

mod browser;
mod copies;
mod listing;
mod review;

use super::{auxiliary::owned, focus};
use crate::desktop::{Workspace, theme, worker::Operation, workspace::Status};
use browser::Browser;
use eframe::egui;
use scanna::{ExportFormat, Page, ScanProfile};
use std::path::PathBuf;

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "jxl", "bmp", "tif", "tiff", "gif", "pbm", "pgm", "ppm", "pam",
];

fn group_option(ui: &mut egui::Ui, include: &mut bool, label: &str, help: &str) -> bool {
    let shortcut = super::alt_shortcut(ui, egui::Key::G);
    let check = ui
        .checkbox(include, theme::cue(ui, label, egui::Key::G))
        .on_hover_text(help);
    if shortcut && !check.changed() {
        *include = !*include;
    }
    shortcut || check.changed()
}

pub(in crate::desktop) enum FileMode {
    Import,
    Source,
    Program,
    Reader,
    Calibration,
    Authorities,
    Model(super::analysis::ModelFile),
    Folder,
    Copies(Box<copies::CopyDraft>),
    Export(
        ExportFormat,
        Vec<Page>,
        Option<zeroize::Zeroizing<String>>,
        scanna::ExportSettings,
    ),
    Batch(
        Vec<Page>,
        Box<ScanProfile>,
        String,
        Option<zeroize::Zeroizing<String>>,
    ),
}

impl FileMode {
    fn title(&self) -> &'static str {
        match self {
            Self::Authorities => "Open AirScan authority list",
            Self::Calibration => "Open scanner color profile",
            Self::Reader => "Choose OCR program",
            Self::Program => "Choose post-save program",
            Self::Model(_) => "Open ONNX model",
            Self::Source => "Choose scanner image",
            Self::Import => "Import images",
            Self::Folder => "Profile output folder",
            Self::Copies(_) => "Scan with page copies",
            Self::Batch(_, _, _, Some(_)) => super::protection::FOLDER,
            Self::Batch(..) => "Export to folder",
            Self::Export(_, _, Some(_), _) => super::protection::DESTINATION,
            Self::Export(ExportFormat::SearchablePdf, ..) => "Export searchable PDF",
            Self::Export(ExportFormat::Text, ..) => "Export text",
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
        let batch = self.scanner.options.batch.needs_folder();
        let pages: Vec<_> = self
            .export_views(batch || format.is_multipage())
            .cloned()
            .collect();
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

    pub(super) fn open_document_export(&mut self, format: ExportFormat, ctx: &egui::Context) {
        let pages = self.output_pages();
        if !pages.is_empty() {
            self.open_files(
                FileMode::Export(format, pages, None, self.scanner.options.export.clone()),
                ctx,
            );
        }
    }

    pub(super) fn output_profile(&self) -> ScanProfile {
        let mut profile = self.scanner.profile();
        profile.format = self.export_format;
        profile
    }

    pub(super) fn save_to_profile(&mut self, ctx: &egui::Context) {
        self.start(
            Operation::BatchExport {
                pages: self.output_pages(),
                profile: Box::new(self.output_profile()),
                name: self.output_profile_name(),
                password: None,
            },
            ctx,
        );
    }

    fn batch_mode(&self, pages: Vec<Page>, group: bool) -> FileMode {
        let mut profile = self.output_profile();
        profile.batch.per_group |= group;
        FileMode::Batch(pages, Box::new(profile), self.output_profile_name(), None)
    }

    pub(super) fn output_profile_name(&self) -> String {
        self.preferences
            .store
            .active
            .clone()
            .unwrap_or_else(|| "Default".into())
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
        if let Some(pending) = self.files.iter().find(|p| p.mode.title() == mode.title()) {
            focus(ctx, pending.mode.title());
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
        self.files.push(FilePicker {
            mode,
            owner,
            browser,
        });
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    pub(super) fn poll_files(&mut self, parent: &egui::Ui) {
        let mut files = std::mem::take(&mut self.files);
        let mut index = 0;
        while index < files.len() {
            let pending = &mut files[index];
            let mut result = None;
            let source = matches!(
                pending.mode,
                FileMode::Source
                    | FileMode::Calibration
                    | FileMode::Authorities
                    | FileMode::Reader
                    | FileMode::Program
                    | FileMode::Folder
                    | FileMode::Copies(_)
            );
            let enabled = self.worker.is_none()
                && (!matches!(pending.mode, FileMode::Copies(_))
                    || self.scanner.request(false).is_some())
                && (!source || (!self.scanner_busy() && self.scanner.series_pages().is_none()));
            let close = owned(
                parent,
                pending.mode.title(),
                [760., 494.],
                &pending.owner,
                |ui| {
                    result = pending.browser.show(ui, &mut pending.mode, enabled, self);
                },
            );
            if close || pending.browser.cancelled {
                files.remove(index);
            } else if let Some((paths, target)) = result {
                let mode = files.remove(index).mode;
                self.accept_files(mode, paths, target, parent.ctx());
            } else {
                index += 1;
            }
        }
        files.append(&mut self.files);
        self.files = files;
    }

    pub(super) fn has_file_window(&self, title: &str) -> bool {
        self.files.iter().any(|picker| picker.mode.title() == title)
    }

    fn accept_files(
        &mut self,
        mode: FileMode,
        paths: Vec<PathBuf>,
        target: Option<scanna::ExportTarget>,
        ctx: &egui::Context,
    ) {
        let Some(path) = paths.first().cloned() else {
            return;
        };
        self.last_folder = match mode {
            FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..) => Some(path.clone()),
            _ => path.parent().map(|dir| dir.to_owned()),
        };
        let operation = match mode {
            FileMode::Authorities => Operation::Authorities(path),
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
            FileMode::Copies(draft) => {
                match scanna::PageCopies::new(&path, draft.format)
                    .and_then(|copies| copies.with_tiff_groups(draft.keep_groups))
                {
                    Ok(copies) => self.scan_with_copies(copies, draft.series, ctx),
                    Err(error) => {
                        self.status = Status::failure("Cannot prepare page copies.", &error)
                    }
                }
                return;
            }
            FileMode::Folder => {
                self.scanner.options.output.directory = path;
                self.preferences.visible = true;
                return;
            }
            FileMode::Batch(pages, mut profile, name, password) => {
                profile.output.directory = path;
                Operation::BatchExport {
                    password,
                    profile,
                    name,
                    pages,
                }
            }
            FileMode::Export(format, pages, password, encoding) => Operation::Export {
                encoding,
                format,
                pages,
                destination: target.unwrap_or_else(|| scanna::ExportTarget::new_file(&path)),
                password,
            },
        };
        self.start(operation, ctx);
    }
}

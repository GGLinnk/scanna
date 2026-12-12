//! File window state and navigation.

mod conflict;
#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod group_tests;
mod view;

use super::{
    FileMode,
    listing::{self, Entry, Request},
};
use conflict::Conflict;
use eframe::egui;
use scanna::{ExportFormat, ExportTarget};
use std::{collections::BTreeSet, path::PathBuf, sync::mpsc::TryRecvError};

pub(super) type Selection = (Vec<PathBuf>, Option<ExportTarget>);

#[derive(Default)]
pub(super) struct Browser {
    directory: PathBuf,
    address: String,
    entries: Vec<Entry>,
    visible: Vec<usize>,
    selection: BTreeSet<usize>,
    anchor: Option<usize>,
    current: Option<usize>,
    pending: Option<Request>,
    search: String,
    hidden: bool,
    keep_groups: bool,
    name: String,
    creating: Option<String>,
    conflict: Option<Conflict>,
    message: String,
    ready: bool,
    pub(super) cancelled: bool,
}

impl Browser {
    pub(super) fn new(directory: PathBuf, mode: &FileMode, ctx: &egui::Context) -> Self {
        let mut browser = Self::default();
        if let FileMode::Export(format, _, password, _) = mode {
            let base = if password.is_some() {
                "Scanna protected"
            } else if *format == ExportFormat::SearchablePdf {
                "Scanna searchable"
            } else {
                "Scanna"
            };
            browser.name = format!("{base}.{}", format.extension());
        }
        browser.load(directory, false, ctx);
        browser
    }

    fn load(&mut self, directory: PathBuf, create: bool, ctx: &egui::Context) {
        self.message.clear();
        self.conflict = None;
        self.creating = None;
        self.address = directory.display().to_string();
        self.pending = match listing::read(directory, create, ctx.clone()) {
            Ok(request) => Some(request),
            Err(error) => {
                self.message = error.to_string();
                None
            }
        };
    }

    fn poll(&mut self, mode: &FileMode) {
        let Some(request) = &self.pending else {
            return;
        };
        match request.try_recv() {
            Ok(Ok((path, rows))) => {
                self.directory = path;
                self.entries = rows;
                self.search.clear();
                self.filter(mode);
                self.ready = true;
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.message = "The folder reader stopped.".into(),
            Ok(Err(error)) => self.message = error.to_string(),
        }
        if self.ready {
            self.address = self.directory.display().to_string();
        }
        self.pending = None;
    }

    fn filter(&mut self, mode: &FileMode) {
        let search = self.search.trim().to_lowercase();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.matches(mode, &search, self.hidden))
            .map(|(index, _)| index)
            .collect();
        self.selection.clear();
        self.current = None;
        self.anchor = None;
        self.conflict = None;
    }

    fn select(&mut self, row: usize, modifiers: egui::Modifiers, mode: &FileMode) {
        let index = self.visible[row];
        let entry = &self.entries[index];
        self.current = Some(row);
        self.message.clear();
        self.conflict = None;
        let multiple = matches!(mode, FileMode::Import) && !entry.directory;
        if !multiple || !modifiers.command {
            self.selection.clear();
        }
        if multiple
            && modifiers.shift
            && let Some(anchor) = self.anchor
        {
            for i in &self.visible[anchor.min(row)..=anchor.max(row)] {
                if !self.entries[*i].directory {
                    self.selection.insert(*i);
                }
            }
        } else {
            self.anchor = Some(row);
            if !self.selection.remove(&index) {
                self.selection.insert(index);
            }
        }
        if !entry.directory && matches!(mode, FileMode::Export(..)) {
            self.name.clone_from(&entry.name);
        }
    }

    fn folder(&self) -> Option<PathBuf> {
        let entry = self.entries.get(*self.visible.get(self.current?)?)?;
        entry.directory.then(|| entry.path.clone())
    }

    fn destination(&mut self, format: ExportFormat, ctx: &egui::Context) -> Option<Selection> {
        let name = self.name.trim();
        if !listing::simple_name(name) {
            self.message = "Enter a file name without a path.".into();
            return None;
        }
        let mut path = self.directory.join(name);
        if path.extension().is_none() {
            path.set_extension(format.extension());
        }
        if !ExportFormat::from_path(&path).is_ok_and(|f| f.extension() == format.extension()) {
            self.message = format!("Use a .{} file for this format.", format.extension());
            return None;
        }
        if self.conflict.is_some() {
            return None;
        }
        if let Some(entry) = self.entries.iter().find(|entry| {
            entry.path == path
                || (cfg!(any(windows, target_os = "macos"))
                    && entry
                        .path
                        .as_os_str()
                        .eq_ignore_ascii_case(path.as_os_str()))
        }) {
            if entry.directory {
                self.message = "A folder already has that name.".into();
            } else {
                self.message.clear();
                self.conflict = Some(Conflict::begin(path, ctx.clone()));
                ctx.request_repaint();
            }
            return None;
        }
        Some((vec![path], None))
    }

    fn can_submit(&self, mode: &FileMode) -> bool {
        if !self.ready || self.pending.is_some() {
            return false;
        }
        if let Some(name) = &self.creating {
            return listing::simple_name(name);
        }
        if self.folder().is_some() {
            return true;
        }
        match mode {
            FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..) => true,
            FileMode::Export(..) => listing::simple_name(self.name.trim()),
            _ => self.selection.iter().any(|&index| {
                self.entries
                    .get(index)
                    .is_some_and(|entry| !entry.directory)
            }),
        }
    }

    fn submit(&mut self, mode: &FileMode, ctx: &egui::Context) -> Option<Selection> {
        if self.pending.is_some() || !self.ready {
            return None;
        }
        if let Some(name) = &self.creating {
            if listing::simple_name(name) {
                self.load(self.directory.join(name), true, ctx);
            } else {
                self.message = "Enter a single folder name.".into();
            }
            return None;
        }
        if let Some(folder) = self.folder()
            && matches!(
                mode,
                FileMode::Source
                    | FileMode::Import
                    | FileMode::Model(_)
                    | FileMode::Program
                    | FileMode::Reader
                    | FileMode::Calibration
                    | FileMode::Authorities
                    | FileMode::Export(..)
            )
        {
            self.load(folder, false, ctx);
            return None;
        }
        match mode {
            FileMode::Source
            | FileMode::Import
            | FileMode::Model(_)
            | FileMode::Program
            | FileMode::Reader
            | FileMode::Calibration
            | FileMode::Authorities => {
                let paths: Vec<_> = self
                    .selection
                    .iter()
                    .map(|i| &self.entries[*i])
                    .filter(|entry| !entry.directory)
                    .map(|entry| entry.path.clone())
                    .collect();
                if paths.is_empty() {
                    self.message = "Choose a file to open.".into();
                    None
                } else {
                    Some((paths, None))
                }
            }
            FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..) => Some((
                vec![self.folder().unwrap_or_else(|| self.directory.clone())],
                None,
            )),
            FileMode::Export(format, ..) => self.destination(*format, ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_requires_a_current_choice_and_filtering_clears_the_action() {
        let mut browser = Browser {
            ready: true,
            ..Default::default()
        };
        browser.entries.push(Entry {
            path: "sheet.png".into(),
            name: "sheet.png".into(),
            directory: false,
            hidden: false,
            size: 1,
        });
        let mode = FileMode::Import;
        browser.filter(&mode);
        assert!(!browser.can_submit(&mode));
        browser.select(0, egui::Modifiers::NONE, &mode);
        assert!(browser.can_submit(&mode));
        browser.search = "unrelated".to_owned();
        browser.filter(&mode);
        assert!(!browser.can_submit(&mode));
        assert!(browser.can_submit(&FileMode::Folder));
        browser.creating = Some("../invalid".into());
        assert!(!browser.can_submit(&FileMode::Folder));
        browser.creating = Some("Archive".into());
        assert!(browser.can_submit(&FileMode::Folder));
    }

    #[test]
    fn repeating_save_never_approves_replacement() {
        let ctx = egui::Context::default();
        let mut browser = Browser {
            directory: "folder".into(),
            name: "scan".into(),
            ..Default::default()
        };
        browser.entries.push(Entry {
            path: browser.directory.join("scan.pdf"),
            name: "scan.pdf".into(),
            directory: false,
            hidden: false,
            size: 1,
        });
        assert!(browser.destination(ExportFormat::Pdf, &ctx).is_none());
        assert!(browser.conflict.is_some());
        assert!(browser.destination(ExportFormat::Pdf, &ctx).is_none());
        browser.conflict = None;
        browser.name = "report".into();
        assert!(
            browser
                .destination(ExportFormat::Pdf, &ctx)
                .unwrap()
                .1
                .is_none()
        );
        browser.name = "../no".into();
        assert!(browser.destination(ExportFormat::Pdf, &ctx).is_none());
    }
}

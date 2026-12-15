//! A directory is usable only after the current address has been read successfully.

use super::{
    Browser, FileMode,
    listing::{self, Request},
};
use eframe::egui;
use std::{path::PathBuf, sync::mpsc::TryRecvError};

#[derive(Default)]
pub(super) enum FolderState {
    #[default]
    Editing,
    Opening(Request),
    Creating(Request),
    Unavailable(String),
    Ready,
}

impl FolderState {
    pub(super) fn ready(&self) -> bool {
        matches!(self, Self::Ready)
    }

    pub(super) fn issue(&self) -> Option<&str> {
        match self {
            Self::Unavailable(reason) => Some(reason),
            _ => None,
        }
    }
}

impl Browser {
    pub(super) fn edit_address(&mut self) {
        // Dropping the receiver keeps a late directory read from committing over a new draft.
        self.folder_state = FolderState::Editing;
        self.entries.clear();
        self.visible.clear();
        self.clear_selection();
        self.creating = None;
        self.message.clear();
    }

    pub(super) fn requested_directory(&self) -> Option<PathBuf> {
        if self.folder_state.ready() {
            return Some(self.directory.clone());
        }
        (!self.address.trim().is_empty()).then(|| self.directory.join(&self.address))
    }

    pub(super) fn load(&mut self, directory: PathBuf, ctx: &egui::Context) {
        self.address = directory.display().to_string();
        self.open_directory(Some(directory), ctx);
    }

    pub(super) fn open_directory(&mut self, directory: Option<PathBuf>, ctx: &egui::Context) {
        self.edit_address();
        let Some(directory) = directory else {
            self.folder_state = FolderState::Unavailable("Enter a folder path.".into());
            return;
        };
        self.request_folder(Some(directory), ctx);
    }

    pub(super) fn request_folder(&mut self, directory: Option<PathBuf>, ctx: &egui::Context) {
        match listing::read(directory, false, &self.places, ctx) {
            Ok(request) => self.folder_state = FolderState::Opening(request),
            Err(error) => self.folder_error(false, error),
        }
    }

    pub(super) fn create_folder(&mut self, directory: PathBuf, ctx: &egui::Context) {
        self.message.clear();
        match listing::read(Some(directory), true, &self.places, ctx) {
            Ok(request) => self.folder_state = FolderState::Creating(request),
            Err(error) => self.folder_error(true, error),
        }
    }

    fn folder_error(&mut self, creating: bool, error: impl std::fmt::Display) {
        if creating {
            self.folder_state = FolderState::Ready;
            self.message = format!("Could not create or open this folder. {error}");
        } else {
            self.folder_state =
                FolderState::Unavailable(format!("Could not open this folder. {error}"));
        }
    }

    pub(super) fn poll(&mut self, mode: &FileMode) {
        let (request, creating) = match &self.folder_state {
            FolderState::Opening(request) => (request, false),
            FolderState::Creating(request) => (request, true),
            _ => return,
        };
        match request.try_recv() {
            Ok((path, Ok(rows))) => {
                self.address = path.display().to_string();
                self.directory = path;
                self.entries = rows;
                self.search.clear();
                self.creating = None;
                self.message.clear();
                self.filter(mode);
                self.folder_state = FolderState::Ready;
            }
            Err(TryRecvError::Empty) => (),
            Err(TryRecvError::Disconnected) => {
                self.folder_error(creating, "The folder reader stopped.")
            }
            Ok((path, Err(error))) => {
                if self.address.is_empty() && !creating {
                    self.address = path.display().to_string();
                }
                self.folder_error(creating, error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{
        Workspace,
        layout::tests::{check_explanation, tool_labels},
        theme,
    };
    use egui::{Key, Modifiers};
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };
    use scanna::{ExportFormat, Page};
    use std::{io, sync::mpsc};

    const INVALID: &str = "Could not open this folder. Check the folder name.";

    fn opened() -> Browser {
        Browser {
            folder_state: FolderState::Ready,
            directory: "Scans".into(),
            address: "Scans".into(),
            name: "Batch.pdf".into(),
            ..Default::default()
        }
    }

    fn document() -> (Workspace, FileMode) {
        let mut workspace = Workspace::empty();
        let page = Page::from_image(image::DynamicImage::new_luma8(18, 8), "Test".into()).unwrap();
        workspace.document.append(vec![page.clone()]);
        let mode = FileMode::Export(ExportFormat::Pdf, vec![page], None, Default::default());
        (workspace, mode)
    }

    #[test]
    fn a_failed_folder_read_never_submits_the_previous_selection() {
        let context = egui::Context::default();
        let (_, export) = document();
        for mode in [FileMode::Import, FileMode::Folder, export] {
            let mut browser = opened();
            browser.entries.push(listing::Entry {
                path: browser.directory.join("One.png"),
                name: "One.png".into(),
                directory: false,
                hidden: false,
                size: 1,
            });
            browser.filter(&mode);
            if matches!(mode, FileMode::Import) {
                browser.select(0, Modifiers::NONE, &mode);
            }
            assert!(browser.can_submit(&mode));
            browser.address = "Missing".into();
            browser.edit_address();
            assert!(browser.selection.is_empty() && browser.current.is_none());
            assert!(browser.submit(&mode, &context).is_none());
            let (sender, request) = mpsc::channel();
            browser.folder_state = FolderState::Opening(request);
            assert!(!browser.can_submit(&mode));
            sender
                .send(("Scans/Missing".into(), Err(io::ErrorKind::NotFound.into())))
                .unwrap();
            browser.poll(&mode);
            assert_eq!(browser.address, "Missing");
            assert_eq!(browser.name, "Batch.pdf");
            assert!(browser.folder_state.issue().is_some());
            for _ in 0..2 {
                assert!(!browser.can_submit(&mode));
                assert!(browser.submit(&mode, &context).is_none());
            }
            assert_eq!(
                browser.requested_directory(),
                Some(browser.directory.join("Missing"))
            );
        }
    }

    #[test]
    fn a_late_result_cannot_replace_the_new_folder_draft() {
        let mut browser = opened();
        let (sender, request) = mpsc::channel();
        browser.folder_state = FolderState::Opening(request);
        browser.address = "New".into();
        browser.edit_address();
        assert!(sender.send(("Old".into(), Ok(Vec::new()))).is_err());
        browser.poll(&FileMode::Folder);
        assert!(matches!(browser.folder_state, FolderState::Editing));
        assert_eq!(browser.address, "New");
        assert!(!browser.can_submit(&FileMode::Folder));
        browser.address = " Draft".into();
        assert_eq!(
            browser.requested_directory(),
            Some(browser.directory.join(" Draft"))
        );
        browser.address = "   ".into();
        browser.open_directory(browser.requested_directory(), &egui::Context::default());
        assert_eq!(browser.folder_state.issue(), Some("Enter a folder path."));
    }

    #[test]
    fn a_failed_creation_retains_the_name_and_never_chooses_the_parent() {
        let mut browser = opened();
        let mode = FileMode::Folder;
        let (sender, request) = mpsc::channel();
        browser.creating = Some("Archive".into());
        browser.folder_state = FolderState::Creating(request);
        assert!(!browser.can_submit(&mode));
        sender
            .send((
                "Scans/Archive".into(),
                Err(io::ErrorKind::AlreadyExists.into()),
            ))
            .unwrap();
        browser.poll(&mode);
        assert_eq!(browser.creating.as_deref(), Some("Archive"));
        assert!(!browser.message.is_empty());
        assert_eq!(browser.address, "Scans");
        browser.creating = Some("Corrected".into());
        let target = browser.directory.join("Corrected");
        let (sender, request) = mpsc::channel();
        browser.folder_state = FolderState::Creating(request);
        sender.send((target.clone(), Ok(Vec::new()))).unwrap();
        browser.poll(&mode);
        assert!(browser.creating.is_none());
        let (paths, _) = browser.submit(&mode, &egui::Context::default()).unwrap();
        assert_eq!(paths, [target]);
    }

    #[test]
    fn typing_a_folder_revokes_the_previous_replacement_choice() {
        let (workspace, mode) = document();
        let mut browser = opened();
        browser.conflict = Some(super::super::Conflict::Blocked {
            path: browser.directory.join(&browser.name),
            reason: "Changed on disk".into(),
        });
        let mut view = Harness::builder()
            .with_size([728., 424.])
            .with_pixels_per_point(1.5)
            .with_context_setup(theme::configure)
            .build_ui_state(
                |ui, (workspace, mode, browser)| {
                    assert!(browser.show(ui, mode, true, workspace).is_none());
                },
                (workspace, mode, browser),
            );
        view.run();
        view.get_by_label("Keep both");
        view.key_press_modifiers(Modifiers::COMMAND, Key::L);
        view.run();
        view.get_by_label("Folder path").type_text("Incoming");
        view.run();
        assert_eq!(view.state().2.address, "Incoming");
        assert!(view.state().2.conflict.is_none());
        assert!(view.get_by_label("Save").accesskit_node().is_disabled());
        view.key_press_modifiers(Modifiers::ALT, Key::K);
        view.run();
        assert!(view.state().2.selection.is_empty());
        view.state_mut().2.folder_state = FolderState::Unavailable(INVALID.into());
        view.run();
        view.get_by_label(INVALID).focus();
        view.run();
        assert!(view.get_by_label("Save").accesskit_node().is_disabled());
        assert_eq!(view.state().2.name, "Batch.pdf");
    }

    #[test]
    fn folder_explanations_keep_the_address_and_save_actions_aligned() {
        for appearance in [egui::Theme::Light, egui::Theme::Dark] {
            for scale in [1., 1.25, 1.5, 2.] {
                for size in [[500., 370.], [760., 494.]] {
                    let context = egui::Context::default();
                    context.set_theme(appearance);
                    theme::configure(&context);
                    let (workspace, mut mode) = document();
                    let mut browser = opened();
                    browser.address = "Missing".into();
                    browser.edit_address();
                    let mut draw = |ui: &mut egui::Ui| {
                        assert!(browser.show(ui, &mut mode, true, &workspace).is_none());
                    };
                    tool_labels(&context, scale, size, &mut draw);
                    let before = tool_labels(&context, scale, size, &mut draw);
                    browser.folder_state = FolderState::Unavailable(INVALID.into());
                    let mut draw = |ui: &mut egui::Ui| {
                        assert!(browser.show(ui, &mut mode, true, &workspace).is_none());
                    };
                    let after = tool_labels(&context, scale, size, &mut draw);
                    for name in [
                        "Go",
                        "Refresh",
                        "New folder",
                        "File name",
                        "Batch.pdf",
                        "Cancel",
                        "Save",
                    ] {
                        assert_eq!(before[name], after[name], "{name} at {size:?} and {scale}");
                    }
                    let icon = after["i"];
                    assert!(icon.right() < after["Go"].left());
                    assert!((icon.center().y - after["Go"].center().y).abs() <= 1.);
                    check_explanation(&context, scale, size, icon, INVALID, &mut draw);
                }
            }
        }
    }
}

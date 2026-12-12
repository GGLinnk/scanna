//! Review one existing file without blocking the export window.

use crate::desktop::{layout, theme};
use eframe::egui::{self, Key};
use scanna::{DocumentError, ExportTarget};
use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub(super) enum Conflict {
    Checking {
        path: PathBuf,
        result: Receiver<Result<ExportTarget, DocumentError>>,
    },
    Ready(ExportTarget),
    Blocked {
        path: PathBuf,
        reason: String,
    },
}

impl Conflict {
    pub(super) fn begin(path: PathBuf, ctx: egui::Context) -> Self {
        let (sender, result) = mpsc::channel();
        let file = path.clone();
        let worker = std::thread::Builder::new()
            .name("scanna-destination".into())
            .spawn(move || {
                if sender.send(ExportTarget::review(&file)).is_ok() {
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
            });
        match worker {
            Ok(_) => Self::Checking { path, result },
            Err(error) => Self::Blocked {
                path,
                reason: error.to_string(),
            },
        }
    }

    fn path(&self) -> &Path {
        match self {
            Self::Checking { path, .. } | Self::Blocked { path, .. } => path,
            Self::Ready(target) => target.path(),
        }
    }

    pub(super) fn poll(&mut self) {
        let Self::Checking { path, result } = self else {
            return;
        };
        let reason = match result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => "File check interrupted.".to_owned(),
            Ok(Ok(target)) if target.existing_bytes().is_some() => {
                *self = Self::Ready(target);
                return;
            }
            Ok(Ok(_)) => "The original moved. Refresh the folder.".to_owned(),
            Ok(Err(error)) => error
                .source()
                .map_or_else(|| error.to_string(), ToString::to_string),
        };
        *self = Self::Blocked {
            path: path.clone(),
            reason,
        };
    }

    pub(super) fn notice(&self, ui: &mut egui::Ui) {
        theme::action_row(ui, |ui| {
            let (title, detail) = match self {
                Self::Checking { .. } => ("Checking file…", "You can still save a copy."),
                Self::Ready(_) => (
                    "File already exists",
                    "Keep both adds a number to the new file.",
                ),
                Self::Blocked { reason, .. } => ("Cannot replace file", reason.as_str()),
            };
            ui.label(theme::emphasis(title));
            ui.add_space(theme::ITEM_SPACE);
            ui.add(egui::Label::new(theme::muted(detail)).truncate())
                .on_hover_text(detail);
        });
    }

    pub(super) fn actions(
        slot: &mut Option<Self>,
        ui: &mut egui::Ui,
        enabled: bool,
    ) -> Option<ExportTarget> {
        let conflict = slot.as_ref()?;
        let replace_allowed = enabled && matches!(conflict, Self::Ready(_));
        let copy = ui
            .add_enabled(enabled, theme::primary(ui, "Keep both"))
            .on_hover_text("Save a numbered copy (Alt+K)")
            .clicked()
            || enabled && layout::alt_shortcut(ui, Key::K);
        ui.label(theme::muted("Alt+K"));
        ui.add_space(theme::SECTION_SPACE);
        let replace = ui
            .add_enabled(replace_allowed, theme::quiet("Replace file"))
            .on_hover_text("Replace only if the checked file is unchanged (Alt+R)")
            .clicked()
            || replace_allowed && layout::alt_shortcut(ui, Key::R);
        ui.label(theme::muted("Alt+R"));
        ui.add_space(theme::SECTION_SPACE);
        if copy {
            return Some(ExportTarget::keep_both(conflict.path()));
        }
        if replace && let Some(Self::Ready(target)) = slot.take() {
            return Some(target);
        }
        None
    }
}

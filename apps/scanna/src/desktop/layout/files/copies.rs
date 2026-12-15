//! A folder and copy format for one explicit scan or series.

use super::{FileMode, Workspace};
use crate::desktop::{layout, theme};
use eframe::egui::{self, Key};
use scanna::{DuplexBack, ExportFormat, PageCopies, PaperFormat, ScanProfile, ScanRequest};

const FORMAT_WIDTH: f32 = 108.;
pub(super) const OPTION_ROWS: u8 = 2;

pub(in crate::desktop) struct CopyDraft {
    pub(super) format: ExportFormat,
    pub(super) series: bool,
    pub(super) keep_groups: bool,
    options: ScanProfile,
    output: ExportFormat,
    request: Option<ScanRequest>,
    limit: u32,
    back: DuplexBack,
    skip: bool,
    crop: Option<[f32; 4]>,
    paper: PaperFormat,
    source: String,
}

impl Workspace {
    pub(in crate::desktop) fn open_page_copies(&mut self, ctx: &egui::Context) {
        self.open_files(FileMode::Copies(Box::new(CopyDraft::new(self))), ctx);
    }
}

impl CopyDraft {
    pub(super) fn new(workspace: &Workspace) -> Self {
        let scanner = &workspace.scanner;
        let source = scanner.selected_source().map_or_else(
            || "Choose a scanner".to_owned(),
            |input| input.label.clone(),
        );
        Self {
            format: ExportFormat::Png,
            series: false,
            keep_groups: false,
            options: scanner.options.clone(),
            output: workspace.export_format,
            request: scanner.request(false),
            limit: scanner.capture_limit,
            back: scanner.back_side,
            skip: scanner.skip_blank_backs,
            crop: scanner.manual_crop.then_some(scanner.crop),
            paper: scanner.paper_format,
            source,
        }
    }

    pub(super) fn current(&self, workspace: &Workspace) -> bool {
        let scanner = &workspace.scanner;
        self.request.is_some()
            && self.request == scanner.request(false)
            && self.options == scanner.options
            && self.output == workspace.export_format
            && self.limit == scanner.capture_limit
            && self.back == scanner.back_side
            && self.skip == scanner.skip_blank_backs
            && self.crop == scanner.manual_crop.then_some(scanner.crop)
            && self.paper == scanner.paper_format
    }

    pub(super) fn refresh(&mut self, workspace: &Workspace) {
        let format = self.format;
        *self = Self::new(workspace);
        self.format = format;
    }

    fn feeder(&self) -> bool {
        self.request
            .as_ref()
            .is_some_and(|request| request.feeder_duplex.is_some())
    }

    pub(super) fn action(&self) -> &'static str {
        if !self.series {
            "Scan now"
        } else if self.feeder() {
            "Start batches"
        } else {
            "Start series"
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, current: bool) -> bool {
        theme::action_row(ui, |ui| {
            let label = ui.label("Image");
            if layout::alt_shortcut(ui, Key::I) {
                let formats = PageCopies::FORMATS;
                let index = formats
                    .iter()
                    .position(|format| *format == self.format)
                    .unwrap_or_default();
                self.format = formats[(index + 1) % formats.len()];
            }
            egui::ComboBox::from_id_salt("page-copy-format")
                .selected_text(self.format.label())
                .width(FORMAT_WIDTH)
                .show_ui(ui, |ui| {
                    theme::menu_list(ui);
                    for format in PageCopies::FORMATS {
                        ui.selectable_value(&mut self.format, format, format.label());
                    }
                })
                .response
                .labelled_by(label.id)
                .on_hover_text("Next image format (Alt+I)");
            ui.label(theme::muted("Alt+I"));
            ui.add_space(theme::SECTION_SPACE);
            let name = if self.feeder() {
                "Repeat batches"
            } else {
                "Scan series"
            };
            let toggle = ui.checkbox(&mut self.series, name);
            if layout::alt_shortcut(ui, Key::S) && !toggle.changed() {
                self.series = !self.series;
            }
            ui.label(theme::muted("Alt+S"));
            if ui.available_width() > FORMAT_WIDTH {
                ui.add_space(theme::SECTION_SPACE);
                ui.add(egui::Label::new(theme::muted(&self.source)).truncate())
                    .on_hover_text(&self.source);
            }
        });
        theme::action_row(ui, |ui| {
            ui.label(theme::emphasis("Unencrypted"));
            ui.add_space(theme::SECTION_SPACE);
            let backs = self.skip && self.feeder();
            if self.format != ExportFormat::Tiff || !current {
                self.keep_groups = false;
                ui.label(theme::muted(if backs {
                    "Copies include backs before blank filtering."
                } else {
                    "Each processed area gets a separate image."
                }));
                return false;
            }
            let changed = super::group_option(
                ui,
                &mut self.keep_groups,
                "Include group names",
                "Anyone with a copy can read the group assigned at capture. This applies only to TIFF copies from this scan or series.",
            );
            ui.add_space(theme::SECTION_SPACE);
            let notice = if backs {
                "Copies include backs before blank filtering."
            } else {
                "Anyone with a copy can read the names."
            };
            if ui.available_width() >= theme::label_width(ui, notice) {
                ui.label(theme::muted(notice));
            } else if backs {
                ui.label(theme::muted("All backs kept")).on_hover_text(notice);
            }
            changed
        }).inner
    }
}

//! Edit physical scanner bounds separately from the visible page and its export size.

use super::defaults::*;
use crate::desktop::{Workspace, layout, theme};
use eframe::egui::{self, Key, Modifiers};
use scanna::{PaperFormat, ScanArea, ScanRequest};

mod fields;
#[cfg(test)]
mod tests;

pub(in crate::desktop) struct AreaDraft {
    request: ScanRequest,
    original: Option<ScanArea>,
    manual: ScanArea,
    fixed: [f32; 2],
    custom: bool,
    pixels: bool,
    invalid_pixels: Option<[u32; 4]>,
    list_focus: Option<(egui::Id, usize)>,
}

impl Workspace {
    pub(in crate::desktop::layout) fn open_scan_area(&mut self, ctx: &egui::Context) {
        if self.scanner_busy() || self.series().is_some() {
            return;
        }
        let Some(request) = self.scanner.request(false) else {
            return;
        };
        if let Some(draft) = &self.area_draft {
            layout::focus(ctx, AREA_WINDOW);
            if draft.matches(&request) {
                return;
            }
        }
        self.area_draft = Some(AreaDraft::new(request, self.scanner.fixed_dimensions));
        ctx.request_repaint();
    }
}

pub(super) fn dimensions(area: ScanArea) -> String {
    let length = |mm| {
        if mm == ScanArea::TO_EDGE {
            String::from("Max")
        } else {
            format!("{mm:.1}")
        }
    };
    let width = length(area.width);
    let height = length(area.height);
    if area.width == ScanArea::TO_EDGE && area.height == ScanArea::TO_EDGE {
        "To both edges".into()
    } else {
        format!("{width} × {height} mm")
    }
}

pub(super) fn control(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let duplex = workspace.scanner.displays_duplex();
    let (value, hint) = if let Some(area) = workspace.scanner.area {
        let paper = area.paper_format();
        let name = paper.label().strip_prefix("US ").unwrap_or(paper.label());
        let hint = format!(
            "{}, {} mm from left, {} mm from top",
            dimensions(area),
            area.left,
            area.top
        );
        let value = if area.uses_edge() {
            match (
                area.width == ScanArea::TO_EDGE,
                area.height == ScanArea::TO_EDGE,
            ) {
                (true, true) => "To edges…".into(),
                (true, false) => "Max width…".into(),
                _ => "Max height…".into(),
            }
        } else if !duplex
            && area.width > area.height
            && !matches!(paper, PaperFormat::Custom { .. })
        {
            format!("{name} landscape…")
        } else {
            format!("{name}…")
        };
        (value, hint)
    } else if workspace.scanner.file_source() {
        (
            "Full page…".to_owned(),
            "Use the whole page or set the same area for each page in the file.".to_owned(),
        )
    } else {
        (
            "Full bed…".to_owned(),
            "Use the entire source or set a physical scan area.".to_owned(),
        )
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::ITEM_SPACE;
        ui.label(theme::emphasis(if duplex { "Area" } else { AREA_WINDOW }));
        if !ui.is_enabled() {
            ui.visuals_mut().hyperlink_color = theme::palette(ui.ctx()).text;
        }
        let label = format!("Scan area, {value} {hint}");
        if ui
            .link(value)
            .accessible_name(label)
            .on_hover_text(hint)
            .clicked()
        {
            workspace.open_scan_area(ui.ctx());
        }
        if duplex {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut turn = workspace.duplex_back() == scanna::DuplexBack::Rotate180;
                if ui
                    .checkbox(&mut turn, "Turn backs")
                    .on_hover_text(layout::BACK_SIDE_HINT)
                    .changed()
                {
                    workspace.scanner.toggle_backs();
                }
            });
        }
    });
}

pub(in crate::desktop::layout::peripherals) fn show(workspace: &mut Workspace, parent: &egui::Ui) {
    let Some(mut draft) = workspace.area_draft.take() else {
        return;
    };
    let mut done = false;
    let close = layout::auxiliary(parent, AREA_WINDOW, AREA_SIZE, |ui| {
        done = draft.content(workspace, ui);
    });
    if !close && !done {
        workspace.area_draft = Some(draft);
    }
}

impl AreaDraft {
    fn new(request: ScanRequest, fixed: Option<[f32; 2]>) -> Self {
        let original = request.area;
        let custom = original.is_some_and(|area| {
            area.uses_edge() || matches!(area.paper_format(), PaperFormat::Custom { .. })
        });
        Self {
            request,
            original,
            manual: original.unwrap_or(DEFAULT_SCAN_AREA),
            fixed: fixed.unwrap_or([DEFAULT_SCAN_AREA.width, DEFAULT_SCAN_AREA.height]),
            custom,
            pixels: false,
            invalid_pixels: None,
            list_focus: None,
        }
    }

    fn matches(&self, request: &ScanRequest) -> bool {
        request.scanner_id == self.request.scanner_id
            && request.source_id == self.request.source_id
            && request.resolution == self.request.resolution
            && request.area == self.original
    }

    fn selected(&self) -> usize {
        let Some(area) = self.request.area else {
            return 0;
        };
        if self.custom {
            return PaperFormat::PRESETS.len();
        }
        let format = area.paper_format();
        PaperFormat::PRESETS
            .iter()
            .position(|&sheet| sheet == format)
            .unwrap_or(PaperFormat::PRESETS.len())
    }

    fn select(&mut self, index: usize) {
        if self.custom
            && let Some(area) = self.request.area
        {
            self.manual = area;
        }
        self.custom = index == PaperFormat::PRESETS.len();
        self.invalid_pixels = None;
        self.request.area = match PaperFormat::PRESETS.get(index) {
            Some(PaperFormat::Original) => None,
            Some(&paper) => {
                let mut next =
                    ScanArea::from_paper(paper).expect("A named sheet has physical dimensions");
                if let Some(area) = self.request.area {
                    next.left = area.left;
                    next.top = area.top;
                    if !area.uses_edge() && area.width > area.height {
                        next = next.transposed();
                    }
                }
                Some(next)
            }
            None => Some(self.manual),
        };
    }

    fn sizes(&mut self, ui: &mut egui::Ui, height: f32) -> bool {
        let last = PaperFormat::PRESETS.len();
        let selected = self.selected();
        let mut next = selected;
        let mut submit = false;
        let focus = ui.memory(|m| m.focused());
        let mut activate = self.list_focus.is_none() && focus.is_none();
        if let Some((id, row)) = self.list_focus
            && Some(id) == focus
        {
            let navigation = ui.input_mut(|input| {
                let mut key = |k| input.consume_key(Modifiers::NONE, k);
                if key(Key::ArrowDown) {
                    Some((row + 1).min(last))
                } else if key(Key::ArrowUp) {
                    Some(row.saturating_sub(1))
                } else if key(Key::Home) {
                    Some(0)
                } else if key(Key::End) {
                    Some(last)
                } else if key(Key::Enter) {
                    submit = row == selected;
                    Some(row)
                } else {
                    None
                }
            });
            if let Some(destination) = navigation {
                // egui queues an arrow move before the list consumes the key.
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                next = destination;
                activate = true;
            }
        }
        let gap = ((height - theme::FIELD_HEIGHT * (last + 1) as f32) / last as f32)
            .clamp(0., theme::ITEM_SPACE);
        ui.spacing_mut().item_spacing.y = gap;
        for index in 0..=last {
            let label = match PaperFormat::PRESETS.get(index) {
                Some(PaperFormat::Original) => "Full bed",
                Some(paper) => paper.label(),
                None => "Custom",
            };
            let response = ui.add_sized(
                [AREA_LIST_WIDTH, theme::FIELD_HEIGHT],
                egui::Button::selectable(index == next, (label, egui::Atom::grow())),
            );
            if response.clicked() {
                next = index;
                activate = true;
            }
            if activate && index == next {
                response.request_focus();
            }
            if response.has_focus() || (activate && index == next) {
                self.list_focus = Some((response.id, index));
            }
        }
        if next != selected {
            self.select(next);
        }
        submit
    }

    fn content(&mut self, workspace: &mut Workspace, ui: &mut egui::Ui) -> bool {
        let height = ui.available_height() - theme::CONTROL_HEIGHT - theme::SECTION_SPACE;
        let mut apply = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let active = !workspace.scanner_busy() && workspace.series().is_none();
        let same = workspace
            .scanner
            .request(false)
            .is_some_and(|current| self.matches(&current));
        let mut ready = active && same;
        ui.spacing_mut().item_spacing.y = theme::SECTION_SPACE;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = AREA_GUTTER;
                ui.vertical(|ui| {
                    ui.set_width(AREA_LIST_WIDTH);
                    apply |= self.sizes(ui, height);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing =
                        egui::vec2(theme::SECTION_SPACE, theme::ITEM_SPACE);
                    ready &= self.fields(ui, active, same);
                });
            },
        );
        let mut cancel = false;
        ui.add_space((ui.available_height() - theme::CONTROL_HEIGHT).max(0.));
        theme::action_row(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                apply |= ui.add_enabled(ready, theme::primary(ui, "Apply")).clicked();
                cancel = ui.add(theme::quiet("Cancel")).clicked();
            });
        });
        if apply && ready && !cancel {
            workspace.scanner.fixed_dimensions = self.request.area.map(|_| self.fixed);
            if workspace.scanner.area != self.request.area {
                workspace.scanner.area = self.request.area;
                workspace.scan_settings_changed();
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            }
            return true;
        }
        cancel
    }
}

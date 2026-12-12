use super::defaults::*;
use crate::desktop::{Workspace, theme};
use eframe::egui::{self, PointerButton, Rect};
use scanna::{PageMove, PageNumber};

pub(super) fn target(
    workspace: &mut Workspace,
    ui: &egui::Ui,
    tile: &egui::Response,
    index: usize,
) -> Option<PageMove> {
    if tile.drag_started_by(PointerButton::Primary) {
        workspace.edits.dragged = Some(index);
    }
    let source = workspace.edits.dragged?;
    let pointer = ui.input(|input| input.pointer.interact_pos())?;
    if !ui.clip_rect().contains(pointer) || !tile.rect.contains(pointer) {
        return None;
    }
    let number = PageNumber::from_index(index)?;
    let (movement, x) = if pointer.x < tile.rect.center().x {
        (PageMove::Before(number), tile.rect.left())
    } else {
        (PageMove::After(number), tile.rect.right())
    };
    workspace.movable_selection(Some(source), movement)?;
    let color = theme::palette(ui.ctx()).accent;
    ui.painter().vline(
        x,
        tile.rect.y_range(),
        egui::Stroke::new(INSERTION_WIDTH, color),
    );
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    Some(movement)
}

pub(super) fn scroll(ui: &egui::Ui, viewport: Rect, extent: f32) {
    let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) else {
        return;
    };
    let strip = ui.min_rect().intersect(ui.clip_rect());
    if !strip.contains(pointer) || !ui.input(|input| input.pointer.primary_down()) {
        return;
    }
    let remaining = extent - viewport.right();
    let delta = if pointer.x < strip.left() + SCROLL_EDGE && viewport.left() > 0. {
        viewport
            .left()
            .min(SCROLL_SPEED * ui.input(|input| input.stable_dt))
    } else if pointer.x > strip.right() - SCROLL_EDGE && remaining > 0. {
        -remaining.min(SCROLL_SPEED * ui.input(|input| input.stable_dt))
    } else {
        return;
    };
    ui.scroll_with_delta_animation(egui::vec2(delta, 0.), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

use super::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH, TITLE_HEIGHT, menu::window, preview::scanner_mark};
use crate::desktop::theme;
use eframe::egui::{self, Key, Modifiers, ViewportBuilder, ViewportId};

pub(in crate::desktop) fn focus(ctx: &egui::Context, title: &str) {
    ctx.send_viewport_cmd_to(
        ViewportId::from_hash_of(title),
        egui::ViewportCommand::Focus,
    );
}

/// Converts the parent center into the new window's logical coordinate system.
fn centered(parent: &egui::ViewportInfo, extent: egui::Vec2, scale: f32) -> Option<egui::Pos2> {
    let center = parent.outer_rect.or(parent.inner_rect)?.center();
    let ratio = parent.native_pixels_per_point.unwrap_or(scale) / scale;
    let origin = center * ratio - extent * 0.5;
    origin.is_finite().then_some(origin)
}

/// Draws a native tool window that shares the document and never takes exclusive input.
pub(super) fn auxiliary(
    parent: &egui::Ui,
    title: &'static str,
    size: [f32; 2],
    content: impl FnMut(&mut egui::Ui),
) -> bool {
    let owner = parent.ctx().input(|i| i.viewport().clone());
    owned(parent, title, size, &owner, content)
}

/// Uses the invoking viewport even if it closed before the first child frame.
pub(super) fn owned(
    parent: &egui::Ui,
    title: &'static str,
    size: [f32; 2],
    owner: &egui::ViewportInfo,
    mut content: impl FnMut(&mut egui::Ui),
) -> bool {
    let id = ViewportId::from_hash_of(title);
    let ctx = parent.ctx();
    let opening = ctx.input(|i| !i.raw.viewports.contains_key(&id));
    let placement = egui::Id::unique(("opening-position", id));
    let mut builder = ViewportBuilder::default()
        .with_title(format!("{title} · {}", crate::desktop::APPLICATION_NAME))
        .with_decorations(false)
        .with_inner_size(size)
        .with_min_inner_size([size[0].min(MIN_TOOL_WIDTH), size[1].min(MIN_TOOL_HEIGHT)]);
    if opening {
        let origin = centered(
            owner,
            size.into(),
            owner.native_pixels_per_point.unwrap_or(1.),
        );
        if let Some(position) = origin {
            builder = builder.with_position(position);
            ctx.data_mut(|d| d.insert_temp(placement, true));
        }
    } else if ctx.data_mut(|d| d.remove_temp::<bool>(placement)).is_some() {
        // Correct a DPI or frame-size difference once. Never interfere with later moves.
        let position = ctx.input(|i| {
            let child = i.raw.viewports.get(&id)?;
            let bounds = child.outer_rect.or(child.inner_rect)?;
            let target = centered(
                owner,
                bounds.size(),
                child.native_pixels_per_point.unwrap_or(1.),
            )?;
            (bounds.min.distance(target) > 1.).then_some(target)
        });
        if let Some(position) = position {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::OuterPosition(position));
        }
    }
    ctx.show_viewport_immediate(id, builder, |ui, _| {
        let mut close = ui.input(|i| i.viewport().close_requested());
        if !crate::desktop::layout::popup_open(ui.ctx()) {
            theme::dismiss_info(ui.ctx());
            close |= ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Escape)
                    || i.consume_key(Modifiers::COMMAND, Key::W)
            });
        }
        egui::Panel::top(("tool-bar", title))
            .show_separator_line(false)
            .exact_size(TITLE_HEIGHT)
            .frame(egui::Frame::new().fill(theme::palette(ui.ctx()).title))
            .show(ui, |ui| {
                ui.set_height(TITLE_HEIGHT);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.add_space(10.);
                    scanner_mark(ui, 22.);
                    ui.add_space(6.);
                    ui.label(theme::emphasis(title));
                    close |= window::controls(ui, None);
                });
                window::resize(ui);
            });
        egui::CentralPanel::default()
            .frame(theme::panel(ui.ctx()))
            .show(ui, |ui| {
                if !close {
                    content(ui);
                }
            });
        close
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, ViewportInfo, pos2, vec2};

    #[test]
    fn center_preserves_negative_screen_origins_and_per_monitor_scale() {
        let parent = ViewportInfo {
            outer_rect: Some(Rect::from_min_size(pos2(-1300., 120.), vec2(1000., 600.))),
            native_pixels_per_point: Some(1.5),
            ..Default::default()
        };
        assert_eq!(
            centered(&parent, vec2(360., 240.), 1.),
            Some(pos2(-1380., 510.))
        );
        assert_eq!(
            centered(&parent, vec2(360., 240.), 1.5),
            Some(pos2(-980., 300.))
        );
        assert!(centered(&ViewportInfo::default(), vec2(360., 240.), 1.).is_none());
    }
}

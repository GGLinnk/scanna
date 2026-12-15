//! Inspect one exact level by keyboard or the most frequent level under the pointer.

use super::{channel::Channel, defaults::*};
use crate::desktop::{layout, theme};
use eframe::egui::{
    self, Key, Modifiers, Rect, Response, Sense, Shape, Stroke, Ui,
    accesskit::{Action, ActionData},
    pos2, vec2,
};
use scanna::ChannelHistogram;

fn keys(ui: &Ui, response: &Response, level: &mut usize, last: usize) {
    if !response.has_focus() {
        return;
    }
    let step = (last + 1) / KEYBOARD_PAGES;
    let handled = ui.input_mut(|input| {
        if input.modifiers.any() {
            return false;
        }
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        *level = if pressed(Key::Home) {
            0
        } else if pressed(Key::End) {
            last
        } else if pressed(Key::ArrowLeft) || pressed(Key::ArrowDown) {
            level.saturating_sub(1)
        } else if pressed(Key::ArrowRight) || pressed(Key::ArrowUp) {
            (*level + 1).min(last)
        } else if pressed(Key::PageDown) {
            level.saturating_sub(step)
        } else if pressed(Key::PageUp) {
            (*level + step).min(last)
        } else {
            return false;
        };
        true
    });
    if handled {
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    }
}

fn accessible_level(ui: &Ui, id: egui::Id, current: usize, last: usize) -> usize {
    ui.input(|input| {
        let added = input.num_accesskit_action_requests(id, Action::Increment);
        let removed = input.num_accesskit_action_requests(id, Action::Decrement);
        let stepped = current
            .saturating_add(added)
            .saturating_sub(removed)
            .min(last);
        input
            .accesskit_action_requests(id, Action::SetValue)
            .filter_map(|request| match request.data {
                Some(ActionData::NumericValue(value)) if value.is_finite() => {
                    Some((value.round() as usize).min(last))
                }
                _ => None,
            })
            .last()
            .unwrap_or(stepped)
    })
}

fn inspect(samples: &ChannelHistogram, fraction: f32) -> usize {
    let count = samples.columns().len();
    let width = samples.bins().len() / count;
    let column = ((fraction * count as f32) as usize).min(count - 1);
    let start = column * width;
    (start..start + width)
        .rev()
        .max_by_key(|&index| samples.bins()[index])
        .unwrap_or(start)
}

pub(super) fn draw(
    ui: &mut Ui,
    samples: &ChannelHistogram,
    channel: Channel,
    level: &mut usize,
    logarithmic: bool,
    height: f32,
) {
    let (frame, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    let last = samples.bins().len() - 1;
    let previous = *level;
    let plot = frame.shrink2(vec2(
        theme::SECTION_SPACE,
        theme::ITEM_SPACE + COLUMN_MARKER,
    ));
    if layout::alt_shortcut(ui, Key::V) {
        response.request_focus();
    }
    if (response.clicked() || response.dragged())
        && let Some(point) = response.interact_pointer_pos()
    {
        response.request_focus();
        *level = inspect(samples, (point.x - plot.left()) / plot.width());
    }
    keys(ui, &response, level, last);
    *level = accessible_level(ui, response.id, *level, last);
    if *level != previous {
        response.mark_changed();
    }
    let label = format!("{} level", channel.label());
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), *level as f64, &label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(0.);
        node.set_max_numeric_value(last as f64);
        node.set_numeric_value_step(1.);
        node.set_value(format!("{}, {} pixels", *level, samples.bins()[*level]));
        node.add_action(Action::SetValue);
        if *level > 0 {
            node.add_action(Action::Decrement);
        }
        if *level < last {
            node.add_action(Action::Increment);
        }
    });

    let colors = theme::palette(ui.ctx());
    ui.painter()
        .rect_filled(frame, theme::ITEM_SPACE, colors.background);
    if response.has_focus() {
        ui.painter().rect_stroke(
            frame,
            theme::ITEM_SPACE,
            Stroke::new(FOCUS_WIDTH, colors.accent),
            egui::StrokeKind::Inside,
        );
    }
    let selected = *level / (samples.bins().len() / samples.columns().len());
    bars(ui, plot, samples.columns(), selected, logarithmic);
    response.on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text("Click or drag to inspect a column. Use the Level field or arrow keys to inspect individual levels.");
}

fn bars(ui: &Ui, plot: Rect, counts: &[usize], selected: usize, logarithmic: bool) {
    let colors = theme::palette(ui.ctx());
    let scale = |count: usize| {
        if logarithmic {
            (count as f64).ln_1p()
        } else {
            count as f64
        }
    };
    let peak = scale(counts.iter().max().copied().unwrap_or_default().max(1));
    let step = plot.width() / counts.len() as f32;
    let painter = ui.painter();
    let pixel = painter.pixels_per_point().recip();
    let snap = |value: f32| (value / pixel).round() * pixel;
    let position = |index: usize| snap(plot.left() + step * index as f32);
    let x = f32::midpoint(position(selected), position(selected + 1));
    let marker = COLUMN_MARKER;
    let top = plot.top();
    let bottom = snap(plot.bottom());
    painter.add(Shape::convex_polygon(
        vec![
            pos2(x - marker, top - marker),
            pos2(x + marker, top - marker),
            pos2(x, top),
        ],
        colors.text,
        Stroke::NONE,
    ));
    // A single mesh shares pixel boundaries. Antialiasing separate bars leaves seams.
    let mut mesh = egui::Mesh::default();
    for (index, &count) in counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let height = (plot.height() * (scale(count) / peak) as f32).max(pixel);
        let bar = Rect::from_min_max(
            pos2(position(index), bottom - height),
            pos2(position(index + 1), bottom),
        );
        mesh.add_colored_rect(
            bar,
            if index == selected {
                colors.text
            } else {
                colors.accent
            },
        );
    }
    painter.add(mesh);
}

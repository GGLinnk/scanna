//! Edit the same curve with a pointer or with focusable numeric controls.

use eframe::egui::{self, DragValue, Sense, Stroke, Ui};

use super::defaults::*;
use crate::desktop::theme;

fn anchors(points: &[[u8; 2]]) -> impl Iterator<Item = [u8; 2]> + '_ {
    let start = points.first().is_none_or(|p| p[0] != 0).then_some([0, 0]);
    let end = points
        .last()
        .is_none_or(|p| p[0] != u8::MAX)
        .then_some([u8::MAX; 2]);
    start.into_iter().chain(points.iter().copied()).chain(end)
}

fn next_point(points: &[[u8; 2]]) -> Option<[u8; 2]> {
    // Bisect the widest open interval and start on the existing curve.
    let mut path = anchors(points);
    let mut left = path.next()?;
    let mut widest = 1;
    let mut next = None;
    for right in path {
        let span = right[0].saturating_sub(left[0]);
        if span > widest {
            widest = span;
            let x = left[0] + span.div_ceil(2);
            let slope = (f32::from(right[1]) - f32::from(left[1])) / f32::from(span);
            let y = f32::from(left[1]) + f32::from(x - left[0]) * slope;
            next = Some([x, y.round() as u8]);
        }
        left = right;
    }
    next.or_else(|| {
        [[0, 0], [u8::MAX; 2]]
            .into_iter()
            .find(|p| points.iter().all(|q| q[0] != p[0]))
    })
}

fn limits(points: &[[u8; 2]], index: usize) -> std::ops::RangeInclusive<u8> {
    let min = points[..index].last().map_or(0, |p| p[0].saturating_add(1));
    let max = points
        .get(index + 1)
        .map_or(u8::MAX, |p| p[0].saturating_sub(1));
    min..=max
}

fn insert(points: &mut Vec<[u8; 2]>, [x, y]: [u8; 2]) -> usize {
    let index = points.partition_point(|p| p[0] < x);
    if points.get(index).is_none_or(|p| p[0] != x) {
        points.insert(index, [x, y]);
    } else {
        points[index][1] = y;
    }
    index
}

fn graph(ui: &mut Ui, points: &mut Vec<[u8; 2]>) {
    let (frame, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), GRAPH_HEIGHT),
        Sense::click_and_drag(),
    );
    let rect = frame.shrink(GRAPH_INSET);
    let max = f32::from(u8::MAX);
    let at = |[x, y]: [u8; 2]| {
        egui::pos2(
            rect.left() + rect.width() * f32::from(x) / max,
            rect.bottom() - rect.height() * f32::from(y) / max,
        )
    };
    if let Some(pos) = response.interact_pointer_pos() {
        let x = (max * (pos.x - rect.left()) / rect.width()).round() as u8;
        let y = (max * (rect.bottom() - pos.y) / rect.height()).round() as u8;
        let nearest = points
            .iter()
            .enumerate()
            .map(|(i, point)| (i, at(*point).distance(pos)))
            .filter(|(_, d)| *d <= PICK_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if response.secondary_clicked() {
            if let Some(index) = nearest {
                points.remove(index);
            }
        } else if response.clicked() || response.drag_started() {
            let index = nearest.unwrap_or_else(|| insert(points, [x, y]));
            ui.data_mut(|d| d.insert_temp(response.id, index));
        }
        if response.dragged()
            && let Some(i) = ui.data(|d| d.get_temp::<usize>(response.id))
            && i < points.len()
        {
            let range = limits(points, i);
            points[i] = [x.clamp(*range.start(), *range.end()), y];
        }
    }

    let colors = theme::palette(ui.ctx());
    let painter = ui.painter_at(frame);
    painter.rect_filled(frame, RADIUS, colors.background);
    for x in MARKS {
        for y in MARKS {
            painter.circle_filled(at([x, y]), 1., colors.border);
        }
    }
    let path = anchors(points).map(at).collect();
    painter.add(egui::Shape::line(
        path,
        Stroke::new(CURVE_STROKE, colors.accent),
    ));
    for &point in points.iter() {
        painter.circle(
            at(point),
            RADIUS,
            colors.panel,
            Stroke::new(CURVE_STROKE, colors.accent),
        );
    }
    response.on_hover_text("Click to add, drag to move or right-click to remove a point.");
}

pub(super) fn show(ui: &mut Ui, points: &mut Vec<[u8; 2]>, focus: bool) {
    let heading = ui.label(theme::emphasis("Tone curve"));
    if focus {
        heading.scroll_to_me(Some(egui::Align::Min));
    }
    graph(ui, points);
    ui.horizontal_wrapped(|ui| {
        let next = next_point(points);
        if let Some(point) = next {
            let add = ui.link("Add point");
            if focus {
                add.request_focus();
            }
            if add.clicked() {
                insert(points, point);
            }
        }
        if !points.is_empty() {
            let reset = ui.link("Reset curve");
            if reset.clicked() {
                points.clear();
            }
        }
    });
    if points.is_empty() {
        return;
    }
    let mut remove = None;
    egui::Grid::new("tone-curve").num_columns(3).show(ui, |ui| {
        let input = ui.label("Input");
        let output = ui.label("Output");
        ui.end_row();
        for index in 0..points.len() {
            let range = limits(points, index);
            ui.add(DragValue::new(&mut points[index][0]).range(range))
                .labelled_by(input.id);
            ui.add(DragValue::new(&mut points[index][1]))
                .labelled_by(output.id);
            if ui.link("Remove").clicked() {
                remove = Some(index);
            }
            ui.end_row();
        }
    });
    if let Some(index) = remove {
        points.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_insertion_can_reach_all_inputs_without_changing_a_neutral_curve() {
        let mut points = Vec::new();
        assert_eq!(next_point(&points), Some([128, 128]));
        for expected in 1..=256 {
            let point = next_point(&points).unwrap();
            assert_eq!(point[0], point[1]);
            insert(&mut points, point);
            assert_eq!(points.len(), expected);
            assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]));
        }
        assert!(next_point(&points).is_none());
        for i in 0..points.len() {
            assert_eq!(limits(&points, i), i as u8..=i as u8);
        }
    }

    #[test]
    fn endpoints_replace_the_implicit_corners_and_reused_inputs_move_in_place() {
        let mut points = vec![[0, 255], [255, 0]];
        assert_eq!(anchors(&points).collect::<Vec<_>>(), points);
        assert_eq!(next_point(&points), Some([128, 127]));
        insert(&mut points, [128, 127]);
        insert(&mut points, [128, 64]);
        assert_eq!(points, [[0, 255], [128, 64], [255, 0]]);
        assert_eq!(limits(&points, 1), 1..=254);
    }
}

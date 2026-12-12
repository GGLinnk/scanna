use eframe::egui::{Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2};

use crate::desktop::theme;

pub(super) const HIT_RADIUS: f32 = 9.0;
const HANDLE_EDGE: f32 = 7.0;
pub(super) const FULL: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Handle {
    Resize {
        left: bool,
        top: bool,
        right: bool,
        bottom: bool,
    },
    Move,
    Draw,
}

impl Handle {
    pub(super) fn at(pointer: Pos2, selection: Rect, full: bool) -> Self {
        if selection.expand(HIT_RADIUS).contains(pointer) {
            let left_dist = (pointer.x - selection.left()).abs();
            let right_dist = (pointer.x - selection.right()).abs();
            let top_dist = (pointer.y - selection.top()).abs();
            let bottom_dist = (pointer.y - selection.bottom()).abs();
            let left = left_dist <= HIT_RADIUS && left_dist <= right_dist;
            let right = right_dist <= HIT_RADIUS && !left;
            let top = top_dist <= HIT_RADIUS && top_dist <= bottom_dist;
            let bottom = bottom_dist <= HIT_RADIUS && !top;
            if left || top || right || bottom {
                return Self::Resize {
                    left,
                    top,
                    right,
                    bottom,
                };
            }
            if !full {
                return Self::Move;
            }
        }
        Self::Draw
    }

    pub(super) fn cursor(self) -> CursorIcon {
        match self {
            Self::Resize {
                left,
                top,
                right,
                bottom,
            } => match (left || right, top || bottom) {
                (true, true) if left == top => CursorIcon::ResizeNwSe,
                (true, true) => CursorIcon::ResizeNeSw,
                (true, false) => CursorIcon::ResizeHorizontal,
                _ => CursorIcon::ResizeVertical,
            },
            Self::Move => CursorIcon::Move,
            Self::Draw => CursorIcon::Crosshair,
        }
    }

    pub(super) fn drag(self, start: Rect, origin: Pos2, current: Pos2, pixel: Vec2) -> Rect {
        let delta = current - origin;
        match self {
            Self::Move => start.translate(delta.clamp(-start.min.to_vec2(), FULL.max - start.max)),
            Self::Draw => {
                let mut rect = Rect::from_two_pos(origin, FULL.clamp(current));
                rect.max = rect.max.max(rect.min + pixel).min(FULL.max);
                rect.min = rect.min.min(rect.max - pixel).max(FULL.min);
                rect
            }
            Self::Resize {
                left,
                top,
                right,
                bottom,
            } => {
                let mut rect = start;
                if left {
                    rect.min.x =
                        (start.min.x + delta.x).clamp(0.0, (start.max.x - pixel.x).max(0.0));
                }
                if right {
                    rect.max.x =
                        (start.max.x + delta.x).clamp((start.min.x + pixel.x).min(1.0), 1.0);
                }
                if top {
                    rect.min.y =
                        (start.min.y + delta.y).clamp(0.0, (start.max.y - pixel.y).max(0.0));
                }
                if bottom {
                    rect.max.y =
                        (start.max.y + delta.y).clamp((start.min.y + pixel.y).min(1.0), 1.0);
                }
                rect
            }
        }
    }
}

pub(super) fn from_bounds([left, top, right, bottom]: [f32; 4]) -> Rect {
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

pub(super) fn bounds(rect: Rect) -> [f32; 4] {
    [rect.left(), rect.top(), rect.right(), rect.bottom()]
}

pub(super) fn project(image: Rect, normalized: Rect) -> Rect {
    Rect::from_min_max(
        image.lerp_inside(normalized.min.to_vec2()),
        image.lerp_inside(normalized.max.to_vec2()),
    )
}

pub(super) fn normalize(image: Rect, position: Pos2) -> Pos2 {
    ((position - image.min) / image.size()).to_pos2()
}

fn outside(image: Rect, selected: Rect, areas: &[[f32; 4]]) -> Vec<Rect> {
    if areas.len() < 2 {
        return image.subtract(&[selected]);
    }
    let frames: Vec<_> = areas
        .iter()
        .map(|&area| project(image, from_bounds(area)))
        .collect();
    image.subtract(&frames)
}

pub(super) fn paint(
    painter: &Painter,
    image: Rect,
    selection: Rect,
    areas: &[[f32; 4]],
    dragging: bool,
) {
    // All numbered areas will be kept, including the ones without resize handles.
    for rect in outside(image, selection, areas) {
        painter.rect_filled(rect, 0., Color32::from_black_alpha(155));
    }
    if dragging {
        let guide = Stroke::new(1.0, Color32::from_white_alpha(120));
        for portion in [1.0 / 3.0, 2.0 / 3.0] {
            let pos = selection.lerp_inside(Vec2::splat(portion));
            painter.vline(pos.x, selection.y_range(), guide);
            painter.hline(selection.x_range(), pos.y, guide);
        }
    }
    painter.rect_stroke(
        selection,
        0.0,
        Stroke::new(1.5, theme::palette(painter.ctx()).accent),
        StrokeKind::Inside,
    );
    for point in [
        selection.left_top(),
        selection.center_top(),
        selection.right_top(),
        selection.left_center(),
        selection.right_center(),
        selection.left_bottom(),
        selection.center_bottom(),
        selection.right_bottom(),
    ] {
        painter.rect(
            Rect::from_center_size(point, Vec2::splat(HANDLE_EDGE)),
            1.0,
            Color32::WHITE,
            Stroke::new(1.0, theme::palette(painter.ctx()).accent),
            StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pixels_outside_every_numbered_area_are_dimmed() {
        let image = Rect::from_min_size(pos2(-8., 4.), Vec2::splat(100.));
        let halves = scanna::Page::BOOK_SPREAD;
        let left = project(image, from_bounds(halves[0]));
        assert!(outside(image, left, &halves).is_empty());
        assert_eq!(
            outside(image, left, &[]),
            [project(image, from_bounds(halves[1]))]
        );
        let overlap = [[0., 0., 0.6, 0.6], [0.4, 0.4, 1., 1.]];
        let mask = outside(image, project(image, from_bounds(overlap[0])), &overlap);
        for x in 0..100 {
            for y in 0..100 {
                let point = image.min + eframe::egui::vec2(x as f32 + 0.5, y as f32 + 0.5);
                let covered = mask.iter().filter(|rect| rect.contains(point)).count();
                assert_eq!(
                    covered,
                    usize::from((x >= 60 && y < 40) || (x < 40 && y >= 60))
                );
            }
        }
    }

    #[test]
    fn crop_coordinates_remain_in_source_space_under_zoom_and_pan() {
        let image = Rect::from_min_size(pos2(-120.0, 73.0), eframe::egui::vec2(1800.0, 900.0));
        let crop = from_bounds([0.25, 0.125, 0.75, 0.5]);
        let projected = project(image, crop);
        assert_eq!(normalize(image, projected.min), crop.min);
        assert_eq!(normalize(image, projected.max), crop.max);
    }

    #[test]
    fn drag_preserves_source_bounds_and_minimum_pixel_extent() {
        let selection = from_bounds([0.25, 0.25, 0.75, 0.75]);
        let pixel = Vec2::splat(1.0 / 256.0);
        let moved = Handle::Move.drag(selection, selection.min, pos2(-2.0, 3.0), pixel);
        assert_eq!(moved, from_bounds([0.0, 0.5, 0.5, 1.0]));
        let handle = Handle::Resize {
            left: true,
            top: true,
            right: false,
            bottom: false,
        };
        let shrunk = handle.drag(selection, selection.min, Pos2::new(1.0, 1.0), pixel);
        assert_eq!(shrunk.size(), pixel);
        assert_eq!(shrunk.max, selection.max);
        let drawn = Handle::Draw.drag(FULL, FULL.max, FULL.max, pixel);
        assert_eq!(drawn.size(), pixel);
        assert_eq!(drawn.max, FULL.max);
    }
}

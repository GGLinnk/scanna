//! Small outline symbols share the widget text color and scale with the viewport.

use super::palette;
use eframe::egui::{self, Atom, Rect, Stroke, StrokeKind, Vec2, vec2};

#[derive(Clone, Copy)]
pub(in crate::desktop) enum Icon {
    Open,
    Print,
    Text,
    Scan,
    Stack,
    Adjust,
    Fit,
    Save,
    Preview,
    Expand,
    Done,
}

impl Icon {
    pub(in crate::desktop) fn atom(self) -> Atom<'static> {
        Atom::paint(Vec2::splat(18.), move |ui, args| {
            self.paint(ui, args.rect, args.fallback_text_color);
        })
    }

    pub(in crate::desktop) fn paint(self, ui: &egui::Ui, rect: Rect, tint: egui::Color32) {
        let paint = ui.painter();
        let colors = palette(ui.ctx());
        let ink = match self {
            Self::Done => colors.success,
            Self::Save | Self::Scan if ui.is_enabled() => colors.accent_ink,
            Self::Save | Self::Scan => colors.text,
            _ => tint,
        };
        let stroke = Stroke::new(1.45, ink);
        let p = |x, y| rect.min + vec2(x, y);
        let line = |a, b, c, d| {
            paint.line_segment([p(a, b), p(c, d)], stroke);
        };
        let path = |points: &[(f32, f32)]| {
            paint.add(egui::Shape::line(
                points.iter().map(|(x, y)| p(*x, *y)).collect(),
                stroke,
            ));
        };
        let frame = |x, y, w, h| {
            paint.rect_stroke(
                Rect::from_min_size(p(x, y), vec2(w, h)),
                2.,
                stroke,
                StrokeKind::Middle,
            );
        };
        match self {
            Self::Open => {
                path(&[
                    (2., 14.),
                    (2., 3.),
                    (7., 3.),
                    (9., 5.),
                    (15., 5.),
                    (15., 8.),
                ]);
                path(&[(2., 14.), (5., 8.), (17., 8.), (14., 14.), (2., 14.)]);
            }
            Self::Print => {
                path(&[(5., 6.), (5., 2.), (13., 2.), (13., 6.)]);
                path(&[
                    (5., 13.),
                    (2., 13.),
                    (2., 6.),
                    (16., 6.),
                    (16., 13.),
                    (13., 13.),
                ]);
                frame(5., 10., 8., 6.);
                paint.circle_filled(p(13., 8.), 0.8, ink);
            }
            Self::Text | Self::Fit => {
                for (x, y, dx, dy) in [
                    (2., 2., 4., 4.),
                    (16., 2., -4., 4.),
                    (2., 16., 4., -4.),
                    (16., 16., -4., -4.),
                ] {
                    path(&[(x, y + dy), (x, y), (x + dx, y)]);
                }
                if matches!(self, Self::Text) {
                    line(6., 6., 12., 6.);
                    line(9., 6., 9., 12.);
                }
            }
            Self::Scan => {
                frame(2., 10., 14., 5.);
                path(&[(4., 10.), (4., 3.), (14., 3.), (14., 10.)]);
                line(6., 7., 12., 7.);
                paint.circle_filled(p(13., 12.5), 0.9, ink);
            }
            Self::Stack => {
                frame(6., 2., 9., 11.);
                path(&[(3., 5.), (3., 16.), (12., 16.)]);
                line(8.5, 6., 12.5, 6.);
                line(8.5, 9., 11., 9.);
            }
            Self::Adjust => {
                for (y, x) in [(4., 6.), (9., 12.), (14., 8.)] {
                    line(2., y, x - 1.6, y);
                    line(x + 1.6, y, 16., y);
                    paint.circle_stroke(p(x, y), 1.6, stroke);
                }
            }
            Self::Save => {
                path(&[(2., 11.), (2., 15.), (16., 15.), (16., 11.)]);
                path(&[(5., 8.), (9., 12.), (13., 8.)]);
                line(9., 2., 9., 12.);
            }
            Self::Preview => {
                paint.circle_stroke(p(7.5, 7.5), 5.5, stroke);
                line(12., 12., 16., 16.);
            }
            Self::Expand => {
                let center = rect.center();
                let half = rect.width() / 4.;
                let rise = half / 2.;
                paint.add(egui::Shape::line(
                    vec![
                        center + vec2(-half, -rise),
                        center + vec2(0., rise),
                        center + vec2(half, -rise),
                    ],
                    stroke,
                ));
            }
            Self::Done => {
                paint.circle_stroke(p(9., 9.), 7., stroke);
                path(&[(5.5, 9.), (8., 11.5), (12.5, 6.5)]);
            }
        }
    }
}

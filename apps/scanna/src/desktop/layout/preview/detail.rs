use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

use eframe::egui::{self, Color32, Painter, Rect, TextureHandle, Vec2, vec2};

use super::crop;
use crate::{
    desktop::theme,
    document::{DocumentError, Page},
};

const SETTLE_TIME: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq)]
struct Request {
    source: egui::TextureId,
    bounds: Rect,
    edge: u32,
}

impl Request {
    fn new(
        source: &TextureHandle,
        native_pixels: [u32; 2],
        image: Rect,
        visible: Rect,
        ctx: &egui::Context,
    ) -> Option<Self> {
        let density = ctx.pixels_per_point();
        let native = vec2(native_pixels[0] as f32, native_pixels[1] as f32);
        if native.x <= source.resolution_vec2().x
            || image.width() * density <= source.resolution_vec2().x + 1.0
        {
            return None;
        }
        let visible = image.intersect(visible);
        if !visible.is_positive() {
            return None;
        }
        let start = (crop::normalize(image, visible.min).to_vec2() * native)
            .floor()
            .clamp(Vec2::ZERO, native - Vec2::splat(1.0));
        let end = (crop::normalize(image, visible.max).to_vec2() * native)
            .ceil()
            .clamp(start + Vec2::splat(1.0), native);
        let bounds = Rect::from_min_max((start / native).to_pos2(), (end / native).to_pos2());
        let edge = (crop::project(image, bounds).size().max_elem() * density).ceil() as u32;
        let limit = ctx.input(|input| input.max_texture_side) as u32;
        Some(Self {
            source: source.id(),
            bounds,
            edge: edge.clamp(1, limit),
        })
    }
}

/// One full-resolution decode at a time; the overview remains interactive while it runs.
#[derive(Default)]
pub(super) struct Detail {
    wanted: Option<(Request, f64)>,
    loading: Option<(Request, Receiver<Result<image::RgbaImage, DocumentError>>)>,
    shown: Option<(Request, TextureHandle)>,
    failure: Option<(Request, String)>,
}

impl Detail {
    pub(super) fn clear(&mut self) {
        self.wanted = None;
        self.shown = None;
        self.failure = None;
    }

    pub(super) fn paint(
        &mut self,
        painter: &Painter,
        page: &Page,
        texture: &TextureHandle,
        image: Rect,
    ) {
        let ctx = painter.ctx();
        let wanted = Request::new(
            texture,
            page.uncropped_dimensions(),
            image,
            painter.clip_rect(),
            ctx,
        );
        let now = ctx.input(|input| input.time);
        if self.wanted.map(|(request, _)| request) != wanted {
            self.wanted = wanted.map(|request| (request, now + SETTLE_TIME.as_secs_f64()));
        }
        if let Some((request, receiver)) = &self.loading {
            match receiver.try_recv() {
                Ok(Ok(buffer)) => {
                    if Some(*request) == wanted {
                        self.shown = Some((*request, theme::texture(ctx, "page-detail", &buffer)));
                        self.failure = None;
                    }
                    self.loading = None;
                }
                Ok(Err(error)) => {
                    self.failure = Some((*request, error.to_string()));
                    self.loading = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.failure = Some((*request, "The image detail worker stopped.".into()));
                    self.loading = None;
                }
                Err(TryRecvError::Empty) => (),
            }
        }
        let Some((request, due)) = self.wanted else {
            return;
        };
        if let Some((cached, handle)) = &self.shown
            && cached.source == request.source
        {
            painter.image(
                handle.id(),
                crop::project(image, cached.bounds),
                crop::FULL,
                Color32::WHITE,
            );
            if *cached == request {
                return;
            }
        }
        if self.loading.is_some()
            || self
                .failure
                .as_ref()
                .is_some_and(|(failed, _)| *failed == request)
        {
            return;
        }
        if now < due {
            ctx.request_repaint_after(Duration::from_secs_f64(due - now));
            return;
        }
        let page = page.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        let repaint = ctx.clone();
        match thread::Builder::new()
            .name("page-detail".into())
            .spawn(move || {
                let result = page.detail_preview(crop::bounds(request.bounds), request.edge);
                if sender.send(result).is_ok() {
                    repaint.request_repaint();
                }
            }) {
            Ok(_) => self.loading = Some((request, receiver)),
            Err(error) => self.failure = Some((request, error.to_string())),
        }
    }

    pub(super) fn error(&self) -> Option<&str> {
        let (wanted, _) = self.wanted?;
        self.failure
            .as_ref()
            .and_then(|(request, error)| (*request == wanted).then_some(error.as_str()))
    }
}

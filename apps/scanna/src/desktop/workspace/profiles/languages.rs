//! Resolve one language catalog per profile window without delaying input.

use eframe::egui;
use scanna::SystemOcr;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(in crate::desktop) enum Languages {
    #[default]
    Idle,
    Loading(Receiver<Result<SystemOcr, String>>),
    Ready(SystemOcr),
    Failed(String),
}

impl Languages {
    pub(in crate::desktop) fn refresh(&mut self, ctx: &egui::Context) {
        if matches!(self, Self::Idle) {
            let (send, receive) = mpsc::sync_channel(1);
            let repaint = ctx.clone();
            let window = ctx.viewport_id();
            *self = match std::thread::Builder::new()
                .name("scanna-reader-languages".into())
                .spawn(move || {
                    let result = SystemOcr::discover()
                        .map_err(|error| super::super::status::describe_error(&error));
                    if send.send(result).is_ok() {
                        repaint.request_repaint_of(window);
                    }
                }) {
                Ok(_) => Self::Loading(receive),
                Err(error) => Self::Failed(error.to_string()),
            };
        }
        if let Self::Loading(receiver) = self {
            *self = match receiver.try_recv() {
                Ok(Ok(catalog)) => Self::Ready(catalog),
                Ok(Err(message)) => Self::Failed(message),
                Err(TryRecvError::Disconnected) => {
                    Self::Failed("Language discovery stopped.".into())
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(super::super::WORKER_REFRESH);
                    return;
                }
            };
        }
    }
}

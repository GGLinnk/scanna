//! Run one decoder per tool and discard results for superseded crops.

use super::defaults::SNAPSHOT_POLL;
use eframe::egui;
use scanna::{DocumentError, Page};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(in crate::desktop) type Pending<T> = Option<(Page, Receiver<Result<T, DocumentError>>)>;

pub(in crate::desktop) fn read<T: Send + 'static>(
    pending: &mut Pending<T>,
    page: &Page,
    ctx: &egui::Context,
    task: &'static str,
    decode: fn(&Page) -> Result<T, DocumentError>,
) -> Option<Result<T, String>> {
    if let Some((loaded, receiver)) = pending {
        let result = match receiver.try_recv() {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(TryRecvError::Disconnected) => Err(format!("The {task} worker stopped.")),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(SNAPSHOT_POLL);
                return None;
            }
        };
        let current = loaded.same_view(page);
        *pending = None;
        if current {
            return Some(result);
        }
    }

    let snapshot = page.clone();
    let (send, receive) = mpsc::sync_channel(1);
    let repaint = ctx.clone();
    let window = ctx.viewport_id();
    let start = std::thread::Builder::new()
        .name(format!("scanna-{task}"))
        .spawn(move || {
            let result = decode(&snapshot);
            if send.send(result).is_ok() {
                repaint.request_repaint_of(window);
                repaint.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
    match start {
        Ok(_) => {
            *pending = Some((page.clone(), receive));
            ctx.request_repaint_after(SNAPSHOT_POLL);
            None
        }
        Err(error) => Some(Err(error.to_string())),
    }
}

// Keep the in-flight slot reserved across a quick close and reopen.
pub(in crate::desktop) fn discard_finished<T>(pending: &mut Pending<T>) {
    if let Some((_, receiver)) = pending
        && !matches!(receiver.try_recv(), Err(TryRecvError::Empty))
    {
        *pending = None;
    }
}

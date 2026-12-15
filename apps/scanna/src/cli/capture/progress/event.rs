//! Only the reporting thread writes live events to the terminal.

use std::{path::PathBuf, sync::mpsc};

pub(super) enum Event {
    Side([u32; 2], Option<scanna::SheetSide>, u16),
    Saved(PathBuf),
    Drained(mpsc::Sender<()>),
    Stop,
}

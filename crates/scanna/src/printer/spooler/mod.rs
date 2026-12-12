mod buffer;
mod discovery;
mod job;
mod layout;
mod settings;
mod state;

pub(in crate::printer) use discovery::discover;
pub(in crate::printer) use job::submit;

use crate::printer::PrinterError;

fn system_error(action: &'static str) -> impl FnOnce(windows::core::Error) -> PrinterError {
    move |source| PrinterError::System { action, source }
}

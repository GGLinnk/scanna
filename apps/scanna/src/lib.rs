//! Embeddable native desktop for the Scanna document and scanner library.
#![forbid(unsafe_code)]

#[cfg(feature = "desktop")]
use scanna::{document, printer, scanner};

/// Shared desktop workspace, layout and event loop integration.
#[cfg(feature = "desktop")]
pub mod desktop;

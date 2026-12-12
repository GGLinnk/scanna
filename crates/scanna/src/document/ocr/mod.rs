mod engine;
mod layer;
mod pack;
pub use pack::OcrPack;
mod tesseract;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as native;
#[cfg(target_os = "macos")]
mod macos;
pub use engine::{LocalOcr, OcrProvider, Recognition};
pub use layer::{TextLayer, Word};
#[cfg(target_os = "macos")]
use macos as native;

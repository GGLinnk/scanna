mod block;
mod engine;
mod layer;
mod pack;
mod pair;
mod signal;
mod system;
pub(crate) use pair::ModelPair;
pub use system::SystemOcr;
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
pub use pack::OcrPack;

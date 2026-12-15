mod accessibility;
mod layout;
mod theme;
mod worker;
mod workspace;

pub use workspace::Workspace;

/// Product name shared by the native window, title bar and assistive technology.
pub const APPLICATION_NAME: &str = "Scanna";

/// Initial window extent in logical points.
pub const WINDOW_SIZE: [f32; 2] = [1220.0, 780.0];
/// Smallest supported desktop extent in logical points.
pub const MIN_WINDOW_SIZE: [f32; 2] = [880.0, 580.0];

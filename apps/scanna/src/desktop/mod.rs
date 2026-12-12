mod layout;
mod theme;
mod worker;
mod workspace;

pub use workspace::Workspace;

pub const WINDOW_SIZE: [f32; 2] = [1220.0, 780.0];
pub const MIN_WINDOW_SIZE: [f32; 2] = [880.0, 580.0];

//! Run one local model request per child process.

mod defaults;
mod error;
mod process;
mod protocol;

pub use error::WorkerError;
pub use process::ModelWorker;

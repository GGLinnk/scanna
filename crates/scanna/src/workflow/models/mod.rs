//! Opt-in metadata suggestions through a loopback model server.

mod defaults;
mod error;
mod info;
mod input;
mod naming;
mod server;
mod service;

pub use error::ModelError;
pub use info::ModelInfo;
pub use input::ModelInput;
pub use naming::NamingModel;
pub use server::ModelServer;
pub use service::ModelService;

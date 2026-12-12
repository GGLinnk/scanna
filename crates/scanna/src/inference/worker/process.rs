use super::{
    WorkerError, defaults,
    protocol::{Reply, Request},
};
use crate::{
    document::{ModelPair, program},
    inference::{ImageInput, TensorSummary},
};
use image::DynamicImage;
use std::{
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::OnceLock,
};

static EXECUTABLE: OnceLock<PathBuf> = OnceLock::new();

/// Runs user-selected ONNX models in a separate local Scanna process.
///
/// The worker limits execution time and isolates crashes.
/// It inherits the current account's permissions and requires trusted models.
pub struct ModelWorker;

impl ModelWorker {
    /// Identifies the worker protocol understood by matching Scanna binaries.
    pub const COMMAND: &str = defaults::COMMAND;

    /// Registers the absolute path of a matching Scanna executable once at startup.
    ///
    /// File-based recognition, installed pairs and [crate::ImageModel::analyze_file]
    /// use this process for model parsing and evaluation.
    /// Embedded models and explicitly opened [crate::ImageModel] instances stay in the caller.
    ///
    /// # Errors
    ///
    /// The executable must be an existing file and registration must be unique.
    pub fn enable(executable: &Path) -> Result<(), WorkerError> {
        if !program::valid(executable) || !executable.is_file() {
            return Err(WorkerError::Executable);
        }
        EXECUTABLE
            .set(executable.to_owned())
            .map_err(|_| WorkerError::Executable)
    }

    /// Handles one private request on the child process's standard streams.
    ///
    /// # Errors
    ///
    /// Malformed messages, invalid page data and failed writes stop the worker.
    pub fn serve(input: impl Read, mut output: impl Write) -> Result<(), WorkerError> {
        let reply = match Request::receive(input) {
            Ok(reply) => reply,
            Err(WorkerError::Model(reason)) => Reply::Failed(reason),
            Err(error) => return Err(error),
        };
        let mut bytes = serde_json::to_vec(&reply).map_err(|_| WorkerError::Protocol)?;
        if bytes.len() as u64 > defaults::REPLY_BYTES {
            bytes = serde_json::to_vec(&Reply::Failed(WorkerError::Limit.to_string()))
                .map_err(|_| WorkerError::Protocol)?;
        }
        output.write_all(&bytes)?;
        output.flush()?;
        Ok(())
    }

    pub(crate) fn enabled() -> bool {
        EXECUTABLE.get().is_some()
    }

    pub(crate) fn validate(pair: &ModelPair) -> Result<(), WorkerError> {
        match execute(Request::Validate(pair.clone()), None)? {
            Reply::Ready => Ok(()),
            _ => Err(WorkerError::Protocol),
        }
    }

    pub(crate) fn read(
        pair: &ModelPair,
        image: &DynamicImage,
    ) -> Result<crate::TextLayer, WorkerError> {
        match execute(Request::Read(pair.clone()), Some(image))? {
            Reply::Text(text) => Ok(text),
            _ => Err(WorkerError::Protocol),
        }
    }

    pub(crate) fn analyze(
        path: &Path,
        image: &DynamicImage,
        input: &ImageInput,
        limit: usize,
    ) -> Result<Vec<TensorSummary>, WorkerError> {
        let request = Request::Analyze {
            path: path.to_owned(),
            input: input.clone(),
            limit,
        };
        match execute(request, Some(image))? {
            Reply::Tensors(values) => Ok(values),
            _ => Err(WorkerError::Protocol),
        }
    }
}

fn execute(request: Request, image: Option<&DynamicImage>) -> Result<Reply, WorkerError> {
    let path = EXECUTABLE.get().ok_or(WorkerError::Executable)?;
    // Anonymous files avoid shared names, exposing page paths and pipe backpressure.
    let mut input = tempfile::tempfile()?;
    request.send(image, &mut input)?;
    input.rewind()?;
    let mut output = tempfile::tempfile()?;
    let mut child = program::prepare(path)
        .arg(defaults::COMMAND)
        .stdin(input)
        .stdout(output.try_clone()?)
        .stderr(Stdio::null())
        .spawn()?;
    match program::wait(&mut child, defaults::TIMEOUT, defaults::POLL) {
        Ok(status) if status.success() => {}
        Ok(_) => return Err(WorkerError::Stopped),
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            return Err(WorkerError::Timeout);
        }
        Err(error) => return Err(error.into()),
    }
    if output.metadata()?.len() > defaults::REPLY_BYTES {
        return Err(WorkerError::Limit);
    }
    output.rewind()?;
    let reply: Reply = serde_json::from_reader(output.take(defaults::REPLY_BYTES))
        .map_err(|_| WorkerError::Protocol)?;
    match reply {
        Reply::Failed(reason) => Err(WorkerError::Model(reason)),
        _ => Ok(reply),
    }
}

use super::Reader;
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct ReadArgs {
    #[arg(env = "SCANNA_READ_IMAGES", hide_env_values = true, required = true)]
    pub images: Vec<PathBuf>,
    /// Use this trusted ONNX detector with a matching recognition model.
    #[arg(
        env = "SCANNA_READ_DETECTION",
        hide_env_values = true,
        long,
        requires = "recognition"
    )]
    pub detection: Option<PathBuf>,
    /// Use this trusted ONNX recognition model.
    #[arg(
        env = "SCANNA_READ_RECOGNITION",
        hide_env_values = true,
        long,
        requires = "detection"
    )]
    pub recognition: Option<PathBuf>,
    /// Select the local reading engine.
    #[arg(
        env = "SCANNA_READ_ENGINE",
        hide_env_values = true,
        long,
        value_enum,
        conflicts_with = "detection"
    )]
    pub engine: Option<Reader>,
    /// Use this absolute path to a trusted Tesseract executable.
    #[arg(env = "SCANNA_READ_TESSERACT", hide_env_values = true, long, conflicts_with_all=["detection","engine"])]
    pub tesseract: Option<PathBuf>,
    /// Prefer a system language tag or a Tesseract language list.
    #[arg(
        env = "SCANNA_READ_LANG",
        hide_env_values = true,
        long,
        conflicts_with = "detection"
    )]
    pub lang: Option<String>,
    /// Emit the rotation and word boxes as JSON.
    #[arg(env = "SCANNA_READ_JSON", hide_env_values = true, long)]
    pub json: bool,
}

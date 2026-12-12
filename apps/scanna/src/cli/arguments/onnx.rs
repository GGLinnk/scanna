use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct OnnxArgs {
    #[arg(
        env = "SCANNA_ONNX_IMAGE",
        hide_env_values = true,
        value_name = "IMAGE"
    )]
    pub image: PathBuf,
    #[arg(env = "SCANNA_ONNX_MODEL", hide_env_values = true, long)]
    pub model: PathBuf,
    #[arg(env = "SCANNA_ONNX_LAYOUT", hide_env_values = true, long, default_value="auto",value_parser=["auto","nchw","nhwc"])]
    pub layout: String,
    #[arg(env = "SCANNA_ONNX_NORMALIZATION", hide_env_values = true, long,default_value="zero-to-one",value_parser=["zero-to-one","minus-one-to-one","raw","imagenet"])]
    pub normalization: String,
    #[arg(env = "SCANNA_ONNX_INPUT_NAME", hide_env_values = true, long)]
    pub input_name: Option<String>,
    #[arg(env = "SCANNA_ONNX_OUTPUT_NAME", hide_env_values = true, long)]
    pub output_name: Option<String>,
    /// Override dynamic input dimensions.
    #[arg(
        env = "SCANNA_ONNX_WIDTH",
        hide_env_values = true,
        long,
        requires = "height"
    )]
    pub width: Option<u32>,
    #[arg(
        env = "SCANNA_ONNX_HEIGHT",
        hide_env_values = true,
        long,
        requires = "width"
    )]
    pub height: Option<u32>,
    /// Maximum values returned for each output.
    #[arg(
        env = "SCANNA_ONNX_LIMIT",
        hide_env_values = true,
        long,
        default_value_t = 16
    )]
    pub limit: usize,
}

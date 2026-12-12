use super::Options;
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct ConvertArgs {
    #[arg(env = "SCANNA_CONVERT_IMAGES", hide_env_values = true, required = true)]
    pub images: Vec<PathBuf>,
    /// Choose input pages before processing, for example 1,3-5.
    #[arg(
        long,
        env = "SCANNA_SELECT_PAGES",
        hide_env_values = true,
        value_name = "LIST"
    )]
    pub select_pages: Option<scanna::PageSelection>,
    #[command(flatten)]
    pub options: Options,
}

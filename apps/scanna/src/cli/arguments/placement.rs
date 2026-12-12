use clap::Args;
use scanna::PageNumber;
use std::{num::NonZeroUsize, path::PathBuf};

#[derive(Args)]
pub(crate) struct PlacementArgs {
    /// Assemble the original document in input order. Repeat for more images or TIFFs.
    /// Requires a new output file when using --output.
    #[arg(
        long,
        env = "SCANNA_DOCUMENT",
        hide_env_values = true,
        requires = "scan_target",
        value_name = "FILE"
    )]
    pub document: Vec<PathBuf>,

    /// Insert all completed pages after this one-based document page.
    #[arg(
        long,
        env = "SCANNA_INSERT_AFTER",
        hide_env_values = true,
        group = "scan_target",
        requires = "document",
        value_name = "PAGE"
    )]
    pub insert_after: Option<PageNumber>,

    /// Replace one document page using a flatbed or one-sided feeder.
    #[arg(long, env="SCANNA_RESCAN_PAGE", hide_env_values=true, group="scan_target", requires="document", value_name="PAGE", conflicts_with_all=["batches","repeat"])]
    pub rescan_page: Option<PageNumber>,

    /// Use one numbered area when the rescan profile defines several.
    #[arg(
        long,
        env = "SCANNA_RESCAN_REGION",
        hide_env_values = true,
        requires = "rescan_page",
        value_name = "N"
    )]
    pub rescan_region: Option<NonZeroUsize>,
}

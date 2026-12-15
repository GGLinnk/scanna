//! Select the same source pages and crops as a text review.

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct HistogramArgs {
    /// Input images and multipage TIFF files, in reading order.
    #[arg(
        env = "SCANNA_HISTOGRAM_IMAGES",
        hide_env_values = true,
        required = true,
        value_name = "IMAGE"
    )]
    pub images: Vec<PathBuf>,
    /// Assign one group per imported page before selection.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_INPUT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub input_group: Vec<String>,
    /// Assign a name to original pages before selection. Use LIST= to clear it.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_PAGE_GROUP",
        hide_env_values = true,
        value_name = "LIST=NAME"
    )]
    pub page_group: Vec<super::PageGroup<String>>,
    /// Copy the original group of a numbered page to a disjoint list of targets.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_GROUP_LIKE",
        hide_env_values = true,
        value_name = "LIST=PAGE"
    )]
    pub group_like: Vec<super::PageGroup<scanna::PageNumber>>,
    /// Keep a named group within the selected pages.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_SELECT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub select_group: Option<String>,
    /// Inspect these original page numbers in document order.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_SELECT_PAGES",
        hide_env_values = true,
        value_name = "LIST"
    )]
    pub select_pages: Option<scanna::PageSelection>,
    /// Keep fronts or backs. Pair unmarked stacks front first.
    #[arg(long,env = "SCANNA_HISTOGRAM_SELECT_SIDE",hide_env_values = true,value_parser = super::sheet_side,value_name = "front|back")]
    pub select_side: Option<scanna::SheetSide>,
    /// Turn original pages before cropping. Use portrait, landscape, 90, 180 or 270.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_PAGE_ROTATE",
        hide_env_values = true,
        value_name = "LIST=TARGET"
    )]
    pub page_rotate: Vec<super::PageRotation>,
    /// Measure each normalized rectangle in order on every page.
    #[arg(long,env = "SCANNA_HISTOGRAM_REGION",hide_env_values = true,value_parser=super::region,value_name="LEFT,TOP,RIGHT,BOTTOM")]
    pub region: Vec<[f32; 4]>,
    /// Measure the two halves of each spread separately.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_BOOK_SPREAD",
        hide_env_values = true,
        conflicts_with = "region"
    )]
    pub book_spread: bool,
    /// Override the default crops on one original page. Repeat in output order.
    #[arg(
        long,
        env = "SCANNA_HISTOGRAM_PAGE_REGION",
        hide_env_values = true,
        value_name = "PAGE=LEFT,TOP,RIGHT,BOTTOM"
    )]
    pub page_region: Vec<super::PageRegion>,
    /// Orient each finished crop before measuring its dimensions.
    #[arg(long,env = "SCANNA_HISTOGRAM_ROTATE",hide_env_values = true,default_value = "0",value_parser=crate::cli::adjustments::rotation)]
    pub rotate: scanna::PageRotation,
}

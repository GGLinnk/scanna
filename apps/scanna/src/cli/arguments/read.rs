use super::Reader;
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct ReadArgs {
    #[arg(env = "SCANNA_READ_IMAGES", hide_env_values = true, required = true)]
    pub images: Vec<PathBuf>,
    /// Assign one group to each imported page before selection. Repeat in input order.
    #[arg(
        long,
        env = "SCANNA_READ_INPUT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub input_group: Vec<String>,
    /// Assign a name to original pages before selection. Use LIST= to clear it.
    #[arg(
        long,
        env = "SCANNA_READ_PAGE_GROUP",
        hide_env_values = true,
        value_name = "LIST=NAME"
    )]
    pub page_group: Vec<super::PageGroup<String>>,
    /// Copy the original group of a numbered page to a disjoint list of targets.
    #[arg(
        long,
        env = "SCANNA_READ_GROUP_LIKE",
        hide_env_values = true,
        value_name = "LIST=PAGE"
    )]
    pub group_like: Vec<super::PageGroup<scanna::PageNumber>>,
    /// Select a TIFF or assigned group within the requested pages and sides.
    #[arg(
        long,
        env = "SCANNA_READ_SELECT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub select_group: Option<String>,
    /// Read these original input pages in document order.
    #[arg(
        long,
        env = "SCANNA_READ_SELECT_PAGES",
        hide_env_values = true,
        value_name = "LIST"
    )]
    pub select_pages: Option<scanna::PageSelection>,
    /// Keep fronts or backs within the selected pages. Pair unmarked stacks front first.
    #[arg(long, env = "SCANNA_READ_SELECT_SIDE", hide_env_values = true, value_parser = super::sheet_side, value_name = "front|back")]
    pub select_side: Option<scanna::SheetSide>,
    /// Turn every second page of this front-first list before any filtering or crops.
    /// Keep other pages unchanged. The numbers refer to the original input.
    #[arg(
        long,
        env = "SCANNA_READ_ROTATE_SELECTED_BACKS",
        hide_env_values = true,
        conflicts_with = "rotate_backs",
        value_name = "LIST"
    )]
    pub rotate_selected_backs: Option<scanna::PageSelection>,
    /// Set the direction of original pages after back correction and before crops.
    /// Use disjoint lists with portrait, landscape, 90, 180 or 270.
    #[arg(
        long,
        env = "SCANNA_READ_PAGE_ROTATE",
        hide_env_values = true,
        value_name = "LIST=TARGET"
    )]
    pub page_rotate: Vec<super::PageRotation>,
    /// Skip blank backs in this list. Pair unmarked stacks front first.
    #[arg(
        long,
        env = "SCANNA_READ_SKIP_SELECTED_BLANK_BACKS",
        hide_env_values = true,
        conflicts_with = "skip_blank_backs",
        value_name = "LIST"
    )]
    pub skip_selected_blank_backs: Option<scanna::PageSelection>,
    /// Read each rectangle in order on every input page.
    #[arg(long, env = "SCANNA_READ_REGION", hide_env_values = true, value_parser = super::region)]
    pub region: Vec<[f32; 4]>,
    /// Read the left and right sides of each spread separately.
    #[arg(
        long,
        env = "SCANNA_READ_BOOK_SPREAD",
        hide_env_values = true,
        conflicts_with = "region"
    )]
    pub book_spread: bool,
    /// Turn backs 180 degrees before filtering. Pair unmarked stacks front first.
    #[arg(long, env = "SCANNA_READ_ROTATE_BACKS", hide_env_values = true)]
    pub rotate_backs: bool,
    /// Omit blank backs before cropping. Keep blank fronts.
    #[arg(long, env = "SCANNA_READ_SKIP_BLANK_BACKS", hide_env_values = true)]
    pub skip_blank_backs: bool,
    /// Override the default crops on one original input page. Repeat in output order.
    #[arg(
        long,
        env = "SCANNA_READ_PAGE_REGION",
        hide_env_values = true,
        value_name = "PAGE=LEFT,TOP,RIGHT,BOTTOM"
    )]
    pub page_region: Vec<super::PageRegion>,
    /// Set portrait or landscape or turn each crop by 0, 90, 180 or 270 degrees clockwise.
    #[arg(long, env = "SCANNA_READ_ROTATE", hide_env_values = true, default_value = "0", value_parser = crate::cli::adjustments::rotation)]
    pub rotate: scanna::PageRotation,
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
    /// Emit editable JSON lines for convert --ocr-edits.
    #[arg(
        long,
        env = "SCANNA_READ_REVIEW",
        hide_env_values = true,
        conflicts_with = "json"
    )]
    pub review: bool,
    /// Emit one JSON record with rotation and word boxes per output view.
    #[arg(env = "SCANNA_READ_JSON", hide_env_values = true, long)]
    pub json: bool,
}

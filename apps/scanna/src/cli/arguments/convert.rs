use super::Options;
use clap::Args;
use scanna::{PageMove, PageNumber};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct ConvertArgs {
    #[arg(env = "SCANNA_CONVERT_IMAGES", hide_env_values = true, required = true)]
    pub images: Vec<PathBuf>,
    /// Apply corrected JSON lines from read --review to searchable PDF or text output.
    #[arg(
        long,
        env = "SCANNA_OCR_EDITS",
        conflicts_with = "print_preview",
        hide_env_values = true,
        value_name = "FILE"
    )]
    pub ocr_edits: Option<PathBuf>,
    /// Override the default crops on one original input page. Repeat in output order.
    #[arg(
        long,
        env = "SCANNA_PAGE_REGION",
        hide_env_values = true,
        value_name = "PAGE=LEFT,TOP,RIGHT,BOTTOM"
    )]
    pub page_region: Vec<super::PageRegion>,
    /// Assign one group to each imported page before selection. Repeat in input order.
    #[arg(
        long,
        env = "SCANNA_INPUT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub input_group: Vec<String>,
    /// Assign a name to original pages before selection. Use LIST= to clear it.
    #[arg(
        long,
        env = "SCANNA_PAGE_GROUP",
        conflicts_with_all = ["group", "groups"],
        hide_env_values = true,
        value_name = "LIST=NAME"
    )]
    pub page_group: Vec<super::PageGroup<String>>,
    /// Copy the original group of a numbered page to a disjoint list of targets.
    #[arg(
        long,
        env = "SCANNA_GROUP_LIKE",
        conflicts_with_all = ["group", "groups"],
        hide_env_values = true,
        value_name = "LIST=PAGE"
    )]
    pub group_like: Vec<super::PageGroup<scanna::PageNumber>>,
    /// Select a TIFF or assigned group within the requested pages and sides.
    #[arg(
        long,
        env = "SCANNA_SELECT_GROUP",
        hide_env_values = true,
        value_name = "NAME"
    )]
    pub select_group: Option<String>,
    /// Choose input pages before processing, for example 1,3-5.
    #[arg(
        long,
        env = "SCANNA_SELECT_PAGES",
        hide_env_values = true,
        value_name = "LIST"
    )]
    pub select_pages: Option<scanna::PageSelection>,
    /// Keep fronts or backs within the selected pages. Pair unmarked stacks front first.
    #[arg(long, env = "SCANNA_SELECT_SIDE", hide_env_values = true, value_parser = super::sheet_side, value_name = "front|back")]
    pub select_side: Option<scanna::SheetSide>,
    /// Turn every second page of this front-first list before any filtering or crops.
    /// Keep other pages unchanged. The numbers refer to the original input.
    #[arg(
        long,
        env = "SCANNA_ROTATE_SELECTED_BACKS",
        hide_env_values = true,
        conflicts_with = "rotate_backs",
        value_name = "LIST"
    )]
    pub rotate_selected_backs: Option<scanna::PageSelection>,
    /// Set the direction of original pages after back correction and before crops.
    /// Use disjoint lists with portrait, landscape, 90, 180 or 270.
    #[arg(
        long,
        env = "SCANNA_PAGE_ROTATE",
        hide_env_values = true,
        value_name = "LIST=TARGET"
    )]
    pub page_rotate: Vec<super::PageRotation>,
    /// Skip blank backs in this list. Pair unmarked stacks front first.
    #[arg(
        long,
        env = "SCANNA_SKIP_SELECTED_BLANK_BACKS",
        hide_env_values = true,
        conflicts_with = "skip_blank_backs",
        value_name = "LIST"
    )]
    pub skip_selected_blank_backs: Option<scanna::PageSelection>,
    /// Move pages by their position after page and group selection, for example 1,3-5.
    #[arg(
        long,
        env = "SCANNA_MOVE_PAGES",
        hide_env_values = true,
        requires = "move_to",
        value_name = "LIST"
    )]
    pub move_pages: Option<scanna::PageSelection>,
    /// Shift each run earlier or later, or gather pages before:N or after:N.
    #[arg(long, env = "SCANNA_MOVE_TO", hide_env_values = true, requires = "move_pages", value_name = "DESTINATION", value_parser = destination)]
    pub move_to: Option<PageMove>,
    #[command(flatten)]
    pub options: Options,
}

fn destination(value: &str) -> Result<PageMove, &'static str> {
    match value {
        "earlier" => Ok(PageMove::Earlier),
        "later" => Ok(PageMove::Later),
        other => {
            let (side, number) = other
                .split_once(':')
                .ok_or("use earlier, later, before:N or after:N")?;
            let number = number
                .parse::<PageNumber>()
                .map_err(|_| "use a positive page number after the colon")?;
            match side {
                "before" => Ok(PageMove::Before(number)),
                "after" => Ok(PageMove::After(number)),
                _ => Err("use before:N or after:N"),
            }
        }
    }
}

use super::Options;
use clap::Args;
use scanna::{PageMove, PageNumber};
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
    /// Move pages by their position after --select-pages, for example 1,3-5.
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

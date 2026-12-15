use super::{Options, ScanBounds, ScanLength};
use clap::Args;
use scanna::{ExportFormat, PageCopies};
use std::path::{Path, PathBuf};

fn page_format(value: &str) -> Result<ExportFormat, &'static str> {
    ExportFormat::from_path(Path::new(&format!("page.{value}")))
        .ok()
        .filter(|format| {
            value.bytes().all(|byte| byte.is_ascii_alphanumeric())
                && PageCopies::FORMATS.contains(format)
        })
        .ok_or("Choose png, tiff, jpeg, webp, jxl, bmp or gif")
}

#[derive(Args)]
pub(crate) struct ScanArgs {
    /// Native ID, AirScan URL, file: followed by an absolute path, or sample.
    #[arg(env = "SCANNA_DEVICE", hide_env_values = true, long, alias = "scanner")]
    pub device: Option<String>,
    /// Read full, a sheet such as a4 or a6-landscape, or left,top,width,height in mm.
    /// Prefix a sheet with left,top or append px to four pixel coordinates.
    #[arg(
        env = "SCANNA_SCAN_AREA",
        hide_env_values = true,
        long,
        value_name = "AREA"
    )]
    pub scan_area: Option<ScanBounds>,
    /// Override scan width with a pixel count, a length such as 80mm or max for the source edge.
    #[arg(
        env = "SCANNA_SCAN_WIDTH",
        hide_env_values = true,
        long,
        value_name = "LENGTH"
    )]
    pub scan_width: Option<ScanLength>,
    /// Override scan height with a pixel count, a length such as 80mm or max for the source edge.
    #[arg(
        env = "SCANNA_SCAN_HEIGHT",
        hide_env_values = true,
        long,
        value_name = "LENGTH"
    )]
    pub scan_height: Option<ScanLength>,
    /// Ignore any saved physical scanner bounds for this scan.
    #[arg(
        env = "SCANNA_FULL_BED",
        hide_env_values = true,
        long,
        conflicts_with = "scan_area"
    )]
    pub full_bed: bool,
    /// Exact source ID from devices.
    #[arg(env = "SCANNA_SOURCE", hide_env_values = true, long)]
    pub source: Option<String>,
    #[arg(env = "SCANNA_DPI", hide_env_values = true, long,value_parser=clap::value_parser!(i32).range(1..))]
    pub dpi: Option<i32>,
    /// Select a color mode. AirScan gray16 and rgb48 require 16 bits per channel.
    #[arg(env = "SCANNA_COLOR", hide_env_values = true, long,value_parser=["mono","gray","rgb","gray16","rgb48"])]
    pub color: Option<String>,
    /// Number of flatbed scans.
    /// Zero continues until q or end of input.
    /// Press Enter to advance once.
    /// Use p and r to pause and resume the timer.
    /// When saving groups, type "group NAME", "ungroup" or "source" between scans.
    #[arg(
        env = "SCANNA_SERIES",
        hide_env_values = true,
        long,
        default_value_t = 1
    )]
    pub series: u32,
    /// Limit faces per feeder batch before processing. Duplex needs an even count.
    /// Use zero to clear the profile limit and scan the whole stack.
    #[arg(env = "SCANNA_PAGES", hide_env_values = true, long, value_parser = clap::value_parser!(u32).range(0..=2147483647))]
    pub pages: Option<u32>,
    /// Report each side on standard error with its dimensions before software cropping.
    /// With --page-folder, also report each copy as soon as the image is saved.
    #[arg(env = "SCANNA_PROGRESS", hide_env_values = true, long)]
    pub progress: bool,
    /// Include progress, recorded front or back and bits per channel for each received side.
    #[arg(env = "SCANNA_SIDE_DETAILS", hide_env_values = true, long)]
    pub side_details: bool,
    /// Keep unencrypted image copies of each processed area in a new numbered subfolder.
    /// Includes backs before duplex blank filtering and excludes later edits.
    #[arg(env = "SCANNA_PAGE_FOLDER", hide_env_values = true, long,
        conflicts_with_all = ["password_stdin", "password_file"], value_name = "DIRECTORY")]
    pub page_folder: Option<PathBuf>,
    /// Image format for page copies. Defaults to PNG.
    #[arg(env = "SCANNA_PAGE_FORMAT", hide_env_values = true, long,
        requires = "page_folder", value_parser = page_format, value_name = "FORMAT")]
    pub page_format: Option<ExportFormat>,
    /// Include readable capture group names in --page-format tiff copies only.
    /// Later changes and --groups apply to the final document separately.
    #[arg(
        env = "SCANNA_KEEP_PAGE_GROUPS",
        hide_env_values = true,
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false
    )]
    pub keep_page_groups: bool,
    /// Wait for paper after each feeder batch until interrupted.
    #[arg(env = "SCANNA_REPEAT", hide_env_values = true, long, conflicts_with_all=["series","output","print_to","batches"])]
    pub repeat: bool,
    /// Save this many feeder batches separately, waiting for paper between jobs.
    #[arg(env = "SCANNA_BATCHES", hide_env_values = true, long,conflicts_with_all=["series","output","print_to"],value_parser=clap::value_parser!(u32).range(1..))]
    pub batches: Option<u32>,
    /// Delay in seconds between automatic captures.
    /// Zero selects manual flatbed advance or one-second feeder polling.
    #[arg(env = "SCANNA_INTERVAL", hide_env_values = true, long)]
    pub interval: Option<u32>,
    #[command(flatten)]
    pub placement: super::PlacementArgs,
    #[command(flatten)]
    pub options: Options,
}

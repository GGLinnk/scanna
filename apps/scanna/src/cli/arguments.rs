mod quality;
use quality::Quality;
mod placement;
pub(super) use placement::PlacementArgs;
mod scan;
pub(super) use scan::ScanArgs;
mod scan_bounds;
pub(super) use scan_bounds::ScanBounds;
mod scan_length;
pub(super) use scan_length::ScanLength;
mod histogram;
pub(super) use histogram::HistogramArgs;
mod read;
pub(super) use read::ReadArgs;
mod onnx;
pub(super) use onnx::OnnxArgs;
mod page_group;
use page_group::PageGroup;
pub(super) use page_group::assign_input_groups;
mod page_rotation;
pub(super) use page_rotation::PageRotation;
mod page_region;
pub(super) use page_region::PageRegion;
mod convert;
pub(super) use convert::ConvertArgs;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    version,
    about,
    subcommand_negates_reqs = true,
    subcommand_precedence_over_arg = true
)]
pub(crate) struct Arguments {
    /// Require a command or --export to prevent desktop startup.
    #[arg(long, global = true, env = "SCANNA_HEADLESS", hide_env_values = true)]
    pub headless: bool,
    /// Use a specific profile store in the desktop or a command.
    #[arg(
        env = "SCANNA_CONFIG",
        hide_env_values = true,
        long,
        global = true,
        value_name = "FILE"
    )]
    pub config: Option<PathBuf>,
    /// Absolute path of the private HTTPS authority list for AirScan.
    #[arg(
        env = "SCANNA_AIRSCAN_TRUST",
        hide_env_values = true,
        long,
        global = true,
        value_name = "FILE"
    )]
    pub airscan_trust: Option<PathBuf>,
    /// Positive seconds to wait for AirScan response headers, including page retries.
    #[arg(long, global = true, env = "SCANNA_AIRSCAN_HEADER_SECONDS", hide_env_values = true,
        default_value_t = scanna::AirScanTimeouts::DEFAULT.header_seconds.to_string(), value_name = "SECONDS")]
    airscan_header_seconds: String,
    /// Positive seconds to receive a whole AirScan page, including headers and retries.
    #[arg(long, global = true, env = "SCANNA_AIRSCAN_PAGE_SECONDS", hide_env_values = true,
        default_value_t = scanna::AirScanTimeouts::DEFAULT.page_seconds.to_string(), value_name = "SECONDS")]
    airscan_page_seconds: String,
    /// Absolute path of a trusted local Windows SANE library.
    #[cfg(windows)]
    #[arg(
        env = "SCANNA_SANE_LIBRARY",
        hide_env_values = true,
        long,
        global = true,
        value_name = "DLL"
    )]
    pub sane_library: Option<PathBuf>,
    /// Seconds to wait for each WIA or SANE query. Zero disables the deadline.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[arg(long, global = true, env = "SCANNA_DRIVER_QUERY_SECONDS", hide_env_values = true,
        default_value_t = scanna::DriverTimeouts::DEFAULT_QUERY_SECONDS, value_name = "SECONDS")]
    pub driver_query_seconds: u64,
    /// Seconds without local scan data or for maintenance. Zero disables the deadline.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[arg(long, global = true, env = "SCANNA_DRIVER_IDLE_SECONDS", hide_env_values = true,
        default_value_t = scanna::DriverTimeouts::DEFAULT_IDLE_SECONDS, value_name = "SECONDS")]
    pub driver_idle_seconds: u64,
    /// Override the idle limit for isolated SANE transfers.
    /// Incoming data resets the limit even before the first preview.
    /// Zero disables this deadline.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[arg(
        long,
        global = true,
        env = "SCANNA_SANE_IDLE_SECONDS",
        hide_env_values = true,
        value_name = "SECONDS"
    )]
    pub sane_idle_seconds: Option<u64>,
    /// Maximum MiB per SANE side for padded input and decoded pixels separately.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[arg(long, global = true, env = "SCANNA_SANE_PAGE_MIB", hide_env_values = true,
        default_value_t = scanna::SanePageLimit::DEFAULT.mebibytes.to_string(), value_name = "MIB")]
    sane_page_mib: String,
    /// Maximum completed sides per acquisition, including blanks before cleanup.
    #[arg(long, global = true, env = "SCANNA_SCAN_SIDES", hide_env_values = true,
        default_value_t = scanna::ScanLimits::DEFAULT.sides.to_string(), value_name = "COUNT")]
    scan_sides: String,
    /// Maximum decoded size in MiB for all sides of one acquisition.
    #[arg(long, global = true, env = "SCANNA_SCAN_MIB", hide_env_values = true,
        default_value_t = scanna::ScanLimits::DEFAULT.mebibytes.to_string(), value_name = "MIB")]
    scan_mib: String,
    /// Maximum input bytes for one driver stream, including padding.
    #[arg(long, global = true, env = "SCANNA_PAGE_BYTES", hide_env_values = true,
        default_value_t = scanna::PageLimits::DEFAULT.bytes.to_string(), value_name = "BYTES")]
    page_bytes: String,
    /// Maximum width times height of one decoded side before local cropping.
    #[arg(long, global = true, env = "SCANNA_PAGE_PIXELS", hide_env_values = true,
        default_value_t = scanna::PageLimits::DEFAULT.pixels.to_string(), value_name = "PIXELS")]
    page_pixels: String,
    #[command(subcommand)]
    pub command: Option<Command>,
    /// Export ordered input images without opening the desktop.
    #[arg(
        env = "SCANNA_EXPORT",
        hide_env_values = true,
        long,
        value_name = "FILE",
        requires = "images"
    )]
    pub export: Option<PathBuf>,
    /// Refuse an existing file before importing the images.
    #[arg(
        long,
        env = "SCANNA_EXPORT_NO_CLOBBER",
        hide_env_values = true,
        requires = "export",
        conflicts_with = "keep_both"
    )]
    pub no_clobber: bool,
    /// Save a numbered sibling on conflict and print the final path.
    #[arg(
        long,
        env = "SCANNA_EXPORT_KEEP_BOTH",
        hide_env_values = true,
        requires = "export"
    )]
    pub keep_both: bool,
    /// Open these images in the desktop workspace.
    #[arg(env = "SCANNA_IMAGES", hide_env_values = true, value_name = "IMAGE")]
    pub images: Vec<PathBuf>,
}

impl Arguments {
    // Clap merges global options after parsing the environment for each command.
    // Validate the winning values so an invalid fallback cannot mask a valid flag.
    fn positive<N: std::str::FromStr<Err = std::num::ParseIntError>>(
        value: &str,
        flag: &str,
        unit: &str,
    ) -> Result<N, clap::Error> {
        use clap::CommandFactory;
        value.parse().map_err(|error| {
            Self::command().error(
                clap::error::ErrorKind::ValueValidation,
                format!("{flag} requires positive whole {unit}. {error}"),
            )
        })
    }

    pub(crate) fn scan_limits(&self) -> Result<scanna::ScanLimits, clap::Error> {
        Ok(scanna::ScanLimits {
            sides: Self::positive(&self.scan_sides, "--scan-sides", "sides")?,
            mebibytes: Self::positive(&self.scan_mib, "--scan-mib", "mebibytes")?,
        })
    }

    pub(crate) fn page_limits(&self) -> Result<scanna::PageLimits, clap::Error> {
        Ok(scanna::PageLimits {
            bytes: Self::positive(&self.page_bytes, "--page-bytes", "bytes")?,
            pixels: Self::positive(&self.page_pixels, "--page-pixels", "pixels")?,
        })
    }

    pub(crate) fn airscan_timeouts(&self) -> Result<scanna::AirScanTimeouts, clap::Error> {
        Ok(scanna::AirScanTimeouts {
            header_seconds: Self::positive(
                &self.airscan_header_seconds,
                "--airscan-header-seconds",
                "seconds",
            )?,
            page_seconds: Self::positive(
                &self.airscan_page_seconds,
                "--airscan-page-seconds",
                "seconds",
            )?,
        })
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(crate) fn sane_page_limit(&self) -> Result<scanna::SanePageLimit, clap::Error> {
        Ok(scanna::SanePageLimit {
            mebibytes: Self::positive(&self.sane_page_mib, "--sane-page-mib", "mebibytes")?,
        })
    }
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Serve one bounded model request from the parent application.
    #[command(name = scanna::ModelWorker::COMMAND, hide = true)]
    ModelWorker,
    /// Handle one private SANE transfer from the current application.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[command(name = scanna::SaneWorker::COMMAND, hide = true)]
    SaneWorker,
    /// List system OCR availability and supported language tags as JSON.
    OcrLanguages,
    /// Install or check trusted local detection and recognition models.
    OcrModel {
        #[command(subcommand)]
        action: PackAction,
    },
    /// Package this build with the manual and notices as ZIP or unsigned Windows MSIX.
    Package {
        /// New .zip or .msix archive to create.
        #[arg(env = "SCANNA_PACKAGE_OUTPUT", hide_env_values = true, short, long)]
        output: PathBuf,
        /// Optional matching console build for a desktop executable or vice versa.
        #[arg(env = "SCANNA_PACKAGE_COMPANION", hide_env_values = true, long)]
        companion: Option<PathBuf>,
        /// Signing certificate subject for MSIX, for example CN=Example.
        #[arg(env = "SCANNA_PACKAGE_PUBLISHER", hide_env_values = true, long)]
        publisher: Option<String>,
    },
    /// Validate a scanner color matrix or fit one to a JSON file of RGB patch pairs.
    ColorProfile {
        /// Measured patches or a saved three-row RGB transform.
        #[arg(
            env = "SCANNA_COLOR_PROFILE_INPUT",
            hide_env_values = true,
            value_name = "FILE"
        )]
        input: PathBuf,
    },
    /// Inspect capabilities or acquire one document for a local host as JSON.
    #[command(visible_alias = "info")]
    Plugin(super::host::Request),
    /// Inspect the validated settings or create an empty store.
    Config {
        /// Create a new settings file without replacing an existing one.
        #[arg(
            env = "SCANNA_CONFIG_INIT",
            hide_env_values = true,
            long,
            conflicts_with = "show"
        )]
        init: bool,
        /// Display all settings as JSON.
        #[arg(env = "SCANNA_CONFIG_SHOW", hide_env_values = true, long)]
        show: bool,
    },
    /// List direct printer queues and identify the system default.
    Printers {
        /// Include the latest queue condition and the job count when available.
        #[arg(env = "SCANNA_PRINTERS_STATUS", hide_env_values = true, long)]
        status: bool,
    },
    /// List device identifiers, source identifiers and available resolutions.
    Devices {
        /// Also discover AirScan devices on the local network.
        #[arg(env = "SCANNA_DEVICES_NETWORK", hide_env_values = true, long)]
        network: bool,
        /// Inspect a single AirScan service without native or multicast discovery.
        #[arg(
            env = "SCANNA_DEVICES_AIRSCAN",
            hide_env_values = true,
            long,
            conflicts_with = "network",
            value_name = "URL"
        )]
        airscan: Option<String>,
    },
    /// List supported scanner maintenance actions or run one explicitly.
    Maintenance {
        /// Select the device ID from devices or use sample to simulate maintenance.
        #[arg(env = "SCANNA_MAINTENANCE_DEVICE", hide_env_values = true, long)]
        device: String,
        #[arg(env = "SCANNA_MAINTENANCE_ACTION", hide_env_values = true, value_parser = ["calibrate","focus"])]
        action: Option<String>,
    },
    /// List saved desktop profiles or print one as JSON.
    Profiles {
        #[arg(env = "SCANNA_PROFILES_SHOW", hide_env_values = true, long)]
        show: Option<String>,
    },
    /// Inspect a local model server without sending document data.
    Models {
        #[arg(
            env = "SCANNA_MODELS_SERVICE",
            hide_env_values = true,
            long,
            value_enum,
            default_value_t
        )]
        service: super::models::Service,
        #[arg(env = "SCANNA_MODELS_PORT", hide_env_values = true, long, value_parser = clap::value_parser!(u16).range(1..))]
        port: Option<u16>,
        /// Load an installed model before listing models.
        #[arg(env = "SCANNA_MODELS_LOAD", hide_env_values = true, long)]
        load: Option<String>,
    },
    /// Show the shared per-user settings path.
    ConfigPath,
    /// Capture one feeder batch or a sequence of flatbed pages.
    Scan(ScanArgs),
    /// Print full-depth luma and RGB histograms as one JSON record per crop.
    Histogram(HistogramArgs),
    /// Recognize printed text locally and optionally return word coordinates.
    Read(ReadArgs),
    /// Analyze one local image with a trusted ONNX image model.
    Onnx(OnnxArgs),
    /// Print group names as a JSON array in input order, using null for ungrouped pages.
    Groups {
        #[arg(env = "SCANNA_GROUP_IMAGES", hide_env_values = true, required = true)]
        images: Vec<PathBuf>,
    },
    /// Process local images in the specified order.
    Convert(ConvertArgs),
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Mode {
    Color,
    Gray,
    Document,
    Negative,
    Sepia,
    Blue,
}

#[derive(Subcommand)]
pub(crate) enum PackAction {
    /// Verify and select a pair of local ONNX models for this configuration.
    Install {
        /// Text detection model.
        #[arg(env = "SCANNA_INSTALL_DETECTION", hide_env_values = true, long)]
        detection: PathBuf,
        /// Matching text recognition model.
        #[arg(env = "SCANNA_INSTALL_RECOGNITION", hide_env_values = true, long)]
        recognition: PathBuf,
    },
    /// Verify the selected model files and show their SHA-256 digests.
    Status,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Reader {
    Bundled,
    /// Read separate 5 by 7 capital letters and digits.
    #[value(alias = "offline")]
    Block,
    Pack,
    Auto,
    System,
}

pub(super) fn configure_ocr(
    target: &mut scanna::Recognition,
    engine: Option<Reader>,
    language: Option<&str>,
    tesseract: Option<&std::path::Path>,
    config: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    use scanna::OcrProvider;
    if let Some(path) = tesseract {
        anyhow::ensure!(
            path.is_absolute() && path.is_file(),
            "Choose an absolute path to an installed Tesseract program"
        );
        target.tesseract = path.to_owned();
        if target.provider != OcrProvider::Tesseract {
            target.language.clear();
        }
        target.provider = OcrProvider::Tesseract;
    } else if let Some(engine) = engine {
        if target.provider == OcrProvider::Tesseract
            || matches!(engine, Reader::Bundled | Reader::Block)
        {
            target.language.clear();
        }
        target.provider = match engine {
            Reader::Pack => {
                let folder = scanna::OcrPack::directory_for(&super::profile_path(config)?);
                *target = scanna::OcrPack::open(&folder)?.settings();
                OcrProvider::Pack
            }
            Reader::Bundled => OcrProvider::Bundled,
            Reader::Block => OcrProvider::Block,
            Reader::System => OcrProvider::System,
            Reader::Auto => OcrProvider::Automatic,
        };
    } else if language.is_some() && target.provider == OcrProvider::Bundled {
        target.provider = OcrProvider::Automatic;
    }
    if let Some(language) = language {
        anyhow::ensure!(
            !matches!(
                target.provider,
                OcrProvider::Bundled | OcrProvider::Block | OcrProvider::Pack
            ),
            "Language selection requires auto, system or Tesseract recognition"
        );
        target.language = language.to_owned();
    }
    anyhow::ensure!(
        target.valid(),
        "Check the reader path and language tag, such as fr-FR or fra+eng for Tesseract"
    );
    Ok(())
}

#[derive(Args)]
pub(crate) struct Options {
    #[command(flatten)]
    pub(super) model: super::models::ModelOptions,
    /// Invoke this trusted absolute program path after each save with the file as its only argument.
    #[arg(
        env = "SCANNA_AFTER_SAVE",
        hide_env_values = true,
        long,
        conflicts_with = "print_to"
    )]
    pub after_save: Option<PathBuf>,
    /// Ignore the post-save program in the chosen profile.
    #[arg(
        env = "SCANNA_NO_AFTER_SAVE",
        hide_env_values = true,
        long,
        conflicts_with = "after_save"
    )]
    pub no_after_save: bool,
    /// Select the local engine for text, searchable PDF and automatic orientation.
    #[arg(env = "SCANNA_OCR_ENGINE", hide_env_values = true, long, value_enum)]
    pub ocr_engine: Option<Reader>,
    /// Use a separately installed Tesseract executable for local text recognition.
    #[arg(
        env = "SCANNA_TESSERACT",
        hide_env_values = true,
        long,
        conflicts_with = "ocr_engine"
    )]
    pub tesseract: Option<PathBuf>,
    /// Prefer a system language tag or a Tesseract language list.
    #[arg(env = "SCANNA_OCR_LANG", hide_env_values = true, long)]
    pub ocr_lang: Option<String>,
    /// Use auto for per-page PDF and JPEG compression and lossless JPEG XL.
    /// Levels 1 through 100 force lossy 8-bit JPEG in PDFs and JPEG files.
    /// JPEG XL is lossless at 100.
    #[arg(
        env = "SCANNA_QUALITY",
        hide_env_values = true,
        long,
        value_name = "auto|1..100"
    )]
    pub(super) quality: Option<Quality>,
    /// Override --quality for JPEG XL only. Use auto or 100 for lossless output.
    #[arg(
        env = "SCANNA_JXL_QUALITY",
        hide_env_values = true,
        long,
        value_name = "auto|1..100"
    )]
    pub(super) jxl_quality: Option<Quality>,
    #[command(flatten)]
    pub(super) corrections: super::color::Color,
    /// Physical output paper or a custom width and height in millimeters.
    #[arg(env = "SCANNA_PAPER", hide_env_values = true, long,value_parser=paper)]
    pub paper: Option<scanna::PaperFormat>,
    /// Output file. The extension selects the encoder.
    #[arg(env = "SCANNA_OUTPUT", hide_env_values = true, short,long,conflicts_with_all=["folder","print_to"])]
    pub output: Option<PathBuf>,
    /// Reject an existing output before acquisition and at final publication.
    #[arg(
        env = "SCANNA_NO_CLOBBER",
        hide_env_values = true,
        long,
        requires = "output"
    )]
    pub no_clobber: bool,
    /// Save a numbered sibling on conflict and print the final path.
    #[arg(long, env = "SCANNA_KEEP_BOTH", hide_env_values = true, requires = "output",
        conflicts_with_all = ["no_clobber", "print_preview"])]
    pub keep_both: bool,
    // Captured during preflight, before a series starts or an input image is read.
    #[arg(skip)]
    pub(super) target: Option<scanna::ExportTarget>,
    /// Save a document or numbered images without replacing existing files.
    #[arg(
        env = "SCANNA_FOLDER",
        hide_env_values = true,
        long,
        conflicts_with = "print_to"
    )]
    pub folder: Option<PathBuf>,
    /// Encoder for folder output. A saved profile supplies the default.
    #[arg(env = "SCANNA_FORMAT", hide_env_values = true, long, requires="folder",value_parser=["pdf","png","jpeg","tiff","bmp","webp","gif","jxl","txt"])]
    pub format: Option<String>,
    /// Filename template for folder output.
    #[arg(env = "SCANNA_NAME", hide_env_values = true, long, requires = "folder")]
    pub name: Option<String>,
    /// Include readable group names in final TIFF output.
    #[arg(
        env = "SCANNA_KEEP_TIFF_GROUPS",
        hide_env_values = true,
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false
    )]
    pub keep_tiff_groups: bool,
    /// Save a separate document for each group in the output folder.
    #[arg(
        env = "SCANNA_SPLIT_BY_GROUP",
        hide_env_values = true,
        long,
        conflicts_with_all = ["output", "print_to", "groups"]
    )]
    pub split_by_group: bool,
    /// Assign groups in output order for folder export or a TIFF with --keep-tiff-groups.
    #[arg(
        env = "SCANNA_GROUPS",
        hide_env_values = true,
        long,
        value_delimiter = ',',
        conflicts_with = "group"
    )]
    pub groups: Vec<String>,
    /// Limit pages per multipage output file. Zero disables the limit.
    #[arg(
        env = "SCANNA_MAX_PAGES",
        hide_env_values = true,
        long,
        requires = "folder"
    )]
    pub max_pages: Option<usize>,
    /// Add numbered PNG contact sheets per group. Defaults to 4x5. Use off to disable.
    #[arg(env = "SCANNA_CONTACT_SHEET", hide_env_values = true, long, requires = "folder", value_name = "COLSxROWS", num_args = 0..=1,
        require_equals = true, default_missing_value = "4x5", value_parser = contact_grid)]
    pub(super) contact_sheet: Option<ContactGrid>,
    /// Also save each batch in this format. Repeat for multiple formats.
    #[arg(env = "SCANNA_ALSO", hide_env_values = true, long,requires="folder",value_parser=["pdf","png","jpeg","tiff","bmp","webp","gif","jxl","txt"])]
    pub also: Vec<String>,
    /// Write one copy of the print content to a new PDF without contacting a printer.
    #[arg(
        env = "SCANNA_PRINT_PREVIEW",
        hide_env_values = true,
        long,
        requires = "output",
        conflicts_with_all = ["print_to", "after_save", "ocr", "quality", "jxl_quality"]
    )]
    pub print_preview: bool,
    /// Native printer queue name.
    #[arg(env = "SCANNA_PRINT_TO", hide_env_values = true, long)]
    pub print_to: Option<String>,
    /// Number of complete copies to print, from one to 999.
    #[arg(env = "SCANNA_COPIES", hide_env_values = true, long, requires = "print_to", conflicts_with_all = ["output","folder"], value_parser = clap::value_parser!(u16).range(1..=999))]
    pub copies: Option<u16>,
    /// Override the print queue's default orientation.
    #[arg(env = "SCANNA_ORIENTATION", hide_env_values = true, long, requires = "print_to", conflicts_with_all = ["output","folder"], value_parser = ["portrait", "landscape"])]
    pub orientation: Option<String>,
    #[arg(env = "SCANNA_PROFILE", hide_env_values = true, short, long)]
    pub profile: Option<String>,
    /// Give every output page the same group name, including pages from separate regions.
    #[arg(env = "SCANNA_GROUP", hide_env_values = true, long)]
    pub group: Option<String>,
    /// Keep incoming group names or clear them before framing, overriding a saved group.
    #[arg(
        env = "SCANNA_SOURCE_GROUPS",
        hide_env_values = true,
        long,
        conflicts_with_all = ["group", "groups"],
        value_parser = ["keep", "clear"]
    )]
    pub source_groups: Option<String>,
    /// Normalized left,top,right,bottom. Repeat for multiple crops per sheet.
    #[arg(env = "SCANNA_REGION", hide_env_values = true, long,value_parser=region)]
    pub region: Vec<[f32; 4]>,
    /// Split each spread into left and right pages before cleanup and rotation.
    #[arg(
        long,
        env = "SCANNA_BOOK_SPREAD",
        hide_env_values = true,
        conflicts_with = "region"
    )]
    pub book_spread: bool,
    /// Turn duplex backs 180 degrees before selection, cropping and blank removal.
    /// Use recorded sides when present. Pair unmarked files front first.
    #[arg(long, env = "SCANNA_ROTATE_BACKS", hide_env_values = true)]
    pub rotate_backs: bool,
    /// Omit blank backs before cropping. Keep blank fronts.
    #[arg(long, env = "SCANNA_SKIP_BLANK_BACKS", hide_env_values = true)]
    pub skip_blank_backs: bool,
    /// Produce a searchable PDF with local text recognition.
    #[arg(
        env = "SCANNA_OCR",
        hide_env_values = true,
        long,
        conflicts_with = "print_to"
    )]
    pub ocr: bool,
    /// Read a PDF opening password from the first line of piped input.
    #[arg(
        env = "SCANNA_PASSWORD_STDIN",
        hide_env_values = true,
        long,
        conflicts_with_all = ["password_file", "print_to"]
    )]
    pub password_stdin: bool,
    /// Read a PDF password from a private UTF-8 file or use a dash for piped input.
    #[arg(
        env = "SCANNA_PASSWORD_FILE",
        hide_env_values = true,
        long,
        alias = "pdf-password-file",
        value_name = "FILE",
        conflicts_with = "print_to"
    )]
    pub password_file: Option<PathBuf>,
    #[command(flatten)]
    pub(super) adjustments: super::adjustments::Adjustments,
}

fn region(value: &str) -> Result<[f32; 4], &'static str> {
    let parts = value
        .split(',')
        .map(str::parse)
        .collect::<Result<Vec<f32>, _>>()
        .map_err(|_| "Invalid region coordinate")?;
    let edges: [f32; 4] = parts.try_into().map_err(|_| "Use left,top,right,bottom")?;
    if !edges.iter().all(|v| (0.0..=1.0).contains(v))
        || edges[0] >= edges[2]
        || edges[1] >= edges[3]
    {
        return Err("Expected an ordered rectangle within 0..1");
    }
    Ok(edges)
}

#[derive(Clone, Copy)]
pub(super) struct ContactGrid(pub Option<scanna::ContactSheet>);

fn contact_grid(value: &str) -> Result<ContactGrid, &'static str> {
    if value.eq_ignore_ascii_case("off") {
        return Ok(ContactGrid(None));
    }
    let (columns, rows) = value
        .split_once(['x', 'X'])
        .ok_or("Use a grid such as 4x5 or off")?;
    let grid = scanna::ContactSheet {
        columns: columns
            .parse()
            .map_err(|_| "Invalid contact sheet column count")?,
        rows: rows
            .parse()
            .map_err(|_| "Invalid contact sheet row count")?,
    };
    if !grid.valid() {
        return Err("Choose 1 to 10 columns and 1 to 12 rows");
    }
    Ok(ContactGrid(Some(grid)))
}

fn sheet_side(value: &str) -> Result<scanna::SheetSide, &'static str> {
    match value {
        "front" => Ok(scanna::SheetSide::Front),
        "back" => Ok(scanna::SheetSide::Back),
        _ => Err("Choose front or back"),
    }
}

fn paper(value: &str) -> Result<scanna::PaperFormat, &'static str> {
    use scanna::PaperFormat::*;
    match value.to_ascii_lowercase().as_str() {
        "original" => Ok(Original),
        "a3" => Ok(A3),
        "a4" => Ok(A4),
        "a5" => Ok(A5),
        "a6" => Ok(A6),
        "letter" => Ok(Letter),
        "legal" => Ok(Legal),
        custom => {
            let (w, h) = custom
                .split_once('x')
                .ok_or("Use original, a3, a4, a5, a6, letter, legal or WIDTHxHEIGHT in mm")?;
            Ok(Custom {
                width_mm: w.parse().map_err(|_| "Invalid width")?,
                height_mm: h.parse().map_err(|_| "Invalid height")?,
            })
        }
    }
}

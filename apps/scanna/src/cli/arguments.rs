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
    /// Use a specific profile store in the desktop or a command.
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<Command>,
    /// Export ordered input images without opening the desktop.
    #[arg(long, value_name = "FILE", requires = "images")]
    pub export: Option<PathBuf>,
    /// Open these images in the desktop workspace.
    #[arg(value_name = "IMAGE")]
    pub images: Vec<PathBuf>,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Install or check trusted local detection and recognition models.
    OcrModel {
        #[command(subcommand)]
        action: PackAction,
    },
    /// Package this build, the manual and license notices in a portable ZIP.
    Package {
        /// New ZIP archive to create.
        #[arg(short, long)]
        output: PathBuf,
        /// Optional matching console build for a desktop executable or vice versa.
        #[arg(long)]
        companion: Option<PathBuf>,
    },
    /// Validate a scanner color matrix or fit one to a JSON file of RGB patch pairs.
    ColorProfile {
        /// Measured patches or a saved three-row RGB transform.
        input: PathBuf,
    },
    /// Inspect capabilities or acquire one document for a local host as JSON.
    #[command(visible_alias = "info")]
    Plugin(super::host::Request),
    /// Inspect the validated settings or create an empty store.
    Config {
        /// Create a new settings file without replacing an existing one.
        #[arg(long, conflicts_with = "show")]
        init: bool,
        /// Display all settings as JSON.
        #[arg(long)]
        show: bool,
    },
    /// List direct printer queues and identify the system default.
    Printers,
    /// List device identifiers, source identifiers and available resolutions.
    Devices {
        /// Also discover AirScan devices on the local network.
        #[arg(long)]
        network: bool,
    },
    /// List supported scanner maintenance actions or run one explicitly.
    Maintenance {
        /// Select the device ID from devices or use sample to simulate maintenance.
        #[arg(long)]
        device: String,
        #[arg(value_parser = ["calibrate","focus"])]
        action: Option<String>,
    },
    /// List saved desktop profiles or print one as JSON.
    Profiles {
        #[arg(long)]
        show: Option<String>,
    },
    /// Inspect a local model server without sending document data.
    Models {
        #[arg(long, value_enum, default_value_t)]
        service: super::models::Service,
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
        port: Option<u16>,
        /// Load an installed model before listing models.
        #[arg(long)]
        load: Option<String>,
    },
    /// Show the shared per-user settings path.
    ConfigPath,
    /// Capture one feeder batch or a sequence of flatbed pages.
    Scan {
        /// Native ID, AirScan URL, file: followed by an absolute path, or sample.
        #[arg(long, alias = "scanner")]
        device: Option<String>,
        /// Physical scanner bounds as left,top,width,height in millimeters.
        #[arg(long, value_parser = scan_area)]
        scan_area: Option<scanna::ScanArea>,
        /// Ignore any saved physical scanner bounds for this scan.
        #[arg(long, conflicts_with = "scan_area")]
        full_bed: bool,
        /// Exact source ID from devices.
        #[arg(long)]
        source: Option<String>,
        #[arg(long,value_parser=clap::value_parser!(i32).range(1..))]
        dpi: Option<i32>,
        #[arg(long,value_parser=["mono","gray","rgb"])]
        color: Option<String>,
        /// Number of flatbed acquisitions. Enter advances between pages by default.
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        series: u32,
        /// Limit faces per feeder batch before processing. Duplex needs an even count.
        /// Use zero to clear the profile limit and scan the whole stack.
        #[arg(long, value_parser = clap::value_parser!(u32).range(0..=2147483647))]
        pages: Option<u32>,
        /// Wait for paper after each feeder batch until interrupted.
        #[arg(long, conflicts_with_all=["series","output","print_to","batches"])]
        repeat: bool,
        /// Save this many feeder batches separately, waiting for paper between jobs.
        #[arg(long,conflicts_with_all=["series","output","print_to"],value_parser=clap::value_parser!(u32).range(1..))]
        batches: Option<u32>,
        /// Delay in seconds between automatic captures. Zero selects manual advance.
        #[arg(long)]
        interval: Option<u32>,
        #[command(flatten)]
        options: Options,
    },
    /// Recognize printed text locally and optionally return word coordinates.
    Read {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Use this trusted ONNX detector with a matching recognition model.
        #[arg(long, requires = "recognition")]
        detection: Option<PathBuf>,
        /// Use this trusted ONNX recognition model.
        #[arg(long, requires = "detection")]
        recognition: Option<PathBuf>,
        /// Select the local reading engine.
        #[arg(long, value_enum, conflicts_with = "detection")]
        engine: Option<Reader>,
        /// Use this absolute path to a trusted Tesseract executable.
        #[arg(long, conflicts_with_all=["detection","engine"])]
        tesseract: Option<PathBuf>,
        /// Prefer a system language tag or a Tesseract language list.
        #[arg(long, conflicts_with = "detection")]
        lang: Option<String>,
        /// Emit the rotation and word boxes as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Analyze one local image with a trusted ONNX image model.
    Onnx {
        image: PathBuf,
        #[arg(long)]
        model: PathBuf,
        #[arg(long, default_value="auto",value_parser=["auto","nchw","nhwc"])]
        layout: String,
        #[arg(long,default_value="zero-to-one",value_parser=["zero-to-one","minus-one-to-one","raw","imagenet"])]
        normalization: String,
        #[arg(long)]
        input_name: Option<String>,
        #[arg(long)]
        output_name: Option<String>,
        /// Override dynamic input dimensions.
        #[arg(long, requires = "height")]
        width: Option<u32>,
        #[arg(long, requires = "width")]
        height: Option<u32>,
        /// Maximum values returned for each output.
        #[arg(long, default_value_t = 16)]
        limit: usize,
    },
    /// Process local images in the specified order.
    Convert {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        #[command(flatten)]
        options: Options,
    },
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
        #[arg(long)]
        detection: PathBuf,
        /// Matching text recognition model.
        #[arg(long)]
        recognition: PathBuf,
    },
    /// Verify the selected model files and show their SHA-256 digests.
    Status,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Reader {
    Bundled,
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
        if target.provider == OcrProvider::Tesseract {
            target.language.clear();
        }
        target.provider = match engine {
            Reader::Pack => {
                let folder = scanna::OcrPack::directory_for(&super::profile_path(config)?);
                *target = scanna::OcrPack::open(&folder)?.settings();
                OcrProvider::Pack
            }
            Reader::Bundled => OcrProvider::Bundled,
            Reader::System => OcrProvider::System,
            Reader::Auto => OcrProvider::Automatic,
        };
    } else if language.is_some() && target.provider == OcrProvider::Bundled {
        target.provider = OcrProvider::Automatic;
    }
    if let Some(language) = language {
        anyhow::ensure!(
            !matches!(target.provider, OcrProvider::Bundled | OcrProvider::Pack),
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
    #[arg(long, conflicts_with = "print_to")]
    pub after_save: Option<PathBuf>,
    /// Ignore the post-save program in the chosen profile.
    #[arg(long, conflicts_with = "after_save")]
    pub no_after_save: bool,
    /// Select the local engine for text, searchable PDF and automatic orientation.
    #[arg(long, value_enum)]
    pub ocr_engine: Option<Reader>,
    /// Use a separately installed Tesseract executable for local text recognition.
    #[arg(long, conflicts_with = "ocr_engine")]
    pub tesseract: Option<PathBuf>,
    /// Prefer a system language tag or a Tesseract language list.
    #[arg(long)]
    pub ocr_lang: Option<String>,
    /// Recompress JPEG or PDF images at this quality.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=100))]
    pub quality: Option<u8>,
    #[command(flatten)]
    pub(super) corrections: super::color::Color,
    /// Physical output paper or a custom width and height in millimeters.
    #[arg(long,value_parser=paper)]
    pub paper: Option<scanna::PaperFormat>,
    /// Output file. The extension selects the encoder.
    #[arg(short,long,conflicts_with_all=["folder","print_to"])]
    pub output: Option<PathBuf>,
    /// Save a document or numbered images without replacing existing files.
    #[arg(long, conflicts_with = "print_to")]
    pub folder: Option<PathBuf>,
    /// Encoder for folder output. A saved profile supplies the default.
    #[arg(long, requires="folder",value_parser=["pdf","png","jpeg","tiff","bmp","webp","gif","jxl","txt"])]
    pub format: Option<String>,
    /// Filename template for folder output.
    #[arg(long, requires = "folder")]
    pub name: Option<String>,
    /// Give each output page a group in page order and export by group.
    #[arg(
        long,
        value_delimiter = ',',
        conflicts_with = "group",
        requires = "folder"
    )]
    pub groups: Vec<String>,
    /// Limit pages per multipage output file. Zero disables the limit.
    #[arg(long, requires = "folder")]
    pub max_pages: Option<usize>,
    /// Add numbered PNG contact sheets per group. Defaults to 4x5. Use off to disable.
    #[arg(long, requires = "folder", value_name = "COLSxROWS", num_args = 0..=1,
        require_equals = true, default_missing_value = "4x5", value_parser = contact_grid)]
    pub(super) contact_sheet: Option<ContactGrid>,
    /// Also save each batch in this format. Repeat for multiple formats.
    #[arg(long,requires="folder",value_parser=["pdf","png","jpeg","tiff","bmp","webp","gif","jxl","txt"])]
    pub also: Vec<String>,
    /// Native printer queue name.
    #[arg(long)]
    pub print_to: Option<String>,
    /// Number of complete copies to print, from one to 999.
    #[arg(long, requires = "print_to", conflicts_with_all = ["output","folder"], value_parser = clap::value_parser!(u16).range(1..=999))]
    pub copies: Option<u16>,
    /// Override the print queue's default orientation.
    #[arg(long, requires = "print_to", conflicts_with_all = ["output","folder"], value_parser = ["portrait", "landscape"])]
    pub orientation: Option<String>,
    #[arg(short, long)]
    pub profile: Option<String>,
    #[arg(long)]
    pub group: Option<String>,
    /// Normalized left,top,right,bottom. Repeat for multiple crops per sheet.
    #[arg(long,value_parser=region)]
    pub region: Vec<[f32; 4]>,
    /// Produce a searchable PDF with local text recognition.
    #[arg(long, conflicts_with = "print_to")]
    pub ocr: bool,
    /// Read a PDF opening password from the first line of piped input.
    #[arg(long, requires = "output")]
    pub password_stdin: bool,
    #[arg(long)]
    pub tone: Option<Mode>,
    #[arg(long, allow_hyphen_values = true)]
    pub brightness: Option<i16>,
    #[arg(long, allow_hyphen_values = true)]
    pub contrast: Option<i16>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub deskew: Option<bool>,
    /// Orient printed pages locally before applying an explicit rotation.
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub auto_orient: Option<bool>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub trim: Option<bool>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub skip_blank: Option<bool>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub white_balance: Option<bool>,
    /// Unsharp mask strength, from 0 to 5. A bare switch selects 1.
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="1",value_parser=clap::value_parser!(u8).range(0..=5))]
    pub sharpen: Option<u8>,
    /// Crop each framed page to left,top,width,height in pixels.
    #[arg(long, value_parser = pixel_crop)]
    pub crop: Option<[u32; 4]>,
    /// Fit the processed page within this pixel width and retain its aspect ratio.
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=65535))]
    pub width: Option<u32>,
    /// Fit the processed page within this pixel height and retain its aspect ratio.
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=65535))]
    pub height: Option<u32>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub mirror: Option<bool>,
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub flip: Option<bool>,
    /// Clockwise rotation in degrees.
    #[arg(long,default_value_t=0,value_parser=rotation)]
    pub rotate: u16,
}

fn rotation(value: &str) -> Result<u16, &'static str> {
    value
        .parse()
        .ok()
        .filter(|v| matches!(v, 0 | 90 | 180 | 270))
        .ok_or("Expected 0, 90, 180 or 270")
}

fn pixel_crop(s: &str) -> Result<[u32; 4], &'static str> {
    let values = s
        .split(',')
        .map(|v| v.trim().parse::<u32>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Use four nonnegative pixel values")?;
    let fields: [u32; 4] = values
        .try_into()
        .map_err(|_| "Expected left,top,width,height")?;
    let [x, y, w, h] = fields;
    if w == 0 || h == 0 || x.checked_add(w).is_none() || y.checked_add(h).is_none() {
        return Err("Choose positive pixel dimensions within the image");
    }
    Ok(fields)
}

fn scan_area(value: &str) -> Result<scanna::ScanArea, &'static str> {
    let values = value
        .split(',')
        .map(|s| s.trim().parse::<f32>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Use four distances in millimeters")?;
    let [left, top, width, height] = values
        .try_into()
        .map_err(|_| "Expected left,top,width,height")?;
    let area = scanna::ScanArea {
        left,
        top,
        width,
        height,
    };
    area.valid()
        .then_some(area)
        .ok_or("Use nonnegative offsets and positive dimensions")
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

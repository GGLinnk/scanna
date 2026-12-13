use super::arguments::Mode;
use scanna::{Cleanup, Tone};

#[derive(clap::Args)]
pub(super) struct Adjustments {
    #[arg(env = "SCANNA_TONE", hide_env_values = true, long)]
    tone: Option<Mode>,
    /// Offset from -255 to 255. Each step spans 257 values on 16-bit input.
    #[arg(
        env = "SCANNA_BRIGHTNESS",
        hide_env_values = true,
        long,
        allow_hyphen_values = true
    )]
    brightness: Option<i16>,
    #[arg(
        env = "SCANNA_CONTRAST",
        hide_env_values = true,
        long,
        allow_hyphen_values = true
    )]
    contrast: Option<i16>,
    #[arg(env = "SCANNA_DESKEW", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    deskew: Option<bool>,
    /// Orient printed pages locally before applying an explicit rotation.
    #[arg(env = "SCANNA_AUTO_ORIENT", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    auto_orient: Option<bool>,
    #[arg(env = "SCANNA_TRIM", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    trim: Option<bool>,
    #[arg(env = "SCANNA_SKIP_BLANK", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    skip_blank: Option<bool>,
    #[arg(env = "SCANNA_WHITE_BALANCE", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    white_balance: Option<bool>,
    /// Unsharp mask strength, from 0 to 5. A bare switch selects 1.
    #[arg(env = "SCANNA_SHARPEN", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="1",value_parser=clap::value_parser!(u8).range(0..=5))]
    sharpen: Option<u8>,
    /// Crop each framed page to left,top,width,height in pixels.
    #[arg(env = "SCANNA_CROP", hide_env_values = true, long, value_parser = pixel_crop)]
    crop: Option<[u32; 4]>,
    /// Fit the processed page within this pixel width and retain its aspect ratio.
    #[arg(env = "SCANNA_WIDTH", hide_env_values = true, long, value_parser=clap::value_parser!(u32).range(1..=65535))]
    width: Option<u32>,
    /// Fit the processed page within this pixel height and retain its aspect ratio.
    #[arg(env = "SCANNA_HEIGHT", hide_env_values = true, long, value_parser=clap::value_parser!(u32).range(1..=65535))]
    height: Option<u32>,
    #[arg(env = "SCANNA_MIRROR", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    mirror: Option<bool>,
    #[arg(env = "SCANNA_FLIP", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    flip: Option<bool>,
    /// Set portrait or landscape, or turn each processed page by 0, 90, 180 or 270 degrees clockwise.
    #[arg(env = "SCANNA_ROTATE", hide_env_values = true, long, default_value="0",value_parser=rotation)]
    pub(super) rotate: scanna::PageRotation,
}

pub(super) fn rotation(value: &str) -> Result<scanna::PageRotation, &'static str> {
    use scanna::{PageOrientation, PageRotation, PageTurn};
    match value {
        v if v.eq_ignore_ascii_case("portrait") => {
            Ok(PageRotation::Orient(PageOrientation::Portrait))
        }
        v if v.eq_ignore_ascii_case("landscape") => {
            Ok(PageRotation::Orient(PageOrientation::Landscape))
        }
        _ => match value.parse::<u16>() {
            Ok(0) => Ok(PageRotation::Keep),
            Ok(90) => Ok(PageRotation::Turn(PageTurn::Right)),
            Ok(180) => Ok(PageRotation::Turn(PageTurn::Half)),
            Ok(270) => Ok(PageRotation::Turn(PageTurn::Left)),
            _ => Err("Expected portrait, landscape, 0, 90, 180 or 270"),
        },
    }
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

impl Adjustments {
    pub(super) fn configure(&self, process: &mut Cleanup) {
        if let Some(tone) = self.tone {
            process.tone = match tone {
                Mode::Color => Tone::Color,
                Mode::Gray => Tone::Gray,
                Mode::Document => Tone::Document,
                Mode::Negative => Tone::Negative,
                Mode::Sepia => Tone::Sepia,
                Mode::Blue => Tone::Blue,
            };
        }
        for (setting, requested) in [
            (&mut process.deskew, self.deskew),
            (&mut process.auto_orient, self.auto_orient),
            (&mut process.trim, self.trim),
            (&mut process.skip_blank, self.skip_blank),
            (&mut process.white_balance, self.white_balance),
            (&mut process.mirror, self.mirror),
            (&mut process.flip, self.flip),
        ] {
            if let Some(value) = requested {
                *setting = value;
            }
        }
        if let Some(strength) = self.sharpen {
            process.sharpen = strength != 0;
            process.sharpness = process.sharpen.then_some(strength);
        }
        if self.width.is_some() || self.height.is_some() {
            process.resize = scanna::Resize {
                width: self.width,
                height: self.height,
            };
        }
        if self.crop.is_some() {
            process.pixel_crop = self.crop;
        }
        if let Some(value) = self.brightness {
            process.brightness = value;
        }
        if let Some(value) = self.contrast {
            process.contrast = value;
        }
    }
}

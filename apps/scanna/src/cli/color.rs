use anyhow::{Result, bail};
use clap::Args;
use scanna::{Cleanup, Film, Reduction};

#[derive(Args, Default)]
pub(super) struct Color {
    /// Correct the scanner response with a JSON matrix or a set of RGB patch pairs.
    #[arg(
        env = "SCANNA_SCANNER_PROFILE",
        hide_env_values = true,
        long,
        alias = "color-profile"
    )]
    scanner_profile: Option<std::path::PathBuf>,
    /// Ignore the color correction in the saved profile for this run.
    #[arg(
        env = "SCANNA_NO_SCANNER_PROFILE",
        hide_env_values = true,
        long,
        conflicts_with = "scanner_profile"
    )]
    no_scanner_profile: bool,
    /// Stretch input levels per color channel.
    #[arg(env = "SCANNA_AUTO_LEVELS", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    auto_levels: Option<bool>,
    /// Black point on the 0 to 255 profile scale at either channel depth.
    #[arg(env = "SCANNA_LEVELS_BLACK", hide_env_values = true, long)]
    levels_black: Option<u8>,
    /// White point on the 0 to 255 profile scale at either channel depth.
    #[arg(env = "SCANNA_LEVELS_WHITE", hide_env_values = true, long)]
    levels_white: Option<u8>,
    /// Gamma from 0.01 to 10.
    #[arg(env = "SCANNA_LEVELS_GAMMA", hide_env_values = true, long)]
    levels_gamma: Option<f32>,
    #[arg(
        env = "SCANNA_SATURATION",
        hide_env_values = true,
        long,
        allow_hyphen_values = true
    )]
    saturation: Option<i16>,
    #[arg(
        env = "SCANNA_HUE",
        hide_env_values = true,
        long,
        allow_hyphen_values = true
    )]
    hue: Option<i16>,
    /// Comma-separated input:output control points in ascending order.
    #[arg(env = "SCANNA_CURVES", hide_env_values = true, long,value_parser=points)]
    curves: Option<VecPoints>,
    /// Red, green and blue shifts. Each step spans 257 values on 16-bit input.
    #[arg(
        env = "SCANNA_CHANNELS",
        hide_env_values = true,
        long,
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    channels: Vec<i16>,
    #[arg(env = "SCANNA_FILM", hide_env_values = true, long,value_parser=film)]
    film: Option<Film>,
    #[arg(env = "SCANNA_GRAIN_REDUCTION", hide_env_values = true, long,value_parser=strength)]
    grain_reduction: Option<Reduction>,
    #[arg(env = "SCANNA_DUST", hide_env_values = true, long,value_parser=strength)]
    dust: Option<Reduction>,
    #[arg(env = "SCANNA_DESCREEN_DPI", hide_env_values = true, long)]
    descreen_dpi: Option<u16>,
    /// Clockwise adjustment from -45 to 45 degrees.
    #[arg(
        env = "SCANNA_ANGLE",
        hide_env_values = true,
        long,
        allow_hyphen_values = true
    )]
    angle: Option<f32>,
}

#[derive(Clone)]
struct VecPoints(Vec<[u8; 2]>);

fn points(input: &str) -> Result<VecPoints, &'static str> {
    input
        .split(',')
        .map(|pair| {
            let (x, y) = pair.split_once(':').ok_or("Expected input:output")?;
            Ok([
                x.parse().map_err(|_| "Invalid input point")?,
                y.parse().map_err(|_| "Invalid output point")?,
            ])
        })
        .collect::<Result<Vec<_>, _>>()
        .map(VecPoints)
}

fn strength(value: &str) -> Result<Reduction, &'static str> {
    match value {
        "off" => Ok(Reduction::Off),
        "light" => Ok(Reduction::Light),
        "medium" => Ok(Reduction::Medium),
        "heavy" => Ok(Reduction::Heavy),
        _ => Err("Use off, light, medium or heavy"),
    }
}

fn film(value: &str) -> Result<Film, &'static str> {
    match value {
        "off" => Ok(Film::Off),
        "negative" => Ok(Film::ColorNegative),
        "mono" => Ok(Film::MonoNegative),
        "slide" => Ok(Film::Slide),
        _ => Err("Use off, negative, mono or slide"),
    }
}

impl Color {
    pub(super) fn configure(&self, cleanup: &mut Cleanup) -> Result<()> {
        if self.no_scanner_profile {
            cleanup.color_profile = None;
        } else if let Some(path) = &self.scanner_profile {
            cleanup.color_profile = Some(scanna::ColorProfile::load(path)?);
        }
        let levels = &mut cleanup.levels;
        if let Some(automatic) = self.auto_levels {
            levels.automatic = automatic;
        }
        if let Some(value) = self.levels_black {
            levels.black = value;
        }
        if let Some(value) = self.levels_white {
            levels.white = value;
        }
        if let Some(gamma) = self.levels_gamma {
            if !(0.01..=10.).contains(&gamma) {
                bail!("Gamma must be within 0.01 and 10");
            }
            levels.gamma = (gamma * 100.).round() as u16;
        }
        if let Some(hue) = self.hue {
            levels.hue = hue;
        }
        if let Some(value) = self.saturation {
            levels.saturation = value;
        }
        if let Some(points) = &self.curves {
            levels.curve.clone_from(&points.0);
        }
        if !self.channels.is_empty() {
            levels.channels = self
                .channels
                .as_slice()
                .try_into()
                .map_err(|_| anyhow::anyhow!("Expected three RGB channel adjustments"))?;
        }
        if let Some(value) = self.film {
            cleanup.film = value;
        }
        if let Some(value) = self.grain_reduction {
            cleanup.grain = value;
        }
        if let Some(value) = self.dust {
            cleanup.dust = value;
        }
        if let Some(value) = self.descreen_dpi {
            cleanup.descreen_dpi = Some(value);
        }
        if let Some(value) = self.angle {
            if !(-45.0..=45.0).contains(&value) {
                bail!("Angle must be within -45 and 45 degrees");
            }
            cleanup.angle_tenths = (value * 10.).round() as i16;
        }
        if !cleanup.valid() {
            bail!("Check the input levels, curve order, screen frequency and color ranges");
        }
        Ok(())
    }
}

//! One invocation exchanges one JSON document with a local host application.

use super::{capture::Capture, profile_path};
use anyhow::{Context, Result, ensure};
use scanna::{ExportFormat, ProfileStore, scanner};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub(crate) struct Request {
    /// Capture one document at this new path. Omit to inspect status only.
    #[arg(
        env = "SCANNA_PLUGIN_OUT",
        hide_env_values = true,
        long,
        short = 'o',
        alias = "output"
    )]
    out: Option<PathBuf>,
    /// Select a scanner ID, AirScan URL or the sample scanner.
    #[arg(
        env = "SCANNA_PLUGIN_DEVICE",
        hide_env_values = true,
        long,
        requires = "out"
    )]
    device: Option<String>,
    /// Select the scanner input by ID.
    #[arg(
        env = "SCANNA_PLUGIN_SOURCE",
        hide_env_values = true,
        long,
        requires = "out"
    )]
    source: Option<String>,
    /// Set a physical scan area as for the scan command.
    #[arg(
        env = "SCANNA_PLUGIN_SCAN_AREA",
        hide_env_values = true,
        long,
        requires = "out",
        value_name = "AREA"
    )]
    scan_area: Option<super::arguments::ScanBounds>,
    /// Override scan width with a pixel count, a length such as 80mm or max for the source edge.
    #[arg(
        env = "SCANNA_PLUGIN_SCAN_WIDTH",
        hide_env_values = true,
        long,
        requires = "out",
        value_name = "LENGTH"
    )]
    scan_width: Option<super::arguments::ScanLength>,
    /// Override scan height with a pixel count, a length such as 80mm or max for the source edge.
    #[arg(
        env = "SCANNA_PLUGIN_SCAN_HEIGHT",
        hide_env_values = true,
        long,
        requires = "out",
        value_name = "LENGTH"
    )]
    scan_height: Option<super::arguments::ScanLength>,
    /// Request the scanner resolution used for pixel coordinates.
    #[arg(env = "SCANNA_PLUGIN_DPI", hide_env_values = true, long, requires = "out", value_parser = clap::value_parser!(i32).range(1..))]
    dpi: Option<i32>,
    /// Limit feeder faces per job. Use zero to clear a profile limit.
    #[arg(env = "SCANNA_PLUGIN_PAGES", hide_env_values = true, long, requires = "out", value_parser = clap::value_parser!(u32).range(0..=2147483647))]
    pages: Option<u32>,
    /// Correct upside-down backs on a duplex feeder before cropping.
    #[arg(
        long,
        env = "SCANNA_PLUGIN_ROTATE_BACKS",
        hide_env_values = true,
        requires = "out"
    )]
    rotate_backs: bool,
    /// Override profile cleanup for all blank pages, including fronts.
    #[arg(env = "SCANNA_PLUGIN_SKIP_BLANK", hide_env_values = true, long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    skip_blank: Option<bool>,
    /// Omit only blank backs of a complete duplex transfer.
    #[arg(
        long,
        env = "SCANNA_PLUGIN_SKIP_BLANK_BACKS",
        hide_env_values = true,
        requires = "out"
    )]
    skip_blank_backs: bool,
    /// Select a profile by name instead of the active one.
    #[arg(
        env = "SCANNA_PLUGIN_PROFILE",
        hide_env_values = true,
        long,
        requires = "out"
    )]
    profile: Option<String>,
    /// Skip native device enumeration in the status report.
    #[arg(env = "SCANNA_PLUGIN_NO_PROBE", hide_env_values = true, long)]
    no_probe: bool,
    /// Suppress JSON output and use the exit code alone.
    #[arg(env = "SCANNA_PLUGIN_QUIET", hide_env_values = true, long)]
    quiet: bool,
}

impl Request {
    pub(super) fn run(&self, config: Option<&Path>, setup: Result<()>) -> Result<()> {
        let mut report = json!({
            "protocol": 1,
            "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "desktop": cfg!(feature = "desktop"),
            "backends": {
                "file": true,
                "airscan": true,
                "sample": true,
                "wia": cfg!(windows),
                "sane": cfg!(any(windows, target_os = "linux", target_os = "macos")),
                "image_capture": cfg!(target_os = "macos"),
            },
            "formats": ExportFormat::ALL,
            "devices": null,
        });
        let result = setup.and_then(|()| self.execute(config, &mut report));
        report["ok"] = json!(result.is_ok());
        if let Err(error) = &result {
            report["error"] = json!(format!("{error:#}"));
        }
        if !self.quiet {
            println!("{report}");
        }
        result
    }

    fn execute(&self, config: Option<&Path>, report: &mut Value) -> Result<()> {
        let path = profile_path(config)?;
        report["config"] = json!(path);
        let store = ProfileStore::load(&path)?;
        report["active"] = json!(store.active);
        if !self.no_probe {
            match scanner::discover() {
                Ok(list) => report["devices"] = json!(list),
                Err(error) => report["discovery_error"] = json!(error.to_string()),
            }
        }
        let Some(out) = &self.out else {
            return Ok(());
        };
        ensure!(!out.try_exists()?, "Output already exists");
        let mut format = ExportFormat::from_path(out)?;
        let name = self.profile.as_ref().or_else(|| {
            if self.device.is_some() {
                None
            } else {
                store.active.as_ref()
            }
        });
        let mut profile = match name {
            Some(name) => store
                .profiles
                .get(name)
                .context("Unknown scan profile")?
                .clone(),
            None => scanna::ScanProfile::default(),
        };
        if format == ExportFormat::Pdf && profile.format == ExportFormat::SearchablePdf {
            format = profile.format;
        }
        profile.format = format;
        if let Some(skip) = self.skip_blank {
            profile.cleanup.skip_blank = skip;
        }
        // An unconfigured host must never start the first physical device by accident.
        let device = self
            .device
            .clone()
            .or_else(|| profile.request.is_none().then(|| "sample".to_owned()));
        let job = Capture {
            copies: None,
            area: self.scan_area,
            lengths: [self.scan_width, self.scan_height],
            page_limit: self.pages,
            back: super::back_side(self.rotate_backs),
            skip_blank_backs: self.skip_blank_backs,
            progress: None,
            group_controls: false,
            device,
            source: self.source.clone(),
            dpi: self.dpi,
            color: None,
            series: 1,
            batches: None,
        };
        let (pages, completion) = job.run(&mut profile, None, |_, _| Ok(()))?;
        let request = profile.request.context("Missing acquisition settings")?;
        report["device"] = json!(request.scanner_id);
        report["source"] = json!(request.source_id);
        report["pages"] = json!(pages.len());
        // Publication belongs to the host. A scan must not launch its profile's export hook.
        profile.export.after_save = None;
        if !pages.is_empty() {
            format.write_with(&pages, out, &profile.export, false, None)?;
            report["output"] = json!(out);
            report["bytes"] = json!(out.metadata()?.len());
        }
        if let super::capture::Completion::Failed(error) = completion {
            return Err(error);
        }
        ensure!(!pages.is_empty(), "No pages to export");
        Ok(())
    }
}

#![cfg_attr(
    all(windows, feature = "desktop", not(debug_assertions)),
    windows_subsystem = "windows"
)]
#![forbid(unsafe_code)]

mod cli;
#[cfg(feature = "desktop")]
mod desktop;

use clap::Parser;
use cli::Arguments;
#[cfg(feature = "desktop")]
use scanna::{document, printer, scanner};

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Scanna: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    let arguments = Arguments::parse();
    if arguments.command.is_some() || arguments.export.is_some() {
        return cli::run(arguments);
    }
    #[cfg(not(feature = "desktop"))]
    anyhow::bail!("This build has no desktop. Use --help for scanning and export commands.");
    #[cfg(feature = "desktop")]
    {
        use eframe::egui;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size(desktop::WINDOW_SIZE)
                .with_min_inner_size(desktop::MIN_WINDOW_SIZE)
                .with_decorations(false)
                .with_drag_and_drop(true),
            ..Default::default()
        };
        eframe::run_native(
            "Scanna",
            options,
            Box::new(move |creation| {
                Ok(Box::new(desktop::Workspace::new(
                    creation,
                    arguments.images,
                )))
            }),
        )
        .map_err(|error| anyhow::anyhow!("{error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn opening_images_still_defaults_to_the_desktop() {
        let options = Arguments::try_parse_from(["scanna", "a.png", "b.jpg"]).unwrap();
        assert!(options.export.is_none());
        assert_eq!(
            options.images,
            vec![PathBuf::from("a.png"), PathBuf::from("b.jpg")]
        );
    }

    #[test]
    fn headless_export_requires_at_least_one_input() {
        assert!(Arguments::try_parse_from(["scanna", "--export", "empty.pdf"]).is_err());
    }
}

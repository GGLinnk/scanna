#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;
mod desktop;
use scanna::{document, printer, scanner};

use std::path::PathBuf;

use clap::Parser;
use eframe::egui;

#[derive(Parser)]
#[command(version, about)]
struct Arguments {
    /// Export the images without opening a window. The output extension selects the format.
    #[arg(long, value_name = "FILE", requires = "images")]
    export: Option<PathBuf>,

    /// Images to add to the new document, in page order.
    #[arg(value_name = "IMAGE")]
    images: Vec<PathBuf>,
}

fn main() -> eframe::Result {
    let arguments = Arguments::parse();
    if let Some(destination) = arguments.export {
        if let Err(message) = cli::export_images(arguments.images, &destination) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(desktop::WINDOW_SIZE)
            .with_min_inner_size(desktop::MIN_WINDOW_SIZE)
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
}

#[cfg(test)]
mod tests {
    use super::*;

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

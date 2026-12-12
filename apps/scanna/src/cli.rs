use crate::document::{ExportFormat, ImportBatch};
use std::path::Path;

/// Export all inputs in order, or leave the destination untouched when an input fails.
pub fn export_images(images: Vec<std::path::PathBuf>, destination: &Path) -> Result<(), String> {
    let extension = destination
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = match extension.as_str() {
        "pdf" => ExportFormat::Pdf,
        "png" => ExportFormat::Png,
        "jpg" | "jpeg" => ExportFormat::Jpeg,
        "tif" | "tiff" => ExportFormat::Tiff,
        _ => {
            return Err(format!(
                "Unsupported output extension for {}",
                destination.display()
            ));
        }
    };
    let batch = ImportBatch::from_paths(images);
    if !batch.failures.is_empty() {
        let failures: Vec<String> = batch
            .failures
            .iter()
            .map(|(path, error)| format!("{}: {error}", path.display()))
            .collect();
        return Err(failures.join("\n"));
    }
    format
        .write(&batch.pages, destination)
        .map_err(|error| format!("{}: {error}", destination.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, RgbImage};

    #[test]
    fn headless_export_writes_the_requested_image() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("source.png");
        RgbImage::from_pixel(5, 3, image::Rgb([17, 35, 91]))
            .save(&input)
            .unwrap();
        let output = directory.path().join("result.PNG");
        export_images(vec![input], &output).unwrap();
        let saved = image::open(output).unwrap().to_rgb8();
        assert_eq!(saved.dimensions(), (5, 3));
        assert_eq!(saved.get_pixel(4, 2).0, [17, 35, 91]);
    }

    #[test]
    fn one_missing_input_leaves_existing_destination_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let image = directory.path().join("page.png");
        DynamicImage::ImageRgb8(RgbImage::new(4, 3))
            .save(&image)
            .unwrap();
        let output = directory.path().join("result.pdf");
        std::fs::write(&output, b"existing file").unwrap();
        assert!(export_images(vec![image, directory.path().join("missing.png")], &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"existing file");
    }
}

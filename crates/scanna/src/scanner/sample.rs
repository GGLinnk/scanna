//! Opt-in test source for acquisition without a driver, network or personal documents.
use super::{
    Acquisition, Control, ScanPreview, ScanRequest, Scanner, ScannerError, Source, Values,
};
use crate::{DocumentError, Page};
use image::{DynamicImage, Rgb, imageops::FilterType};
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const ID: &str = "scanna:sample";
const SAMPLE: &[u8] = include_bytes!("../../assets/sample.png");
const BASE_DPI: u32 = 150;
const RESOLUTIONS: [i32; 3] = [96, BASE_DPI as i32, 300];
const INK: u8 = 160;

impl Scanner {
    /// Returns a local sample source that never appears in hardware discovery.
    pub fn sample() -> Self {
        Self {
            id: ID.into(),
            label: "Sample scanner".into(),
        }
    }
}

pub(super) fn sources() -> Vec<Source> {
    [
        ("platen", "Flatbed", false),
        ("adf", "Feeder · two sheets", true),
        ("duplex", "Duplex · two sheets", true),
    ]
    .into_iter()
    .map(|(id, label, feeder)| Source {
        id: id.into(),
        label: label.into(),
        feeder,
        duplex: id == "duplex",
        resolution: Some(Control {
            current: BASE_DPI as i32,
            values: Values::List(RESOLUTIONS.to_vec()),
        }),
        color: Some(Control {
            current: 3,
            values: Values::List(vec![3, 2, 0]),
        }),
        brightness: None,
        contrast: None,
    })
    .collect()
}

fn raster(index: usize, dpi: u32, color: i32) -> Result<DynamicImage, DocumentError> {
    let source = image::load_from_memory(SAMPLE)
        .map_err(DocumentError::Decode)?
        .into_rgb8();
    let mut image = source;
    // Each face has a visible index even after grayscale or threshold conversion.
    for stripe in 0..=index as u32 {
        let start = 120 + stripe * 96;
        for x in start..start + 76 {
            for y in 656..676 {
                image.put_pixel(x, y, Rgb([22, 102, 168]));
            }
        }
    }
    let mut image = DynamicImage::ImageRgb8(image);
    if dpi != BASE_DPI {
        image = image.resize_exact(
            image.width() * dpi / BASE_DPI,
            image.height() * dpi / BASE_DPI,
            FilterType::Triangle,
        );
    }
    Ok(match color {
        2 => image.grayscale(),
        0 => {
            let mut gray = image.into_luma8();
            for value in gray.as_mut() {
                *value = if *value < INK { 0 } else { 255 };
            }
            DynamicImage::ImageLuma8(gray)
        }
        _ => image,
    })
}

pub(super) fn acquire(
    request: &ScanRequest,
    cancel: &AtomicBool,
    preview: &ScanPreview,
) -> Result<Acquisition, ScannerError> {
    let count = match request.source_id.as_str() {
        "platen" => 1,
        "adf" if !request.preview => 2,
        "duplex" if !request.preview => 4,
        _ => return Err(ScannerError::SourceMissing),
    };
    request.verify_feed(count > 1, request.source_id == "duplex")?;
    let dpi = request.resolution.unwrap_or(BASE_DPI as i32);
    let color = request.color.unwrap_or(3);
    if !RESOLUTIONS.contains(&dpi) || !matches!(color, 0 | 2 | 3) {
        return Err(ScannerError::SourceMissing);
    }
    let mut result = Acquisition::default();
    for index in 0..count {
        if request.at_limit(result.batch.pages.len()) || cancel.load(Ordering::Relaxed) {
            break;
        }
        let page = capture(request, index, dpi as u32, color);
        if result.accept_local(page, preview).is_break() {
            break;
        }
    }
    result.finish_local(cancel.load(Ordering::Relaxed))
}

fn capture(
    request: &ScanRequest,
    index: usize,
    dpi: u32,
    color: i32,
) -> Result<Page, ScannerError> {
    let mut image = raster(index, dpi, color)?;
    if let Some(area) = request.area {
        let [x, y, width, height] =
            area.within([image.width(), image.height()], [dpi as f32; 2])?;
        image = image.crop_imm(x, y, width, height);
    }
    let name = match request.source_id.as_str() {
        "duplex" => format!(
            "Sheet {} · {}",
            index / 2 + 1,
            if index.is_multiple_of(2) {
                "Front"
            } else {
                "Back"
            }
        ),
        "adf" => format!("Sheet {}", index + 1),
        _ => "Sample page".into(),
    };
    let mut page = Page::from_image(image, name)?;
    page.set_dpi(Some([dpi as f32; 2]));
    Ok(page)
}

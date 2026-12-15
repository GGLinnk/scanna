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
const MIXED: &str = "duplex-mixed";
const MIXED_FACES: usize = 8;
const BLANK_SIDES: [usize; 4] = [1, 2, 4, 5];
const SIMPLEX_FACES: usize = 2;
const DUPLEX_FACES: usize = 4;
const RGB: i32 = 3;
const GRAY: i32 = 2;
const MONO: i32 = 0;
const STRIPE_START: u32 = 120;
const STRIPE_STEP: u32 = 96;
const STRIPE_WIDTH: u32 = 76;
const STRIPE_ROWS: std::ops::Range<u32> = 656..676;
const STRIPE_COLOR: Rgb<u8> = Rgb([22, 102, 168]);

fn is_duplex(id: &str) -> bool {
    matches!(id, "duplex" | MIXED)
}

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
        (MIXED, "Duplex · mixed stack", true),
    ]
    .into_iter()
    .map(|(id, label, feeder)| Source {
        id: id.into(),
        label: label.into(),
        feeder,
        duplex: is_duplex(id),
        resolution: Some(Control {
            current: BASE_DPI as i32,
            values: Values::List(RESOLUTIONS.to_vec()),
        }),
        color: Some(Control {
            current: RGB,
            values: Values::List(vec![RGB, GRAY, MONO]),
        }),
        brightness: None,
        contrast: None,
    })
    .collect()
}

fn scaled([width, height]: [u32; 2], dpi: u32) -> [u32; 2] {
    [width * dpi / BASE_DPI, height * dpi / BASE_DPI]
}

pub(super) fn dimensions(dpi: i32) -> Result<[u32; 2], ScannerError> {
    use std::{io::Cursor, sync::OnceLock};
    static SIZE: OnceLock<[u32; 2]> = OnceLock::new();
    if !RESOLUTIONS.contains(&dpi) {
        return Err(ScannerError::SourceMissing);
    }
    let size = if let Some(size) = SIZE.get() {
        *size
    } else {
        let (width, height) =
            image::ImageReader::with_format(Cursor::new(SAMPLE), image::ImageFormat::Png)
                .into_dimensions()
                .map_err(DocumentError::Decode)?;
        *SIZE.get_or_init(|| [width, height])
    };
    Ok(scaled(size, dpi as u32))
}

fn raster(index: Option<usize>, dpi: u32, color: i32) -> Result<DynamicImage, DocumentError> {
    let mut image = image::load_from_memory(SAMPLE)
        .map_err(DocumentError::Decode)?
        .into_rgb8();
    if let Some(index) = index {
        // Each printed face keeps its index after grayscale or threshold conversion.
        for stripe in 0..=index as u32 {
            let start = STRIPE_START + stripe * STRIPE_STEP;
            for x in start..start + STRIPE_WIDTH {
                for y in STRIPE_ROWS {
                    image.put_pixel(x, y, STRIPE_COLOR);
                }
            }
        }
    } else {
        image.as_mut().fill(u8::MAX);
    }
    let mut image = DynamicImage::ImageRgb8(image);
    if dpi != BASE_DPI {
        let [width, height] = scaled([image.width(), image.height()], dpi);
        image = image.resize_exact(width, height, FilterType::Triangle);
    }
    Ok(match color {
        GRAY => image.grayscale(),
        MONO => {
            let mut gray = image.into_luma8();
            for value in gray.as_mut() {
                *value = if *value < INK { 0 } else { u8::MAX };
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
        "adf" if !request.preview => SIMPLEX_FACES,
        "duplex" if !request.preview => DUPLEX_FACES,
        MIXED if !request.preview => MIXED_FACES,
        _ => return Err(ScannerError::SourceMissing),
    };
    request.verify_feed(count > 1, is_duplex(&request.source_id))?;
    let dpi = request.resolution.unwrap_or(BASE_DPI as i32);
    let color = request.color.unwrap_or(RGB);
    if !RESOLUTIONS.contains(&dpi) || !matches!(color, MONO | GRAY | RGB) {
        return Err(ScannerError::SourceMissing);
    }
    let mut result = Acquisition::default();
    for index in 0..count {
        if request.at_limit(preview.received(&result.batch)) || cancel.load(Ordering::Relaxed) {
            break;
        }
        let page = capture(request, index, dpi as u32, color, preview);
        if result.accept_local(page, preview).is_break() {
            break;
        }
    }
    result.finish_local(cancel.load(Ordering::Relaxed), preview)
}

fn capture(
    request: &ScanRequest,
    index: usize,
    dpi: u32,
    color: i32,
    preview: &ScanPreview,
) -> Result<Page, ScannerError> {
    let layout = if color == RGB {
        image::ColorType::Rgb8
    } else {
        image::ColorType::L8
    };
    // A local area selection happens after opening the whole source image.
    let size = dimensions(dpi as i32)?;
    let bytes = crate::document::decode::raster_bytes(size, layout);
    preview.page_limits().check_input(bytes)?;
    preview.check_raster(size, bytes)?;
    let blank = request.source_id == MIXED && BLANK_SIDES.contains(&index);
    let mut image = raster((!blank).then_some(index), dpi, color)?;
    if let Some(area) = request.area {
        let [x, y, width, height] =
            area.pixels_within([image.width(), image.height()], [dpi as f32; 2])?;
        image = image.crop_imm(x, y, width, height);
    }
    let name = match request.source_id.as_str() {
        id if is_duplex(id) => format!(
            "Sheet {} · {}",
            index / crate::document::DUPLEX_SIDES + 1,
            if index.is_multiple_of(crate::document::DUPLEX_SIDES) {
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

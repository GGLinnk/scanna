use image::{DynamicImage, GrayImage, Luma};
use serde::{Deserialize, Serialize};

const BLOCK_RADIUS: u32 = 15;
const BACKGROUND_TOLERANCE: u32 = 9;

/// Output color treatment for a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    /// Preserve color channels.
    #[default]
    Color,
    /// Convert to luminance.
    Gray,
    /// Threshold against the local background on unevenly lit paper.
    Document,
    /// Invert a film negative.
    Negative,
    /// Convert luminance to a warm brown scale.
    Sepia,
    /// Convert luminance to a blue scale.
    Blue,
}

impl Tone {
    pub(super) fn apply(self, mut image: DynamicImage) -> DynamicImage {
        match self {
            Self::Color => image,
            Self::Gray => image.grayscale(),
            Self::Negative => {
                image.invert();
                image
            }
            Self::Sepia | Self::Blue => {
                let tint = if self == Self::Sepia {
                    [255., 224., 174.]
                } else {
                    [170., 215., 255.]
                };
                let mut rgb = image.into_rgb8();
                for pixel in rgb.pixels_mut() {
                    let [r, g, b] = pixel.0.map(f32::from);
                    let intensity = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.;
                    pixel.0 = tint.map(|channel| (channel * intensity).round() as u8);
                }
                DynamicImage::ImageRgb8(rgb)
            }
            Self::Document => DynamicImage::ImageLuma8(document(&image.to_luma8())),
        }
    }
}

// Sliding vertical sums keep memory proportional to row width at high DPI.
fn document(gray: &GrayImage) -> GrayImage {
    let (width, height) = gray.dimensions();
    let mut output = GrayImage::new(width, height);
    let mut columns = vec![0_u32; width as usize];
    let row = |y: u32| &gray.as_raw()[y as usize * width as usize..][..width as usize];
    for y in 0..height {
        let first = y.saturating_sub(BLOCK_RADIUS);
        let last = (y + BLOCK_RADIUS).min(height - 1);
        if y > BLOCK_RADIUS {
            for (sum, pixel) in columns.iter_mut().zip(row(first - 1)) {
                *sum -= u32::from(*pixel);
            }
        }
        let start = if y == 0 { 0 } else { y + BLOCK_RADIUS };
        for r in start..=last {
            for (sum, pixel) in columns.iter_mut().zip(row(r)) {
                *sum += u32::from(*pixel);
            }
        }
        let mut sum = 0;
        for x in 0..width {
            let left = x.saturating_sub(BLOCK_RADIUS);
            let right = (x + BLOCK_RADIUS).min(width - 1);
            if x > BLOCK_RADIUS {
                sum -= columns[(left - 1) as usize];
            }
            if x == 0 {
                sum = columns[..=right as usize].iter().sum();
            } else if x + BLOCK_RADIUS < width {
                sum += columns[right as usize];
            }
            let area = (last - first + 1) * (right - left + 1);
            let value = u32::from(gray.get_pixel(x, y)[0]);
            let ink = value + BACKGROUND_TOLERANCE < sum / area || value < BACKGROUND_TOLERANCE;
            output.put_pixel(x, y, Luma([if ink { 0 } else { u8::MAX }]));
        }
    }
    output
}

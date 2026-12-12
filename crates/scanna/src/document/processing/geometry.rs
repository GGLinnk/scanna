use image::{DynamicImage, Luma, Rgb};
use imageproc::geometric_transformations::{Border, Interpolation, rotate_about_center_no_crop};

const INK_LIMIT: u8 = 210;
const SAMPLE_EDGE: u32 = 720;
const ANGLE_STEPS: i32 = 28;
const STEP_DEGREES: f32 = 0.25;
const MIN_GAIN: f64 = 1.08;
const MIN_INK_PIXELS: usize = 32;
const CONTENT_MARGIN: u32 = 4;

pub(super) fn trim(image: DynamicImage) -> DynamicImage {
    let (mut left, mut top) = (image.width(), image.height());
    let (mut right, mut bottom) = (0, 0);
    for (x, y, pixel) in image.to_luma8().enumerate_pixels() {
        if pixel[0] < INK_LIMIT {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    if left >= right {
        return image;
    }
    left = left.saturating_sub(CONTENT_MARGIN);
    top = top.saturating_sub(CONTENT_MARGIN);
    right = (right + CONTENT_MARGIN).min(image.width());
    bottom = (bottom + CONTENT_MARGIN).min(image.height());
    image.crop_imm(left, top, right - left, bottom - top)
}

// Aligned text rows maximize the sum of squared ink counts in horizontal strips.
pub(super) fn deskew(image: DynamicImage) -> DynamicImage {
    let sample = image.thumbnail(SAMPLE_EDGE, SAMPLE_EDGE).into_luma8();
    let points: Vec<_> = sample
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] < INK_LIMIT)
        .map(|(x, y, _)| (x as f32, y as f32))
        .collect();
    if points.len() < MIN_INK_PIXELS {
        return image;
    }
    let score = |step: i32| {
        let slope = (step as f32 * STEP_DEGREES).to_radians().tan();
        let mut rows = vec![0_u32; (SAMPLE_EDGE * 3) as usize];
        for &(x, y) in &points {
            let row = (y + slope * x).round() + SAMPLE_EDGE as f32;
            rows[row as usize] += 1;
        }
        rows.into_iter().map(|n| f64::from(n).powi(2)).sum::<f64>()
    };
    let mut best = (0, score(0) * MIN_GAIN);
    for step in -ANGLE_STEPS..=ANGLE_STEPS {
        let candidate = score(step);
        if candidate > best.1 {
            best = (step, candidate);
        }
    }
    if best.0 == 0 {
        return image;
    }
    rotate(image, best.0 as f32 * STEP_DEGREES)
}

pub(super) fn rotate(image: DynamicImage, degrees: f32) -> DynamicImage {
    let angle = degrees.to_radians();
    let method = Interpolation::Bilinear;
    match image {
        DynamicImage::ImageLuma16(gray) => DynamicImage::ImageLuma16(rotate_about_center_no_crop(
            &gray,
            angle,
            method,
            Border::Constant(Luma([u16::MAX])),
        )),
        DynamicImage::ImageRgb16(rgb) => DynamicImage::ImageRgb16(rotate_about_center_no_crop(
            &rgb,
            angle,
            method,
            Border::Constant(Rgb([u16::MAX; 3])),
        )),
        other => DynamicImage::ImageRgb8(rotate_about_center_no_crop(
            &other.into_rgb8(),
            angle,
            method,
            Border::Constant(Rgb([u8::MAX; 3])),
        )),
    }
}

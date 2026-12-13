pub(crate) const MILLIMETERS_PER_INCH: f64 = 25.4;
const PDF_POINTS_PER_INCH: f64 = 72.0;
const DEFAULT_IMAGE_DPI: f32 = 300.0;

// Standard sheet dimensions in millimeters, in portrait orientation.
const A3_MM: [f32; 2] = [297.0, 420.0];
const A4_MM: [f32; 2] = [210.0, 297.0];
const A5_MM: [f32; 2] = [148.0, 210.0];
const A6_MM: [f32; 2] = [105.0, 148.0];
const LETTER_MM: [f32; 2] = [215.9, 279.4];
const LEGAL_MM: [f32; 2] = [215.9, 355.6];

/// The physical format of a page and the starting frame for its crop.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PaperFormat {
    /// Preserve the pixel aspect ratio and use source resolution when known.
    #[default]
    Original,
    /// ISO A3, 297 by 420 mm.
    A3,
    /// ISO A4, 210 by 297 mm.
    A4,
    /// ISO A5, 148 by 210 mm.
    A5,
    /// ISO A6, 105 by 148 mm.
    A6,
    /// US Letter, 8.5 by 11 inches.
    Letter,
    /// US Legal, 8.5 by 14 inches.
    Legal,
    /// User-defined physical size in millimeters.
    Custom {
        /// Positive horizontal dimension.
        width_mm: f32,
        /// Positive vertical dimension.
        height_mm: f32,
    },
}

impl PaperFormat {
    /// Largest sheet side in the default PDF coordinate space.
    pub(super) const MAX_PDF_POINTS: f32 = 14_400.0;
    /// Largest sheet side in millimeters for an ordinary PDF page.
    pub const MAX_CUSTOM_MM: f32 =
        (Self::MAX_PDF_POINTS as f64 * MILLIMETERS_PER_INCH / PDF_POINTS_PER_INCH) as f32;

    /// Centers a physical paper frame in an oriented raster.
    pub fn centered_crop(self, dimensions: [u32; 2], dpi: Option<[f32; 2]>) -> [f32; 4] {
        if dimensions.contains(&0) {
            return [0., 0., 1., 1.];
        }
        let fractions = self.frame_fraction(dimensions, dpi);
        let [width, height] = std::array::from_fn(|axis| {
            let pixel = (1.0 / dimensions[axis] as f32).max(f32::EPSILON);
            fractions[axis].clamp(pixel, 1.0)
        });
        let left = (1.0 - width) * 0.5;
        let top = (1.0 - height) * 0.5;
        [left, top, left + width, top + height]
    }

    /// Choices that do not require entering custom sheet dimensions.
    pub const PRESETS: [Self; 7] = [
        Self::Original,
        Self::A3,
        Self::A4,
        Self::A5,
        Self::A6,
        Self::Letter,
        Self::Legal,
    ];

    /// Returns the name displayed in the paper format selector.
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::A3 => "A3",
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::A6 => "A6",
            Self::Letter => "US Letter",
            Self::Legal => "US Legal",
            Self::Custom { .. } => "Custom",
        }
    }

    /// Returns the sheet's width and height in millimeters, if a sheet was specified.
    pub fn millimeters(self) -> Option<[f32; 2]> {
        match self {
            Self::Original => None,
            Self::A3 => Some(A3_MM),
            Self::A4 => Some(A4_MM),
            Self::A5 => Some(A5_MM),
            Self::A6 => Some(A6_MM),
            Self::Letter => Some(LETTER_MM),
            Self::Legal => Some(LEGAL_MM),
            Self::Custom {
                width_mm,
                height_mm,
            } => Some([width_mm, height_mm]),
        }
    }

    /// Rotates an explicitly oriented custom sheet through a quarter turn.
    pub fn rotated(self) -> Self {
        match self {
            Self::Custom {
                width_mm,
                height_mm,
            } => Self::Custom {
                width_mm: height_mm,
                height_mm: width_mm,
            },
            format => format,
        }
    }

    fn oriented_millimeters(self, source: [f64; 2]) -> Option<[f64; 2]> {
        let mut size = self.millimeters()?.map(f64::from);
        if !matches!(self, Self::Custom { .. }) && source[0] > source[1] {
            size.swap(0, 1);
        }
        Some(size)
    }

    /// Returns the normalized size of a paper-sized crop in the source image.
    ///
    /// Without a measured resolution the frame uses the largest inscribed sheet aspect.
    pub fn frame_fraction(self, source_pixels: [u32; 2], dpi: Option<[f32; 2]>) -> [f32; 2] {
        if source_pixels.contains(&0) {
            return [1.0; 2];
        }
        let source_size =
            image_inches(source_pixels, dpi).map(|inches| inches * MILLIMETERS_PER_INCH);
        let Some([paper_width, paper_height]) = self.oriented_millimeters(source_size) else {
            return [1.0; 2];
        };
        if [paper_width, paper_height]
            .iter()
            .any(|side| !side.is_finite() || *side <= 0.0)
        {
            return [1.0; 2];
        }
        let [source_width, source_height] = source_size;
        let fit = (source_width / paper_width).min(source_height / paper_height);
        let scale = if dpi.is_some() { fit.min(1.0) } else { fit };
        [
            (paper_width * scale / source_width) as f32,
            (paper_height * scale / source_height) as f32,
        ]
    }

    /// Resolves the exported PDF sheet size, using 300 DPI for images without a measured resolution.
    pub(super) fn pdf_points(self, pixels: [u32; 2], dpi: Option<[f32; 2]>) -> [f32; 2] {
        let inches = image_inches(pixels, dpi);
        if let Some(size) = self.oriented_millimeters(inches) {
            return size.map(|mm| (mm * PDF_POINTS_PER_INCH / MILLIMETERS_PER_INCH) as f32);
        }
        inches.map(|side| (side * PDF_POINTS_PER_INCH) as f32)
    }
}

pub(super) fn image_inches(pixels: [u32; 2], dpi: Option<[f32; 2]>) -> [f64; 2] {
    let density = dpi.unwrap_or([DEFAULT_IMAGE_DPI; 2]);
    std::array::from_fn(|axis| f64::from(pixels[axis]) / f64::from(density[axis]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_frame_distinguishes_physical_sizes_with_the_same_aspect() {
        let bed = [2100, 2970];
        let resolution = Some([254.0; 2]);
        assert_eq!(PaperFormat::A4.frame_fraction(bed, resolution), [1.0, 1.0]);
        let [width, height] = PaperFormat::A5.frame_fraction(bed, resolution);
        assert!((width * bed[0] as f32 - 1480.0).abs() < 0.001);
        assert!((height * bed[1] as f32 - 2100.0).abs() < 0.001);
    }

    #[test]
    fn oversized_and_unmeasured_formats_fit_inside_the_image() {
        let landscape_bed = [300, 240];
        let expected = [1.0, (210.0 * 300.0 / 297.0) / 240.0];
        for dpi in [None, Some([1200.0; 2])] {
            let actual = PaperFormat::A4.frame_fraction(landscape_bed, dpi);
            assert!((actual[0] - expected[0]).abs() < 0.0001);
            assert!((actual[1] - expected[1]).abs() < 0.0001);
        }
    }

    #[test]
    fn custom_dimensions_keep_their_orientation_and_rotate_with_the_page() {
        let paper = PaperFormat::Custom {
            width_mm: 254.0,
            height_mm: 127.0,
        };
        assert_eq!(paper.pdf_points([200, 400], None), [720.0, 360.0]);
        assert_eq!(paper.frame_fraction([200, 400], None), [1.0, 0.25]);
        assert_eq!(paper.rotated().pdf_points([400, 200], None), [360.0, 720.0]);
    }

    #[test]
    fn original_uses_edited_pixels_and_the_source_resolution() {
        assert_eq!(
            PaperFormat::Original.frame_fraction([500, 300], None),
            [1.0; 2]
        );
        assert_eq!(
            PaperFormat::Original.pdf_points([600, 300], None),
            [144.0, 72.0]
        );
        assert_eq!(
            PaperFormat::Original.pdf_points([600, 300], Some([150.0; 2])),
            [288.0, 144.0]
        );
    }
}

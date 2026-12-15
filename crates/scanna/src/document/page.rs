mod areas;
pub use areas::AreaIndex;
mod correction;
use correction::Correction;
mod defaults;
mod error;
pub use error::TextEditError;
mod page_orientation;
pub use page_orientation::PageOrientation;
mod preview;
use preview::Preview;
mod review;
pub use review::{TextReview, TextRevision};
mod sheet_side;
pub use sheet_side::SheetSide;
mod text;
mod tiff_group;
mod tiff_side;
pub(super) use defaults::PAGE_NAME;

use std::{
    borrow::Cow,
    io::{BufWriter, Write},
    path::Path,
    sync::Arc,
};

use image::{DynamicImage, ImageFormat, RgbaImage};
use tempfile::NamedTempFile;

use super::{DocumentError, PaperFormat, crop::PixelRegion};

use defaults::{MAX_QUARTER_TURNS, PREVIEW_EDGE, THUMBNAIL_EDGE};

/// A shared source snapshot with independent crop, orientation and group metadata.
#[derive(Clone)]
pub struct Page {
    source: Arc<NamedTempFile>,
    blank_source: bool,
    side: Option<SheetSide>,
    history: Arc<text::History>,
    correction: Option<Correction>,
    name: String,
    group: Option<String>,
    share_group: bool,
    pub(crate) series: Option<Arc<()>>,
    dimensions: [u32; 2],
    pub(super) color: image::ColorType,
    preview: Arc<Preview>,
    quarter_turns: u8,
    pub(super) rotation_locked: bool,
    crop: PixelRegion,
    areas: Option<Arc<areas::Areas>>,
    paper_format: PaperFormat,
    dpi: Option<[f32; 2]>,
}

impl Page {
    /// Creates a page snapshot from a decoded image.
    pub fn from_image(image: DynamicImage, name: String) -> Result<Self, DocumentError> {
        Self::snapshot(image, name, None)
    }

    pub(super) fn snapshot(
        image: DynamicImage,
        name: String,
        jpeg: Option<&[u8]>,
    ) -> Result<Self, DocumentError> {
        if image.width() == 0 || image.height() == 0 {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        let source = NamedTempFile::with_suffix(if jpeg.is_some() { ".jpg" } else { ".png" })
            .map_err(DocumentError::TemporaryFile)?;
        let mut writer = BufWriter::new(source.as_file());
        if let Some(bytes) = jpeg {
            writer.write_all(bytes).map_err(DocumentError::Write)?;
        } else {
            image
                .write_to(&mut writer, ImageFormat::Png)
                .map_err(DocumentError::Encode)?;
        }
        writer.flush().map_err(DocumentError::Write)?;
        drop(writer);

        let dimensions = [image.width(), image.height()];
        Ok(Self {
            source: Arc::new(source),
            blank_source: super::Cleanup::blank_snapshot(&image),
            side: None,
            history: Arc::default(),
            correction: None,
            name,
            group: None,
            share_group: false,
            series: None,
            dimensions,
            color: image.color(),
            preview: Arc::new(Preview::new(image)),
            quarter_turns: 0,
            rotation_locked: false,
            crop: PixelRegion::entire(dimensions),
            areas: None,
            paper_format: PaperFormat::default(),
            dpi: None,
        })
    }

    /// Returns the captured sheet side, if the source recorded it.
    ///
    /// Duplex transfers and Scanna TIFFs retain this information through edits.
    /// An ordinary imported image has no recorded side.
    pub fn sheet_side(&self) -> Option<SheetSide> {
        self.side
    }

    // A scanner response can carry old document tags. The transfer owns the physical order
    // and only the active job may assign groups that affect subsequent filing.
    pub(crate) fn begin_capture(&mut self, number: usize) {
        self.name = format!("Scan {number:03}");
        self.side = None;
        self.set_group("");
    }

    pub(crate) fn set_sheet_side(&mut self, side: SheetSide) {
        self.side = Some(side);
        for view in self.area_views_mut() {
            view.side = Some(side);
        }
    }

    pub(crate) fn inherit_origin(&mut self, original: &Self) {
        self.series.clone_from(&original.series);
        self.set_group(original.group().unwrap_or_default());
        self.side = original.side;
        self.rotation_locked = original.rotation_locked;
        // A processed crop cannot establish that its whole source was blank.
        self.blank_source &= original.blank_source;
    }

    /// Returns the optional document group used for batch operations.
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Assigns a trimmed group name, clearing membership for a blank name.
    pub fn set_group(&mut self, name: &str) {
        let group = super::GroupName::new(name).map(super::GroupName::as_str);
        if self.group() == group {
            return;
        }
        self.group = group.map(str::to_owned);
        self.share_group = false;
        for view in self.area_views_mut() {
            view.group = group.map(str::to_owned);
            view.share_group = false;
        }
    }

    /// Splits the oriented full image into independent views in the supplied order.
    ///
    /// # Errors
    ///
    /// A region outside the unit square or without positive area rejects the whole split.
    pub fn regions(&self, bounds: &[[f32; 4]]) -> Result<Vec<Self>, DocumentError> {
        if bounds.is_empty() {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        bounds
            .iter()
            .enumerate()
            .map(|(index, &edges)| {
                let mut view = self.clone();
                view.areas = None;
                view.change_crop(self.to_source(self.region_pixels(edges)?));
                if bounds.len() > 1 {
                    view.name = format!("{} · {}", self.name, index + 1);
                }
                Ok(view)
            })
            .collect()
    }

    /// Moves numbered areas with a planned quarter-turn of this page.
    ///
    /// The bounds refer to the full oriented image, in the same order as [Self::regions].
    /// The returned edges follow the same source pixels even on odd-sized images.
    /// Apply [Self::rotate] to the page after the calculation succeeds.
    ///
    /// # Errors
    ///
    /// An empty list, a nonpositive area or an edge outside the unit square rejects the list.
    ///
    /// # Examples
    ///
    /// ```
    /// let mut page = scanna::Page::from_image(image::DynamicImage::new_luma8(9, 6), "Book".into())?;
    /// let halves = scanna::Page::BOOK_SPREAD;
    /// let rotated = page.rotated_regions(&halves, false)?;
    /// page.rotate(false);
    /// let views = page.regions(&rotated)?;
    /// assert_eq!(views[0].dimensions(), [6, 5]);
    /// assert_eq!(views[1].dimensions(), [6, 4]);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn rotated_regions(
        &self,
        bounds: &[[f32; 4]],
        clockwise: bool,
    ) -> Result<Vec<[f32; 4]>, DocumentError> {
        let turns = if clockwise { 1 } else { MAX_QUARTER_TURNS - 1 };
        let [width, height] = self.uncropped_dimensions();
        if bounds.is_empty() {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        bounds
            .iter()
            .map(|&edges| {
                let area = self.region_pixels(edges)?;
                Ok(area
                    .rotated([width, height], turns)
                    .normalized([height, width]))
            })
            .collect()
    }

    fn region_pixels(&self, edges: [f32; 4]) -> Result<PixelRegion, DocumentError> {
        if !edges.iter().all(|edge| (0.0..=1.0).contains(edge)) {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        PixelRegion::from_normalized(edges, self.uncropped_dimensions())
            .ok_or(DocumentError::InvalidPreviewRegion)
    }

    /// Checks for the same snapshot, edits and page metadata, ignoring TIFF sharing choices.
    pub fn same_view(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
            && self.quarter_turns == other.quarter_turns
            && self.crop == other.crop
            && self.same_correction(other)
            && self.paper_format == other.paper_format
            && self.dpi == other.dpi
            && self.group == other.group
            && self.side == other.side
            && self.same_areas(other)
    }

    /// Returns whether the source and any processed snapshot were both nearly white.
    ///
    /// The test uses [super::Cleanup::is_blank] before software crops and turns.
    /// A blank region of a printed source does not make the entire side blank.
    /// This reads a cached result without opening the image again.
    pub fn source_is_blank(&self) -> bool {
        self.blank_source
    }

    /// Returns the original file name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the identity of this page's temporary snapshot.
    pub fn snapshot_path(&self) -> &Path {
        self.source.path()
    }

    pub(super) fn original_jpeg(
        &self,
        quality: Option<u8>,
    ) -> Result<Option<Vec<u8>>, DocumentError> {
        if quality.is_some() {
            return Ok(None);
        }
        if self.quarter_turns == 0
            && self.crop == PixelRegion::entire(self.dimensions)
            && self
                .source
                .path()
                .extension()
                .is_some_and(|ext| ext == "jpg")
        {
            return std::fs::read(self.source.path())
                .map(Some)
                .map_err(DocumentError::Read);
        }
        Ok(None)
    }

    /// Reports whether the stored samples have separate color channels.
    ///
    /// An RGB scan of a gray document still has color channels.
    /// The alpha channel does not affect the result.
    ///
    /// # Examples
    ///
    /// ```
    /// let page = scanna::Page::from_image(image::DynamicImage::new_luma_a16(2, 1), "Gray".into())?;
    /// assert!(!page.has_color_channels());
    /// assert_eq!(page.bits_per_channel(), 16);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn has_color_channels(&self) -> bool {
        self.color.has_color()
    }

    /// Returns the number of bits in each stored color or grayscale channel.
    ///
    /// The display preview always uses eight bits per channel.
    /// Cropping and rotation leave this value unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// let page = scanna::Page::from_image(image::DynamicImage::new_rgb16(2, 1), "Photo".into())?;
    /// assert_eq!(page.bits_per_channel(), 16);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn bits_per_channel(&self) -> u16 {
        self.color.bits_per_pixel() / u16::from(self.color.channel_count())
    }

    /// Returns the decoded size of the original pixels, including all channels.
    ///
    /// Cropping, rotation and compressed snapshot size do not affect this count.
    pub fn decoded_bytes(&self) -> u64 {
        let [width, height] = self.dimensions;
        let pixels = u64::from(width) * u64::from(height);
        pixels.saturating_mul(u64::from(self.color.bytes_per_pixel()))
    }

    /// Returns the edited dimensions in pixels.
    pub fn dimensions(&self) -> [u32; 2] {
        let crop = self.crop.rotated(self.dimensions, self.quarter_turns);
        [crop.width, crop.height]
    }

    /// Returns the oriented full-page dimensions before cropping.
    pub fn uncropped_dimensions(&self) -> [u32; 2] {
        let [width, height] = self.dimensions;
        if self.quarter_turns.is_multiple_of(2) {
            [width, height]
        } else {
            [height, width]
        }
    }

    /// Returns normalized left, top, right and bottom edges on the oriented full page.
    pub fn crop(&self) -> [f32; 4] {
        self.crop
            .rotated(self.dimensions, self.quarter_turns)
            .normalized(self.uncropped_dimensions())
    }

    /// Returns an exact pixel crop relative to the visible, oriented page.
    ///
    /// # Errors
    ///
    /// The nonempty rectangle must fit entirely inside the current crop.
    pub fn cropped_pixels(
        &self,
        [left, top, width, height]: [u32; 4],
    ) -> Result<Self, DocumentError> {
        let view = self.crop.rotated(self.dimensions, self.quarter_turns);
        if width == 0
            || height == 0
            || left
                .checked_add(width)
                .is_none_or(|right| right > view.width)
            || top
                .checked_add(height)
                .is_none_or(|bottom| bottom > view.height)
        {
            return Err(DocumentError::InvalidCrop {
                bounds: [left, top, width, height],
                size: [view.width, view.height],
            });
        }
        let mut page = self.clone();
        let region = PixelRegion {
            x: view.x + left,
            y: view.y + top,
            width,
            height,
        };
        page.areas = None;
        page.change_crop(self.to_source(region));
        Ok(page)
    }

    /// Sets the underlying single crop and reports whether any source pixel edge changed.
    ///
    /// Numbered areas take precedence until cleared with [Self::set_areas].
    pub fn set_crop(&mut self, bounds: [f32; 4]) -> bool {
        self.source_region(bounds)
            .is_some_and(|region| self.change_crop(region))
    }

    fn change_crop(&mut self, region: PixelRegion) -> bool {
        if self.crop == region {
            return false;
        }
        self.crop = region;
        self.correction = None;
        true
    }

    fn source_region(&self, bounds: [f32; 4]) -> Option<PixelRegion> {
        let pixels = PixelRegion::from_normalized(bounds, self.uncropped_dimensions())?;
        Some(self.to_source(pixels))
    }

    fn to_source(&self, region: PixelRegion) -> PixelRegion {
        let inverse_turns = (MAX_QUARTER_TURNS - self.quarter_turns) % MAX_QUARTER_TURNS;
        region.rotated(self.uncropped_dimensions(), inverse_turns)
    }

    /// Returns the paper size selected for this page.
    pub fn paper_format(&self) -> PaperFormat {
        self.paper_format
    }

    /// Changes the paper size used for output.
    pub fn set_paper_format(&mut self, format: PaperFormat) {
        self.paper_format = format;
        for view in self.area_views_mut() {
            view.paper_format = format;
        }
    }

    /// Returns horizontal and vertical pixels per inch in the displayed orientation.
    pub fn dpi(&self) -> Option<[f32; 2]> {
        self.dpi
    }

    /// Records a known positive source resolution.
    pub fn set_dpi(&mut self, dpi: Option<[f32; 2]>) {
        let dpi = dpi.filter(|axes| axes.iter().all(|value| value.is_finite() && *value > 0.0));
        self.dpi = dpi;
        for view in self.area_views_mut() {
            view.dpi = dpi;
        }
    }

    /// Applies a clockwise or counterclockwise quarter-turn.
    pub fn rotate(&mut self, clockwise: bool) {
        self.rotate_areas(clockwise);
        self.rotation_locked = true;
        let step = if clockwise { 1 } else { MAX_QUARTER_TURNS - 1 };
        self.quarter_turns = (self.quarter_turns + step) % MAX_QUARTER_TURNS;
        if let Some(correction) = &mut self.correction {
            let layer = Arc::make_mut(&mut correction.edited);
            layer.turns = (layer.turns + MAX_QUARTER_TURNS - step) % MAX_QUARTER_TURNS;
        }
        self.paper_format = self.paper_format.rotated();
        if let Some(axes) = &mut self.dpi {
            axes.swap(0, 1);
        }
    }

    /// Turns this view and all its numbered areas through 180 degrees.
    ///
    /// The edit keeps crop order, group, paper size and corrected text.
    /// Automatic orientation respects the manual turn.
    pub fn rotate_half_turn(&mut self) {
        self.rotate(true);
        self.rotate(true);
    }

    /// Returns a monitor-sized preview of the edited page.
    ///
    /// Clones and crops share a lossless preview in memory.
    /// Displaying it does not read the full-resolution snapshot.
    pub fn preview(&self) -> RgbaImage {
        self.cropped_preview(PREVIEW_EDGE)
    }

    /// Returns the oriented preview in its stored eight-bit channel layout.
    ///
    /// The full image is visible even when the page has a crop.
    /// Opaque gray and RGB scans need no temporary alpha channel.
    /// Borrowed pixels stay valid until the page is edited.
    /// Packed or rotated previews allocate their display buffer in memory.
    /// This operation never opens the full-resolution snapshot.
    pub fn display_preview(&self) -> Cow<'_, DynamicImage> {
        self.orient(self.preview.pixels())
    }

    /// Returns the entire oriented preview for interactive cropping.
    pub fn uncropped_preview(&self) -> RgbaImage {
        preview::rgba(self.display_preview()).into_owned()
    }

    /// Returns a small image for the page list.
    pub fn thumbnail(&self) -> RgbaImage {
        self.cropped_preview(THUMBNAIL_EDGE)
    }

    fn cropped_preview(&self, max_edge: u32) -> RgbaImage {
        let image = self.preview.pixels();
        let size = [image.width(), image.height()];
        let region = self.crop.scaled(self.dimensions, size);
        let longest = region.width.max(region.height);
        // Reduce the stored channels before expanding a small tile to RGBA.
        let preview = if longest > max_edge {
            let scaled = |length| {
                ((u64::from(length) * u64::from(max_edge) + u64::from(longest / 2))
                    / u64::from(longest))
                .max(1) as u32
            };
            Cow::Owned(preview::thumbnail(
                &image,
                region,
                scaled(region.width),
                scaled(region.height),
            ))
        } else if region == PixelRegion::entire(size) {
            image
        } else {
            Cow::Owned(image.crop_imm(region.x, region.y, region.width, region.height))
        };
        preview::rgba(self.orient(preview)).into_owned()
    }

    /// Loads detail from the oriented full page, rounding each normalized edge to its nearest pixel edge.
    pub fn detail_preview(
        &self,
        bounds: [f32; 4],
        max_edge: u32,
    ) -> Result<RgbaImage, DocumentError> {
        let region = self
            .source_region(bounds)
            .filter(|_| max_edge > 0)
            .ok_or(DocumentError::InvalidPreviewRegion)?;
        self.preview_region(region, max_edge)
    }

    /// Reads the exact output crop before resizing it for a preview.
    ///
    /// Call this on each [Self::output_views] entry from a worker thread.
    /// Unlike the cached [Self::preview], resizing never samples outside the crop.
    ///
    /// # Errors
    ///
    /// A zero size or an unreadable snapshot prevents rendering.
    pub fn output_preview(&self, max_edge: u32) -> Result<RgbaImage, DocumentError> {
        if max_edge == 0 {
            return Err(DocumentError::InvalidPreviewRegion);
        }
        self.preview_region(self.crop, max_edge)
    }

    fn preview_region(
        &self,
        region: PixelRegion,
        max_edge: u32,
    ) -> Result<RgbaImage, DocumentError> {
        let image = self.render_region(region)?;
        let image = if image.width().max(image.height()) > max_edge {
            image.thumbnail(max_edge, max_edge)
        } else {
            image
        };
        Ok(image.into_rgba8())
    }

    /// Loads the underlying single crop at full resolution in its current orientation.
    ///
    /// Use [Self::output_views] to render every numbered area separately.
    pub fn render(&self) -> Result<DynamicImage, DocumentError> {
        self.render_region(self.crop)
    }

    fn render_region(&self, region: PixelRegion) -> Result<DynamicImage, DocumentError> {
        let image = image::open(self.source.path()).map_err(DocumentError::Decode)?;
        let cropped = if region == PixelRegion::entire(self.dimensions) {
            image
        } else {
            image.crop_imm(region.x, region.y, region.width, region.height)
        };
        Ok(self.orient(Cow::Owned(cropped)).into_owned())
    }

    fn orient<'a>(&self, image: Cow<'a, DynamicImage>) -> Cow<'a, DynamicImage> {
        match self.quarter_turns {
            1 => Cow::Owned(image.rotate90()),
            2 => Cow::Owned(image.rotate180()),
            3 => Cow::Owned(image.rotate270()),
            _ => image,
        }
    }
}

use super::{Control, defaults};

/// An acquisition mode with its own supported controls.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Source {
    /// Identifier within the scanner, including any duplex mode.
    pub id: String,
    /// Display name for this input.
    pub label: String,
    /// Whether one acquisition can consume a stack of sheets.
    pub feeder: bool,
    /// Whether this source captures both sides of each fed sheet.
    pub duplex: bool,
    /// Available resolutions in dots per inch.
    pub resolution: Option<Control>,
    /// Supported color codes.
    pub color: Option<Control>,
    /// Hardware brightness range in driver units.
    pub brightness: Option<Control>,
    /// Hardware contrast range in driver units.
    pub contrast: Option<Control>,
}

impl Source {
    /// Builds a request constrained to this source's advertised settings.
    ///
    /// The settings are resolution, color, brightness and contrast, in that order.
    /// Use [super::AIRSCAN_RGB48] or [super::AIRSCAN_GRAY16] for sixteen bits per channel.
    /// An unavailable AirScan color or high-depth mode returns `None`.
    pub fn request(
        &self,
        device: &super::Scanner,
        settings: [Option<i32>; 4],
        preview: bool,
    ) -> Option<super::ScanRequest> {
        if preview && self.feeder {
            return None;
        }
        let controls = [
            &self.resolution,
            &self.color,
            &self.brightness,
            &self.contrast,
        ];
        let [resolution, color, brightness, contrast] = std::array::from_fn(|index| {
            let value = if index == 0 && preview {
                Some(defaults::OVERVIEW_DPI)
            } else {
                settings[index]
            };
            controls[index]
                .as_ref()
                .zip(value)
                .map(|(control, desired)| control.values.nearest(desired))
        });
        if settings[1].is_some()
            && settings[1] != color
            && (device.id.starts_with(super::airscan::PREFIX)
                || matches!(
                    settings[1],
                    Some(super::AIRSCAN_RGB48 | super::AIRSCAN_GRAY16)
                ))
        {
            return None;
        }
        if resolution.is_some_and(|dpi| dpi <= 0) {
            return None;
        }
        Some(super::ScanRequest {
            scanner_id: device.id.clone(),
            source_id: self.id.clone(),
            resolution,
            color,
            brightness,
            contrast,
            area: None,
            feeder_duplex: self.feeder.then_some(self.duplex),
            page_limit: None,
            preview,
        })
    }

    /// Returns the values the scanner will start with.
    /// A zero or out-of-range resolution uses the supported value nearest to 300 dpi.
    pub fn defaults(&self) -> [Option<i32>; 4] {
        let mut settings = [
            &self.resolution,
            &self.color,
            &self.brightness,
            &self.contrast,
        ]
        .map(|control| control.as_ref().map(|control| control.current));
        if let Some(resolution) = &self.resolution
            && (resolution.current <= 0
                || resolution.values.nearest(resolution.current) != resolution.current)
        {
            settings[0] = Some(resolution.values.nearest(defaults::DOCUMENT_DPI));
        }
        settings
    }
}

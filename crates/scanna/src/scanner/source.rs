use super::Control;

#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    pub label: String,
    pub feeder: bool,
    pub resolution: Option<Control>,
    pub color: Option<Control>,
    pub brightness: Option<Control>,
    pub contrast: Option<Control>,
}

impl Source {
    /// Builds a request constrained to this source's advertised settings.
    pub fn request(
        &self,
        device: &super::Scanner,
        settings: [Option<i32>; 4],
        preview: bool,
    ) -> Option<super::ScanRequest> {
        const OVERVIEW_DPI: i32 = 96;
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
                Some(OVERVIEW_DPI)
            } else {
                settings[index]
            };
            controls[index]
                .as_ref()
                .zip(value)
                .map(|(control, desired)| control.values.nearest(desired))
        });
        Some(super::ScanRequest {
            scanner_id: device.id.clone(),
            source_id: self.id.clone(),
            resolution,
            color,
            brightness,
            contrast,
            preview,
        })
    }

    /// Returns the values the scanner will start with.
    pub fn defaults(&self) -> [Option<i32>; 4] {
        [
            &self.resolution,
            &self.color,
            &self.brightness,
            &self.contrast,
        ]
        .map(|control| control.as_ref().map(|control| control.current))
    }
}

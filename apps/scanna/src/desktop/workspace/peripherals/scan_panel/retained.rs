//! Preserve the capture panel while the driver verifies a previously selected source.

use super::{ScanPanel, Scanner, Source};

/// Display data only. A capture must resolve its source from the current device response.
pub(super) struct RetainedSource {
    device: Scanner,
    source: Source,
    region: usize,
}

impl ScanPanel {
    pub(in crate::desktop::workspace) fn retain_source(&mut self) {
        if let (Some(device), Some(source)) = (self.selected_device(), self.selected_source()) {
            self.retained = Some(RetainedSource {
                device: device.clone(),
                source: source.clone(),
                region: self.region,
            });
        }
    }

    pub(in crate::desktop::workspace) fn forget_source(&mut self) {
        self.retained = None;
    }

    pub(in crate::desktop::workspace) fn restore_regions(&mut self, regions: Vec<[f32; 4]>) {
        let active = self.retained.take().map_or(0, |previous| previous.region);
        self.use_regions(regions, active);
    }

    pub(in crate::desktop) fn displayed_source(&self) -> Option<&Source> {
        self.selected_source()
            .or_else(|| self.retained.as_ref().map(|previous| &previous.source))
    }

    pub(in crate::desktop) fn displayed_device(&self) -> Option<&Scanner> {
        self.selected_device()
            .or_else(|| self.retained.as_ref().map(|previous| &previous.device))
    }

    pub(in crate::desktop) fn displays_duplex(&self) -> bool {
        self.displayed_source()
            .is_some_and(|source| source.feeder && source.duplex)
    }

    pub(in crate::desktop) fn source_pending(&self) -> bool {
        self.retained.is_some() && self.selected_source().is_none()
    }
}

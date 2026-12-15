/// A native or driverless scanner endpoint.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Scanner {
    /// Opaque identifier used to query capabilities.
    pub id: String,
    /// Human-readable device name.
    pub label: String,
}

impl Scanner {
    /// Finds the current source for a saved scan without substituting a control value.
    ///
    /// Pass the current list from [super::sources] for this device.
    /// A base AirScan input can resolve to a different index if its supported modes changed.
    /// An omitted setting leaves that control to the device.
    /// Older requests can omit the feeder type.
    ///
    /// Returns `None` if a different device, source, feeder type or setting would be required.
    /// This operation checks the advertised controls. The driver validates the physical area at capture.
    pub fn restore_source(
        &self,
        sources: &[super::Source],
        saved: &super::ScanRequest,
    ) -> Option<usize> {
        if saved.scanner_id != self.id || saved.preview {
            return None;
        }
        let index = self.source_index(
            sources,
            Some(&saved.source_id),
            saved.resolution,
            saved.color,
        )?;
        let source = &sources[index];
        saved.verify_feed(source.feeder, source.duplex).ok()?;
        let settings = saved.settings();
        let actual = source.request(self, settings, false)?;
        (settings == actual.settings()).then_some(index)
    }

    /// Finds the source to use for a requested input, resolution and color.
    ///
    /// Pass the list returned by [super::sources] for this scanner.
    /// Omitting the input chooses the first physical source.
    /// AirScan can advertise several modes for one input.
    /// A base ID such as `duplex` selects the first compatible mode for that input.
    /// A numbered mode requires an exact match.
    /// Other drivers continue to negotiate their settings through [super::Source::request].
    /// Returns `None` if the input is missing or the AirScan settings are incompatible.
    pub fn source_index(
        &self,
        sources: &[super::Source],
        id: Option<&str>,
        resolution: Option<i32>,
        color: Option<i32>,
    ) -> Option<usize> {
        let id = id.unwrap_or(&sources.first()?.id);
        let network = self.id.starts_with(super::airscan::PREFIX);
        sources.iter().position(|source| {
            if network {
                super::airscan::matches(source, id, resolution, color)
            } else {
                source.id == id
            }
        })
    }
}

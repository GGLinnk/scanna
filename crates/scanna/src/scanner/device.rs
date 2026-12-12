/// A native or driverless scanner endpoint.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Scanner {
    /// Opaque identifier used to query capabilities.
    pub id: String,
    /// Human-readable device name.
    pub label: String,
}

impl Scanner {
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

/// A native or driverless scanner endpoint.
#[derive(Clone, Debug)]
pub struct Scanner {
    /// Opaque identifier used to query capabilities.
    pub id: String,
    /// Human-readable device name.
    pub label: String,
}

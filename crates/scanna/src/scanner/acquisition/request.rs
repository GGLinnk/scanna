/// Device and driver settings for one acquisition or a flatbed preview.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScanRequest {
    /// Identifier returned by native discovery or AirScan.
    pub scanner_id: String,
    /// Source identifier, including the requested feeder mode.
    pub source_id: String,
    /// Resolution in dots per inch, if configurable.
    pub resolution: Option<i32>,
    /// Driver color code, if configurable.
    pub color: Option<i32>,
    /// Brightness in source-specific units.
    pub brightness: Option<i32>,
    /// Contrast in source-specific units.
    pub contrast: Option<i32>,
    /// Optional physical acquisition bounds, independent of subsequent page crops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<super::ScanArea>,
    /// Request a preview without consuming a feeder batch.
    pub preview: bool,
}

/// Device and driver settings for one acquisition or a flatbed preview.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScanRequest {
    pub scanner_id: String,
    pub source_id: String,
    pub resolution: Option<i32>,
    pub color: Option<i32>,
    pub brightness: Option<i32>,
    pub contrast: Option<i32>,
    pub preview: bool,
}

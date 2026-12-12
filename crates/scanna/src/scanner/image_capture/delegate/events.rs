use std::path::PathBuf;

use crate::scanner::image_capture::raster::Band;

#[derive(Default)]
pub(in crate::scanner::image_capture) struct Events {
    pub(in crate::scanner::image_capture) opened: Option<Result<(), String>>,
    pub(in crate::scanner::image_capture) selected: Option<Result<(), String>>,
    pub(in crate::scanner::image_capture) completed: Option<Result<(), String>>,
    pub(in crate::scanner::image_capture) paths: Vec<PathBuf>,
    pub(in crate::scanner::image_capture) bands: Vec<Result<Band, &'static str>>,
    pub(in crate::scanner::image_capture) removed: bool,
    pub(in crate::scanner::image_capture) closed: bool,
}

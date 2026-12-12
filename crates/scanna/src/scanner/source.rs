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

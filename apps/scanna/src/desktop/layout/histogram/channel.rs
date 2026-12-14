use eframe::egui::Key;
use scanna::{ChannelHistogram, ImageHistogram};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Channel {
    #[default]
    Luma,
    Red,
    Green,
    Blue,
}

impl Channel {
    pub(super) const ALL: [Self; 4] = [Self::Luma, Self::Red, Self::Green, Self::Blue];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Luma => "Luma",
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
        }
    }

    pub(super) fn key(self) -> Key {
        match self {
            Self::Luma => Key::L,
            Self::Red => Key::R,
            Self::Green => Key::G,
            Self::Blue => Key::B,
        }
    }

    pub(super) fn samples(self, image: &ImageHistogram) -> &ChannelHistogram {
        match self {
            Self::Luma => &image.luma,
            Self::Red => &image.red,
            Self::Green => &image.green,
            Self::Blue => &image.blue,
        }
    }
}

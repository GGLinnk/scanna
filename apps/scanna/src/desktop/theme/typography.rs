//! Font fallback keeps symbols outside the primary typeface available.

use super::defaults::*;
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText, TextStyle};

pub(super) fn install(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, bytes) in [
        (
            REGULAR,
            FontFamily::Proportional,
            include_bytes!("../../../assets/inter/Inter-Regular.ttf").as_slice(),
        ),
        (
            MEDIUM,
            FontFamily::Name(MEDIUM.into()),
            include_bytes!("../../../assets/inter/Inter-Medium.ttf").as_slice(),
        ),
        (
            SEMIBOLD,
            FontFamily::Name(SEMIBOLD.into()),
            include_bytes!("../../../assets/inter/Inter-SemiBold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        let faces = std::iter::once(name.to_owned()).chain(fallback.iter().cloned());
        fonts.families.insert(family, faces.collect());
    }
    context.set_fonts(fonts);
}

pub(super) fn configure(style: &mut egui::Style) {
    for (role, size, family) in [
        (TextStyle::Small, CAPTION, FontFamily::Proportional),
        (TextStyle::Monospace, CAPTION, FontFamily::Monospace),
        (TextStyle::Body, READING, FontFamily::Proportional),
        (TextStyle::Button, READING, FontFamily::Name(MEDIUM.into())),
        (
            TextStyle::Heading,
            HEADING,
            FontFamily::Name(SEMIBOLD.into()),
        ),
    ] {
        style.text_styles.insert(role, FontId::new(size, family));
    }
}

pub(in crate::desktop) fn emphasis(label: impl Into<String>) -> RichText {
    RichText::new(label).family(FontFamily::Name(SEMIBOLD.into()))
}

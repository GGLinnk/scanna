//! Recognition belongs to the exact visible pixels of one immutable source.

use super::{DocumentError, Page, PixelRegion};
use crate::{Recognition, TextLayer};
use std::{collections::VecDeque, sync::Mutex};

/// Bound the history retained for crops, turns and alternate languages of one source.
const MAX_VIEWS: usize = 4;

struct Reading {
    crop: PixelRegion,
    turns: u8,
    settings: Recognition,
    layer: TextLayer,
}

impl Reading {
    fn matches(&self, page: &Page, settings: &Recognition) -> bool {
        self.crop == page.crop && self.turns == page.quarter_turns && self.settings == *settings
    }
}

#[derive(Default)]
pub(super) struct History(Mutex<VecDeque<Reading>>);

impl Page {
    /// Returns the applied correction or previously recognized text for this crop and reader.
    ///
    /// The lookup never waits for a running read or starts a new one.
    /// A manual correction takes precedence over every reader until the pixels change.
    pub fn cached_text(&self, settings: &Recognition) -> Option<TextLayer> {
        if let Some(layer) = self.corrected_text() {
            return Some(layer.clone());
        }
        self.history
            .0
            .try_lock()
            .ok()?
            .iter()
            .find(|reading| reading.matches(self.active_view(), settings))
            .map(|reading| reading.layer.clone())
    }

    pub(in crate::document) fn read_with(
        &self,
        settings: &Recognition,
        read: impl FnOnce() -> Result<TextLayer, DocumentError>,
    ) -> Result<TextLayer, DocumentError> {
        // A foreground export can reuse a read already underway on this source.
        let mut history = self
            .history
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(reading) = history.iter().find(|entry| entry.matches(self, settings)) {
            return Ok(reading.layer.clone());
        }
        let layer = read()?;
        if history.len() == MAX_VIEWS {
            history.pop_front();
        }
        history.push_back(Reading {
            crop: self.crop,
            turns: self.quarter_turns,
            settings: settings.clone(),
            layer: layer.clone(),
        });
        Ok(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OcrProvider, Word};

    #[test]
    fn text_is_reused_only_for_the_same_visible_pixels_and_reader() {
        let page =
            Page::from_image(image::DynamicImage::new_rgb8(48, 16), "Source".into()).unwrap();
        let settings = Recognition::default();
        assert!(
            page.read_with(&settings, || Err(DocumentError::InvalidProcessing))
                .is_err()
        );
        assert!(page.cached_text(&settings).is_none());
        let layer = TextLayer {
            lines: vec![vec![Word {
                text: "Private".into(),
                bounds: [0., 0., 0.3, 0.8],
            }]],
            turns: 0,
        };
        page.read_with(&settings, || Ok(layer)).unwrap();
        let mut copy = page.clone();
        copy.set_group("Archive");
        assert_eq!(
            copy.read_with(&settings, || panic!("duplicate read"))
                .unwrap()
                .text(),
            "Private"
        );
        copy.rotate(true);
        assert!(copy.cached_text(&settings).is_none());
        copy.rotate(false);
        assert!(copy.set_crop([0.5, 0., 1., 1.]));
        assert!(copy.cached_text(&settings).is_none());
        assert!(
            page.cached_text(&Recognition {
                provider: OcrProvider::System,
                language: "fr-FR".into(),
                ..settings.clone()
            })
            .is_none()
        );
        for x in 1..=MAX_VIEWS {
            let crop = page.cropped_pixels([x as u32, 0, 40, 16]).unwrap();
            crop.read_with(&settings, || Ok(TextLayer::default()))
                .unwrap();
        }
        assert!(page.cached_text(&settings).is_none());
    }
}

//! Check native levels, stale measurements and the smallest supported window.

use super::*;
use crate::desktop::layout::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH, tests::tool_labels};
use channel::Channel;
use egui::{Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};
use scanna::AreaIndex;

fn ramp() -> Page {
    let image = image::ImageBuffer::from_fn(256, 256, |x, y| image::Luma([(x + y * 256) as u16]));
    Page::from_image(image.into(), "Ramp".into()).unwrap()
}

fn measured(page: &Page) -> HistogramWindow {
    HistogramWindow {
        visible: true,
        shown: Some((page.active_view().clone(), Ok(page.histogram().unwrap()))),
        ..Default::default()
    }
}

#[test]
fn pointer_keyboard_and_assistive_actions_share_one_exact_level() {
    let page = ramp();
    let viewer = measured(&page);
    let mut view = Harness::builder()
        .with_size([468., 300.])
        .with_pixels_per_point(1.5)
        .with_context_setup(theme::configure)
        .build_ui_state(
            move |ui, viewer: &mut HistogramWindow| viewer.content(ui, 0, &page, false),
            viewer,
        );
    view.run();
    assert_eq!(view.state().controls.level, Some(32767));
    view.get_by_label("Luma level").set_value_accesskit(257.);
    view.run();
    assert_eq!(view.state().controls.level, Some(257));
    view.get_by_label("Luma level").increment_accesskit();
    view.run();
    assert_eq!(view.state().controls.level, Some(258));
    view.get_by_label("Blue").click();
    view.run();
    assert!(view.state().controls.channel == Channel::Blue);
    view.get_by_label("Blue level").click();
    view.run();
    let selected = view.state().controls.level.unwrap();
    assert!((32512..=32768).contains(&selected));
    assert_eq!(selected % 256, 0);
    view.key_press_modifiers(Modifiers::ALT, Key::R);
    view.run();
    view.get_by_label("Red level");
    view.key_press_modifiers(Modifiers::ALT, Key::S);
    view.run();
    assert!(!view.state().controls.logarithmic);
    view.key_press_modifiers(Modifiers::ALT, Key::V);
    view.run();
    for (key, value) in [
        (Key::End, 65535),
        (Key::ArrowRight, 65535),
        (Key::ArrowLeft, 65534),
        (Key::Home, 0),
        (Key::ArrowDown, 0),
        (Key::ArrowUp, 1),
        (Key::PageUp, 4097),
        (Key::PageDown, 1),
    ] {
        view.key_press(key);
        view.run();
        assert_eq!(view.state().controls.level, Some(value), "{key:?}");
    }
    view.get_by_label("1 of 65536 pixels");
    view.get_by_label("<0.01%");
}

#[test]
fn an_old_measurement_cannot_replace_an_equal_size_crop() {
    let mut page = ramp();
    page.set_areas(&Page::BOOK_SPREAD, AreaIndex(0)).unwrap();
    let mut viewer = measured(&page);
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    viewer.loading = Some((page.active_view().clone(), receive));
    send.send(page.histogram()).unwrap();
    page.select_area(AreaIndex(1));
    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let labels = tool_labels(&ctx, 1., SIZE, |ui| viewer.content(ui, 0, &page, true));
    assert!(labels.contains_key("Release the crop to update the histogram."));
    assert!(viewer.shown.is_none());
    assert!(
        !viewer
            .loading
            .as_ref()
            .unwrap()
            .0
            .same_view(page.active_view())
    );
    tool_labels(&ctx, 1., SIZE, |ui| viewer.content(ui, 0, &page, false));
    let pending = viewer.loading.as_ref().map(|(page, _)| page);
    let current = viewer.shown.as_ref().map(|(page, _)| page);
    assert!(pending.or(current).unwrap().same_view(page.active_view()));
    let mut workspace = Workspace::empty();
    workspace.histogram = measured(&page);
    workspace.document.append(vec![page]);
    assert_eq!(workspace.image_histogram().unwrap().red.minimum(), 128);
    workspace.document.append(vec![ramp()]);
    assert!(workspace.image_histogram().is_none());
}

#[test]
fn a_stopped_decoder_offers_a_retry_without_losing_the_page() {
    let page = ramp();
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    drop(send);
    let viewer = HistogramWindow {
        visible: true,
        loading: Some((page.clone(), receive)),
        ..Default::default()
    };
    let mut view = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(theme::configure)
        .build_ui_state(
            move |ui, viewer: &mut HistogramWindow| viewer.content(ui, 0, &page, false),
            viewer,
        );
    view.run();
    view.get_by_label("Cannot read this crop. The histogram worker stopped.");
    view.get_by_label("Retry").click();
    view.run();
    let viewer = view.state();
    assert!(viewer.loading.is_some() || matches!(viewer.shown, Some((_, Ok(_)))));
}

#[test]
fn the_smallest_window_keeps_each_row_visible_and_centered() {
    let mut page = ramp();
    // Leave both extreme values to the axis labels.
    page.set_areas(
        &[[1. / 256., 0., 129. / 256., 1.], [129. / 256., 0., 1., 1.]],
        AreaIndex(0),
    )
    .unwrap();
    let mut viewer = measured(&page);
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let ctx = egui::Context::default();
                ctx.set_theme(appearance);
                theme::configure(&ctx);
                let mut render =
                    || tool_labels(&ctx, scale, size, |ui| viewer.content(ui, 0, &page, false));
                render();
                let labels = render();
                let caption = "Levels 32512 to 32767   ·   128 pixels";
                for row in [
                    &["Page 1", "Area 1 of 2", "128 × 256 px", "16-bit"][..],
                    &["Luma", "Red", "Green", "Blue", "Log scale"],
                    &["0", caption, "65535"],
                    &["Level", "1 of 32768 pixels", "<0.01%"],
                    &["Minimum", "Median", "Mean", "Maximum"],
                    &["1", "32640", "32704.50", "65408"],
                ] {
                    let center = labels[row[0]].center().y;
                    for item in row {
                        let bounds = labels
                            .get(*item)
                            .unwrap_or_else(|| panic!("{item} clipped at {scale} in {size:?}"));
                        assert!(
                            (bounds.center().y - center).abs() <= 1.,
                            "{item} misaligned at {scale}"
                        );
                    }
                }
                let midpoint = size[0] * 0.5 - f32::from(theme::PADDING);
                assert!((labels[caption].center().x - midpoint).abs() <= 1.);
                assert!(labels["Blue"].right() + theme::ITEM_SPACE <= labels["Log scale"].left());
            }
        }
    }
}

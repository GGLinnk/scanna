use super::*;
use std::sync::mpsc;

#[test]
fn a_late_result_with_the_same_name_and_size_never_replaces_the_new_page() {
    let page = || Page::from_image(image::DynamicImage::new_luma8(8, 8), "Test".into()).unwrap();
    let ctx = egui::Context::default();
    let old = page();
    let new = page();
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut viewer = PrintViewer {
        loading: Some((old.clone(), receiver)),
        ..Default::default()
    };
    assert!(viewer.image(&new, &ctx).is_none());
    sender.send(Ok(image::RgbaImage::new(8, 8))).unwrap();
    assert!(viewer.image(&new, &ctx).is_none());
    assert!(!viewer.ready(&old));
    assert!(viewer.loading.as_ref().unwrap().0.same_view(&new));
}

#[test]
fn disconnected_workers_report_failure_without_reusing_a_picture() {
    let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Test".into()).unwrap();
    let ctx = egui::Context::default();
    let mut viewer = PrintViewer {
        loading: Some((page.clone(), mpsc::channel().1)),
        ..Default::default()
    };
    assert!(matches!(viewer.image(&page, &ctx), Some(Err(message)) if message.contains("stopped")));
    assert!(!viewer.ready(&page));
}

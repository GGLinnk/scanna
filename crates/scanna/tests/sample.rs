use scanna::{ScanPreview, Scanner, scanner};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn duplex_test_source_preserves_sheet_order_and_honors_cancel() {
    let device = Scanner::sample();
    let sources = scanner::sources(&device).unwrap();
    let source = sources.iter().find(|s| s.id == "duplex").unwrap();
    assert!(source.request(&device, source.defaults(), true).is_none());
    let request = source.request(&device, source.defaults(), false).unwrap();
    let complete =
        scanner::acquire(request.clone(), Arc::default(), ScanPreview::new(|_| {})).unwrap();
    let names: Vec<_> = complete.batch.pages.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "Sheet 1 · Front",
            "Sheet 1 · Back",
            "Sheet 2 · Front",
            "Sheet 2 · Back"
        ]
    );
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    let canceled = scanner::acquire(
        request,
        stop,
        ScanPreview::new(move |_| signal.store(true, Ordering::Relaxed)),
    )
    .unwrap();
    assert!(canceled.canceled);
    assert_eq!(canceled.batch.pages.len(), 1);
}

#[test]
fn flatbed_preview_is_reduced_and_grayscale_is_selectable() {
    let device = Scanner::sample();
    let source = &scanner::sources(&device).unwrap()[0];
    let request = source
        .request(&device, [Some(300), Some(2), None, None], true)
        .unwrap();
    assert_eq!(request.resolution, Some(96));
    let preview = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
    let page = &preview.batch.pages[0];
    assert_eq!(page.dimensions(), [844, 524]);
    assert_eq!(page.dpi(), Some([96., 96.]));
    assert_eq!(page.render().unwrap().color(), image::ColorType::L8);
}

//! Check non-destructive framing from the source document through saved pixels.

use image::{Rgb, RgbImage};
use scanna::{
    AreaIndex, Document, DocumentError, ExportFormat, Page, PageNumber, PaperFormat, ScanProfile,
};

const AREAS: [[f32; 4]; 2] = [[0.75, 0., 1., 1.], [0., 0., 0.5, 1.]];

fn spread() -> Page {
    let source = RgbImage::from_fn(81, 65, |x, y| Rgb([x as u8, y as u8, 41]));
    let mut page = Page::from_image(source.into(), "Book".into()).unwrap();
    page.set_areas(&AREAS, AreaIndex(1)).unwrap();
    page
}

#[test]
fn edits_are_local_to_each_occurrence_of_the_same_image() {
    let page = spread();
    let mut document = Document::default();
    document.append(vec![page.clone(), page.clone(), page.clone()]);
    document.select(1);
    document.assign_group(&[1], "Tickets");
    let middle = document.page_mut().unwrap();
    middle.set_dpi(Some([150., 300.]));
    middle.set_paper_format(PaperFormat::A5);
    middle.select_area(AreaIndex(0));
    middle.rotate(true);
    document.reorder(1, 0);
    let first = document.page().unwrap();
    assert_eq!(first.areas().1, AreaIndex(0));
    for (turned, previous) in first.output_views().iter().zip(page.output_views()) {
        assert_eq!(turned.group(), Some("Tickets"));
        assert_eq!(turned.dpi(), Some([300., 150.]));
        assert_eq!(turned.paper_format(), first.paper_format());
        assert_eq!(
            turned.render().unwrap(),
            previous.render().unwrap().rotate90()
        );
        assert!(turned.areas().0.is_empty());
    }
    assert_eq!(document.output_views().count(), 6);
    assert!(
        document.pages()[1..]
            .iter()
            .all(|other| other.same_view(&page))
    );
    assert_eq!(page.areas(), (AREAS.as_slice(), AreaIndex(1)));
    assert_eq!(page.active_view().dimensions(), [41, 65]);
    assert!(page.group().is_none());
    assert_eq!(page.dpi(), None);
}

#[test]
fn invalid_areas_leave_the_last_valid_output_intact() {
    let mut page = spread();
    let original = page.clone();
    for (bounds, focus) in [
        (vec![AREAS[0], [0., 0., f32::NAN, 1.]], 1),
        (AREAS.to_vec(), 2),
        (vec![], 1),
    ] {
        assert!(matches!(
            page.set_areas(&bounds, AreaIndex(focus)),
            Err(DocumentError::InvalidPreviewRegion)
        ));
        assert!(page.same_view(&original));
        assert_eq!(page.areas(), original.areas());
    }
    page.select_area(AreaIndex(0));
    assert!(page.same_view(&original));
    assert_eq!(page.active_view().dimensions(), [20, 65]);
    page.select_area(AreaIndex(7));
    assert_eq!(page.areas().1, AreaIndex(0));
    page.set_areas(&[AREAS[0]], AreaIndex(0)).unwrap();
    assert!(!page.same_view(&original));
    page.set_crop([0., 0.5, 1., 1.]);
    assert_eq!(page.active_view().dimensions(), [20, 65]);
    page.set_areas(&[], AreaIndex(0)).unwrap();
    assert_eq!(page.output_views()[0].dimensions(), [81, 32]);
}

#[test]
fn processed_views_preserve_focus_and_never_repeat_the_original_frames() {
    let page = spread();
    let mut doc = Document::default();
    doc.append(vec![page.clone(); 3]);
    doc.select(1);
    let first = PageNumber::new(1).unwrap();
    doc.replace_pages(first, page.output_views().to_vec());
    assert_eq!(doc.selection(), Some(2));
    assert_eq!(doc.output_views().count(), 6);
    doc.replace_pages(first, Vec::new());
    assert_eq!(doc.selection(), Some(1));
    doc.replace_pages(PageNumber::new(2).unwrap(), Vec::new());
    assert_eq!(doc.selection(), Some(1));
    assert_eq!(doc.output_views().count(), 3);
    doc.replace_pages(PageNumber::new(3).unwrap(), Vec::new());
    assert_eq!(doc.pages().len(), 2);
    doc.replace_pages(PageNumber::new(2).unwrap(), Vec::new());
    assert_eq!(doc.selection(), Some(0));
    doc.replace_pages(first, Vec::new());
    assert_eq!(doc.selection(), None);
}

#[test]
fn direct_batch_and_recovery_exports_exclude_the_gap_between_areas() {
    let dir = tempfile::tempdir().unwrap();
    let mut page = spread();
    page.rotate(false);
    page.set_group("Tickets");
    let pages = std::slice::from_ref(&page);
    let output = dir.path().join("whole.png");
    assert!(matches!(
        ExportFormat::Png.write(pages, &output),
        Err(DocumentError::SelectPage)
    ));
    assert!(!output.exists());
    let mut profile = ScanProfile {
        format: ExportFormat::Png,
        ..Default::default()
    };
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "{group} {pages} {counter:02}".into();
    profile.batch.per_group = true;
    let preview = profile.preview_path(pages, "Book").unwrap();
    let batch = profile.save_batch(pages, "Book").unwrap();
    assert_eq!(batch[0], dir.path().join(preview));
    for paths in [
        batch,
        profile
            .output
            .save(pages, ExportFormat::Png, "Book")
            .unwrap(),
        profile
            .recover_after_failure(pages, Some(&output), None)
            .unwrap(),
        profile.recover_after_failure(pages, None, None).unwrap(),
    ] {
        assert_eq!(paths.len(), 2);
        for (path, view) in paths.iter().zip(page.output_views()) {
            assert_eq!(
                image::open(path).unwrap().to_rgb8(),
                view.render().unwrap().to_rgb8()
            );
        }
    }
    let mut single = page.clone();
    single
        .set_areas(&[page.areas().0[1]], AreaIndex(0))
        .unwrap();
    ExportFormat::Png.write_new(&[single], &output).unwrap();
    assert_eq!(
        image::open(output).unwrap().to_rgb8(),
        page.active_view().render().unwrap().to_rgb8()
    );
}

#[test]
fn explicit_areas_override_only_the_default_framing_on_their_own_source() {
    let first = spread();
    let mut second = first.clone();
    second.set_areas(&[], AreaIndex(0)).unwrap();
    let profile = ScanProfile {
        regions: vec![[0., 0., 0.25, 1.]],
        group: "Library".into(),
        ..Default::default()
    };
    let views = profile.process(vec![first.clone(), second]).unwrap();
    assert_eq!(
        views.iter().map(Page::dimensions).collect::<Vec<_>>(),
        [[20, 65], [41, 65], [20, 65]]
    );
    assert!(views.iter().all(|view| view.group() == Some("Library")));
    for (view, expected) in views.iter().zip(first.output_views()) {
        assert_eq!(view.render().unwrap(), expected.render().unwrap());
        assert!(view.areas().0.is_empty());
    }
    assert!(first.group().is_none());
}

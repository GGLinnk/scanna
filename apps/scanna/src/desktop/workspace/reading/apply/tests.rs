use super::*;
use scanna::{ExportFormat, Page};

fn sample(ctx: &egui::Context) -> Workspace {
    let source = image::load_from_memory(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/scanna/assets/sample.png"
    )))
    .unwrap();
    // Keep the number line on the left and a blank area on the right.
    let number = source.crop_imm(80, 270, 1152, 112);
    let page = Page::from_image(number, "Letter".into()).unwrap();
    let mut spread = page.clone();
    spread.set_areas(&Page::BOOK_SPREAD, AreaIndex(1)).unwrap();
    let mut workspace = Workspace::empty();
    workspace.document.append(vec![page.clone(), page, spread]);
    workspace.document.assign_group(&[0, 2], "Review");
    workspace.edits.marked = [0, 2].into();
    workspace.recognize(ctx);
    workspace.finish_pending_for_test(ctx);
    let reading = workspace.edits.reading.as_mut().unwrap();
    assert_eq!(reading.text.len(), 3);
    assert_eq!(reading.text[0], "Document number 42871");
    assert_eq!(reading.text[1], reading.text[0]);
    assert!(reading.text[2].is_empty());
    reading.text[0] = reading.text[0].replace("42871", "90210");
    reading.text[1] = reading.text[1].replace("42871", "31415");
    reading.draft_changed();
    reading.step(1);
    reading.draft_changed();
    reading.step(-1);
    workspace
}

#[test]
fn the_last_error_rejects_all_edits_and_recovery_preserves_marks_and_group_names() {
    let ctx = egui::Context::default();
    let mut w = sample(&ctx);
    let reading = w.edits.reading.as_mut().unwrap();
    reading.text[2] = "No matching word".into();
    w.apply_reading();
    assert!(
        w.document
            .output_views()
            .all(|page| page.corrected_text().is_none())
    );
    assert!(w.edits.history.is_empty());
    let reading = w.edits.reading.as_mut().unwrap();
    assert_eq!(reading.index, 2);
    assert!(reading.message().unwrap().starts_with("Page 3."));
    reading.text[2].clear();
    w.edits.marked.clear();
    w.apply_reading();
    assert!(w.edits.history.is_empty());
    w.edits.marked = [0, 2].into();
    w.apply_reading();
    assert!(w.dirty);
    assert_eq!(w.edits.history.len(), 1);
    let pages = w.document.pages();
    assert!(pages[0].corrected_text().unwrap().text().contains("90210"));
    assert!(pages[1].corrected_text().is_none());
    assert!(
        pages[2].output_views()[0]
            .corrected_text()
            .unwrap()
            .text()
            .contains("31415")
    );
    assert!(pages[2].corrected_text().is_none());
    assert_eq!(pages[2].areas().1, AreaIndex(1));
    assert_eq!(w.document.group_counts(), [("Review", 2)]);
    w.undo(&ctx);
    assert_eq!(w.edits.marked, [0, 2].into());
    assert!(
        w.document
            .output_views()
            .all(|page| page.corrected_text().is_none())
    );
    w.redo(&ctx);
    assert!(w.edits.reading.as_ref().unwrap().current(&w));
    w.restore_reading(&ctx);
    w.edits.marked.clear();
    w.finish_pending_for_test(&ctx);
    assert!(w.document.pages()[0].corrected_text().is_some());
    assert_eq!(w.edits.history.len(), 1);
    w.edits.marked = [0, 2].into();
    w.restore_reading(&ctx);
    w.finish_pending_for_test(&ctx);
    assert!(
        w.document
            .output_views()
            .all(|page| page.corrected_text().is_none())
    );
    assert!(w.recognized_page().unwrap().1.contains("42871"));
    assert_eq!(w.edits.history.len(), 2);

    let reading = w.edits.reading.as_mut().unwrap();
    reading.text[0] = "Document number 42 871".into();
    reading.draft_changed();
    reading.step(1);
    reading.text[1] = "Missing word".into();
    reading.draft_changed();
    w.apply_reading();
    let reading = w.edits.reading.as_mut().unwrap();
    assert_eq!(reading.index, 1);
    assert!(reading.can_reset_line());
    assert_eq!(reading.reset_line(), Some("Document number 42871".len()));
    assert!(reading.edited());
    assert_eq!(reading.text[0], "Document number 42 871");
    assert_eq!(reading.text[1], "Document number 42871");
    assert!(reading.message().is_none());
    assert_eq!(w.edits.history.len(), 2);
    w.apply_reading();
    assert_eq!(w.edits.history.len(), 3);
    assert_eq!(
        w.document.pages()[0].corrected_text().unwrap().text(),
        "Document number 42 871"
    );
    assert!(
        w.document.pages()[2].output_views()[0]
            .corrected_text()
            .is_none()
    );
}

#[test]
fn saving_pixels_alone_keeps_the_unsaved_text_indicator() {
    let ctx = egui::Context::default();
    let mut w = sample(&ctx);
    w.apply_reading();
    w.clear_selection();
    let directory = tempfile::tempdir().unwrap();
    for (format, name, dirty) in [
        (ExportFormat::Pdf, "image.pdf", true),
        (ExportFormat::Text, "copy.txt", true),
        (ExportFormat::SearchablePdf, "complete.pdf", false),
    ] {
        let path = directory.path().join(name);
        w.start(
            Operation::Export {
                format,
                pages: w.output_pages(),
                destination: path.clone(),
                replace: false,
                password: None,
                encoding: Default::default(),
            },
            &ctx,
        );
        w.finish_pending_for_test(&ctx);
        assert!(path.exists(), "{}", w.status.text);
        assert_eq!(w.dirty, dirty);
    }
}

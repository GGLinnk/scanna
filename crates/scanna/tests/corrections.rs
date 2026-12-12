use scanna::{AreaIndex, ExportFormat, LocalOcr, Page, Recognition, TextEditError};

fn letter() -> Page {
    let source = image::load_from_memory(include_bytes!("../assets/sample.png")).unwrap();
    Page::from_image(source, "Letter".into()).unwrap()
}

#[test]
fn the_corrected_number_follows_the_rotated_crop_in_text_and_pdf() {
    let mut page = letter();
    page.set_areas(&Page::BOOK_SPREAD, AreaIndex(0)).unwrap();
    let before = page.clone();
    let reader = LocalOcr::new().unwrap();
    let mut review = reader.review(&page).unwrap();
    let original = review.layer().clone();
    assert!(original.text().contains("42871"));
    let revised = original.text().replace("42871", "90210");
    let fingerprint = review.fingerprint().unwrap();
    assert!(review.apply(&mut page, AreaIndex(0), &revised).unwrap());
    assert!(!review.apply(&mut page, AreaIndex(0), &revised).unwrap());
    assert!(!before.same_view(&page));
    assert_ne!(review.fingerprint().unwrap(), fingerprint);
    assert_eq!(
        reader.review(&before).unwrap().fingerprint().unwrap(),
        fingerprint
    );
    assert_eq!(reader.read(&before).unwrap(), original);
    assert_eq!(
        page.cached_text(&Recognition::default()).unwrap().text(),
        revised
    );
    assert_eq!(
        before.active_view().render().unwrap(),
        page.active_view().render().unwrap()
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("letter.pdf");
    for turns in [0, 3, 2, 1] {
        let layer = reader.read(&page).unwrap();
        assert_eq!(layer.turns, turns);
        assert_eq!(layer.text(), revised);
        for (old, new) in original
            .lines
            .iter()
            .flatten()
            .zip(layer.lines.iter().flatten())
        {
            assert_eq!(old.bounds, new.bounds);
        }
        ExportFormat::SearchablePdf
            .write(std::slice::from_ref(&page), &path)
            .unwrap();
        let pdf = lopdf::Document::load(&path).unwrap();
        assert_eq!(pdf.get_pages().len(), 2);
        let text = pdf.extract_text(&[1]).unwrap();
        assert!(text.contains("90210") && !text.contains("42871"), "{text}");
        assert!(!pdf.extract_text(&[2]).unwrap().contains("90210"));
        page.rotate(true);
    }
    let text_path = dir.path().join("letter.txt");
    ExportFormat::Text
        .write(std::slice::from_ref(&page), &text_path)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(text_path).unwrap(),
        format!("{revised}\n\x0c\n\n")
    );
    assert!(page.clear_text_correction(AreaIndex(0)));
    assert!(page.same_view(&before));
    assert_eq!(reader.read(&page).unwrap(), original);
}

#[test]
fn incompatible_edits_and_stale_reviews_leave_every_word_unchanged() {
    let mut page = letter();
    let reader = LocalOcr::new().unwrap();
    let mut review = reader.review(&page).unwrap();
    let first = review.clone();
    let text = first.layer().text();
    let revised = text.replace("42871", "90210");
    let mut other = letter();
    assert_eq!(
        review.apply(&mut other, AreaIndex(0), &revised),
        Err(TextEditError::Changed)
    );
    for edit in [
        text.replace("Scanna", "Scanna extra"),
        text.replace("42871", "0\x0c1"),
        text.replace("light", "light\n"),
        text.replace("quick brown", "red"),
    ] {
        assert!(review.apply(&mut page, AreaIndex(0), &edit).is_err());
        assert_eq!(review.layer(), first.layer());
        assert!(page.same_view(first.source()));
    }
    assert!(review.apply(&mut page, AreaIndex(0), &revised).unwrap());
    assert_eq!(
        first.clone().apply(&mut page, AreaIndex(0), &text),
        Err(TextEditError::Changed)
    );
    assert!(
        review
            .apply(
                &mut page,
                AreaIndex(0),
                &revised.replace("Paper and light", "")
            )
            .unwrap()
    );
    assert_eq!(review.layer().lines[3], first.layer().lines[3]);
    assert!(review.layer().lines[2].is_empty());
    let mut return_to_page = reader.review(&page).unwrap();
    assert!(
        return_to_page
            .apply(&mut page, AreaIndex(0), &revised)
            .unwrap()
    );
    assert_eq!(return_to_page.layer().lines[2], first.layer().lines[2]);
    assert!(
        page.cropped_pixels([0, 0, 1320, 200])
            .unwrap()
            .corrected_text()
            .is_none()
    );
    assert!(page.set_crop([0., 0., 1., 0.3]));
    assert!(page.corrected_text().is_none());
    assert!(!reader.read(&page).unwrap().text().contains("90210"));
}

#[test]
fn changing_another_area_or_its_position_keeps_the_correction_local() {
    let mut page = letter();
    let [left, right] = Page::BOOK_SPREAD;
    page.set_areas(&[left, right], AreaIndex(0)).unwrap();
    let reader = LocalOcr::new().unwrap();
    let mut review = reader.review(&page).unwrap();
    let revised = review.layer().text().replace("42871", "12345");
    assert!(review.apply(&mut page, AreaIndex(0), &revised).unwrap());
    let empty = [0.8, 0., 1., 1.];
    page.set_areas(&[left, empty], AreaIndex(0)).unwrap();
    assert_eq!(page.corrected_text().unwrap().text(), revised);
    page.set_areas(&[empty, left], AreaIndex(1)).unwrap();
    assert_eq!(page.corrected_text().unwrap().text(), revised);
    assert!(page.output_views()[0].corrected_text().is_none());
    page.set_areas(&[empty, [0., 0., 0.5, 0.3]], AreaIndex(1))
        .unwrap();
    assert!(page.corrected_text().is_none());
    assert!(!reader.read(&page).unwrap().text().contains("12345"));
}

#[test]
fn revision_checks_include_visible_pixels_and_exclude_the_rest_of_the_sheet() {
    use scanna::{OcrProvider, PageNumber, TextRevision};
    let reader = Recognition {
        provider: OcrProvider::Block,
        ..Default::default()
    }
    .engine()
    .unwrap();
    let review = |x| {
        let mut pixels = image::GrayImage::from_pixel(120, 40, image::Luma([255]));
        pixels.put_pixel(x, 15, image::Luma([0]));
        let mut page = Page::from_image(pixels.into(), "Test".into()).unwrap();
        page.set_crop([0., 0., 0.5, 1.]);
        reader.review(&page).unwrap()
    };
    let number = PageNumber::new(1).unwrap();
    let original = review(80);
    let bytes = serde_json::to_vec(&original.revision(number).unwrap()).unwrap();
    let draft: TextRevision = serde_json::from_slice(&bytes).unwrap();
    assert!(draft.matches(number, &review(100)).unwrap());
    assert!(!draft.matches(number, &review(20)).unwrap());
    assert!(
        !draft
            .matches(PageNumber::new(2).unwrap(), &original)
            .unwrap()
    );
    assert!(serde_json::from_str::<PageNumber>("0").is_err());
}

#[test]
fn searchable_words_keep_unicode_across_font_changes() {
    let mut page = letter();
    let reader = LocalOcr::new().unwrap();
    let mut review = reader.review(&page).unwrap();
    let alphabet = ('一'..='乭').collect::<String>();
    let revised = review
        .layer()
        .text()
        .replace("Scanna", "École")
        .replace("Paper", "cœur")
        .replace("light", "東京")
        .replace("fox", "Δοκιμή")
        .replace("Library", &format!("{alphabet}𐐀É"));
    assert!(review.apply(&mut page, AreaIndex(0), &revised).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("unicode.pdf");
    for _ in 0..4 {
        ExportFormat::SearchablePdf
            .write(std::slice::from_ref(&page), &path)
            .unwrap();
        let pdf = lopdf::Document::load(&path).unwrap();
        let extracted = pdf.extract_text(&[1]).unwrap();
        let compact = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(compact(&extracted), compact(&revised));
        page.rotate(true);
    }
}

#[test]
fn spacing_corrections_follow_the_crop_and_do_not_move_adjacent_words() {
    let reader = LocalOcr::new().unwrap();
    let mut page = letter();
    page.set_areas(&Page::BOOK_SPREAD, AreaIndex(0)).unwrap();
    let mut review = reader.review(&page).unwrap();
    let original = review.layer().clone();
    let input = original.text();
    let changed = input
        .replace("Scanna", "Scan na")
        .replace("Document number 42871", "Documentnumber 90210")
        .replace("quick brown", "quickb rown");
    assert!(review.apply(&mut page, AreaIndex(0), &changed).unwrap());
    assert_eq!(review.layer().text(), changed);
    let lines = &review.layer().lines;
    let [left, top, right, bottom] = original.lines[0][0].bounds;
    assert_eq!(lines[0][0].bounds[0], left);
    assert_eq!(lines[0][1].bounds[2], right);
    assert!(lines[0][0].bounds[2] < lines[0][1].bounds[0]);
    for part in &lines[0][..2] {
        assert_eq!([part.bounds[1], part.bounds[3]], [top, bottom]);
    }
    assert_eq!(lines[0][2], original.lines[0][1]);
    assert_eq!(lines[1][0].bounds[0], original.lines[1][0].bounds[0]);
    assert_eq!(lines[1][0].bounds[2], original.lines[1][1].bounds[2]);
    assert_eq!(lines[1][1].bounds, original.lines[1][2].bounds);
    assert_eq!(lines[2], original.lines[2]);
    assert_eq!(lines[3][0], original.lines[3][0]);
    assert_eq!(lines[3][3], original.lines[3][3]);
    assert_eq!(lines[3][2].bounds[2], original.lines[3][2].bounds[2]);
    assert!(lines[3][2].bounds[0] > original.lines[3][2].bounds[0]);
    assert!(page.output_views()[1].corrected_text().is_none());

    page.rotate(true);
    let mut next = reader.review(&page).unwrap();
    assert_eq!(next.layer().turns, 3);
    assert_eq!(next.layer().text(), changed);
    let respelled = changed.replace("quickb rown", "quickB rown");
    assert!(next.apply(&mut page, AreaIndex(0), &respelled).unwrap());
    assert_eq!(next.layer().lines[3][1].bounds, lines[3][1].bounds);
    assert_eq!(next.layer().lines[3][2], lines[3][2]);
    assert!(next.apply(&mut page, AreaIndex(0), &input).unwrap());
    assert_eq!(next.layer().turns, 3);
    assert_eq!(next.layer().lines, original.lines);
    assert_eq!(review.layer().text(), changed);
    assert_eq!(
        review.apply(&mut page, AreaIndex(0), &input),
        Err(TextEditError::Changed)
    );
}

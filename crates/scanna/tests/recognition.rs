use scanna::{Cleanup, ExportFormat, LocalOcr, Page};
const SAMPLE: &[u8] = include_bytes!("../assets/sample.png");
const PRINTED_LINES: &str =
    "Scanna Library\nDocument number 42871\nPaper and light\nThe quick brown fox";

#[test]
fn duplex_face_marks_do_not_add_text_after_extending_a_sheet() {
    use scanna::{ScanArea, ScanPreview, Scanner, scanner};
    let device = Scanner::sample();
    let source = scanner::sources(&device)
        .unwrap()
        .into_iter()
        .find(|source| source.id == "duplex")
        .unwrap();
    let mut scan = source.request(&device, source.defaults(), false).unwrap();
    scan.page_limit = Some(2);
    scan.area = Some(ScanArea {
        left: 12.7,
        width: 148.,
        ..ScanArea::FULL
    });
    let result = scanner::acquire(scan, Default::default(), ScanPreview::new(|_| {})).unwrap();
    assert!(result.issue.is_none());
    assert_eq!(result.batch.pages.len(), 2);
    let engine = LocalOcr::new().unwrap();
    for page in &result.batch.pages {
        assert_eq!(page.dimensions(), [874, 820]);
        let text = engine.read(page).unwrap();
        assert_eq!(text.text(), PRINTED_LINES);
    }
}

#[test]
fn cropped_sideways_text_matches_the_printed_lines_and_pdf_layer() {
    let source = image::load_from_memory(SAMPLE).unwrap();
    let mut page = Page::from_image(source, "Letter".into()).unwrap();
    assert!(page.set_crop([0.05, 0.12, 0.95, 0.9]));
    page.rotate(true);
    let engine = LocalOcr::new().unwrap();
    let layer = engine.read(&page).unwrap();
    assert_eq!(layer.turns, 3);
    assert_eq!(layer.text(), PRINTED_LINES);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("letter.pdf");
    ExportFormat::SearchablePdf.write(&[page], &path).unwrap();
    let pdf = std::fs::read(path).unwrap();
    for token in [b"(Scanna)".as_slice(), b"(42871)", b"3 Tr"] {
        assert!(pdf.windows(token.len()).any(|data| data == token));
    }
}

#[test]
fn automatic_orientation_respects_deliberate_page_rotation() {
    let sideways = image::load_from_memory(SAMPLE).unwrap().rotate90();
    let original = Page::from_image(sideways, "Sideways".into()).unwrap();
    let cleanup = Cleanup {
        auto_orient: true,
        ..Default::default()
    };
    let apply = cleanup.prepare().unwrap();
    let mut upright = apply(&original).unwrap().unwrap();
    assert_eq!(upright.dimensions(), [1320, 820]);
    upright.rotate(true);
    assert_eq!(apply(&upright).unwrap().unwrap().dimensions(), [820, 1320]);
}

#[test]
fn recropping_a_recognized_page_removes_the_excluded_text_from_the_pdf() {
    let source = image::load_from_memory(SAMPLE).unwrap();
    let mut page = Page::from_image(source, "Letter".into()).unwrap();
    let original = LocalOcr::new().unwrap().read(&page).unwrap();
    assert!(original.text().contains("42871"));
    assert!(page.set_crop([0.0, 0.0, 1.0, 0.30]));
    assert!(page.cached_text(&scanna::Recognition::default()).is_none());
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("heading.pdf");
    ExportFormat::SearchablePdf.write(&[page], &path).unwrap();
    let reopened = lopdf::Document::load(&path).unwrap();
    let text = reopened.extract_text(&[1]).unwrap();
    assert!(text.contains("Scanna"), "{text}");
    assert!(!text.contains("42871"), "{text}");
}

#[test]
fn saved_profiles_keep_their_verified_pair_when_the_active_record_changes() {
    use scanna::{OcrPack, ProfileStore, ScanProfile};
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("profiles.json");
    let directory = OcrPack::directory_for(&config);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ocr");
    let pack = OcrPack::install(
        &directory,
        &assets.join("text-detection.onnx"),
        &assets.join("text-recognition.onnx"),
    )
    .unwrap();
    let mut profile = ScanProfile::default();
    profile.export.recognition = pack.settings();
    let mut store = ProfileStore::default();
    store.profiles.insert("Local".into(), profile);
    store.save(&config).unwrap();
    std::fs::write(
        directory.join("current.json"),
        br#"["../outside","../bad"]"#,
    )
    .unwrap();
    assert!(matches!(
        OcrPack::open(&directory),
        Err(scanna::DocumentError::InvalidPack)
    ));
    let reopened = ProfileStore::load(&config).unwrap();
    let settings = &reopened.profiles["Local"].export.recognition;
    let input = image::load_from_memory(SAMPLE).unwrap();
    let page = Page::from_image(input, "Letter".into()).unwrap();
    let layer = settings.engine().unwrap().read(&page).unwrap();
    assert!(layer.text().contains("42871"));
    assert_eq!(page.cached_text(settings).unwrap().text(), layer.text());
    assert!(page.cached_text(&Default::default()).is_none());
}

#[test]
fn reading_output_views_preserves_blank_areas_and_crop_specific_text() {
    let source = image::load_from_memory(SAMPLE).unwrap();
    let mut page = Page::from_image(source, "Letter".into()).unwrap();
    page.set_areas(
        &[[0.75, 0., 1., 1.], [0., 0., 0.5, 1.]],
        scanna::AreaIndex(0),
    )
    .unwrap();
    page.rotate(true);
    let engine = LocalOcr::new().unwrap();
    let settings = scanna::Recognition::default();
    let layers = engine
        .read_views(std::slice::from_ref(&page))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(layers.len(), 2);
    assert!(layers[0].text().is_empty());
    assert!(layers[1].text().contains("42871"));
    assert_eq!(layers[1].turns, 3);
    assert!(page.cached_text(&settings).unwrap().text().is_empty());
    page.select_area(scanna::AreaIndex(1));
    assert_eq!(
        page.cached_text(&settings).unwrap().text(),
        layers[1].text()
    );
}

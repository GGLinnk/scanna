use scanna::{Cleanup, ExportFormat, LocalOcr, Page};
const SAMPLE: &[u8] = include_bytes!("../assets/sample.png");

#[test]
fn cropped_sideways_text_matches_the_printed_lines_and_pdf_layer() {
    let source = image::load_from_memory(SAMPLE).unwrap();
    let mut page = Page::from_image(source, "Letter".into()).unwrap();
    assert!(page.set_crop([0.05, 0.12, 0.95, 0.9]));
    page.rotate(true);
    let engine = LocalOcr::new().unwrap();
    let layer = engine.read(&page).unwrap();
    assert_eq!(layer.turns, 3);
    assert_eq!(
        layer.text(),
        "Scanna Library\nDocument number 42871\nPaper and light\nThe quick brown fox"
    );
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

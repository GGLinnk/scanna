//! The installed client doubles as the local worker for library integrations.

use scanna::{ImageInput, ImageModel, InferenceError, LocalOcr, ModelWorker, Page, WorkerError};
use std::path::Path;

#[test]
fn the_worker_recovers_after_a_rejected_model_and_preserves_a_crop() {
    let binary = Path::new(env!("CARGO_BIN_EXE_scanna"));
    assert!(ModelWorker::enable(Path::new("relative")).is_err());
    ModelWorker::enable(binary).unwrap();
    assert!(ModelWorker::enable(binary).is_err());
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/scanna/assets");
    let detector = assets.join("ocr/text-detection.onnx");
    let recognizer = assets.join("ocr/text-recognition.onnx");
    let sample = assets.join("sample.png");
    let mut page = Page::from_image(image::open(&sample).unwrap(), "original".into()).unwrap();
    assert!(page.set_crop([0., 0., 1., 0.30]));
    page.rotate(true);
    let options = ImageInput {
        size: Some([128, 96]),
        ..Default::default()
    };
    assert!(matches!(
        ImageModel::analyze_file(&sample, &page, &options, 4),
        Err(InferenceError::Worker(WorkerError::Model(_)))
    ));
    let result = ImageModel::analyze_file(&detector, &page, &options, 4).unwrap();
    let direct = ImageModel::open(&detector)
        .unwrap()
        .analyze(&page, &options, 4)
        .unwrap();
    assert_eq!(result[0].shape, direct[0].shape);
    assert_eq!(result[0].values.len(), 4);
    for (a, b) in result[0].values.iter().zip(&direct[0].values) {
        assert!((a - b).abs() < 0.0001);
    }
    let engine = LocalOcr::from_files(&detector, &recognizer).unwrap();
    let layer = engine.read(&page).unwrap();
    assert_eq!(layer.turns, 3);
    assert!(layer.text().contains("Scanna"));
    assert!(!layer.text().contains("42871"));
}

#[test]
fn malformed_worker_input_fails_without_opening_a_window() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_scanna"))
        .arg(ModelWorker::COMMAND)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&u32::MAX.to_le_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
}

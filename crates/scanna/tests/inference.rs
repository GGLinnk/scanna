use scanna::{
    Page,
    inference::{ImageInput, ImageModel},
};
use std::path::Path;

#[test]
fn a_trusted_model_returns_a_bounded_sample_of_its_heatmap() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ocr/text-detection.onnx");
    let model = ImageModel::open(&path).unwrap();
    let page = Page::from_encoded(include_bytes!("../assets/sample.png"), "sample".into()).unwrap();
    let mut options = ImageInput {
        size: Some([128, 96]),
        ..Default::default()
    };
    let result = model.analyze(&page, &options, 4).unwrap();
    assert!(result[0].count > 4);
    assert_eq!(result[0].values.len(), 4);
    assert!(result[0].values.iter().all(|v| v.is_finite()));
    options.input_name = Some("unknown-input".into());
    assert!(model.analyze(&page, &options, 4).is_err());
}

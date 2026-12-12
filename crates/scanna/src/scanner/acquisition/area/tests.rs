use super::*;
use crate::PaperFormat;

#[test]
fn standard_sheets_survive_rotation_and_offsets() {
    for paper in PaperFormat::PRESETS {
        let Some([width, height]) = paper.millimeters() else {
            assert!(ScanArea::from_paper(paper).is_err());
            continue;
        };
        let mut area = ScanArea::from_paper(paper).unwrap();
        assert_eq!([area.width, area.height], [width, height]);
        area.left = 4.;
        area.top = 9.;
        let wide = area.transposed();
        assert_eq!(
            [wide.left, wide.top, wide.width, wide.height],
            [4., 9., height, width]
        );
        assert_eq!(wide.paper_format(), paper);
        assert_eq!(wide.transposed(), area);
    }
    let custom = |width_mm| PaperFormat::Custom {
        width_mm,
        height_mm: 100.,
    };
    assert_eq!(
        ScanArea::from_paper(custom(91.)).unwrap().paper_format(),
        custom(91.)
    );
    for width in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(ScanArea::from_paper(custom(width)).is_err());
    }
}

#[test]
fn the_pixel_window_round_trips_at_scan_and_preview_resolutions() {
    for dpi in [[96., 96.], [150., 300.], [600., 1200.], [203., 101.]] {
        let bounds = [731, 48, 427, 169];
        let area = ScanArea::from_pixels(bounds, dpi).unwrap();
        assert_eq!(area.pixels(dpi).unwrap(), bounds);
        assert_eq!(
            area.pixels(dpi.map(|axis| axis * 2.)).unwrap(),
            bounds.map(|n| n * 2)
        );
    }
    for dpi in [0., -1., f32::INFINITY, f32::NAN] {
        assert!(ScanArea::from_pixels([0, 0, 1, 1], [dpi, 300.]).is_err());
    }
    for bounds in [[0, 0, 1, 0], [u32::MAX, 0, 10, 4], [1 << 29, 0, 1, 42]] {
        assert!(ScanArea::from_pixels(bounds, [300., 600.]).is_err());
    }
}

#[test]
fn edges_scale_independently_for_non_square_pixels() {
    let area = ScanArea {
        left: 25.4,
        top: 12.7,
        width: 50.8,
        height: 25.4,
    };
    assert_eq!(area.pixels([300., 600.]).unwrap(), [300, 300, 600, 600]);
    assert!(area.pixels_within([899, 900], [300., 600.]).is_err());
    assert!(area.pixels([0., 300.]).is_err());
    assert!(
        !ScanArea {
            width: f32::INFINITY,
            ..area
        }
        .valid()
    );
}

#[test]
fn open_lengths_keep_a_distinct_wire_value_and_follow_the_current_edges() {
    let area = ScanArea {
        left: 2.54,
        top: 5.08,
        width: ScanArea::TO_EDGE,
        height: 25.4,
    };
    assert_eq!(area.paper_format(), PaperFormat::Original);
    let saved = serde_json::to_value(area).unwrap();
    assert_eq!(saved["width"], "max");
    assert_eq!(
        serde_json::from_value::<ScanArea>(saved.clone()).unwrap(),
        area
    );
    assert_eq!(
        area.pixel_axes([100., 200.]).unwrap(),
        [(10, None), (40, Some(200))]
    );
    assert!(area.pixels([100., 200.]).is_err());
    for end in [90, 200] {
        assert_eq!(
            area.pixels_within([end, 240], [100., 200.]).unwrap(),
            [10, 40, end - 10, 200]
        );
    }
    for size in [[10, 240], [9, 240], [11, 239]] {
        assert!(area.pixels_within(size, [100., 200.]).is_err());
    }
    assert_eq!(
        area.transposed()
            .pixels_within([111, 240], [100., 200.])
            .unwrap(),
        [10, 40, 100, 200]
    );
    for value in [
        serde_json::json!("unlimited"),
        serde_json::json!(f32::MAX),
        serde_json::Value::Null,
    ] {
        let mut bad = saved.clone();
        bad["width"] = value;
        assert!(serde_json::from_value::<ScanArea>(bad).is_err());
    }
}

#[test]
fn pixel_overrides_keep_the_opposite_axis_and_fractional_origin() {
    let full = ScanArea {
        left: 0.13,
        top: 12.7,
        ..ScanArea::FULL
    };
    let dpi = [150., 300.];
    let strip = full.with_pixel_size([Some(117), None], dpi).unwrap();
    assert_eq!(
        strip.pixel_axes(dpi).unwrap(),
        [(1, Some(117)), (150, None)]
    );
    let fixed = strip.with_pixel_size([None, Some(290)], dpi).unwrap();
    assert_eq!([fixed.left, fixed.top], [full.left, full.top]);
    assert_eq!(fixed.width, strip.width);
    assert_eq!(fixed.pixels(dpi).unwrap(), [1, 150, 117, 290]);
    assert_eq!(fixed.with_pixel_size([None, None], dpi).unwrap(), fixed);
    for lengths in [[Some(0), None], [None, Some(u32::MAX)]] {
        assert!(strip.with_pixel_size(lengths, dpi).is_err());
    }
}

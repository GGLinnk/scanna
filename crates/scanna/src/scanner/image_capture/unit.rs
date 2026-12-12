use objc2::{msg_send, rc::Retained, runtime::Bool};
use objc2_foundation::{NSIndexSet, NSObject, NSPoint, NSRect, NSSize};

use crate::scanner::{Control, ScanRequest, ScannerError, Source, Values};

use super::raster::Layout;

const FLATBED: usize = 0;
const POSITIVE_TRANSPARENCY: usize = 1;
const NEGATIVE_TRANSPARENCY: usize = 2;
const FEEDER: usize = 3;

const DUPLEX_FEEDER_ID: &str = "feeder-duplex";
const EXIF_UPRIGHT: usize = 1;

pub(super) fn parse_source_id(id: &str) -> Result<(usize, bool), ScannerError> {
    if id == DUPLEX_FEEDER_ID {
        return Ok((FEEDER, true));
    }
    id.parse::<usize>()
        .map(|kind| (kind, false))
        .map_err(|_| ScannerError::SourceMissing)
}

fn verify_selected_kind(unit: &NSObject, expected: usize) -> Result<(), ScannerError> {
    let actual: usize = unsafe { msg_send![unit, type] };
    if actual != expected {
        return Err(ScannerError::SourceMissing);
    }
    Ok(())
}

fn supports_duplex(unit: &NSObject, kind: usize) -> bool {
    kind == FEEDER
        && unsafe {
            let supported: Bool = msg_send![unit, supportsDuplexScanning];
            supported.as_bool()
        }
}

pub(super) fn describe(unit: &NSObject, kind: usize) -> Result<Vec<Source>, ScannerError> {
    verify_selected_kind(unit, kind)?;
    let label = match kind {
        FLATBED => "Flatbed",
        POSITIVE_TRANSPARENCY => "Positive transparency",
        NEGATIVE_TRANSPARENCY => "Negative transparency",
        FEEDER => "Document feeder",
        _ => "Scanner source",
    };
    // The selected functional unit owns its resolution capability set.
    let resolution = unsafe {
        let current: isize = msg_send![unit, resolution];
        let set: Option<Retained<NSIndexSet>> = msg_send![unit, supportedResolutions];
        set.and_then(|set| {
            let mut index = set.firstIndex();
            let resolutions: Vec<_> = (0..set.count())
                .filter_map(|_| {
                    let result = i32::try_from(index).ok();
                    index = set.indexGreaterThanIndex(index);
                    result
                })
                .collect();
            (!resolutions.is_empty()).then_some(Control {
                current: current as i32,
                values: Values::List(resolutions),
            })
        })
    };
    let source = Source {
        id: kind.to_string(),
        label: label.into(),
        feeder: kind == FEEDER,
        duplex: false,
        resolution,
        color: None,
        brightness: None,
        contrast: None,
    };
    if !supports_duplex(unit, kind) {
        return Ok(vec![source]);
    }
    let duplex = Source {
        id: DUPLEX_FEEDER_ID.into(),
        duplex: true,
        label: "Document feeder (two-sided)".into(),
        ..source.clone()
    };
    Ok(vec![
        Source {
            label: "Document feeder (one-sided)".into(),
            ..source
        },
        duplex,
    ])
}

fn apply_duplex(
    supported: bool,
    requested: bool,
    set_and_read: impl FnOnce(bool) -> bool,
) -> Result<(), ScannerError> {
    if !supported {
        return if requested {
            Err(ScannerError::SourceMissing)
        } else {
            Ok(())
        };
    }
    if set_and_read(requested) != requested {
        return Err(ScannerError::ImageCapture {
            action: "select the feeder mode",
            reason: if requested {
                "The feeder did not enable two-sided scanning.".into()
            } else {
                "The feeder did not enable one-sided scanning.".into()
            },
        });
    }
    Ok(())
}

pub(super) fn configure(
    unit: &NSObject,
    kind: usize,
    duplex: bool,
    request: &ScanRequest,
) -> Result<(), ScannerError> {
    verify_selected_kind(unit, kind)?;
    request.verify_feed(kind == FEEDER, duplex)?;
    if request.color.is_some() || request.brightness.is_some() || request.contrast.is_some() {
        return Err(ScannerError::ImageCapture {
            action: "apply the scan settings",
            reason: "This source does not expose color, brightness or contrast controls in Scanna."
                .into(),
        });
    }
    // Resolution and scan area belong to the currently selected functional unit.
    unsafe {
        if let Some(resolution) = request.resolution {
            let _: () = msg_send![unit, setResolution: resolution as isize];
        }
        let scan_area: NSRect = msg_send![unit, scanArea];
        if let Some(area) = request.area {
            let measurement: usize = msg_send![unit, measurementUnit];
            let resolution: usize = msg_send![unit, resolution];
            let physical: NSSize = msg_send![unit, physicalSize];
            let target = physical_area(area, measurement, resolution, physical)?;
            if (physical.width > 0.
                && (target.origin.x + target.size.width) > physical.width + 0.0001)
                || (physical.height > 0.
                    && (target.origin.y + target.size.height) > physical.height + 0.0001)
            {
                return Err(ScannerError::Area);
            }
            let _: () = msg_send![unit, setScanArea: target];
            let actual: NSRect = msg_send![unit, scanArea];
            let tolerance = if measurement == 5 { 1. } else { 0.01 };
            if (actual.origin.x - target.origin.x).abs() > tolerance
                || (actual.origin.y - target.origin.y).abs() > tolerance
                || (actual.size.width - target.size.width).abs() > tolerance
                || (actual.size.height - target.size.height).abs() > tolerance
            {
                return Err(ScannerError::Area);
            }
        } else if scan_area.size.width <= 0.0 || scan_area.size.height <= 0.0 {
            let physical: NSSize = msg_send![unit, physicalSize];
            if physical.width > 0.0 && physical.height > 0.0 {
                let _: () = msg_send![unit, setScanArea: NSRect::new(NSPoint::ZERO, physical)];
            }
        }
    }
    apply_duplex(supports_duplex(unit, kind), duplex, |enabled| unsafe {
        let _: () = msg_send![unit, setDuplexScanningEnabled: Bool::new(enabled)];
        let selected: Bool = msg_send![unit, duplexScanningEnabled];
        selected.as_bool()
    })
}

fn physical_area(
    area: crate::ScanArea,
    measurement: usize,
    resolution: usize,
    physical: NSSize,
) -> Result<NSRect, ScannerError> {
    // ICScannerMeasurementUnit defines inches, centimeters, picas, points, twips and pixels.
    let units_per_inch = match measurement {
        0 => 1.,
        1 => 2.54,
        2 => 6.,
        3 => 72.,
        4 => 1440.,
        5 if resolution > 0 => resolution as f64,
        _ => return Err(ScannerError::Area),
    };
    let convert = |mm| f64::from(mm) * units_per_inch / crate::document::MILLIMETERS_PER_INCH;
    let origin = NSPoint::new(convert(area.left), convert(area.top));
    let extent = |length, start, limit| {
        let value: f64 = if length == crate::ScanArea::TO_EDGE {
            limit - start
        } else {
            convert(length)
        };
        (value.is_finite() && value > 0.)
            .then_some(value)
            .ok_or(ScannerError::Area)
    };
    Ok(NSRect::new(
        origin,
        NSSize::new(
            extent(area.width, origin.x, physical.width)?,
            extent(area.height, origin.y, physical.height)?,
        ),
    ))
}

pub(super) fn supports_bands(unit: &NSObject, source_kind: usize) -> bool {
    // Image Capture's file renderer handles color conversion and device-requested orientation.
    unsafe {
        let kind: usize = msg_send![unit, pixelDataType];
        let depth: usize = msg_send![unit, bitDepth];
        let orientation: usize = if source_kind == FEEDER {
            let odd: usize = msg_send![unit, oddPageOrientation];
            let even: usize = msg_send![unit, evenPageOrientation];
            odd.max(even)
        } else {
            msg_send![unit, scanAreaOrientation]
        };
        orientation <= EXIF_UPRIGHT && Layout::new(kind, depth).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_numeric_sources_select_one_sided_scanning() {
        for kind in [
            FLATBED,
            POSITIVE_TRANSPARENCY,
            NEGATIVE_TRANSPARENCY,
            FEEDER,
        ] {
            assert_eq!(parse_source_id(&kind.to_string()).unwrap(), (kind, false));
        }
        assert_eq!(parse_source_id(DUPLEX_FEEDER_ID).unwrap(), (FEEDER, true));
        assert!(matches!(
            parse_source_id("0:duplex"),
            Err(ScannerError::SourceMissing)
        ));
    }

    #[test]
    fn unavailable_duplex_does_not_send_a_feeder_command() {
        assert!(apply_duplex(false, false, |_| unreachable!()).is_ok());
        assert!(matches!(
            apply_duplex(false, true, |_| unreachable!()),
            Err(ScannerError::SourceMissing)
        ));
    }

    #[test]
    fn both_modes_set_and_verify_the_driver_value() {
        for requested in [true, false] {
            let mut sent = None;
            apply_duplex(true, requested, |value| {
                sent = Some(value);
                value
            })
            .unwrap();
            assert_eq!(sent, Some(requested));
            assert!(matches!(
                apply_duplex(true, requested, |value| !value),
                Err(ScannerError::ImageCapture { .. })
            ));
        }
    }
}

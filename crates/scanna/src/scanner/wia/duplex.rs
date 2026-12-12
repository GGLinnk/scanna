use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            ADVANCED_DUPLEX, BACK_ONLY, DUPLEX, FRONT_ONLY, IWiaPropertyStorage,
            WIA_IPS_DOCUMENT_HANDLING_SELECT,
        },
        Foundation::E_FAIL,
    },
    core::Error,
};

use crate::scanner::ScannerError;

use super::{driver_error, properties};

const SOURCE_PREFIX: &str = "scanna:wia:duplex:";
const SIDE_SELECTION: u32 = FRONT_ONLY | BACK_ONLY | DUPLEX | ADVANCED_DUPLEX;

pub(super) fn source_id(name: &str) -> String {
    // WIA child item paths contain backslashes. Virtual IDs have none.
    let escaped = name.replace('%', "%25").replace('\\', "%5C");
    format!("{SOURCE_PREFIX}{escaped}")
}

pub(super) fn item_name(source_id: &str) -> Option<String> {
    let escaped = source_id.strip_prefix(SOURCE_PREFIX)?;
    if escaped.contains('\\') {
        return None;
    }
    Some(escaped.replace("%5C", "\\").replace("%25", "%"))
}

fn allows_duplex(mask: Option<u32>) -> bool {
    mask.is_some_and(|mask| mask & DUPLEX != 0)
}

pub(super) fn supported(storage: &IWiaPropertyStorage) -> bool {
    allows_duplex(
        properties::writable_flags(storage, WIA_IPS_DOCUMENT_HANDLING_SELECT)
            .ok()
            .flatten(),
    )
}

fn both_sides(value: u32) -> bool {
    value & SIDE_SELECTION == DUPLEX
}

fn with_both_sides(value: u32) -> u32 {
    (value & !SIDE_SELECTION) | DUPLEX
}

pub(super) fn enable(storage: &IWiaPropertyStorage) -> Result<(), ScannerError> {
    let property = WIA_IPS_DOCUMENT_HANDLING_SELECT;
    let mask = properties::writable_flags(storage, property)
        .map_err(driver_error("read duplex capabilities"))?;
    if !allows_duplex(mask) {
        return Err(ScannerError::SourceMissing);
    }
    let current = properties::integer(storage, property)
        .map_err(driver_error("read the current feeder mode"))? as u32;
    if both_sides(current) {
        return Ok(());
    }
    properties::write_int(storage, property, with_both_sides(current) as i32)
        .map_err(driver_error("enable two-sided scanning"))?;
    let value = properties::integer(storage, property)
        .map_err(driver_error("read the selected feeder mode"))?;
    if !both_sides(value as u32) {
        return Err(driver_error("select two-sided scanning")(Error::new(
            E_FAIL,
            "The scanner retained a different document handling mode",
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Devices::ImageAcquisition::{
        AUTO_ADVANCE, BACK_FIRST, FEEDER, FRONT_FIRST,
    };

    #[test]
    fn native_and_duplex_source_ids_are_distinct_and_round_trip() {
        for name in [
            r"0000\Root\ADF",
            r"scanna:wia:duplex:\Root\Chargeur %5C %25 / é",
        ] {
            assert!(item_name(name).is_none());
            assert_eq!(item_name(&source_id(name)).as_deref(), Some(name));
        }
    }

    #[test]
    fn requires_advertised_basic_duplex() {
        for mask in [None, Some(FRONT_ONLY), Some(ADVANCED_DUPLEX | FRONT_ONLY)] {
            assert!(!allows_duplex(mask));
        }
        assert!(allows_duplex(Some(FRONT_ONLY | DUPLEX)));
    }

    #[test]
    fn readback_accepts_page_order_but_requires_both_sides() {
        assert!(both_sides(DUPLEX));
        assert!(both_sides(DUPLEX | FRONT_FIRST));
        for mode in [
            FRONT_ONLY,
            ADVANCED_DUPLEX,
            DUPLEX | FRONT_ONLY,
            DUPLEX | BACK_ONLY,
        ] {
            assert!(!both_sides(mode));
        }
    }

    #[test]
    fn selecting_duplex_keeps_feeder_order_and_advance_flags() {
        for order in [FRONT_FIRST, BACK_FIRST] {
            let feeder_settings = FEEDER | order | AUTO_ADVANCE;
            for sides in [FRONT_ONLY, BACK_ONLY, ADVANCED_DUPLEX, DUPLEX] {
                assert_eq!(
                    with_both_sides(feeder_settings | sides),
                    feeder_settings | DUPLEX
                );
            }
        }
    }
}

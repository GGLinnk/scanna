use super::defaults::PREFIX;
use windows::Win32::Devices::ImageAcquisition::{
    AUTO_ADVANCE, BACK_FIRST, BACK_ONLY, DUP, DUPLEX, FEED, FEEDER, FLAT, FLATBED, FRONT_FIRST,
    FRONT_ONLY, PREFEED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Platen,
    Feeder,
    Duplex,
}

impl Mode {
    pub(super) fn available(self, caps: u32) -> bool {
        match self {
            Self::Platen => caps & (FEED | FLAT) == 0 || caps & FLAT != 0,
            Self::Feeder => caps & FEED != 0,
            Self::Duplex => caps & (FEED | DUP) == FEED | DUP,
        }
    }

    /// WIA_DPS_PAGES counts faces, even when both belong to the same sheet.
    pub(super) fn faces_per_sheet(self) -> Option<i32> {
        match self {
            Self::Platen => None,
            Self::Feeder => Some(1),
            Self::Duplex => Some(2),
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Platen => "Flatbed",
            Self::Feeder => "Document feeder",
            Self::Duplex => "Document feeder (two-sided)",
        }
    }

    pub(super) fn id(self, item: &str) -> String {
        let kind = match self {
            Self::Platen => "flatbed",
            Self::Feeder => "feeder",
            Self::Duplex => "duplex",
        };
        format!("{PREFIX}{kind}:{item}")
    }

    pub(super) fn parse(selection: &str) -> Option<(Self, &str)> {
        let (kind, item) = selection.strip_prefix(PREFIX)?.split_once(':')?;
        let mode = match kind {
            "flatbed" => Self::Platen,
            "feeder" => Self::Feeder,
            "duplex" => Self::Duplex,
            _ => return None,
        };
        (!item.is_empty()).then_some((mode, item))
    }

    pub(super) fn selection(self, current: u32) -> u32 {
        let advance = current & (AUTO_ADVANCE | PREFEED);
        match self {
            Self::Platen => FLATBED,
            Self::Feeder => FEEDER | advance,
            Self::Duplex => FEEDER | DUPLEX | advance | (current & (FRONT_FIRST | BACK_FIRST)),
        }
    }

    pub(super) fn matches(self, selected: u32) -> bool {
        selected & (FLATBED | FEEDER | DUPLEX | BACK_ONLY) == self.selection(0)
            && (self != Self::Duplex || selected & FRONT_ONLY == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_feeder_requests_whole_sheets_in_face_units() {
        assert_eq!(Mode::Platen.faces_per_sheet(), None);
        assert_eq!(Mode::Feeder.faces_per_sheet(), Some(1));
        assert_eq!(Mode::Duplex.faces_per_sheet(), Some(2));
    }

    #[test]
    fn legacy_ids_keep_full_paths_and_require_both_feeder_and_duplex() {
        let path = r"device:2\0001";
        for mode in [Mode::Platen, Mode::Feeder, Mode::Duplex] {
            assert_eq!(Mode::parse(&mode.id(path)), Some((mode, path)));
        }
        assert!(!Mode::Duplex.available(DUP));
        assert!(Mode::Duplex.available(FEED | FLAT | DUP));
        let duplex = Mode::Duplex.selection(FEEDER | AUTO_ADVANCE | BACK_FIRST);
        assert!(Mode::Duplex.matches(duplex));
        assert_eq!(Mode::Feeder.selection(duplex), FEEDER | AUTO_ADVANCE);
        assert!(!Mode::Feeder.matches(duplex));
        assert!(!Mode::Duplex.matches(duplex | FRONT_ONLY));
        assert!(!Mode::Feeder.matches(FEEDER | BACK_ONLY));
        assert_eq!(Mode::Platen.selection(duplex), FLATBED);
    }
}

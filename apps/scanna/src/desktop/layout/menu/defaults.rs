use super::{Command::*, Entry, Key, egui};

pub(super) const MENUS: [(&str, Key, &[Entry]); 6] = [
    (
        "File",
        Key::F,
        &[
            ("Open images…", Key::O, Open),
            ("Scan with page copies…", Key::C, PageCopies),
            ("Export…", Key::E, Export),
            ("Export searchable PDF…", Key::B, Searchable),
            ("Export text…", Key::T, Text),
            ("Save to profile folder", Key::S, SaveToProfile),
            ("Export by group…", Key::G, ExportGroups),
            ("Protect PDF…", Key::D, Protect),
            ("Print…", Key::P, Print),
            ("Profiles and devices", Key::R, Profiles),
            ("Quit", Key::Q, Quit),
        ],
    ),
    (
        "Edit",
        Key::E,
        &[
            ("Undo", Key::U, Undo),
            ("Redo", Key::R, Redo),
            ("Select all", Key::A, SelectAll),
            ("Select pages…", Key::P, SelectPages),
            ("Select group…", Key::S, SelectGroup),
            ("Extend backward", Key::B, ExtendBack),
            ("Extend forward", Key::F, ExtendForward),
            ("Clear selection", Key::C, Clear),
            ("Group selection…", Key::G, Group),
            ("Ungroup", Key::N, Ungroup),
            ("Remove selection", Key::M, Remove),
        ],
    ),
    (
        "Scan",
        Key::S,
        &[
            ("Scan now", Key::N, Scan),
            ("Preview bed", Key::P, Preview),
            ("Scan area…", Key::E, ScanArea),
            ("Start series", Key::S, Series),
            ("Change next group…", Key::G, NextGroup),
            ("Pause timer", Key::T, Timer),
            ("Finish series", Key::F, Finish),
            ("Cancel scan", Key::C, Cancel),
            ("Turn backs 180°", Key::B, RotateBacks),
            ("Skip blank backs", Key::K, SkipBlankBacks),
            ("Refresh scanners", Key::R, Refresh),
            ("Find AirScan devices", Key::A, Network),
            ("Use image as scanner…", Key::I, ImageSource),
            ("Use sample scanner", Key::U, Sample),
        ],
    ),
    (
        "Page",
        Key::P,
        &[
            ("Rotate left", Key::L, Left),
            ("Rotate right", Key::R, Right),
            ("Rotate 180°", Key::O, HalfTurn),
            (
                "Use portrait",
                Key::U,
                Orient(scanna::PageOrientation::Portrait),
            ),
            (
                "Use landscape",
                Key::D,
                Orient(scanna::PageOrientation::Landscape),
            ),
            ("Turn selected backs 180°", Key::K, SelectedBacks),
            ("Frame book spread", Key::B, Book),
            ("Next area", Key::N, NextArea),
            ("Split into pages", Key::G, Split),
            ("Move earlier", Key::E, Earlier),
            ("Move later", Key::M, Later),
            ("Move pages…", Key::P, Place),
            ("Insert scan after", Key::I, Insert),
            ("Rescan page", Key::S, Rescan),
        ],
    ),
    (
        "Tools",
        Key::T,
        &[
            ("Adjustments", Key::A, Process),
            ("Tone curve", Key::C, Curve),
            ("Histogram…", Key::H, Histogram),
            ("Apply selection", Key::Y, Apply),
            ("Read text", Key::T, Read),
            ("Analyze page", Key::Z, Analyze),
            ("Select blank backs", Key::K, SelectBlankBacks),
        ],
    ),
    (
        "View",
        Key::V,
        &[
            ("Fit to view", Key::F, Fit),
            ("Scanner bed", Key::S, Bed),
            ("Current page", Key::C, Page),
            ("Go to page", Key::G, GoToPage),
            ("First page", Key::I, FirstPage),
            ("Previous page", Key::P, Previous),
            ("Next page", Key::N, Next),
            ("Last page", Key::A, LastPage),
            ("Operation details", Key::E, Details),
            (
                "System theme",
                Key::Y,
                Appearance(egui::ThemePreference::System),
            ),
            (
                "Light theme",
                Key::L,
                Appearance(egui::ThemePreference::Light),
            ),
            (
                "Dark theme",
                Key::D,
                Appearance(egui::ThemePreference::Dark),
            ),
        ],
    ),
];

pub(in crate::desktop::layout) const CONTROL_WIDTH: f32 = 44.;
pub(super) const TITLE_ITEM_GAP: f32 = 2.;
pub(super) const BRAND_INSET: f32 = 10.;
pub(super) const BRAND_MARK_SIZE: f32 = 24.;
pub(super) const BRAND_MARK_GAP: f32 = 4.;
pub(super) const BRAND_MENU_GAP: f32 = 16.;
pub(super) const TITLE_TEXT_PADDING: f32 = 12.;
pub(super) const MNEMONIC_WEIGHT: f32 = 1.;
pub(super) const LIGHT_UNAVAILABLE_OPACITY: f32 = 0.80;
pub(super) const MENU_WIDTH: f32 = 388.;
pub(super) const MENU_INSET: i8 = 8;
pub(super) const SECTION_WIDTH: f32 = 116.;
pub(super) const SECTION_TEXT_INSET: f32 = 12.;
pub(super) const SECTION_GAP: f32 = 8.;
pub(super) const SECTION_PADDING_MIN: f32 = 3.;
pub(super) const SECTION_PADDING_MAX: f32 = 12.;
pub(super) const ROW_HEIGHT_STEP: f32 = 4.;
pub(super) const ROW_HEIGHT_MAX: f32 = 44.;
pub(super) const MENU_TEXT_PADDING: f32 = 16.;
pub(super) const MENU_ACCELERATOR_GAP: f32 = 56.;
pub(super) const ICON_SIZE: f32 = 11.;
pub(super) const RESIZE_EDGE: f32 = 5.;
pub(super) const CORNER: f32 = 10.;

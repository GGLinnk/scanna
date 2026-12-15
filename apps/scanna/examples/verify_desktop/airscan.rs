//! Check a four-face transfer, scan limits, driver settings and export quality.

use super::{PROFILES, Scenario, check_center, service};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};

const SCANNER_INFO_X: f32 = 115.;
const SCANNER_INFO_COMPACT_Y: f32 = 163.;
const SCANNER_INFO_Y: f32 = 177.;

impl Scenario {
    fn check_missing_source(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        use scanna::DuplexBack;
        match self.source_step {
            0 => {
                ensure!(
                    self.workspace.configure_feeder_series("duplex-2", 0, None),
                    "Missing original duplex mode"
                );
                ensure!(self.workspace.set_duplex_back(DuplexBack::Rotate180));
                ensure!(self.workspace.set_skip_blank_backs(true));
            }
            1 => self.capture(ctx, "source-confirmed", ViewportId::ROOT),
            2 => ensure!(self.workspace.refresh_sources(ctx)),
            3 => {
                ensure!(
                    !self.workspace.set_duplex_back(DuplexBack::AsScanned),
                    "Changed resolution left a feeder selected"
                );
                self.capture(ctx, "source-unavailable", ViewportId::ROOT);
            }
            4 => self.send_main(input, command, Key::N),
            5 => {
                ensure!(self.workspace.document().pages().is_empty());
                let y = if self.compact {
                    SCANNER_INFO_COMPACT_Y
                } else {
                    SCANNER_INFO_Y
                };
                input
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(SCANNER_INFO_X, y)));
            }
            6 => self.capture(ctx, "source-explanation", ViewportId::ROOT),
            7 => self.send_main(input, Modifiers::NONE, Key::Escape),
            8 => self.capture(ctx, "source-dismissed", ViewportId::ROOT),
            9 => {
                input.events.push(egui::Event::PointerGone);
                ensure!(self.workspace.refresh_sources(ctx));
                return Ok(true);
            }
            _ => anyhow::bail!("Unexpected source recovery step"),
        }
        self.source_step += 1;
        Ok(false)
    }

    pub(super) fn check_airscan(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        match self.step {
            3 => {
                if !self.check_missing_source(ctx, input, command)? {
                    return Ok(false);
                }
            }
            4 => {
                ensure!(self.workspace.document().pages().is_empty());
                ensure!(self.workspace.duplex_back() == scanna::DuplexBack::Rotate180);
                ensure!(self.workspace.skips_blank_backs());
                ensure!(
                    self.workspace.set_skip_blank_backs(true),
                    "Feeder did not recover"
                );
            }
            5 => self.capture(ctx, "source-restored", ViewportId::ROOT),
            6 => ensure!(
                self.workspace.configure_feeder_series("duplex-3", 0, None),
                "Missing 16-bit grayscale duplex mode"
            ),
            7 => self.send_main(input, command | Modifiers::SHIFT, Key::U),
            8 => {
                ensure!(
                    self.workspace.duplex_back() == scanna::DuplexBack::Rotate180,
                    "Back rotation shortcut failed"
                );
                self.capture(ctx, "airscan-gray", ViewportId::ROOT);
            }
            9 => self.send_main(input, command, Key::N),
            10 => {
                service::check(self.workspace.document().pages(), 16);
                self.capture(ctx, "airscan-pages", ViewportId::ROOT);
            }
            11 => self.send_main(input, Modifiers::NONE, Key::PageDown),
            12 => {
                ensure!(
                    self.workspace.document().selection() == Some(1),
                    "Expected the first back"
                );
                self.send_main(input, Modifiers::ALT, Key::P);
            }
            13 => self.capture(ctx, "page-turn-menu", ViewportId::ROOT),
            14 => self.send_main(input, Modifiers::NONE, Key::O),
            15 | 18 => {
                let pages = self.workspace.document().pages();
                let mut expected = pages.to_vec();
                expected[1].rotate_half_turn();
                service::check(&expected, 16);
                if self.step == 15 {
                    self.capture(ctx, "back-turned", ViewportId::ROOT);
                }
            }
            16 | 19 | 22 => self.send_main(input, command, Key::Z),
            17 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::Num2);
            }
            20 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::R);
            }
            21 => {
                let pages = self.workspace.document().pages();
                let [width, height] = pages[0].dimensions();
                ensure!(
                    pages[1].dimensions() == [height, width],
                    "Expected a portrait back"
                );
                self.capture(ctx, "mixed-orientation", ViewportId::ROOT);
            }
            23 => {
                service::check(self.workspace.document().pages(), 16);
                ensure!(
                    self.workspace.document().selection() == Some(1),
                    "Undo moved the focus"
                );
                self.send_main(input, command, Key::End);
            }
            24 => {
                ensure!(
                    self.workspace.document().selection() == Some(3),
                    "Expected last page"
                );
                self.send_main(input, command, Key::Home);
            }
            25 => {
                ensure!(
                    self.workspace.document().selection() == Some(0),
                    "Expected first page"
                );
                self.send_main(input, Modifiers::ALT, Key::V);
            }
            26 => self.capture(ctx, "page-navigation-menu", ViewportId::ROOT),
            27 => self.send_main(input, Modifiers::NONE, Key::G),
            28 => self.capture(ctx, "page-number", ViewportId::ROOT),
            29 => input.events.push(egui::Event::Text("5".into())),
            30 | 34 => self.send_main(input, Modifiers::NONE, Key::Enter),
            31 => {
                ensure!(
                    self.workspace.document().selection() == Some(0),
                    "Invalid page accepted"
                );
                self.capture(ctx, "page-error", ViewportId::ROOT);
            }
            32 => input.events.push(egui::Event::Text("3".into())),
            33 => ensure!(
                self.workspace.document().selection() == Some(0),
                "Jump before Enter"
            ),
            35 => {
                ensure!(
                    self.workspace.document().selection() == Some(2),
                    "Expected third page"
                );
                self.capture(ctx, "page-jump", ViewportId::ROOT);
            }
            36 => {
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, command, Key::Comma);
            }
            37 => {
                check_center(input, PROFILES)?;
                self.send_to(PROFILES, Modifiers::ALT, Key::W);
            }
            38 => self.capture(ctx, "airscan-timeouts", ViewportId::from_hash_of(PROFILES)),
            39 | 43 | 46 => self.send_to(PROFILES, command, Key::A),
            40 => self.enter_text(PROFILES, "0"),
            41 | 48 => self.send_to(PROFILES, Modifiers::NONE, Key::Enter),
            42 => {
                ensure!(
                    scanna::AirScanTimeouts::current() == scanna::AirScanTimeouts::DEFAULT,
                    "Zero changed the active AirScan limits"
                );
                self.capture(ctx, "airscan-invalid", ViewportId::from_hash_of(PROFILES));
                self.send_to(PROFILES, Modifiers::ALT, Key::W);
            }
            44 => self.enter_text(PROFILES, "75"),
            45 => self.send_to(PROFILES, Modifiers::NONE, Key::Tab),
            47 => self.enter_text(PROFILES, "135"),
            49 => {
                let active = scanna::AirScanTimeouts::current();
                ensure!(
                    (active.header_seconds.get(), active.page_seconds.get()) == (75, 135),
                    "Unexpected AirScan limits {active:?}"
                );
                self.capture(ctx, "airscan-applied", ViewportId::from_hash_of(PROFILES));
            }
            50 => self.send_to(PROFILES, Modifiers::ALT, Key::Q),
            51 => {
                check_center(input, PROFILES)?;
                ensure!(
                    self.workspace.export_settings().jpeg_xl_quality.is_none(),
                    "JPEG XL started with loss"
                );
                self.capture(ctx, "jxl-quality", ViewportId::from_hash_of(PROFILES));
            }
            52 => self.send_to(PROFILES, Modifiers::NONE, Key::ArrowLeft),
            53 => {
                ensure!(
                    self.workspace.export_settings().jpeg_xl_quality == Some(99),
                    "JPEG XL did not step down"
                );
                self.capture(ctx, "jxl-lossy", ViewportId::from_hash_of(PROFILES));
            }
            54 | 58 => self.send_to(PROFILES, Modifiers::ALT, Key::J),
            55 => {
                let settings = self.workspace.export_settings();
                ensure!(
                    settings.jpeg_quality == Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY)
                        && settings.jpeg_xl_quality == Some(99),
                    "JPEG changed JPEG XL"
                );
                self.capture(ctx, "quality-both", ViewportId::from_hash_of(PROFILES));
            }
            56 => self.send_to(PROFILES, Modifiers::ALT, Key::X),
            57 => {
                let settings = self.workspace.export_settings();
                ensure!(
                    settings.jpeg_xl_quality.is_none()
                        && settings.jpeg_quality
                            == Some(scanna::ExportSettings::DEFAULT_JPEG_QUALITY),
                    "Reset changed JPEG"
                );
                self.capture(ctx, "quality-restored", ViewportId::from_hash_of(PROFILES));
            }
            59 | 64 | 69 | 77 => self.send_to(PROFILES, Modifiers::ALT, Key::M),
            60 => {
                let profile = ViewportId::from_hash_of(PROFILES);
                let bounds = |id| {
                    let info = input.viewports.get(&id)?;
                    let pixels = info.native_pixels_per_point.unwrap_or(1.);
                    let rect = info.outer_rect.or(info.inner_rect)?;
                    Some(egui::Rect::from_min_max(
                        rect.min * pixels,
                        rect.max * pixels,
                    ))
                };
                if let (Some(parent), Some(child)) = (bounds(ViewportId::ROOT), bounds(profile)) {
                    println!("Device settings bounds {child:?} within {parent:?}");
                    ensure!(
                        parent.expand(1.).contains_rect(child),
                        "Profile window extends outside its parent"
                    );
                }
                self.capture(ctx, "sane-limit", profile);
                self.send_to(PROFILES, command, Key::A);
            }
            61 => self.enter_text(PROFILES, "0"),
            62 | 67 => self.send_to(PROFILES, Modifiers::NONE, Key::Enter),
            63 => {
                ensure!(
                    scanna::SanePageLimit::current() == scanna::SanePageLimit::DEFAULT,
                    "Zero changed the active SANE page limit"
                );
                self.capture(ctx, "sane-invalid", ViewportId::from_hash_of(PROFILES));
            }
            65 | 70 | 74 | 78 | 87 | 90 | 106 | 109 => self.send_to(PROFILES, command, Key::A),
            66 => self.enter_text(PROFILES, "768"),
            68 => {
                check_center(input, PROFILES)?;
                ensure!(
                    scanna::SanePageLimit::current().mebibytes.get() == 768,
                    "The valid SANE limit did not apply"
                );
                let active = scanna::AirScanTimeouts::current();
                ensure!(
                    (active.header_seconds.get(), active.page_seconds.get()) == (75, 135),
                    "The SANE limit changed the AirScan settings"
                );
                self.capture(ctx, "sane-applied", ViewportId::from_hash_of(PROFILES));
            }
            71 => self.enter_text(PROFILES, "0"),
            72 | 76 | 80 | 92 | 111 => self.send_to(PROFILES, Modifiers::ALT, Key::Q),
            73 => {
                ensure!(
                    scanna::SanePageLimit::current().mebibytes.get() == 768,
                    "Changing tabs applied an invalid SANE limit"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::W);
            }
            75 => self.enter_text(PROFILES, "90"),
            79 => self.enter_text(PROFILES, "704"),
            81 => {
                let active = scanna::AirScanTimeouts::current();
                ensure!(
                    (active.header_seconds.get(), active.page_seconds.get()) == (90, 135),
                    "A shortcut lost the AirScan edit"
                );
                ensure!(
                    scanna::SanePageLimit::current().mebibytes.get() == 704,
                    "A shortcut lost the SANE edit"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::S);
            }
            82 => {
                check_center(input, PROFILES)?;
                self.capture(ctx, "scan-limits", ViewportId::from_hash_of(PROFILES));
                self.send_to(PROFILES, command, Key::A);
            }
            83 => self.enter_text(PROFILES, "0"),
            84 => self.send_to(PROFILES, Modifiers::NONE, Key::Enter),
            85 => {
                ensure!(
                    scanna::ScanLimits::current() == scanna::ScanLimits::DEFAULT,
                    "Zero changed the active scan limits"
                );
                self.capture(
                    ctx,
                    "scan-limits-invalid",
                    ViewportId::from_hash_of(PROFILES),
                );
            }
            86 => self.send_to(PROFILES, Modifiers::ALT, Key::S),
            88 => self.enter_text(PROFILES, "24"),
            89 => self.send_to(PROFILES, Modifiers::NONE, Key::Tab),
            91 => self.enter_text(PROFILES, "512"),
            93 => {
                let active = scanna::ScanLimits::current();
                ensure!(
                    (active.sides.get(), active.mebibytes.get()) == (24, 512),
                    "A shortcut lost the scan limits {active:?}"
                );
                ensure!(
                    scanna::SanePageLimit::current().mebibytes.get() == 704
                        && scanna::AirScanTimeouts::current().header_seconds.get() == 90,
                    "Editing scan limits changed an unrelated driver setting"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::S);
            }
            94 => {
                check_center(input, PROFILES)?;
                self.capture(
                    ctx,
                    "scan-limits-applied",
                    ViewportId::from_hash_of(PROFILES),
                );
            }
            95 | 105 => self.send_to(PROFILES, Modifiers::ALT, Key::U),
            96 => {
                check_center(input, PROFILES)?;
                self.capture(ctx, "page-limits", ViewportId::from_hash_of(PROFILES));
                self.send_to(PROFILES, command, Key::A);
            }
            97 => self.enter_text(PROFILES, "0"),
            98 => self.send_to(PROFILES, Modifiers::NONE, Key::Enter),
            99 => {
                ensure!(
                    scanna::PageLimits::current() == scanna::PageLimits::DEFAULT,
                    "Zero changed the page limits"
                );
                self.capture(
                    ctx,
                    "page-limits-invalid",
                    ViewportId::from_hash_of(PROFILES),
                );
            }
            100 => {
                let id = ViewportId::from_hash_of(PROFILES);
                let height = input
                    .viewports
                    .get(&id)
                    .and_then(|view| view.inner_rect)
                    .ok_or_else(|| anyhow::anyhow!("Profile window has no bounds"))?
                    .height();
                let point = egui::pos2(31., height - 72.);
                *self.child_key.lock().unwrap() = Some((id, egui::Event::PointerMoved(point)));
            }
            101 => self.capture(ctx, "limit-explanation", ViewportId::from_hash_of(PROFILES)),
            102 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            103 => {
                check_center(input, PROFILES)?;
                ensure!(
                    scanna::PageLimits::current() == scanna::PageLimits::DEFAULT,
                    "Dismissal applied an invalid value"
                );
                self.capture(ctx, "limit-dismissed", ViewportId::from_hash_of(PROFILES));
            }
            104 => {
                *self.child_key.lock().unwrap() =
                    Some((ViewportId::from_hash_of(PROFILES), egui::Event::PointerGone));
            }
            107 => self.enter_text(PROFILES, "64000000"),
            108 => self.send_to(PROFILES, Modifiers::NONE, Key::Tab),
            110 => self.enter_text(PROFILES, "12000000"),
            112 => {
                let active = scanna::PageLimits::current();
                ensure!(
                    (active.bytes.get(), active.pixels.get()) == (64_000_000, 12_000_000),
                    "Page settings lost on tab change {active:?}"
                );
                let scan = scanna::ScanLimits::current();
                ensure!(
                    (scan.sides.get(), scan.mebibytes.get()) == (24, 512),
                    "Page settings changed the scan limits"
                );
                self.send_to(PROFILES, Modifiers::ALT, Key::U);
            }
            113 => {
                check_center(input, PROFILES)?;
                self.capture(
                    ctx,
                    "page-limits-applied",
                    ViewportId::from_hash_of(PROFILES),
                );
            }
            114 => {
                *self.child_key.lock().unwrap() = Some((
                    ViewportId::from_hash_of(PROFILES),
                    egui::Event::ModifiersChanged(Modifiers::ALT),
                ));
            }
            115 => self.capture(ctx, "access-letters", ViewportId::from_hash_of(PROFILES)),
            116 => self.send_to(PROFILES, Modifiers::NONE, Key::Escape),
            117 => {
                ensure!(
                    !input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(PROFILES)),
                    "Settings stayed open after Escape"
                );
                service::check(self.workspace.document().pages(), 16);
                self.send_main(input, Modifiers::NONE, Key::F6);
            }
            118 => input.events.push(egui::Event::Text("5".into())),
            119 => self.send_main(input, Modifiers::NONE, Key::Enter),
            120 => self.send_main(input, Modifiers::NONE, Key::Tab),
            121 => {
                ensure!(
                    self.workspace.document().selection() == Some(2),
                    "Inspecting the error changed the selected page"
                );
                self.capture(ctx, "page-explanation", ViewportId::ROOT);
            }
            122 => {
                return self.finish_captures();
            }
            _ => anyhow::bail!("Unexpected AirScan step"),
        }
        self.step += 1;
        Ok(false)
    }
}

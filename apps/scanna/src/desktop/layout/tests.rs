use super::TITLE_HEIGHT;
use std::collections::BTreeMap;

use eframe::egui::{self, Event, Pos2, Rect};

use crate::{
    desktop::{MIN_WINDOW_SIZE, Workspace, theme},
    document::{ExportFormat, Page, PaperFormat},
};

pub(super) fn tool_labels(
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
    content: impl FnMut(&mut egui::Ui),
) -> BTreeMap<String, egui::Rect> {
    tool_frame(context, scale, size, vec![], content)
}

/// Move the pointer onto a visible indicator and check that its entire explanation fits.
pub(super) fn check_explanation(
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
    icon: Rect,
    message: &str,
    mut content: impl FnMut(&mut egui::Ui),
) {
    let pointer = Event::PointerMoved(icon.center());
    tool_frame(context, scale, size, vec![pointer.clone()], &mut content);
    tool_frame(context, scale, size, vec![pointer.clone()], &mut content);
    let shown = tool_frame(context, scale, size, vec![pointer], &mut content);
    assert!(
        shown.contains_key(message),
        "Missing explanation {message} at {scale} in {size:?}. Visible labels {shown:?}"
    );
    tool_frame(context, scale, size, vec![Event::PointerGone], &mut content);
}

fn tool_frame(
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
    events: Vec<Event>,
    content: impl FnMut(&mut egui::Ui),
) -> BTreeMap<String, egui::Rect> {
    let margin = 2. * f32::from(theme::PADDING);
    let extent = egui::vec2(size[0] - margin, size[1] - margin - TITLE_HEIGHT);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, extent);
    let mut input = egui::RawInput {
        events,
        screen_rect: Some(screen),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    let frame = context.run_ui(input, content);
    let labels = frame
        .shapes
        .iter()
        .filter_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return None;
            };
            let visible = screen.intersect(clipped.clip_rect).expand(1.);
            visible.contains_rect(text.visual_bounding_rect()).then(|| {
                (
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )
            })
        })
        .collect();
    frame.drop_without_applying_deltas();
    labels
}

fn render(
    workspace: &mut Workspace,
    ctx: &egui::Context,
    events: Vec<Event>,
) -> BTreeMap<String, Rect> {
    render_at(workspace, ctx, events, 1.0)
}

fn render_at(
    workspace: &mut Workspace,
    ctx: &egui::Context,
    events: Vec<Event>,
    scale: f32,
) -> BTreeMap<String, Rect> {
    let output = workspace_frame(workspace, ctx, events, scale, MIN_WINDOW_SIZE);
    visible_labels(output, MIN_WINDOW_SIZE)
}

fn workspace_frame(
    workspace: &mut Workspace,
    ctx: &egui::Context,
    events: Vec<Event>,
    scale: f32,
    size: [f32; 2],
) -> egui::FullOutput {
    let screen = Rect::from_min_size(Pos2::ZERO, size.into());
    let mut input = egui::RawInput {
        screen_rect: Some(screen),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    ctx.run_ui(input, |ui| super::draw(workspace, ui))
}

fn visible_labels(output: egui::FullOutput, size: [f32; 2]) -> BTreeMap<String, Rect> {
    let screen = Rect::from_min_size(Pos2::ZERO, size.into());
    let labels = output
        .shapes
        .iter()
        .filter_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return None;
            };
            // Ink bounds include descenders. Alignment uses the full line box.
            let bounds = text.visual_bounding_rect();
            let line = text.galley.rect.translate(text.pos.to_vec2());
            let visible = screen.intersect(clipped.clip_rect).expand(1.0);
            visible
                .contains_rect(bounds)
                .then(|| (text.galley.text().to_owned(), line))
        })
        .collect();
    output.drop_without_applying_deltas();
    labels
}

#[test]
fn compact_workspace_exposes_scan_controls_and_accepts_a_file_format_before_import() {
    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let mut workspace = Workspace::empty();
    render(&mut workspace, &ctx, vec![]);
    let controls = render(&mut workspace, &ctx, vec![]);
    for label in [
        "Capture",
        "Profiles",
        "Adjust",
        "Scanner",
        "Source",
        "Preview scan",
        "Scan",
        "Scan series",
        "File format",
        "PDF",
        "TIFF",
        "PNG",
        "JPEG",
        "Export",
        "Print",
    ] {
        assert!(
            controls.contains_key(label),
            "{label} is outside the visible workspace: {controls:?}"
        );
    }

    click(&mut workspace, &ctx, controls["TIFF"]);
    assert!(workspace.export_format == ExportFormat::Tiff);
    click(&mut workspace, &ctx, controls["PNG"]);
    assert!(workspace.export_format == ExportFormat::Png);
}

fn click(workspace: &mut Workspace, ctx: &egui::Context, target: Rect) {
    click_at(workspace, ctx, target, 1.);
}

fn click_at(workspace: &mut Workspace, ctx: &egui::Context, target: Rect, scale: f32) {
    let pos = target.center();
    for pressed in [true, false] {
        render_at(
            workspace,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            scale,
        );
    }
}

#[test]
fn the_orientation_choices_fit_between_the_heading_and_the_preview_tabs() {
    for size in [MIN_WINDOW_SIZE, crate::desktop::WINDOW_SIZE] {
        for appearance in [egui::Theme::Light, egui::Theme::Dark] {
            for scale in [1., 1.25, 1.5, 2.] {
                let ctx = egui::Context::default();
                ctx.set_theme(appearance);
                theme::configure(&ctx);
                let mut workspace = Workspace::empty();
                let pages = [(60, 90), (90, 60)].map(|(width, height)| {
                    Page::from_image(
                        image::DynamicImage::new_luma8(width, height),
                        "Receipt".into(),
                    )
                    .unwrap()
                });
                workspace.document.append(pages.into());
                workspace.select(0, &ctx);
                workspace.select_all();
                let mut render = || {
                    visible_labels(
                        workspace_frame(&mut workspace, &ctx, vec![], scale, size),
                        size,
                    )
                };
                render();
                let labels = render();
                let row = [
                    "Preview",
                    "Portrait",
                    "Landscape",
                    "Mixed",
                    "Scanner bed",
                    "Page 1",
                ];
                let mut previous = labels[row[0]];
                assert!((previous.center().y - labels["Capture"].center().y).abs() <= 1.);
                for label in &row[1..] {
                    let rect = labels.get(*label).unwrap_or_else(|| {
                        panic!("Missing {label} at {size:?} and {scale}: {labels:?}")
                    });
                    assert!(
                        rect.left() - previous.right() >= theme::ITEM_SPACE,
                        "{label}: {previous:?} {rect:?}"
                    );
                    assert!(
                        (rect.center().y - labels["Portrait"].center().y).abs() <= 1.,
                        "{label}: {rect:?} {:?}",
                        labels["Portrait"]
                    );
                    previous = *rect;
                }
            }
        }
    }
}

#[test]
fn compact_workspace_keeps_the_selected_page_and_its_editing_tools_in_view() {
    let ctx = egui::Context::default();
    theme::configure(&ctx);
    let mut workspace = Workspace::empty();
    let pages = ["Front", "Back"].map(|name| {
        Page::from_image(image::DynamicImage::new_rgb8(60, 90), name.to_owned()).unwrap()
    });
    workspace.document.append(pages.into());
    workspace.select(1, &ctx);
    render(&mut workspace, &ctx, vec![]);
    let controls = render(&mut workspace, &ctx, vec![]);
    for label in [
        "Pages",
        "Page actions",
        "2   Back",
        "Paper size",
        "Crop",
        "Reset crop",
        "Zoom",
        "+",
        "Fit",
    ] {
        assert!(
            controls.contains_key(label),
            "{label} is outside the visible workspace: {controls:?}"
        );
    }

    let percent = |labels: &BTreeMap<String, Rect>| {
        labels
            .keys()
            .find_map(|label| label.strip_suffix('%')?.parse::<u32>().ok())
            .unwrap()
    };
    click(&mut workspace, &ctx, controls["+"]);
    let zoomed = render(&mut workspace, &ctx, vec![]);
    assert!(percent(&zoomed) > percent(&controls));
    click(&mut workspace, &ctx, zoomed["Fit"]);
    assert_eq!(
        percent(&render(&mut workspace, &ctx, vec![])),
        percent(&controls)
    );

    let format = controls[workspace.paper_format().label()];
    click(&mut workspace, &ctx, format);
    let choices = render(&mut workspace, &ctx, vec![]);
    click(&mut workspace, &ctx, choices["A4"]);
    assert_eq!(workspace.paper_format(), PaperFormat::A4);

    let controls = render(&mut workspace, &ctx, vec![]);
    click(&mut workspace, &ctx, controls["Page actions"]);
    let menu = render(&mut workspace, &ctx, vec![]);
    click(&mut workspace, &ctx, menu["Remove"]);
    assert_eq!(workspace.document.pages().len(), 1);
    let status = render(&mut workspace, &ctx, vec![]);
    click(&mut workspace, &ctx, status["Undo removal"]);
    assert_eq!(workspace.document.page().unwrap().name(), "Back");
}

#[test]
fn section_boundaries_and_active_tabs_never_cross_the_reading_area() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for size in [MIN_WINDOW_SIZE, crate::desktop::WINDOW_SIZE] {
            for scale in [1., 1.25, 1.5, 2.] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size.into())),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let output = context.run_ui(input, |ui| super::draw(&mut workspace, ui));
                let colors = theme::palette(&context);
                let mut active_tab = false;
                let mut tool_boundary = false;
                let mut pane_boundary = false;
                for item in &output.shapes {
                    if let egui::Shape::LineSegment {
                        points: [a, b],
                        stroke,
                    } = &item.shape
                    {
                        if a.y == b.y
                            && stroke.color == colors.accent
                            && a.distance(*b) > theme::FIELD_HEIGHT
                        {
                            active_tab = true;
                        }
                        if stroke.color == colors.divider {
                            if a.x == b.x {
                                if a.distance(*b) > theme::CONTROL_HEIGHT {
                                    pane_boundary = true;
                                    assert!(
                                        a.x >= super::COMPACT_SCANNER_WIDTH - 1.
                                            && a.x <= super::MAX_SCANNER_WIDTH + 1.
                                    );
                                } else {
                                    tool_boundary |= a.distance(*b) >= theme::SECTION_SPACE;
                                }
                            } else {
                                assert!(
                                    a.x.max(b.x) <= super::MAX_SCANNER_WIDTH,
                                    "Line crossing the reading area at {a:?} to {b:?} in {size:?} at {scale}"
                                );
                            }
                        }
                    }
                }
                assert!(tool_boundary, "No toolbar groups at {scale}");
                assert!(pane_boundary, "No pane boundary at {scale}");
                assert!(active_tab, "The active tab lost its underline at {scale}");
                output.drop_without_applying_deltas();
            }
        }
    }
}

#[test]
fn toolbar_and_capture_actions_share_a_visible_vertical_center() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            check_control_rows(appearance, scale);
        }
    }
}

fn check_control_rows(appearance: egui::Theme, scale: f32) {
    let context = egui::Context::default();
    context.set_theme(appearance);
    theme::configure(&context);
    let mut workspace = Workspace::empty();
    let device = crate::scanner::Scanner::sample();
    workspace.scanner.sources = crate::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    workspace.scanner.reset_for_source(0);
    render_at(&mut workspace, &context, vec![], scale);
    let labels = render_at(&mut workspace, &context, vec![], scale);
    assert_eq!(context.pixels_per_point(), scale);
    for row in [
        &[
            "Import images",
            "Print",
            "File format",
            "PDF",
            "TIFF",
            "PNG",
            "JPEG",
            "More",
            "Export",
        ][..],
        &["Capture", "Adjust", "Preview"],
        &["Resolution", "Color mode"],
        &["Group", "Delay", "Scans"],
        &["Optional", "Manual", "Any"],
        &["Profiles", "Preview scan"],
        &["Scan", "Scan series"],
    ] {
        let reference = labels[row[0]].center().y;
        for &label in row {
            let center = labels
                .get(label)
                .unwrap_or_else(|| panic!("{label} is clipped"))
                .center()
                .y;
            assert!(
                (center - reference).abs() <= 1.0,
                "{label} at {center}, expected {reference} with scale {scale}"
            );
        }
    }
    for label in [
        "Sample scanner",
        "Flatbed",
        "RGB",
        "Manual",
        "Optional",
        "Any",
    ] {
        assert!(
            labels.contains_key(label),
            "{label} unavailable in the compact layout"
        );
    }
    click_at(&mut workspace, &context, labels["Profiles"], scale);
    assert!(workspace.preferences.visible);
}

#[test]
fn long_page_titles_leave_the_menu_and_window_controls_visible() {
    let context = egui::Context::default();
    theme::configure(&context);
    let mut workspace = Workspace::empty();
    let name = format!("{}cover.png", "Expédition 2026 ".repeat(18));
    let page = Page::from_image(image::DynamicImage::new_rgb8(48, 32), name.clone()).unwrap();
    workspace.document.append(vec![page]);
    workspace.dirty = true;
    workspace.export_format = ExportFormat::SearchablePdf;
    let title = format!("•  {name}");
    for scale in [1.0, 1.25, 1.5, 2.0] {
        render_at(&mut workspace, &context, vec![], scale);
        let labels = render_at(&mut workspace, &context, vec![], scale);
        let caption = labels[&title];
        assert!(caption.left() > labels["View"].right());
        let buttons = 3. * super::menu::CONTROL_WIDTH;
        assert!(caption.right() < MIN_WINDOW_SIZE[0] - buttons);
        assert!((caption.center().y - labels["View"].center().y).abs() <= 1.);
        assert!(labels["File format"].right() < labels["PDF"].left());
        assert!(labels["PDF + OCR"].right() < labels["Export"].left());
    }
}

#[test]
fn discovery_errors_leave_the_source_and_actions_in_place() {
    use crate::desktop::workspace::Status;
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_theme(appearance);
        theme::configure(&ctx);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut workspace = Workspace::empty();
            let device = scanna::Scanner::sample();
            workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
            workspace.scanner.select_device(device);
            workspace.scanner.reset_for_source(0);
            render_at(&mut workspace, &ctx, vec![], scale);
            let normal = render_at(&mut workspace, &ctx, vec![], scale);
            workspace.scanner.status =
                Status::failure("Scanner discovery failed.", &scanna::ScannerError::Busy);
            let failed = render_at(&mut workspace, &ctx, vec![], scale);
            assert!(failed.contains_key("i"));
            assert!(!failed.contains_key("Scanner discovery failed."));
            workspace.scanner.status = Status::default();
            let restored = render_at(&mut workspace, &ctx, vec![], scale);
            for name in [
                "Scanner",
                "Refresh",
                "Sample scanner",
                "Source",
                "Flatbed",
                "Group",
                "Scan",
                "Scan series",
            ] {
                assert_eq!(
                    normal[name], failed[name],
                    "{name} moved on error at {scale}"
                );
                assert_eq!(
                    normal[name], restored[name],
                    "{name} moved on recovery at {scale}"
                );
            }
        }
    }
}

#[test]
fn the_recovery_message_fits_beside_details_in_a_compact_window() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_theme(appearance);
        theme::configure(&ctx);
        let mut workspace = Workspace::empty();
        workspace.status = crate::desktop::workspace::Status::scan_failure(
            &scanna::ScannerError::IncompleteDuplex,
            21,
            Some(true),
            Some(213),
        );
        for scale in [1., 1.25, 1.5, 2.] {
            render_at(&mut workspace, &ctx, vec![], scale);
            let labels = render_at(&mut workspace, &ctx, vec![], scale);
            let recovery = labels[&workspace.status.text];
            let details = labels["Details"];
            assert!(recovery.right() + theme::SECTION_SPACE <= details.left());
            assert!((details.center().y - recovery.center().y).abs() <= 1.);
            assert!(details.right() <= MIN_WINDOW_SIZE[0]);
        }
    }
}

#[test]
fn feeder_fields_fit_on_both_sides_of_the_height_breakpoint() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = Workspace::empty();
            let device = scanna::Scanner::sample();
            workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
            workspace.scanner.select_device(device);
            workspace.scanner.reset_for_source(0);
            assert!(workspace.configure_feeder_series(
                "duplex-mixed",
                60,
                std::num::NonZeroU32::new(2)
            ));
            for height in [
                MIN_WINDOW_SIZE[1],
                super::ROOMY_HEIGHT - 1.,
                super::ROOMY_HEIGHT,
                super::FEEDER_HEADING_MIN_WINDOW_HEIGHT - 1.,
                super::FEEDER_HEADING_MIN_WINDOW_HEIGHT,
                crate::desktop::WINDOW_SIZE[1],
            ] {
                let size = [MIN_WINDOW_SIZE[0], height];
                let mut frame = || workspace_frame(&mut workspace, &ctx, vec![], scale, size);
                frame().drop_without_applying_deltas();
                let output = frame();
                for label in ["All", "2", "60"] {
                    let center = output
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == label => {
                                Some(t.visual_bounding_rect().center())
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| panic!("Missing {label} at {height} and {scale}"));
                    let (field, clip) = output
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::Rect(r)
                                if r.rect.contains(center)
                                    && (r.rect.height() - theme::FIELD_HEIGHT).abs() <= 1. =>
                            {
                                Some((r.rect, s.clip_rect))
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| {
                            panic!("Missing field around {label} at {height} and {scale}")
                        });
                    assert!(
                        clip.contains_rect(field),
                        "{label} field {field:?} clipped by {clip:?} at {height} and {scale}"
                    );
                }
                output.drop_without_applying_deltas();
            }
        }
    }
}

#[test]
fn the_two_dither_modes_remain_distinct_beside_four_digit_resolutions() {
    use scanna::scanner::{Control, Values};

    let context = egui::Context::default();
    theme::configure(&context);
    let mut workspace = Workspace::empty();
    let device = scanna::Scanner::sample();
    workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
    workspace.scanner.select_device(device);
    let source = &mut workspace.scanner.sources[0];
    source.resolution = Some(Control {
        current: 1200,
        values: Values::List(vec![600, 1200]),
    });
    source.color = Some(Control {
        current: 1,
        values: Values::List(vec![1, 5]),
    });
    workspace.scanner.reset_for_source(0);
    for scale in [1., 1.25, 1.5, 2.] {
        for (code, caption) in [(1, "B&W dither"), (5, "Color dither")] {
            workspace.scanner.settings[1] = Some(code);
            let output = workspace_frame(&mut workspace, &context, vec![], scale, MIN_WINDOW_SIZE);
            for expected in [caption, "1200 DPI"] {
                assert!(
                    output.shapes.iter().any(|item| matches!(
                        &item.shape, egui::Shape::Text(text)
                            if text.galley.text() == expected && !text.galley.elided
                            && item.clip_rect.contains_rect(text.visual_bounding_rect())
                    )),
                    "{expected} at {scale}"
                );
            }
            output.drop_without_applying_deltas();
        }
    }
}

#[test]
fn the_compact_feeder_exposes_all_settings_and_keeps_each_row_centered() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_theme(appearance);
        theme::configure(&ctx);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut workspace = Workspace::empty();
            let device = scanna::Scanner::sample();
            workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
            workspace.scanner.select_device(device);
            workspace.scanner.reset_for_source(0);
            assert!(!workspace.configure_feeder_series("flatbed", 0, None));
            assert!(workspace.configure_feeder_series("duplex", 0, None));
            render_at(&mut workspace, &ctx, vec![], scale);
            let labels = render_at(&mut workspace, &ctx, vec![], scale);
            assert!(!labels.contains_key("Preview scan"));
            for row in [
                &["Source", "Skip blank backs"][..],
                &["Area", "Full bed…", "Turn backs"],
                &["Sheets", "Batches", "Delay"],
                &["All", "Any", "1"],
                &["Group", "Optional", "Profiles"],
                &["Scan", "Repeat"],
            ] {
                for pair in row.windows(2) {
                    let rect = |name: &str| {
                        *labels
                            .get(name)
                            .unwrap_or_else(|| panic!("{name} is clipped at {scale}"))
                    };
                    let [left, right] = [rect(pair[0]), rect(pair[1])];
                    assert!(left.right() < right.left(), "{pair:?}");
                    assert!(
                        (left.center().y - right.center().y).abs() <= 1.,
                        "{pair:?} at {scale}"
                    );
                }
            }
            // A visible number does not guarantee its whole field fits above the fixed actions.
            for field in ["All", "Any", "1"] {
                let bottom = labels[field].center().y + theme::FIELD_HEIGHT / 2.;
                let group_top = labels["Group"].center().y - theme::FIELD_HEIGHT / 2.;
                assert!(
                    group_top - bottom >= theme::SECTION_SPACE,
                    "{field} at {scale}"
                );
            }
            let seconds = labels[" s"];
            assert!((labels["1"].right() - seconds.left()).abs() <= 1.);
            assert!((labels["1"].center().y - seconds.center().y).abs() <= 1.);
            assert_eq!(workspace.scanner.options.interval_seconds, 0);
            click_at(&mut workspace, &ctx, labels["Skip blank backs"], scale);
            assert!(workspace.skips_blank_backs());
            click_at(&mut workspace, &ctx, labels["Turn backs"], scale);
            assert_eq!(workspace.duplex_back(), scanna::DuplexBack::Rotate180);
            assert!(workspace.scanner.area.is_none());
            click_at(&mut workspace, &ctx, labels["Profiles"], scale);
            assert!(workspace.preferences.visible);
        }
    }
}

#[test]
fn a_compact_duplex_summary_shows_the_mode_once_without_clipping_the_lock() {
    use scanna::scanner::{Control, Source, Values};
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = Workspace::empty();
            let device = scanna::Scanner::airscan("https://scanner.local").unwrap();
            let choice = |current| {
                Some(Control {
                    current,
                    values: Values::List(vec![current]),
                })
            };
            workspace.scanner.select_device(device);
            workspace.scanner.sources = vec![Source {
                id: "duplex-2".into(),
                label: "Duplex · Gray · 600 DPI".into(),
                feeder: true,
                duplex: true,
                resolution: choice(600),
                color: choice(2),
                brightness: None,
                contrast: None,
            }];
            workspace.scanner.reset_for_source(0);
            assert!(workspace.configure_feeder_series("duplex-2", 0, None));
            assert!(workspace.set_duplex_back(scanna::DuplexBack::Rotate180));
            assert!(workspace.scanner.begin_feeder());
            render_at(&mut workspace, &ctx, vec![], scale);
            let labels = render_at(&mut workspace, &ctx, vec![], scale);
            let mode = labels["600 DPI · Gray · Backs 180°"];
            assert!(mode.height() <= labels["Duplex"].height() + 1.);
            assert!(!labels.contains_key("Duplex · Gray · 600 DPI"));
            let lock = labels["Locked until the series ends."];
            assert!(lock.bottom() < labels["0 batches  ·  0 pages kept"].top());
        }
    }
}

#[test]
fn a_compact_series_keeps_pause_resume_and_both_scan_actions_visible() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_theme(appearance);
        theme::configure(&ctx);
        let mut workspace = Workspace::empty();
        let device = scanna::Scanner::sample();
        workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
        workspace.scanner.select_device(device);
        workspace.scanner.reset_for_source(0);
        assert!(workspace.configure_flatbed_series(60, std::num::NonZeroU32::new(5)));
        assert!(workspace.scanner.begin_series());
        workspace.receive_test_scan(&ctx);
        render(&mut workspace, &ctx, vec![]);
        for (action, paused) in [("Pause", true), ("Resume", false)] {
            let controls = render(&mut workspace, &ctx, vec![]);
            for label in [
                "1 of 5 scans  ·  1 page kept",
                "Sample scanner",
                "Flatbed",
                "Series settings",
                "Original paper size",
                "Locked until the series ends.",
                "Next group",
                "Change…",
                "Ungrouped",
                "Scan now",
                "Finish series",
                action,
            ] {
                assert!(controls.contains_key(label), "Missing {label}");
            }
            click(&mut workspace, &ctx, controls[action]);
            assert_eq!(workspace.scanner.timer_paused(), paused);
            assert!(workspace.worker.is_none());
            assert_eq!(workspace.series().unwrap().captures(), 1);
        }
    }
}

#[test]
fn adjustments_keep_the_current_depth_centered_and_the_numeric_limits_readable() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            ctx.set_theme(appearance);
            theme::configure(&ctx);
            let mut workspace = Workspace::empty();
            workspace.edits.adjusting = true;
            workspace.scanner.options.cleanup.brightness = -255;
            workspace.scanner.options.cleanup.contrast = -100;
            let source = [
                image::DynamicImage::new_luma16(80, 60),
                image::DynamicImage::new_rgb8(80, 60),
            ];
            workspace.document.append(
                source
                    .into_iter()
                    .map(|pixels| Page::from_image(pixels, "Scan".into()).unwrap())
                    .collect(),
            );
            for (index, label) in ["16-bit page", "8-bit page"].into_iter().enumerate() {
                workspace.select(index, &ctx);
                render_at(&mut workspace, &ctx, vec![], scale);
                let items = render_at(&mut workspace, &ctx, vec![], scale);
                let title = items["Color treatment"];
                let depth = items[label];
                assert!(depth.left() > title.right());
                assert!((title.center().y - depth.center().y).abs() <= 1.);
                let low = items["-255"];
                let number = items["-100"];
                let unit = items["%"];
                assert!((number.center().y - unit.center().y).abs() <= 1.);
                assert!((number.right() - unit.left()).abs() <= 1.);
                let percent = number.union(unit);
                assert!(low.top() > items["Brightness"].bottom());
                assert!(percent.top() > items["Contrast"].bottom());
                assert!((low.center().x - percent.center().x).abs() <= 1.);
            }
        }
    }
}

#[test]
fn the_curve_shortcut_reveals_its_target_before_the_first_edit() {
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            ctx.set_theme(mode);
            theme::configure(&ctx);
            let mut workspace = Workspace::empty();
            workspace.edits.adjusting = true;
            render_at(&mut workspace, &ctx, vec![], scale);
            workspace.edits.focus_curve = true;
            for _ in 0..3 {
                render_at(&mut workspace, &ctx, vec![], scale);
            }
            let controls = render_at(&mut workspace, &ctx, vec![], scale);
            for item in ["Tone curve", "Add point"] {
                assert!(
                    controls.contains_key(item),
                    "Missing {item} at {scale} in {mode:?}"
                );
            }
            click_at(&mut workspace, &ctx, controls["Add point"], scale);
            assert_eq!(workspace.scanner.options.cleanup.levels.curve, [[128, 128]]);
            let controls = render_at(&mut workspace, &ctx, vec![], scale);
            for item in ["Tone curve", "Input", "Output", "Remove", "Reset curve"] {
                assert!(
                    controls.contains_key(item),
                    "Missing {item} at {scale} in {mode:?}"
                );
            }
            assert!(controls["Input"].right() < controls["Output"].left());
            click_at(&mut workspace, &ctx, controls["Remove"], scale);
            assert!(workspace.scanner.options.cleanup.levels.curve.is_empty());
        }
    }
}

#[test]
fn the_first_frame_after_capture_fits_the_series_controls_and_first_thumbnail() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = Workspace::empty();
            let device = scanna::Scanner::sample();
            workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
            workspace.scanner.select_device(device);
            workspace.scanner.reset_for_source(0);
            workspace.start_series(&context);
            let scan = workspace.active_scan().unwrap();
            assert!(
                scan.wait_timeout(std::time::Duration::from_secs(8))
                    .unwrap()
            );
            let incoming = render_at(&mut workspace, &context, vec![], scale);
            assert!(incoming.contains_key("Side"), "{incoming:?}");
            assert!(incoming.contains_key("Cancel scan"), "{incoming:?}");
            assert!(incoming.contains_key("Finish after scan"), "{incoming:?}");
            assert!(workspace.scanner.live_preview.is_some());
            assert_eq!(workspace.scanner.live_dimensions, [1320, 820]);
            assert!(workspace.document.pages().is_empty());
            workspace.finish_pending_for_test(&context);
            let first = render_at(&mut workspace, &context, vec![], scale);
            let next = render_at(&mut workspace, &context, vec![], scale);
            for label in [
                "Ready for the next scan",
                "Scan now",
                "Finish series",
                "1   Sample page",
                "Page actions",
            ] {
                assert!(
                    first.contains_key(label),
                    "Missing {label} at {scale}. Visible {first:?}"
                );
                assert_eq!(first[label], next[label], "{label} moved at {scale}");
            }
            assert_eq!(incoming["Scan now"], first["Scan now"]);
            assert_eq!(
                incoming["Finish after scan"].center().y,
                first["Finish series"].center().y
            );
            assert!(first["Finish series"].bottom() < first["Added 1 page."].top());
        }
    }
}

#[test]
fn the_split_action_stays_with_its_crop_controls_in_a_compact_window() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            let context = egui::Context::default();
            context.set_theme(appearance);
            theme::configure(&context);
            let mut workspace = Workspace::empty();
            workspace.receive_test_scan(&context);
            workspace.frame_book();
            render_at(&mut workspace, &context, vec![], scale);
            let controls = render_at(&mut workspace, &context, vec![], scale);
            let row = controls["Paper"].center().y;
            let mut right = controls["Paper"].right();
            for label in [
                "Original",
                "Crop",
                "Result",
                "Reset crop",
                "Area 1 / 2",
                "Split",
            ] {
                let item = controls
                    .get(label)
                    .unwrap_or_else(|| panic!("Missing {label} at {scale}"));
                assert!(
                    item.left() - right >= theme::ITEM_SPACE,
                    "{label} touches its neighbor at {scale}"
                );
                assert!(
                    (item.center().y - row).abs() <= 1.,
                    "{label} wrapped at {scale}"
                );
                right = item.right();
            }
            click_at(&mut workspace, &context, controls["Split"], scale);
            assert_eq!(workspace.document.pages().len(), 2);
        }
    }
}

#[test]
fn keyboard_scrolling_stays_inside_the_first_and_last_file_or_group() {
    let spacing = 6.;
    let stride = theme::FIELD_HEIGHT + spacing;
    let viewport = 5. * stride - spacing;
    let offset = |index, count| super::centered_row_offset(index, count, viewport, spacing);
    assert_eq!(offset(0, 0), 0.);
    assert_eq!(offset(1, 2), 0.);
    assert_eq!(offset(0, 240), 0.);
    assert_eq!(offset(15, 240), 13. * stride);
    assert_eq!(offset(238, 240), 235. * stride);
    assert_eq!(offset(239, 240), 235. * stride);
}

#[test]
fn the_file_scanner_keeps_the_group_and_both_series_fields_above_the_actions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Book.tiff");
    std::fs::write(&path, []).unwrap();
    let device = scanna::Scanner::from_file(&path).unwrap();
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_theme(appearance);
        theme::configure(&ctx);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut workspace = Workspace::empty();
            workspace.scanner.sources = scanna::scanner::sources(&device).unwrap();
            workspace.scanner.select_device(device.clone());
            workspace.scanner.reset_for_source(0);
            render_at(&mut workspace, &ctx, vec![], scale);
            let labels = render_at(&mut workspace, &ctx, vec![], scale);
            assert!(!labels.contains_key("Device default"));
            for [first, last] in [
                ["Scan area", "Full page…"],
                ["Group", "Use file groups"],
                ["Delay", "Scans"],
                ["Manual", "Any"],
            ] {
                let left = labels
                    .get(first)
                    .unwrap_or_else(|| panic!("{first} missing at {scale}"));
                let right = labels
                    .get(last)
                    .unwrap_or_else(|| panic!("{last} missing at {scale}"));
                assert!(
                    left.right() + theme::ITEM_SPACE <= right.left(),
                    "{first} at {scale}"
                );
                assert!(
                    (left.center().y - right.center().y).abs() <= 1.,
                    "{first} at {scale}"
                );
            }
            let bottom = labels["Manual"].center().y + theme::FIELD_HEIGHT / 2.;
            let actions = labels["Profiles"].center().y - theme::CONTROL_HEIGHT / 2.;
            assert!(
                bottom + theme::SECTION_SPACE <= actions,
                "{bottom} to {actions} at {scale}"
            );
        }
    }
}

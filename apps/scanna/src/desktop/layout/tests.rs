use std::collections::BTreeMap;

use eframe::egui::{self, Event, Pos2, Rect};

use crate::{
    desktop::{MIN_WINDOW_SIZE, Workspace, theme},
    document::{ExportFormat, Page, PaperFormat},
};

fn render(
    workspace: &mut Workspace,
    ctx: &egui::Context,
    events: Vec<Event>,
) -> BTreeMap<String, Rect> {
    let screen = Rect::from_min_size(Pos2::ZERO, MIN_WINDOW_SIZE.into());
    let input = egui::RawInput {
        screen_rect: Some(screen),
        events,
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        super::draw(workspace, ui, &eframe::Frame::_new_kittest())
    });
    let labels = output
        .shapes
        .iter()
        .filter_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return None;
            };
            let bounds = text.visual_bounding_rect();
            let visible = screen.intersect(clipped.clip_rect).expand(1.0);
            visible
                .contains_rect(bounds)
                .then(|| (text.galley.text().to_owned(), bounds))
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
        "Scan document",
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
    let pos = target.center();
    for pressed in [true, false] {
        render(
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
        );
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

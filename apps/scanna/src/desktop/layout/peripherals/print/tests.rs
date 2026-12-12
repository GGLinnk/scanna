use super::*;
use crate::desktop::layout::{MIN_TOOL_HEIGHT, MIN_TOOL_WIDTH, TITLE_HEIGHT};
use scanna::{Page, PrintQueue, Printer, QueueState};
use std::collections::BTreeMap;

fn labels(
    workspace: &mut Workspace,
    context: &egui::Context,
    scale: f32,
    size: [f32; 2],
) -> BTreeMap<String, egui::Rect> {
    let margin = 2. * f32::from(theme::PADDING);
    let extent = egui::vec2(size[0] - margin, size[1] - margin - TITLE_HEIGHT);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, extent);
    let mut input = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    let frame = context.run_ui(input, |ui| content(workspace, ui, true));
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

#[test]
fn the_queue_notice_preserves_all_controls_and_vertical_centers() {
    for appearance in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1., 1.25, 1.5, 2.] {
            for size in [WINDOW_SIZE, [MIN_TOOL_WIDTH, MIN_TOOL_HEIGHT]] {
                let context = egui::Context::default();
                context.set_theme(appearance);
                theme::configure(&context);
                let mut workspace = Workspace::empty();
                let page =
                    Page::from_image(image::DynamicImage::new_rgb8(48, 36), "Test".into()).unwrap();
                workspace.document.append(vec![page]);
                workspace.printer.selection = Some("Test printer".into());
                workspace.printer.devices.push(PrintQueue {
                    printer: Printer {
                        name: "Test printer".into(),
                        is_default: true,
                    },
                    state: QueueState::OfflineMode,
                    jobs: Some(0),
                });
                labels(&mut workspace, &context, scale, size);
                let controls = labels(&mut workspace, &context, scale, size);
                for item in ["Offline mode  ·  0 jobs", "The job may wait in the queue."] {
                    assert!(controls.contains_key(item), "{item} is clipped at {scale}");
                }
                for row in [
                    &["Test printer", "Refresh"][..],
                    &["Pages", "All (1)", "Selection (0)", "Current page"],
                    &["Orientation", "Printer default"],
                    &["Copies", "1"],
                    &["1 page × 1 copy", "Close", "Queue job"],
                ] {
                    let center = controls[row[0]].center().y;
                    for item in row {
                        let bounds = controls
                            .get(*item)
                            .unwrap_or_else(|| panic!("{item} is clipped at {scale}"));
                        assert!(
                            (bounds.center().y - center).abs() <= 1.,
                            "{item} is misaligned at {scale}"
                        );
                    }
                }
                workspace.printer.devices[0].state = QueueState::Rejecting;
                workspace.printer.devices[0].jobs = None;
                let controls = labels(&mut workspace, &context, scale, size);
                assert!(controls.contains_key("Not accepting jobs"));
                assert!(!controls.contains_key("Queue job"));
                workspace.printer.selection = Some("Removed".into());
                let controls = labels(&mut workspace, &context, scale, size);
                assert!(
                    controls.contains_key("The previous printer is unavailable. Choose a printer.")
                );
                assert!(controls.contains_key("Select a printer"));
            }
        }
    }
}

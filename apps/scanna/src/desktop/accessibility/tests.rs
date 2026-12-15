use super::Windows;
use eframe::egui::{self, ViewportId, accesskit::Role};

#[test]
fn the_native_title_names_the_accessible_window_without_replacing_its_controls() {
    let context = egui::Context::default();
    context.enable_accesskit();
    context.add_plugin(Windows::default());
    for (name, expected) in [
        ("", "Scanna"),
        ("Scanna", "Scanna"),
        (
            "Profiles and devices · Scanna",
            "Profiles and devices · Scanna",
        ),
    ] {
        let mut input = egui::RawInput::default();
        input.viewports.entry(ViewportId::ROOT).or_default().title = Some(name.into());
        let frame = context.run_ui(input, |ui| {
            ui.label("Separate document for each group");
        });
        let tree = frame.platform_output.accesskit_update.as_ref().unwrap();
        let root = tree.tree.as_ref().unwrap().root;
        let window = &tree.nodes.iter().find(|(id, _)| *id == root).unwrap().1;
        assert_eq!(window.role(), Role::Window);
        assert_eq!(window.label(), Some(expected));
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.label() == Some("Separate document for each group")
                || node.value() == Some("Separate document for each group")
        }));
        frame.drop_without_applying_deltas();
    }
}

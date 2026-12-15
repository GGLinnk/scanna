use super::*;
use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler};

#[test]
fn a_reader_can_wake_the_window_but_cannot_keep_it_alive() {
    let ctx = egui::Context::default();
    ctx.add_plugin(Windows::default());
    let owner = connect(&ctx);
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut handler = Callbacks {
        context: Arc::downgrade(&owner),
        events: Arc::downgrade(&events),
    };
    let request = ActionRequest {
        action: Action::Focus,
        target_tree: accesskit::TreeId::ROOT,
        target_node: accesskit::NodeId(42),
        data: None,
    };
    assert!(handler.request_initial_tree().is_none());
    handler.do_action(request.clone());
    assert_eq!(
        events.lock().as_slice(),
        &[egui::Event::AccessKitActionRequest(request.clone())]
    );
    handler.deactivate_accessibility();
    assert!(events.lock().is_empty());
    drop(events);
    handler.do_action(request);
    assert!(handler.events.upgrade().is_none());
    drop(owner);
    assert!(handler.context.upgrade().is_none());
}

#[test]
fn window_bounds_use_pixels_even_on_the_monitor_to_the_left() {
    let rect = egui::Rect::from_min_size(egui::pos2(-320., 25.), egui::vec2(200., 100.));
    assert_eq!(
        physical(rect, 1.5),
        accesskit::Rect::new(-480., 37.5, -180., 187.5)
    );
}

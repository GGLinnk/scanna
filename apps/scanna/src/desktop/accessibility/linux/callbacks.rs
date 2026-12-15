//! Request another root frame for an immediate window without keeping that window alive.

use eframe::egui::{self, accesskit, mutex::Mutex};
use std::sync::Weak;

#[derive(Clone)]
pub(super) struct Callbacks {
    pub(super) context: Weak<egui::Context>,
    pub(super) events: Weak<Mutex<Vec<egui::Event>>>,
}

impl Callbacks {
    fn wake(&self) {
        if let Some(ctx) = self.context.upgrade() {
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    }
}

impl accesskit::ActivationHandler for Callbacks {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        self.wake();
        None
    }
}

impl accesskit::ActionHandler for Callbacks {
    fn do_action(&mut self, request: accesskit::ActionRequest) {
        if let Some(events) = self.events.upgrade() {
            events
                .lock()
                .push(egui::Event::AccessKitActionRequest(request));
            self.wake();
        }
    }
}

impl accesskit::DeactivationHandler for Callbacks {
    fn deactivate_accessibility(&mut self) {
        if let Some(events) = self.events.upgrade() {
            events.lock().clear();
        }
    }
}

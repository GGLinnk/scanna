//! Name native windows and keep assistive input with the viewport that owns it.

use eframe::egui;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::connect;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Windows {
    #[cfg(target_os = "linux")]
    children: linux::Children,
}

impl egui::Plugin for Windows {
    fn debug_name(&self) -> &'static str {
        "Scanna window accessibility"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        let window = egui::accesskit_root_id();
        if ctx.has_accesskit_node(window) {
            // Some window systems cannot read back titles that the application set.
            let title = ctx.viewport(|state| {
                state
                    .input
                    .viewport()
                    .title
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or(state.builder.title.as_deref().filter(|s| !s.is_empty()))
                    .unwrap_or(super::APPLICATION_NAME)
                    .to_owned()
            });
            ctx.accesskit_node_builder(window, |root| {
                root.set_label(title);
            });
        }
        // The output hook runs after egui has restored the parent viewport.
        #[cfg(target_os = "linux")]
        {
            self.children.finished = ctx.viewport_id();
        }
    }

    #[cfg(target_os = "linux")]
    fn input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        self.children.receive(input);
    }

    #[cfg(target_os = "linux")]
    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        self.children.publish(ctx, output);
    }

    #[cfg(target_os = "linux")]
    fn on_exit(&mut self, _: &egui::Context) {
        self.children = linux::Children::default();
    }
}

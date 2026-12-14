//! Keep exact sample counts available beside the chart at all window sizes.

use super::{channel::Channel, chart, defaults::*};
use crate::desktop::{layout, theme};
use eframe::egui::{self, Align, Key, Layout, Ui};
use scanna::{ChannelHistogram, ImageHistogram};

pub(super) struct Controls {
    pub(super) level: Option<usize>,
    pub(super) channel: Channel,
    pub(super) logarithmic: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            level: None,
            channel: Channel::default(),
            logarithmic: true,
        }
    }
}

impl Controls {
    fn choose(&mut self, ui: &mut Ui) {
        theme::action_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = f32::from(theme::PADDING);
            ui.spacing_mut().icon_spacing = theme::ITEM_SPACE;
            let controls = Channel::ALL.map(|channel| {
                let key = channel.key();
                let shortcut = layout::alt_shortcut(ui, key);
                if shortcut {
                    self.channel = channel;
                }
                let response =
                    ui.radio_value(&mut self.channel, channel, channel.label())
                        .on_hover_text(ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(
                            egui::Modifiers::ALT,
                            key,
                        )));
                if shortcut {
                    response.request_focus();
                }
                response
            });
            if let Some(index) = layout::radio_navigation(ui, &controls) {
                self.channel = Channel::ALL[index];
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if layout::alt_shortcut(ui, Key::S) {
                    self.logarithmic = !self.logarithmic;
                }
                ui.checkbox(&mut self.logarithmic, "Log scale")
                    .on_hover_text("Show small counts beside large peaks. The pixel counts stay exact. (Alt+S)");
            });
        });
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, image: &ImageHistogram) {
        self.choose(ui);
        let samples = self.channel.samples(image);
        let level = self
            .level
            .get_or_insert_with(|| usize::from(samples.median()));
        let gap = ui.spacing().item_spacing.y;
        let height =
            ui.available_height() - AXIS_HEIGHT - READOUT_HEIGHT - STATS_HEIGHT - gap * FOOTER_GAPS;
        chart::draw(
            ui,
            samples,
            self.channel,
            level,
            self.logarithmic,
            height.max(theme::FIELD_HEIGHT),
        );
        axis(ui, samples, *level);
        readout(ui, samples, level, image.pixels);
        statistics(ui, samples);
    }
}

fn axis(ui: &mut Ui, samples: &ChannelHistogram, level: usize) {
    let count = samples.bins().len();
    let width = count / samples.columns().len();
    let index = level / width;
    let low = index * width;
    let caption = if width > 1 {
        format!(
            "Levels {low} to {}   ·   {} pixels",
            low + width - 1,
            samples.columns()[index]
        )
    } else {
        format!(
            "Peak   {} pixels",
            samples.columns().iter().max().copied().unwrap_or_default()
        )
    };
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), AXIS_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let row = ui.available_rect_before_wrap();
            ui.label(theme::muted("0"));
            ui.place(row, egui::Label::new(theme::muted(caption)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::muted((count - 1).to_string()));
            });
        },
    );
}

fn readout(ui: &mut Ui, samples: &ChannelHistogram, level: &mut usize, pixels: usize) {
    theme::action_row(ui, |ui| {
        let prompt = ui.label(theme::emphasis("Level"));
        ui.add_sized(
            [LEVEL_WIDTH, theme::FIELD_HEIGHT],
            egui::DragValue::new(level).range(0..=samples.bins().len() - 1),
        )
        .labelled_by(prompt.id)
        .on_hover_text("Type an exact value or use the arrows on the chart. (Alt+V)");
        let count = samples.bins()[*level];
        let percentage = count as f64 * PERCENT / pixels as f64;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let percent = if count > 0 && percentage < MIN_PERCENTAGE {
                format!("<{MIN_PERCENTAGE:.2}%")
            } else if count < pixels && percentage > PERCENT - MIN_PERCENTAGE {
                format!(">{:.2}%", PERCENT - MIN_PERCENTAGE)
            } else {
                format!("{percentage:.2}%")
            };
            ui.label(theme::emphasis(percent));
            ui.add_space(theme::ITEM_SPACE);
            ui.label(format!("{count} of {pixels} pixels"));
        });
    });
}

fn statistics(ui: &mut Ui, samples: &ChannelHistogram) {
    let values = [
        ("Minimum", samples.minimum().to_string()),
        ("Median", samples.median().to_string()),
        ("Mean", format!("{:.2}", samples.mean())),
        ("Maximum", samples.maximum().to_string()),
    ];
    ui.columns(values.len(), |columns| {
        for (column, (label, value)) in columns.iter_mut().zip(values) {
            column.add_space(theme::ITEM_SPACE);
            column.label(theme::muted(label));
            column.label(theme::emphasis(value));
        }
    });
}

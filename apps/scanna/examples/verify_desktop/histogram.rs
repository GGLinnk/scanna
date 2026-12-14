//! Compare a full spread and two equal-size crops with disjoint channel ranges.

use super::{FixtureDrop, Scenario, check_center};
use anyhow::{Result, ensure};
use eframe::egui::{self, Key, Modifiers, ViewportId};
use std::sync::Arc;

const TITLE: &str = "Histogram";
const EDGE: u32 = 512;
const MIDPOINT: u16 = 1 << 15;

impl Scenario {
    pub(super) fn check_histogram(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        command: Modifiers,
    ) -> Result<bool> {
        let child = ViewportId::from_hash_of(TITLE);
        let measured = self.workspace.image_histogram();
        if matches!(self.step, 7 | 13 | 15 | 18 | 21) && measured.is_none() {
            return Ok(false);
        }
        let half = (EDGE * EDGE) as usize;
        match self.step {
            3 => {
                let path = self.fixture.path().join("Spread.png");
                image::ImageBuffer::from_fn(EDGE * 2, EDGE, |x, y| {
                    let base = (x / EDGE) as u16 * MIDPOINT;
                    let column = x % EDGE;
                    image::Rgb([
                        base + ((column + y) * 32 + y % 32) as u16,
                        base + (y * 64) as u16,
                        base + (column * 64) as u16,
                    ])
                })
                .save(&path)?;
                input.dropped_files.push(Arc::new(FixtureDrop(path)));
            }
            4 => self.send_main(input, Modifiers::ALT, Key::T),
            5 => self.capture(ctx, "menu", ViewportId::ROOT),
            6 => self.send_main(input, Modifiers::NONE, Key::H),
            7 => {
                check_center(input, TITLE)?;
                ensure!(
                    measured.is_some_and(|image| image.depth == 16
                        && image.pixels == 2 * half
                        && image.red.minimum() == 0
                        && image.red.maximum() >= MIDPOINT),
                    "Missing full image"
                );
                self.capture(ctx, "full", child);
            }
            8 => {
                if self.compact {
                    ctx.send_viewport_cmd_to(
                        child,
                        egui::ViewportCommand::InnerSize(egui::vec2(500., 370.)),
                    );
                }
                self.send_to(TITLE, Modifiers::ALT, Key::R);
            }
            9 => self.send_to(TITLE, Modifiers::ALT, Key::S),
            10 => self.send_to(TITLE, Modifiers::ALT, Key::V),
            11 => self.send_to(TITLE, Modifiers::NONE, Key::Home),
            12 => self.send_to(TITLE, Modifiers::NONE, Key::ArrowRight),
            13 => self.capture(ctx, "red", child),
            14 => self.send_main(input, command | Modifiers::SHIFT, Key::B),
            15 => {
                ensure!(measured.is_some_and(|image| image.pixels == half && image.red.maximum() < MIDPOINT), "Unexpected pixels in left crop");
                self.capture(ctx, "left", child);
            }
            16 => self.send_main(input, Modifiers::ALT, Key::P),
            17 => self.send_main(input, Modifiers::NONE, Key::N),
            18 => {
                ensure!(
                    measured.is_some_and(
                        |image| image.pixels == half && image.red.minimum() >= MIDPOINT
                    ),
                    "Unexpected pixels in right crop"
                );
                self.capture(ctx, "right", child);
            }
            19 | 21 => {
                if self.step == 21 {
                    check_center(input, TITLE)?;
                }
                self.send_to(TITLE, Modifiers::NONE, Key::Escape);
            }
            20 | 22 => {
                ensure!(
                    measured.is_none() && !input.viewports.contains_key(&child),
                    "Histogram stayed open"
                );
                if self.step == 22 {
                    return self.finish_captures();
                }
                self.send_main(input, command, Key::T);
            }
            _ => anyhow::bail!("Unexpected histogram step"),
        }
        self.started = std::time::Instant::now();
        self.step += 1;
        Ok(false)
    }
}

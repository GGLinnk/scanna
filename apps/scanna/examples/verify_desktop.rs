//! Exercises real native viewports with scripted, process-local egui events.
#![forbid(unsafe_code)]

use anyhow::{Context, Result, ensure};
use clap::Parser;
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand, ViewportId};
use scanna_app::desktop::{MIN_WINDOW_SIZE, WINDOW_SIZE, Workspace};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(40);
const SETTLE_FRAMES: usize = 6;
const PROFILES: &str = "Profiles and devices";
const GROUP: &str = "Group pages";
const CONFIRM: &str = "Close document";

#[derive(Parser)]
struct Arguments {
    /// Output folder for images of the synthetic session.
    output: PathBuf,
    /// Use the smallest supported window.
    #[arg(long)]
    compact: bool,
}

struct Scenario {
    workspace: Workspace,
    output: PathBuf,
    started: Instant,
    step: usize,
    idle: usize,
    released: Option<Key>,
    captures: Vec<Receiver<image::ImageResult<()>>>,
    done: Sender<Result<()>>,
    finished: bool,
}

fn check_center(input: &egui::RawInput, title: &str) -> Result<()> {
    let rect = |id| {
        let info = input.viewports.get(&id)?;
        Some(
            info.outer_rect.or(info.inner_rect)?.center()
                * info.native_pixels_per_point.unwrap_or(1.),
        )
    };
    let parent = rect(ViewportId::ROOT);
    let child = rect(ViewportId::from_hash_of(title));
    if let (Some(a), Some(b)) = (parent, child) {
        println!("{title} center compared to parent {a:?} {b:?}");
        ensure!(
            a.distance(b) <= 2.,
            "{title} is offset by {:.1} pixels",
            a.distance(b)
        );
    } else {
        ensure!(!cfg!(windows), "Native window bounds missing for {title}");
        println!("Window positions unavailable for {title}");
    }
    Ok(())
}

impl Scenario {
    fn capture(&mut self, ctx: &egui::Context, name: &str, window: ViewportId) {
        let path = self.output.join(format!("{name}.png"));
        let (sender, receiver) = mpsc::channel();
        self.captures.push(receiver);
        ctx.send_viewport_cmd_to(
            window,
            ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                let rgba: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                let saved = image::save_buffer(
                    path,
                    &rgba,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                );
                let _ = sender.send(saved);
            })),
        );
    }

    fn advance(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) -> Result<bool> {
        ensure!(
            self.started.elapsed() < TIMEOUT,
            "Desktop check timed out at step {}",
            self.step
        );
        // All input belongs to this isolated workspace. Never forward events to other apps.
        input.events.clear();
        input.dropped_files.clear();
        input.focused = true;
        if let Some(key) = self.released.take() {
            input.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            input.events.push(Event::ModifiersChanged(Modifiers::NONE));
            return Ok(false);
        }
        if self.workspace.busy() {
            self.idle = 0;
            return Ok(false);
        }
        self.idle += 1;
        if self.idle < SETTLE_FRAMES {
            return Ok(false);
        }
        self.idle = 0;
        let command = Modifiers::COMMAND
            | if cfg!(target_os = "macos") {
                Modifiers::MAC_CMD
            } else {
                Modifiers::CTRL
            };
        let root = ViewportId::ROOT;
        let pages = self.workspace.document().pages();
        let action = match self.step {
            0 => Some((command | Modifiers::SHIFT, Key::N)),
            1 => {
                ensure!(
                    self.workspace.series_pages() == Some(1),
                    "First capture failed"
                );
                Some((Modifiers::NONE, Key::Enter))
            }
            2 => {
                ensure!(
                    self.workspace.series_pages() == Some(2),
                    "Enter did not capture exactly one extra page"
                );
                Some((command, Key::Enter))
            }
            3 => {
                ensure!(
                    self.workspace.series_pages().is_none() && pages.len() == 2,
                    "Series did not finish"
                );
                self.capture(ctx, "workspace", root);
                None
            }
            4 => Some((Modifiers::ALT, Key::P)),
            5 => {
                self.capture(ctx, "page-menu", root);
                None
            }
            6 => Some((Modifiers::NONE, Key::R)),
            7 => {
                ensure!(pages[1].dimensions() == [820, 1320], "Page mnemonic failed");
                Some((command, Key::Comma))
            }
            8 => {
                let profile = ViewportId::from_hash_of(PROFILES);
                ensure!(
                    input.viewports.contains_key(&profile),
                    "Missing profile window"
                );
                check_center(input, PROFILES)?;
                self.capture(ctx, "profiles", profile);
                if let Some(bounds) = input.viewports[&profile].outer_rect {
                    ctx.send_viewport_cmd_to(
                        profile,
                        ViewportCommand::OuterPosition(bounds.min + egui::vec2(48., 24.)),
                    );
                }
                Some((command, Key::A))
            }
            9 => Some((command, Key::G)),
            10 => {
                for title in [GROUP, PROFILES] {
                    ensure!(
                        input
                            .viewports
                            .contains_key(&ViewportId::from_hash_of(title)),
                        "Missing {title} window"
                    );
                }
                check_center(input, GROUP)?;
                if let (Some(profile), Some(parent)) = (
                    input.viewports[&ViewportId::from_hash_of(PROFILES)].outer_rect,
                    input.viewports[&root].outer_rect,
                ) {
                    ensure!(
                        profile.center().distance(parent.center()) > 20.,
                        "User position was overridden"
                    );
                }
                self.capture(ctx, "group", ViewportId::from_hash_of(GROUP));
                Some((command, Key::Q))
            }
            11 => {
                ensure!(
                    input
                        .viewports
                        .contains_key(&ViewportId::from_hash_of(CONFIRM)),
                    "Close protection failed"
                );
                check_center(input, CONFIRM)?;
                ensure!(pages.len() == 2, "Pages lost while closing");
                Some((Modifiers::NONE, Key::Delete))
            }
            12 => {
                ensure!(
                    pages.is_empty(),
                    "Selection could not be removed with tools open"
                );
                for capture in self.captures.drain(..) {
                    capture
                        .recv_timeout(Duration::from_secs(3))
                        .context("Missing native frame")??;
                }
                return Ok(true);
            }
            _ => anyhow::bail!("Unexpected desktop step"),
        };
        if let Some((modifiers, key)) = action {
            input.events.push(Event::ModifiersChanged(modifiers));
            input.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            });
            self.released = Some(key);
        }
        self.step += 1;
        Ok(false)
    }
}

impl eframe::App for Scenario {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.finished || input.viewport_id != ViewportId::ROOT {
            return;
        }
        let result = self.advance(ctx, input);
        if matches!(result, Ok(false)) {
            return;
        }
        self.finished = true;
        let _ = self.done.send(result.map(|_| ()));
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.finished {
            self.workspace.logic(ctx, frame);
        }
        ctx.request_repaint_after(Duration::from_millis(25));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.finished {
            self.workspace.ui(ui, frame);
        }
    }
}

fn main() -> Result<()> {
    let args = Arguments::parse();
    std::fs::create_dir_all(&args.output)?;
    let (done, result) = mpsc::channel();
    let size = if args.compact {
        MIN_WINDOW_SIZE
    } else {
        WINDOW_SIZE
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size(MIN_WINDOW_SIZE)
            .with_decorations(false)
            .with_active(false)
            .with_drag_and_drop(false),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Scanna verification",
        options,
        Box::new(move |creation| {
            Ok(Box::new(Scenario {
                workspace: Workspace::sample(&creation.egui_ctx),
                output: args.output,
                started: Instant::now(),
                step: 0,
                idle: 0,
                released: None,
                captures: Vec::new(),
                done,
                finished: false,
            }))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
        .recv()
        .context("Scanna closed before completing the desktop check")?
}

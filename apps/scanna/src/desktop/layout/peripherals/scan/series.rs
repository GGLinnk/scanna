use crate::desktop::{Workspace, theme, workspace::Status};
use eframe::egui;
use scanna::{ScanSeries, scanner::color_label};

pub(super) fn summary(workspace: &Workspace, ui: &mut egui::Ui, session: &ScanSeries) -> bool {
    let scanner = &workspace.scanner;
    let profile = session.profile();
    let Some(request) = &profile.request else {
        return false;
    };
    let device = scanner
        .selected_device()
        .map_or(request.scanner_id.as_str(), |d| d.label.as_str());
    let source = scanner
        .selected_source()
        .map_or(request.source_id.as_str(), |s| s.label.as_str());
    ui.add(egui::Label::new(theme::emphasis(device).heading()).truncate())
        .on_hover_text(device);
    // AirScan mode names include the capabilities. Show the actual choice just once.
    let input = match source.split_once(" · ") {
        Some((input @ ("Duplex" | "Feeder" | "Flatbed"), _)) if request.color.is_some() => input,
        _ => source,
    };
    ui.add(egui::Label::new(input).truncate())
        .on_hover_text(source);
    let mut settings = Vec::new();
    if let Some(dpi) = request.resolution {
        settings.push(format!("{dpi} DPI"));
    }
    if let Some(mode) = request.color {
        let color = match color_label(mode) {
            "Grayscale" => "Gray",
            name => super::compact_label(name),
        };
        settings.push(color.to_owned());
    }
    if workspace.duplex_back() == scanna::DuplexBack::Rotate180 {
        settings.push("Backs 180°".to_owned());
    }
    if !settings.is_empty() {
        ui.label(settings.join(" · "));
    }
    theme::separate_sections(ui);
    let change = ui
        .horizontal(|ui| {
            ui.label(theme::emphasis("Next group"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(theme::ITEM_SPACE);
                let edit = ui.add_enabled(!workspace.scanner_busy(), egui::Link::new("Change…"));
                ui.ctx()
                    .accesskit_node_builder(edit.id, |node| node.set_label("Change next group"));
                edit.on_hover_text("Change the group for future scans and pause any active timer.")
                    .clicked()
            })
            .inner
        })
        .inner;
    let group = match profile.capture_group() {
        scanna::CaptureGroup::Named(name) => name.as_str(),
        scanna::CaptureGroup::FromSource if scanner.file_source() => "From file",
        _ => "Ungrouped",
    };
    ui.add(egui::Label::new(group).truncate())
        .on_hover_text(group);
    theme::separate_sections(ui);
    ui.label(theme::emphasis("Series settings"));
    let paper = profile.paper.label();
    let frame = if workspace.skips_blank_backs() {
        let areas = match profile.regions.len() {
            0 => paper.to_owned(),
            count => Status::quantity(count, "crop"),
        };
        format!("{areas}  ·  Skip blank backs")
    } else {
        match profile.regions.len() {
            0 => format!("{paper} paper size"),
            1 => "One crop per page".to_owned(),
            count => format!("{count} crops per page"),
        }
    };
    ui.label(frame);
    if let Some(area) = request.area {
        ui.label(format!("{} scan area", super::area::dimensions(area)));
    }
    if let Some(pages) = request.page_limit {
        let sides = if request.feeder_duplex == Some(true) {
            2
        } else {
            1
        };
        let sheets = pages / sides;
        let unit = if sheets == 1 { "sheet" } else { "sheets" };
        ui.label(format!("{sheets} {unit} per batch"));
    }
    if profile.output.automatic {
        ui.label(format!("Auto save  ·  {}", profile.format.label()));
    }
    ui.label(theme::muted("Locked until the series ends."));
    change
}

impl Workspace {
    pub(in crate::desktop::layout) fn series_finish_label(&self) -> &'static str {
        if self.active_scan().is_none() {
            "Finish series"
        } else if self.scanner.feeder_batches().is_some() {
            "Finish after batch"
        } else {
            "Finish after scan"
        }
    }
}

pub(super) fn progress(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let Some(series) = workspace.series() else {
        return;
    };
    let summary = Status::series_progress(series, series.capture_limit());
    ui.add(egui::Label::new(theme::emphasis(&summary)).truncate())
        .on_hover_text(summary);
    theme::action_row(ui, |ui| {
        if let Some(scan) = workspace.active_scan() {
            let finishing = workspace.series().is_some_and(ScanSeries::finish_requested);
            let feeder = workspace.scanner.feeder_batches().is_some();
            let canceling = scan.cancellation_requested();
            ui.label(match (finishing, feeder) {
                (true, true) => "Last batch",
                (true, false) => "Last scan",
                _ => "Scanning",
            });
            let cancel = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.push_id("cancel-transfer", |ui| {
                    ui.add_enabled(!canceling, theme::quiet(super::cancel_label(canceling)))
                        .on_hover_text("Stop now and keep the completed pages.")
                        .clicked()
                })
                .inner
            });
            if cancel.inner {
                workspace.cancel_scan();
            }
        } else if workspace.scanner.group_draft.is_some() {
            ui.label(theme::muted("Apply or cancel the group edit."));
        } else if let Some(remaining) = workspace.scanner.countdown() {
            let paused = workspace.scanner.timer_paused();
            let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
            let state = if paused { "Paused  · " } else { "Next in" };
            let action = if paused { "Resume" } else { "Pause" };
            ui.label(format!("{state} {seconds} s"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(active, theme::quiet(action))
                    .on_hover_text(
                        "Pause or resume the countdown. Scan now advances once while paused.",
                    )
                    .clicked()
                {
                    workspace.scanner.toggle_timer(ui.ctx());
                }
            });
        } else if active {
            ui.label(theme::muted("Ready for the next scan"));
        } else if let Some(worker) = &workspace.worker {
            ui.add(egui::Label::new(theme::muted(worker.label())).truncate());
        }
    });
}

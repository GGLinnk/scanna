use crate::desktop::{Workspace, theme};
use eframe::egui;
use scanna::{ScanSeries, scanner::color_label};

pub(super) fn summary(workspace: &Workspace, ui: &mut egui::Ui, session: &ScanSeries) {
    let scanner = &workspace.scanner;
    let profile = session.profile();
    let Some(request) = &profile.request else {
        return;
    };
    let device = scanner
        .devices
        .get(scanner.device)
        .map_or(request.scanner_id.as_str(), |d| d.label.as_str());
    let source = scanner
        .sources
        .get(scanner.source)
        .map_or(request.source_id.as_str(), |s| s.label.as_str());
    ui.label(theme::emphasis(device).heading());
    ui.label(source);
    let mut settings = Vec::new();
    if let Some(dpi) = request.resolution {
        settings.push(format!("{dpi} DPI"));
    }
    if let Some(mode) = request.color {
        settings.push(color_label(mode).to_owned());
    }
    if !settings.is_empty() {
        ui.label(settings.join("  ·  "));
    }
    theme::separate_sections(ui);
    ui.label(theme::emphasis("Series settings"));
    let paper = profile.paper.label();
    let frame = match profile.regions.len() {
        0 => format!("{paper} paper size"),
        1 => "One crop per page".to_owned(),
        count => format!("{count} crops per page"),
    };
    ui.label(frame);
    if let Some(area) = request.area {
        ui.label(format!(
            "{:.1} × {:.1} mm scan area",
            area.width, area.height
        ));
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
    if !profile.group.is_empty() {
        ui.label(format!("Group  ·  {}", profile.group));
    }
    if profile.output.automatic {
        ui.label(format!("Auto save  ·  {}", profile.format.label()));
    }
    theme::separate_sections(ui);
    ui.label(theme::muted("Finish the series to change these settings."));
}

pub(super) fn progress(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let Some(series) = workspace.series() else {
        return;
    };
    let feeder = series.batches().is_some();
    let scans = series.captures();
    let pages = series.completed();
    let unit = match (feeder, scans == 1 && series.capture_limit().is_none()) {
        (true, true) => "batch",
        (true, false) => "batches",
        (false, true) => "scan",
        (false, false) => "scans",
    };
    let progress = match series.capture_limit() {
        Some(limit) => format!("{scans} of {limit}"),
        None => scans.to_string(),
    };
    let noun = if pages == 1 { "page" } else { "pages" };
    ui.label(theme::emphasis(format!(
        "{progress} {unit}  ·  {pages} {noun}"
    )));
    if let Some(remaining) = workspace.scanner.countdown() {
        let paused = workspace.scanner.timer_paused();
        let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
        let state = if paused { "Paused  · " } else { "Next in" };
        let action = if paused { "Resume" } else { "Pause" };
        theme::action_row(ui, |ui| {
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
        });
    } else if active {
        ui.label("Press Enter for the next scan.");
    }
}

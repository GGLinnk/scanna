use crate::desktop::{Workspace, workspace::Placement};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Open,
    Export,
    Searchable,
    Text,
    ExportGroups,
    SaveToProfile,
    Protect,
    Print,
    Profiles,
    Quit,
    Undo,
    Redo,
    SelectAll,
    SelectPages,
    SelectGroup,
    Ungroup,
    ExtendBack,
    ExtendForward,
    Clear,
    Group,
    Remove,
    Scan,
    Preview,
    ScanArea,
    PageCopies,
    RotateBacks,
    SkipBlankBacks,
    Series,
    NextGroup,
    Timer,
    Finish,
    Cancel,
    Refresh,
    Network,
    Sample,
    ImageSource,
    Insert,
    Rescan,
    Left,
    Right,
    HalfTurn,
    Orient(scanna::PageOrientation),
    SelectedBacks,
    SelectBlankBacks,
    Book,
    NextArea,
    Split,
    Earlier,
    Later,
    Place,
    Process,
    Curve,
    Histogram,
    Apply,
    Read,
    Analyze,
    Details,
    Fit,
    Bed,
    Page,
    GoToPage,
    FirstPage,
    LastPage,
    Next,
    Previous,
    Appearance(egui::ThemePreference),
}

impl Command {
    pub(super) fn shortcut(self) -> Option<KeyboardShortcut> {
        use Command::*;
        let command = Modifiers::COMMAND;
        let shift = command | Modifiers::SHIFT;
        let plain = Modifiers::NONE;
        let (mods, key) = match self {
            Open => (command, Key::O),
            ImageSource => (shift, Key::O),
            Export => (command, Key::S),
            ExportGroups => (shift, Key::G),
            SaveToProfile => (shift, Key::F),
            Protect => (shift, Key::S),
            Print => (command, Key::P),
            Profiles => (command, Key::Comma),
            Quit => (command, Key::Q),
            Undo => (command, Key::Z),
            Redo => (shift, Key::Z),
            SelectAll => (command, Key::A),
            SelectPages => (shift, Key::A),
            SelectGroup => (command, Key::J),
            ExtendBack => (Modifiers::SHIFT, Key::ArrowLeft),
            ExtendForward => (Modifiers::SHIFT, Key::ArrowRight),
            Clear => (command, Key::D),
            Group => (command, Key::G),
            Remove => (plain, Key::Delete),
            Scan => (command, Key::N),
            Preview => (shift, Key::P),
            ScanArea => (shift, Key::C),
            PageCopies => (shift, Key::Y),
            RotateBacks => (shift, Key::U),
            SkipBlankBacks => (shift, Key::H),
            Series => (shift, Key::N),
            NextGroup => (shift, Key::J),
            Timer => (shift, Key::L),
            Finish => (command, Key::Enter),
            Cancel => (plain, Key::Escape),
            Refresh => (plain, Key::F5),
            Left => (shift, Key::R),
            Right => (command, Key::R),
            HalfTurn => (command, Key::Num2),
            Orient(scanna::PageOrientation::Portrait) => (shift, Key::Num1),
            Orient(scanna::PageOrientation::Landscape) => (shift, Key::Num2),
            SelectedBacks => (command, Key::U),
            SelectBlankBacks => (command, Key::K),
            Book => (shift, Key::B),
            Split => (shift, Key::X),
            Earlier => (command, Key::ArrowLeft),
            Later => (command, Key::ArrowRight),
            Place => (shift, Key::M),
            Process => (command, Key::E),
            Curve => (shift, Key::E),
            Histogram => (command, Key::T),
            Apply => (shift, Key::Enter),
            Read => (shift, Key::T),
            Analyze => (shift, Key::I),
            Details => return Some(super::super::defaults::details_shortcut()),
            Fit => (command, Key::Num0),
            Bed => (command, Key::B),
            Page => (command, Key::L),
            GoToPage => (plain, Key::F6),
            FirstPage => (command, Key::Home),
            LastPage => (command, Key::End),
            Next => (plain, Key::PageDown),
            Previous => (plain, Key::PageUp),
            Insert => (command, Key::I),
            Rescan => (shift, Key::K),
            Network | Sample | Ungroup | NextArea | Searchable | Text | Appearance(_) => {
                return None;
            }
        };
        Some(KeyboardShortcut::new(mods, key))
    }

    pub(super) fn enabled(self, w: &Workspace) -> bool {
        use Command::*;
        let scanner = &w.scanner;
        let series = scanner.series_pages().is_some();
        let has = w.document.page().is_some();
        if self == Finish {
            return w.can_finish_series();
        }
        if self == Cancel {
            return scanner.transfer.is_some() || scanner.feeder_batches().is_some();
        }
        if matches!(self, Appearance(_)) {
            return true;
        }
        if self == Details && w.active_page_copies().is_some() {
            return true;
        }
        if self != Read
            && let Some(worker) = &w.worker
            && let Some(number) = worker.review.position()
        {
            let index = number.index();
            return match self {
                FirstPage => index > 0 || worker.review.selection().is_none(),
                Previous => index > 0,
                Next => index + 1 < worker.received(),
                Page => has && (w.show_scan_preview || worker.review.selection().is_some()),
                LastPage => worker
                    .review
                    .selection()
                    .is_none_or(|selected| selected.index() + 1 < worker.received()),
                GoToPage => true,
                Fit => worker.review.selection().is_some(),
                Bed => !w.show_scan_preview || worker.review.selection().is_some(),
                _ => false,
            };
        }
        if w.worker.is_some() && self != Read {
            return false;
        }
        match self {
            Read => w.can_open_reading(),
            Export | Searchable | Text | ExportGroups | Protect | Print | Remove | Left | Right
            | HalfTurn | Histogram | Analyze | Page | Group | SelectAll | SelectPages => has,
            Orient(target) => has && w.selected_orientation().can_turn_to(target),
            SelectBlankBacks => w.has_back(),
            SelectedBacks => !w.edits.marked.is_empty() && w.has_back(),
            SelectGroup => w.document.pages().iter().any(|page| page.group().is_some()),
            Ungroup => w.can_ungroup(),
            SaveToProfile => has && scanner.options.output.can_save(),
            Book => w.can_frame_areas(),
            NextArea => super::super::preview::regions::can_cycle(w),
            Split => w.can_split_areas(),
            Earlier => w.can_move(scanna::PageMove::Earlier),
            Later => w.can_move(scanna::PageMove::Later),
            Place => w.can_place_pages(),
            GoToPage => has && w.document.pages().len() > 1,
            FirstPage | Previous | ExtendBack => w.document.selection().is_some_and(|i| i > 0),
            LastPage | Next | ExtendForward => w
                .document
                .selection()
                .is_some_and(|i| i + 1 < w.document.pages().len()),
            Undo => !w.edits.history.is_empty(),
            Redo => !w.edits.future.is_empty(),
            Clear => !w.edits.marked.is_empty(),
            Scan => {
                !w.scanner_busy()
                    && scanner.group_draft.is_none()
                    && scanner.request(false).is_some()
            }
            Preview => !w.scanner_busy() && scanner.request(true).is_some(),
            ScanArea | PageCopies => {
                !series && !w.scanner_busy() && scanner.request(false).is_some()
            }
            RotateBacks => !w.scanner_busy() && scanner.can_edit_duplex(),
            SkipBlankBacks => w.can_skip_blank_backs(),
            Series => {
                !w.scanner_busy() && (scanner.can_start_series() || scanner.can_repeat_feeder())
            }
            NextGroup => series && !w.scanner_busy(),
            Timer => scanner.countdown().is_some() && scanner.group_draft.is_none(),
            Finish | Cancel => false,
            Details => {
                w.operation_details.is_some() || w.status.has_report() || w.last_export.is_some()
            }
            Refresh | Network | Sample | ImageSource | Profiles => !series && !w.scanner_busy(),
            Insert | Rescan => {
                has && !series
                    && !w.scanner_busy()
                    && scanner.request(false).is_some_and(|request| {
                        self != Rescan || request.feeder_duplex != Some(true)
                    })
            }
            Curve => !series,
            Apply => w.can_adjust(),
            Open | Quit | Process | Fit | Bed | Appearance(_) => true,
        }
    }

    pub(super) fn run(self, w: &mut Workspace, ctx: &egui::Context) {
        use Command::*;
        if !self.enabled(w) {
            return;
        }
        if let Some(worker) = &mut w.worker
            && let Some(number) = worker.review.position()
        {
            let index = number.index();
            match self {
                Fit => return worker.side_canvas.fit(),
                Bed | Page => {
                    worker.inspect(None, ctx);
                    return w.show_scanner_preview(self == Bed);
                }
                GoToPage => return w.edits.navigation.request_focus(),
                FirstPage | LastPage | Next | Previous => {
                    let target = match self {
                        FirstPage => 0,
                        Previous => index.saturating_sub(1),
                        Next => index + 1,
                        _ => worker.received() - 1,
                    };
                    return worker.inspect(scanna::PageNumber::from_index(target), ctx);
                }
                _ => {}
            }
        }
        match self {
            Appearance(preference) => ctx.set_theme(preference),
            Open => w.open_files(super::super::FileMode::Import, ctx),
            Export => w.open_export(ctx),
            Searchable => w.open_document_export(scanna::ExportFormat::SearchablePdf, ctx),
            Text => w.open_document_export(scanna::ExportFormat::Text, ctx),
            ExportGroups => w.export_groups(ctx),
            SaveToProfile => w.save_to_profile(ctx),
            Protect => w.open_protection(ctx),
            Print => w.open_printer(ctx),
            Profiles => {
                if w.preferences.visible {
                    super::super::focus(ctx, "Profiles and devices");
                }
                w.preferences.visible = true;
            }
            Quit => w.request_close(ctx),
            Undo => w.undo(ctx),
            Redo => w.redo(ctx),
            SelectAll => w.select_all(),
            SelectPages => w.open_page_selection(ctx),
            SelectGroup => w.open_group_finder(ctx),
            Ungroup => w.ungroup(),
            Clear => w.clear_selection(),
            Group => w.open_group(ctx),
            Remove => w.remove(ctx),
            Scan => w.run_scan(false, ctx),
            Preview => w.run_scan(true, ctx),
            ScanArea => w.open_scan_area(ctx),
            PageCopies => w.open_page_copies(ctx),
            RotateBacks => w.scanner.toggle_backs(),
            SkipBlankBacks => {
                w.set_skip_blank_backs(!w.skips_blank_backs());
            }
            Series => w.start_series(ctx),
            NextGroup => w.open_next_group(ctx),
            Timer => w.scanner.toggle_timer(ctx),
            Finish => w.end_series(ctx),
            Cancel => w.cancel_scan(),
            Refresh => w.refresh_scanners(ctx),
            Network => w.discover_network(ctx),
            Sample => w.choose_sample(ctx),
            ImageSource => w.open_files(super::super::FileMode::Source, ctx),
            Insert | Rescan => {
                let placement = if self == Rescan {
                    Placement::Replace
                } else {
                    Placement::After
                };
                if w.prepare_placement(placement) {
                    w.run_scan(false, ctx);
                }
            }
            Left | Right => w.rotate(self == Right, ctx),
            HalfTurn => w.turn_pages(scanna::PageTurn::Half, ctx),
            Orient(target) => w.orient_pages(target, ctx),
            SelectedBacks => w.rotate_selected_backs(ctx),
            SelectBlankBacks => w.select_blank_backs(ctx),
            Book => w.frame_book(),
            NextArea => super::super::preview::regions::cycle(w),
            Split => w.split_areas(ctx),
            Earlier => w.move_selected(scanna::PageMove::Earlier, ctx),
            Later => w.move_selected(scanna::PageMove::Later, ctx),
            Place => w.open_move(ctx),
            Process => {
                w.edits.focus_curve = false;
                w.edits.adjusting = !w.edits.adjusting;
            }
            Curve => {
                w.edits.adjusting = true;
                w.edits.focus_curve = true;
            }
            Apply => w.adjust(ctx, false),
            Read => w.recognize(ctx),
            Histogram => w.open_histogram(ctx),
            Analyze => w.analyze(ctx),
            Details => super::super::chrome::open_details(w, ctx),
            Fit => w.canvas.fit(),
            Bed | Page => w.show_scanner_preview(self == Bed),
            GoToPage => w.edits.navigation.request_focus(),
            FirstPage => w.select(0, ctx),
            LastPage => w.select(w.document.pages().len() - 1, ctx),
            Next | Previous | ExtendBack | ExtendForward => {
                if let Some(index) = w.document.selection() {
                    let destination = if matches!(self, Next | ExtendForward) {
                        index + 1
                    } else {
                        index.saturating_sub(1)
                    };
                    if matches!(self, ExtendBack | ExtendForward) {
                        w.mark(destination, Modifiers::SHIFT, ctx);
                    } else {
                        w.select(destination, ctx);
                    }
                }
            }
        }
    }
}

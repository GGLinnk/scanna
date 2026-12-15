//! Edit a relative filename without applying the profile or starting recognition.

use super::{alt_shortcut, defaults::*, theme};
use crate::desktop::layout::focus_text;
use eframe::egui::{self, Align, Key, Layout, Popup, TextBuffer, Ui, text::CCursorRange};
use scanna::OutputPlan;

const FILE: &[(&str, &str)] = &[
    ("Group name", "{group}"),
    ("File counter", "{counter}"),
    ("First page number", "{page}"),
    ("Page count", "{pages}"),
    ("Profile name", "{profile}"),
    ("Scanner identifier", "{scanner}"),
];
const CLOCK: &[(&str, &str)] = &[
    ("Date", "{date}"),
    ("Time", "{time}"),
    ("Date and time", "{datetime}"),
    ("Year", "{year}"),
    ("Month", "{month}"),
    ("Day", "{day}"),
];
const TEXT: &[(&str, &str)] = &[
    ("Title", "{title}"),
    ("Sender", "{sender}"),
    ("Document type", "{type}"),
    ("Document date", "{doc_date}"),
    ("Suggested name", "{suggested}"),
];

type FieldGroup = (&'static str, &'static [(&'static str, &'static str)]);

const GROUPS: &[FieldGroup] = &[
    ("Document", FILE),
    ("Export date", CLOCK),
    ("Recognized text", TEXT),
];

#[test]
fn every_offered_field_can_be_previewed_and_has_a_distinct_name() {
    let mut profile = scanna::ScanProfile::default();
    let mut labels = std::collections::BTreeSet::new();
    let mut tokens = std::collections::BTreeSet::new();
    for &(_, fields) in GROUPS {
        for &(label, token) in fields {
            assert!(labels.insert(label));
            assert!(tokens.insert(token));
            profile.output.template = token.into();
            profile.output.validate_template().unwrap();
            assert!(profile.preview_path([], "Receipts").unwrap().is_relative());
        }
    }
}

fn picker(ui: &mut Ui) -> (Option<&'static str>, bool) {
    let label = "Insert field";
    let button = ui.add(theme::quiet((
        theme::cue(ui, label, Key::F),
        theme::Icon::Expand.atom(),
    )));
    let id = Popup::default_response_id(&button);
    let cancel =
        Popup::is_id_open(ui.ctx(), id) && ui.input(|input| input.key_pressed(Key::Escape));
    let shortcut = alt_shortcut(ui, Key::F);
    if shortcut {
        Popup::open_id(ui.ctx(), id);
    }
    let opening = button.clicked() || shortcut;
    let mut choice = None;
    Popup::menu(&button)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(theme::ACTION_PADDING)
        .accessible_name("Filename fields")
        .show(|ui| {
            theme::menu_list(ui);
            ui.set_width(FIELD_MENU_WIDTH);
            let gap = theme::ACTION_PADDING / 2.;
            ui.spacing_mut().item_spacing.y = gap;
            let heading = ui.text_style_height(&egui::TextStyle::Button);
            egui::ScrollArea::vertical()
                .animated(false)
                .max_height(heading + FIELD_MENU_ROWS * (theme::CONTROL_HEIGHT + gap))
                .show(ui, |ui| {
                    for (group, &(heading, fields)) in GROUPS.iter().enumerate() {
                        if group != 0 {
                            theme::separate_sections(ui);
                        }
                        ui.label(theme::emphasis(heading).color(theme::palette(ui.ctx()).accent));
                        for (index, &(label, token)) in fields.iter().enumerate() {
                            let row = ui.add_sized(
                                [ui.available_width(), theme::CONTROL_HEIGHT],
                                theme::quiet(label).shortcut_text(token),
                            );
                            ui.ctx().accesskit_node_builder(row.id, |node| {
                                node.set_label(label);
                                node.set_description(token);
                            });
                            if opening && group == 0 && index == 0 {
                                row.request_focus();
                            }
                            if row.gained_focus() {
                                row.scroll_to_me(Some(Align::Center));
                            }
                            if row.clicked() {
                                choice = Some(token);
                                ui.close();
                            }
                        }
                    }
                });
        });
    let expanded = Popup::is_id_open(ui.ctx(), id);
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(label);
        node.set_keyboard_shortcut("Alt+F");
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(expanded);
    });
    (choice, cancel)
}

// TextEdit collapses the selection when the popup takes focus.
// Only reuse character positions from the same draft.
fn selection(ui: &Ui, editor: egui::Id, template: &str) -> Option<CCursorRange> {
    let (version, cursor) =
        ui.data(|data| data.get_temp::<(egui::Id, CCursorRange)>(editor.with("selection")))?;
    (version == editor.with(template)).then_some(cursor)
}

fn replace(template: &mut String, selection: Option<CCursorRange>, token: &str) -> usize {
    let start = if let Some(cursor) = selection {
        let range = cursor.as_sorted_char_range();
        let start = range.start;
        template.delete_char_range(range);
        start
    } else {
        template.chars().count().into()
    };
    start.0 + template.insert_text(token, start)
}

#[test]
fn field_insertion_uses_character_offsets_across_writing_systems() {
    use egui::text::CCursor;
    let mut template = String::from("Été/東京 下書き文書");
    let selection = CCursorRange::two(CCursor::new(10), CCursor::new(7));
    let end = replace(&mut template, Some(selection), "{counter}");
    assert_eq!(template, "Été/東京 {counter}文書");
    assert_eq!(end, "Été/東京 {counter}".chars().count());
}

pub(super) fn edit(ui: &mut Ui, plan: &mut OutputPlan) {
    let (heading, (choice, cancel)) = theme::action_row(ui, |ui| {
        let label = ui.label(theme::heading(ui, "Filename template", Key::N));
        let choice = ui
            .with_layout(Layout::right_to_left(Align::Center), picker)
            .inner;
        (label.id, choice)
    })
    .inner;
    let editor = ui.make_persistent_id("output-template");
    if let Some(token) = choice {
        let template = &mut plan.template;
        let cursor = selection(ui, editor, template);
        let end = replace(template, cursor, token);
        focus_text(ui, editor, end..end);
    }
    theme::action_row(ui, |ui| {
        let width = ui.available_width() - theme::FIELD_HEIGHT - ui.spacing().item_spacing.x;
        let mut field = ui
            .add_sized(
                [width, theme::FIELD_HEIGHT],
                theme::field(&mut plan.template)
                    .id(editor)
                    .hint_text("Enter a template"),
            )
            .labelled_by(heading);
        if choice.is_some() {
            field.mark_changed();
        }
        if alt_shortcut(ui, Key::N) || choice.is_some() {
            field.request_focus();
            field.scroll_to_me(None);
        }
        if cancel && let Some(cursor) = selection(ui, editor, &plan.template) {
            let mut state = egui::TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
            state.cursor.set_char_range(Some(cursor));
            state.store(ui.ctx(), editor);
            field.request_focus();
        }
        if field.has_focus()
            && let Some(cursor) = egui::TextEdit::load_state(ui.ctx(), editor)
                .and_then(|state| state.cursor.char_range())
        {
            let version = editor.with(&plan.template);
            ui.data_mut(|data| data.insert_temp(editor.with("selection"), (version, cursor)));
        }
        let issue = plan
            .validate_template()
            .err()
            .map(|error| error.to_string());
        theme::field_issue(ui, &field, issue.as_deref());
    });
}

use eframe::egui::{self, AtomExt};

use crate::desktop::{Workspace, theme};

mod defaults;
mod drag;
mod finder;
pub(in crate::desktop) use finder::GroupFinder;
pub(super) use finder::show as finder;
mod grouping;
mod navigation;
pub(in crate::desktop) use navigation::PageNavigation;
mod placement;
pub(in crate::desktop) use placement::MoveDraft;
pub(super) use placement::show as placement;
mod selection;
#[cfg(test)]
mod tests;
use defaults::*;
pub(super) use grouping::show as grouping;
pub(super) use selection::show as selection;

pub(super) fn draw(workspace: &mut Workspace, ui: &mut egui::Ui, active: bool) {
    let count = workspace.document.pages().len();
    ui.horizontal(|ui| {
        ui.label(theme::emphasis("Pages"));
        navigation::draw(workspace, ui, active);
        if let Some(worker) = &workspace.worker
            && worker.received() > 0
        {
            theme::separate_sections(ui);
            ui.label(theme::muted("Incoming"));
            for item in &worker.recent {
                ui.add(egui::Image::new(item).max_width(28.).max_height(28.));
            }
            return;
        }
        if workspace.document.selection().is_some() {
            theme::separate_sections(ui);
            ui.add_enabled_ui(active, |ui| {
                groups(workspace, ui);
            });
            let whole = workspace.export_format.is_multipage()
                || workspace.scanner.options.batch.needs_folder();
            let sources = if !workspace.edits.marked.is_empty() {
                workspace.edits.marked.len()
            } else if whole {
                count
            } else {
                1
            };
            let outputs = workspace.export_views(whole).count();
            if outputs > sources {
                ui.label(theme::muted(format!("{outputs} pages on export")))
                    .on_hover_text("Each numbered crop contributes one page, in order.");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(active, |ui| {
                    if ui.available_width() < TOOLS_MIN_WIDTH {
                        ui.menu_button("Page actions", |ui| {
                            theme::menu_list(ui);
                            page_actions(workspace, ui, true);
                        });
                    } else {
                        page_actions(workspace, ui, false);
                    }
                });
            });
        }
    });
    let count = workspace.document.pages().len();
    if !active || count == 0 || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        workspace.edits.dragged = None;
    }
    if count == 0 {
        return;
    }

    ui.add_space(theme::ACTION_PADDING);
    let selected = workspace.document.selection();
    let mut clicked = None;
    let mut drop_at = None;
    let stride = TILE_WIDTH + ui.spacing().item_spacing.x;
    let extent = count as f32 * stride - ui.spacing().item_spacing.x;
    let width = ui.available_width();
    let overflow = extent > width;
    let mut area = egui::ScrollArea::new([overflow, false]);
    if workspace.edits.scroll_to_page
        && let Some(index) = selected
    {
        let middle = f32::midpoint(0., width - TILE_WIDTH);
        let offset = (index as f32 * stride - middle).clamp(0., (extent - width).max(0.));
        // A new batch can move the edge past the previous frame's scroll bounds.
        // Skip the spring for this jump while retaining it for manual scrolling.
        ui.spacing_mut().scroll.kinetic.rubber_band = false;
        area = area.horizontal_scroll_offset(offset);
        workspace.edits.scroll_to_page = false;
    }
    area.id_salt(("document-pages", overflow))
        .auto_shrink([false, true])
        .show_viewport(ui, |ui, viewport| {
            let first = ((viewport.min.x / stride).floor() as usize).min(count);
            let end = ((viewport.max.x / stride).ceil() as usize).min(count);
            ui.set_min_width(extent);
            ui.horizontal(|ui| {
                ui.spacing_mut().icon_spacing = theme::SECTION_SPACE + theme::ACTION_PADDING;
                ui.add_space(first as f32 * stride);
                for index in first..end {
                    let page = &workspace.document.pages()[index];
                    let texture = workspace.thumbnails.entry(index).or_insert_with(|| {
                        theme::texture(ui.ctx(), "page-thumbnail", &page.thumbnail())
                    });
                    let image = egui::Atom::paint(egui::Vec2::splat(THUMBNAIL_EDGE), |ui, slot| {
                        let pixels = texture.resolution_vec2();
                        let size = pixels * (THUMBNAIL_EDGE / pixels.max_elem());
                        let bounds = egui::Rect::from_center_size(slot.rect.center(), size);
                        egui::Image::new(&*texture).paint_at(ui, bounds);
                    });
                    let (label, caption) = tile_caption(ui, page, index + 1);
                    let marked = if workspace.edits.marked.is_empty() {
                        selected == Some(index)
                    } else {
                        workspace.edits.marked.contains(&index)
                    };
                    let text = caption
                        .atom_grow(true)
                        .atom_align(egui::Align2::LEFT_CENTER);
                    let tile = egui::Button::new((image, text))
                        .gap(ui.spacing().icon_spacing)
                        .selected(marked)
                        .frame_when_inactive(marked)
                        .sense(egui::Sense::click_and_drag())
                        .truncate();
                    let tile = ui
                        .add_enabled_ui(active, |ui| ui.add_sized([TILE_WIDTH, TILE_HEIGHT], tile))
                        .inner;
                    if selected == Some(index) {
                        ui.painter().rect_stroke(
                            tile.rect,
                            5.,
                            egui::Stroke::new(1.5, theme::palette(ui.ctx()).accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let [width, height] = page.dimensions();
                    let depth = page.bits_per_channel();
                    let hint = format!("{label}\n{width} × {height} px\n{depth} bits per channel");
                    let tile = tile.accessible_name(label);
                    if active && let Some(target) = drag::target(workspace, ui, &tile, index) {
                        drop_at = Some(target);
                    }
                    if tile.on_hover_text(hint).clicked() {
                        clicked = Some(index);
                    }
                }
            });
            if overflow && workspace.edits.dragged.is_some() {
                drag::scroll(ui, viewport, extent);
            }
        });
    if ui.input(|i| !i.pointer.primary_down() || i.pointer.interact_pos().is_none())
        && let Some(from) = workspace.edits.dragged.take()
        && ui.input(|i| i.pointer.primary_released())
        && let Some(movement) = drop_at
    {
        workspace.move_pages(Some(from), movement, ui.ctx());
    }
    if let Some(index) = clicked {
        workspace.mark(index, ui.input(|i| i.modifiers), ui.ctx());
    }
}

fn tile_caption(
    ui: &egui::Ui,
    page: &scanna::Page,
    number: usize,
) -> (String, std::sync::Arc<egui::Galley>) {
    let width = TILE_WIDTH
        - THUMBNAIL_EDGE
        - ui.spacing().button_padding.x * 2.
        - ui.spacing().icon_spacing;
    let font = egui::TextStyle::Small.resolve(ui.style());
    let color = theme::palette(ui.ctx()).text;
    let name = page.name();
    let areas = page.areas().0.len();
    let details = match areas {
        0 => None,
        1 => Some("1 area".to_owned()),
        _ => Some(format!("{areas} areas")),
    };
    let lines = if let Some(side) = page.sheet_side() {
        let (face, suffix) = match side {
            scanna::SheetSide::Front => ("Front", " · Front"),
            scanna::SheetSide::Back => ("Back", " · Back"),
        };
        let short = name.strip_suffix(suffix).unwrap_or(name);
        let title = page.group().unwrap_or(short);
        let subtitle = match details {
            Some(count) => format!("{face} · {count}"),
            None if page.group().is_some() => format!("{face} · {short}"),
            None => face.to_owned(),
        };
        Some((title, subtitle))
    } else if let Some(group) = page.group() {
        let subtitle = details.map_or_else(|| name.to_owned(), |count| format!("{count}   {name}"));
        Some((group, subtitle))
    } else {
        details.map(|count| (name, count))
    };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.break_anywhere = true;
    let primary = egui::TextFormat::simple(font.clone(), color);
    let mut label = if let Some((title, subtitle)) = lines {
        // Fit the heading independently so a long name cannot push the side out of view.
        let mut heading = egui::text::LayoutJob::simple_singleline(
            format!("{number}   {title}").replace(['\r', '\n'], " "),
            font.clone(),
            color,
        );
        heading.wrap = egui::text::TextWrapping::truncate_at_width(width);
        let line = ui.painter().layout_job(heading);
        let visible = line.rows.first().map(|row| row.text()).unwrap_or_default();
        job.append(&visible, 0., primary);
        job.append(
            &format!("\n{}", subtitle.replace(['\r', '\n'], " ")),
            0.,
            egui::TextFormat::simple(font, theme::palette(ui.ctx()).muted),
        );
        job.wrap.max_rows = 2;
        format!("{number}   {title}\n{subtitle}")
    } else {
        let label = format!("{number}   {name}");
        job.append(&label.replace(['\r', '\n'], " "), 0., primary);
        job.wrap.max_rows = 1;
        label
    };
    if page.sheet_side().is_some() && page.group().is_some() && areas > 0 {
        label.push('\n');
        label.push_str(name);
    }
    (label, ui.painter().layout_job(job))
}

fn groups(workspace: &mut Workspace, ui: &mut egui::Ui) {
    let marked = workspace.edits.marked.len();
    let label = if marked > 0 {
        format!("{marked} selected")
    } else {
        "Groups".into()
    };
    let menu = ui.menu_button(label, |ui| {
        theme::menu_list(ui);
        if ui.button("Group selection").clicked() {
            workspace.open_group(ui.ctx());
            ui.close();
        }
        if ui
            .add_enabled(workspace.can_ungroup(), egui::Button::new("Ungroup"))
            .clicked()
        {
            workspace.ungroup();
            ui.close();
        }
        theme::separate_groups(ui);
        if ui.button("Select all").clicked() {
            workspace.select_all();
            ui.close();
        }
        if ui.button("Select pages…").clicked() {
            workspace.open_page_selection(ui.ctx());
            ui.close();
        }
        if ui
            .add_enabled(
                workspace.can_place_pages(),
                egui::Button::new("Move pages…"),
            )
            .clicked()
        {
            workspace.open_move(ui.ctx());
            ui.close();
        }
        if ui.button("Clear selection").clicked() {
            workspace.clear_selection();
            ui.close();
        }
        let names = workspace.document.groups();
        if names.is_empty() {
            return;
        }
        theme::separate_groups(ui);
        if ui.button("Select group…").clicked() {
            workspace.open_group_finder(ui.ctx());
            ui.close();
            return;
        }
        if names.len() <= QUICK_GROUPS {
            ui.set_max_width(GROUP_MENU_WIDTH);
            let name = names.into_iter().find(|name| {
                ui.add(egui::Button::new(*name).truncate())
                    .on_hover_text(*name)
                    .clicked()
            });
            if let Some(name) = name.map(str::to_owned) {
                workspace.select_group(&name, ui.ctx());
                ui.close();
            }
        }
    });
    let modifier = if cfg!(target_os = "macos") {
        "Command"
    } else {
        "Ctrl"
    };
    menu.response.on_hover_text(format!("{modifier}-click to toggle pages.\nShift-click or use Shift+Left and Shift+Right to extend a range.\nExport and print use the selection."));
}

fn page_actions(workspace: &mut Workspace, ui: &mut egui::Ui, menu: bool) {
    let button = |label: &'static str| egui::Button::new(label).frame_when_inactive(false);
    let remove = |ui: &mut egui::Ui| {
        ui.add(button("Remove"))
            .on_hover_text("Remove the selected pages")
            .clicked()
    };
    // The toolbar flows right to left. Keep Remove last in the vertical menu as well.
    let mut removed = false;
    if !menu {
        removed = remove(ui);
        theme::separate_tools(ui);
    }
    let later = ui
        .add_enabled(
            workspace.can_move(scanna::PageMove::Later),
            button("Move later"),
        )
        .clicked();
    let earlier = ui
        .add_enabled(
            workspace.can_move(scanna::PageMove::Earlier),
            button("Move earlier"),
        )
        .clicked();
    let right = ui.add(button("Rotate right")).clicked();
    let left = ui.add(button("Rotate left")).clicked();
    if menu {
        theme::separate_groups(ui);
        removed = remove(ui);
    }
    if removed {
        workspace.remove(ui.ctx());
    } else if later {
        workspace.move_selected(scanna::PageMove::Later, ui.ctx());
    } else if earlier {
        workspace.move_selected(scanna::PageMove::Earlier, ui.ctx());
    } else if right || left {
        workspace.rotate(right, ui.ctx());
    } else {
        return;
    }
    if menu {
        ui.close();
    }
}

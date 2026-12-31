use super::controls::{act, control_keytip};
use super::{Color32, Icon, Sense, SheetApp, Stroke, StrokeKind, Tokens, Ui, icon_button, json, pos2, small_button, theme, theme_choices, vec2};

/// macOS draws the window into the title bar (`with_fullsize_content_view`) and AppKit paints the
/// traffic lights itself, centred in its standard 28 pt title-bar band. Moving them would take
/// AppKit calls (`unsafe`, forbidden here), so on macOS the title bar is that band: the lights sit
/// vertically centred in it, with the controls beside them (#170).
const MAC: bool = cfg!(target_os = "macos");

pub const MAC_TITLE_BAR: f32 = 28.0;

/// The traffic lights as AppKit lays them out: button diameter, centre-to-centre pitch and the
/// first button's left edge (8–10 pt depending on the macOS version; the larger value keeps the
/// gap after them from shrinking).
const MAC_LIGHT: f32 = 12.0;

const MAC_LIGHT_PITCH: f32 = 20.0;

const MAC_LIGHTS_LEFT: f32 = 10.0;

/// Where title-bar content starts on macOS: the end of the three lights plus the gap the lights
/// keep from the top of the window.
pub const MAC_CONTENT_LEFT: f32 = MAC_LIGHTS_LEFT + 2.0 * MAC_LIGHT_PITCH + MAC_LIGHT + (MAC_TITLE_BAR - MAC_LIGHT) / 2.0;

/// Leave room for the macOS traffic lights when the content extends into the title bar.
pub const TITLE_LEFT_PAD: f32 = if MAC { MAC_CONTENT_LEFT } else { 8.0 };

pub(super) const TITLE_BAR_H: f32 = if MAC { MAC_TITLE_BAR } else { 38.0 };

/// The tallest title-bar controls, smaller on macOS to keep a margin in the shorter bar.
pub(super) const TITLE_CONTROL_H: f32 = if MAC { 22.0 } else { 26.0 };

/// Draws the title bar: drag/maximize, AutoSave toggle, Quick Access, search and theme controls, with a truncated title beside Quick Access.
pub fn title_bar(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let ch = TITLE_CONTROL_H;
    egui::Panel::top("title_bar").show_separator_line(false).exact_size(TITLE_BAR_H).frame(egui::Frame::NONE.fill(t.window)).show(ui, |ui| {
        let rect = ui.max_rect();
        super::liquid_metal(ui, rect, false);
        // Dragging the empty title area moves the window.
        let drag_rect = if app.window_controls && !ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)) {
            egui::Rect::from_min_max(rect.min + vec2(RESIZE_BAND, RESIZE_BAND), rect.max - vec2(RESIZE_BAND, 0.0))
        } else {
            rect
        };
        let bg = ui.interact(drag_rect, ui.scope_id().with("drag_title"), Sense::click_and_drag());
        if bg.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if bg.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(TITLE_LEFT_PAD);
            let id = egui::Id::unique("alt-xlsx.title_app_icon");
            let icon = ui.ctx().data_mut(|data| data.get_temp::<egui::TextureHandle>(id)).or_else(|| {
                let png = include_bytes!("../../../../assets/app-icon/hicolor/128x128/apps/io.github.fukaminlab.altxlsx.png");
                let rgba = image::load_from_memory(png).ok()?.into_rgba8();
                let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
                let texture = ui.ctx().load_texture("alt-xlsx", pixels, egui::TextureOptions::LINEAR);
                ui.ctx().data_mut(|data| data.insert_temp(id, texture.clone()));
                Some(texture)
            });
            if let Some(icon) = icon {
                ui.add(egui::Image::new((icon.id(), vec2(20.0, 20.0))));
            }
            // AutoSave toggle (saves after each change when the workbook has a file).
            ui.label(egui::RichText::new(app.ui.language.tr("AutoSave")).font(theme::ui_font(12.5)).color(t.text_dim));
            let on = app.ui.autosave;
            let (r, resp) = ui.allocate_exact_size(vec2(30.0, 16.0), Sense::click());
            ui.painter().rect_filled(r, 8.0, if on { t.accent } else { Color32::TRANSPARENT });
            ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, if on { t.accent } else { t.text_dim }), StrokeKind::Inside);
            let knob = if on { pos2(r.right() - 8.0, r.center().y) } else { pos2(r.left() + 8.0, r.center().y) };
            ui.painter().circle_filled(knob, 5.0, if on { t.on_accent } else { t.text_dim });
            if resp.on_hover_text(app.ui.language.tr("AutoSave: save after every change (workbooks saved to a file)")).clicked() {
                app.toggle_autosave();
            }
            ui.add_space(6.0);
            let unified = cfg!(target_os = "windows") && app.window_controls;
            if !app.ui.quick_access_below {
                quick_access(app, ui, &t, rect.right());
            }
            let left_end = ui.min_rect().right();
            let half = (rect.center().x - left_end - 68.).min(rect.width() * 0.5 - 3. * CONTROL_W - 50.);
            let show_actions = unified && rect.width() >= 1000.0 && half >= 80.;
            let right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.window_controls {
                    ui.add_space(3.0 * CONTROL_W);
                }
                ui.add_space(8.0);
                if !show_actions {
                    let __k = icon_button(ui, Icon::Search, t.text_dim, "Search commands", vec2(28.0, ch));
                    control_keytip(app, ui, &__k, "commandSearch");
                    if __k.clicked() {
                        app.open_dialog("commandSearch", json!({}));
                    }
                }
                if unified {
                    let theme = icon_button(ui, Icon::Appearance, t.text_dim, "Display theme", vec2(28., ch));
                    theme.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, app.ui.language.tr("Display theme")));
                    egui::Popup::menu(&theme).show(|ui| theme_choices(app, ui));
                } else {
                    let lang = app.ui.language;
                    let theme = icon_button(ui, Icon::Appearance, t.text_dim, "Dark Mode", vec2(28.0, 26.0));
                    let dark = ui.ctx().theme() == egui::Theme::Dark;
                    theme.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, dark, lang.tr("Dark Mode")));
                    if theme.clicked() {
                        act(app, "view.darkMode", json!({}));
                    }
                    theme.context_menu(|ui| theme_choices(app, ui));
                }
                ui.min_rect().left()
            });
            let mut title_end = right.inner;
            if show_actions {
                // Wide where the window has room, but the title beside it keeps its share.

                let search_rect = egui::Rect::from_center_size(rect.center(), vec2((2.0 * half).clamp(160.0, 320.0), ch));
                if search_rect.left() - left_end >= 56.0 && search_rect.right() + TITLE_GAP <= right.inner {
                    title_end = search_rect.left();
                    ui.scope_builder(egui::UiBuilder::new().max_rect(search_rect), |ui| {
                        let label = app.ui.language.tr("Search commands");
                        let color = t.text_dim;
                        let glass =
                            egui::Atom::paint(vec2(14.0, 14.0), move |ui, args| crate::icons::paint(ui.painter(), args.rect, Icon::Search, color));
                        let text = egui::RichText::new(label).font(theme::ui_font(12.5)).color(color);
                        let search = ui.add_sized(search_rect.size(), egui::Button::new((glass, text)).right_text(()));
                        control_keytip(app, ui, &search, "commandSearch");
                        if search.clicked() {
                            app.open_dialog("commandSearch", json!({}));
                        }
                    });
                }
            }
            let title = app.session.active().map(|d| d.display_title()).unwrap_or_default();
            let dirty = app.session.active().is_some_and(|d| d.is_dirty());
            let max_w = title_max_width(left_end, title_end);
            if max_w >= 24.0 {
                paint_title(ui, pos2(left_end + TITLE_GAP, rect.center().y), &title, dirty, max_w, t.text);
            }
        });
    });
}

const QUICK_COMMANDS: &[(&str, &str, Icon)] = &[
    ("start", "Home", Icon::Home),
    ("file.save", "Save", Icon::Save),
    ("edit.undo", "Undo", Icon::Undo),
    ("undoList", "Undo list", Icon::Chevron),
    ("edit.redo", "Redo", Icon::Redo),
    ("file.new", "New Workbook", Icon::NewFile),
    ("file.open", "Open…", Icon::OpenFolder),
    ("file.saveAs", "Save As…", Icon::FileName),
    ("data.sortAscending", "Sort A to Z", Icon::SortAsc),
    ("formulas.calculateNow", "Calculate Now", Icon::Calc),
    ("file.print", "Print…", Icon::Print),
    ("home.bold", "Bold", Icon::Bold),
    ("home.italic", "Italic", Icon::Italic),
    ("home.underline", "Underline", Icon::Underline),
    ("home.wrapText", "Wrap Text", Icon::Wrap),
    ("home.percent", "Percent Style", Icon::Percent),
    ("home.comma", "Comma Style", Icon::Comma),
    ("home.increaseDecimal", "Increase Decimal", Icon::DecInc),
    ("home.decreaseDecimal", "Decrease Decimal", Icon::DecDec),
    ("home.increaseFontSize", "Increase Font Size", Icon::Plus),
    ("home.decreaseFontSize", "Decrease Font Size", Icon::Minus),
    ("formulas.autoSum", "AutoSum", Icon::Sum),
    ("data.sortDescending", "Sort Z to A", Icon::SortDesc),
    ("view.normal", "Normal", Icon::Normal),
    ("view.pageLayout", "Page Layout", Icon::PageLayout),
    ("view.pageBreakPreview", "Page Break Preview", Icon::PageBreak),
];

pub(crate) fn default_quick_access() -> Vec<String> {
    QUICK_COMMANDS[..5].iter().map(|(id, _, _)| (*id).into()).collect()
}

pub(crate) fn normalize_quick_access(order: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    order.retain(|id| QUICK_COMMANDS.iter().any(|(known, _, _)| known == id) && seen.insert(id.clone()));
}

fn run_quick_command(app: &mut SheetApp, id: &str) {
    match id {
        "start" => app.open_dialog("start", json!({})),
        "file.print" => app.open_backstage(crate::backstage::Page::Print),
        "file.save" if !app.commit_edit(0, 0, false, false) => {}
        _ => app.run_or_alert(id, json!({})),
    }
}

fn command_enabled(app: &SheetApp, id: &str) -> bool {
    match id {
        "edit.undo" => alt_xlsx_engine::cmd::can_undo(&app.session).is_ok(),
        "edit.redo" => alt_xlsx_engine::cmd::can_redo(&app.session).is_ok(),
        _ => true,
    }
}

fn undo_history(app: &mut SheetApp, ui: &mut Ui) {
    let labels: Vec<String> = if command_enabled(app, "edit.undo") {
        app.session.active().map(|d| d.undo.iter().rev().take(20).map(|e| e.label.clone()).collect()).unwrap_or_default()
    } else {
        Vec::new()
    };
    if labels.is_empty() {
        ui.label(app.ui.language.tr("Can't Undo"));
    }
    for (i, label) in labels.iter().enumerate() {
        if ui.button(crate::i18n::current(ui.ctx()).tr_fill("Undo {label}", &[("label", &(label).to_string())])).clicked() {
            app.run_or_alert("edit.undo", json!({"steps": i + 1}));
        }
    }
}

fn quick_access(app: &mut SheetApp, ui: &mut Ui, t: &Tokens, right_edge: f32) {
    let step = 26.0 + ui.spacing().item_spacing.x;
    // Keep space for the title, compact search, theme and native controls.
    let right_reserved = if app.ui.quick_access_below { 8.0 } else { 3.0 * CONTROL_W + 180.0 };
    let available = right_edge - ui.next_widget_position().x - right_reserved;
    let visible = ((available / step).floor() as usize).saturating_sub(1);
    let order = app.ui.quick_access.clone();
    for id in order.iter().take(visible) {
        let Some(&(_, label, icon)) = QUICK_COMMANDS.iter().find(|(known, _, _)| known == id) else { continue };
        let enabled = command_enabled(app, id);
        let resp = icon_button(ui, icon, if enabled { t.text_dim } else { t.text_disabled }, label, vec2(26.0, TITLE_CONTROL_H));
        // Preserve the shortcut in Save's accessible name, distinguishing it from dialog actions.
        if id != "file.save" {
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, app.ui.language.tr(label)));
        }
        if id == "start" {
            control_keytip(app, ui, &resp, "start");
        }
        if id == "undoList" {
            egui::Popup::menu(&resp).show(|ui| undo_history(app, ui));
        } else if resp.clicked() && enabled {
            run_quick_command(app, id);
        }
    }
    let label = "Quick access settings";
    let menu = icon_button(ui, Icon::Chevron, t.text_dim, label, vec2(26.0, TITLE_CONTROL_H));
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, app.ui.language.tr(label)));
    egui::Popup::menu(&menu).id(ui.make_persistent_id("quick_access_settings")).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(
        |ui| {
            let max_height = (ui.ctx().content_rect().height() - TITLE_BAR_H - 24.0).max(64.0);
            egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
                let lang = app.ui.language;
                if order.len() > visible {
                    for id in order.iter().skip(visible) {
                        let Some(&(_, label, _)) = QUICK_COMMANDS.iter().find(|(known, _, _)| known == id) else { continue };
                        if id == "undoList" {
                            ui.menu_button(lang.tr(label), |ui| undo_history(app, ui));
                        } else if ui.add_enabled(command_enabled(app, id), egui::Button::new(lang.tr(label))).clicked() {
                            ui.close();
                            run_quick_command(app, id);
                        }
                    }
                    ui.separator();
                }

                ui.strong(lang.tr(label));
                for &(id, label, _) in &QUICK_COMMANDS[..11] {
                    quick_checkbox(app, ui, id, label);
                }
                ui.separator();
                if ui.button(lang.tr("More commands")).clicked() {
                    app.ui.quick_access_editor = true;
                    app.ui.quick_access_filter.clear();
                    ui.close();
                }
                let place = if app.ui.quick_access_below { "Show Above the Ribbon" } else { "Show Below the Ribbon" };
                if ui.button(lang.tr(place)).clicked() {
                    app.ui.quick_access_below = !app.ui.quick_access_below;
                    ui.close();
                }
                ui.menu_button(lang.tr("Run command"), |ui| more_commands(app, ui));
            });
        },
    );
}

fn quick_checkbox(app: &mut SheetApp, ui: &mut Ui, id: &str, label: &str) {
    let mut chosen = app.ui.quick_access.iter().any(|entry| entry == id);
    if ui.checkbox(&mut chosen, app.ui.language.tr(label)).changed() {
        if chosen {
            app.ui.quick_access.push(id.into());
        } else {
            app.ui.quick_access.retain(|entry| entry != id);
        }
    }
}

pub(super) fn below_and_editor(app: &mut SheetApp, ui: &mut Ui) {
    if !app.chrome.title_bar {
        return;
    }
    let t = Tokens::get(ui.ctx());
    if app.ui.quick_access_below {
        egui::Panel::top("quick_access_below")
            .exact_size(30.)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(t.window).inner_margin(egui::Margin::symmetric(10, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let edge = ui.max_rect().right();
                    quick_access(app, ui, &t, edge);
                });
            });
    }
    if !app.ui.quick_access_editor {
        return;
    }
    let lang = app.ui.language;
    let mut open = true;
    egui::Window::new(lang.tr("Quick access settings"))
        .id(egui::Id::unique("qat_editor"))
        .open(&mut open)
        .collapsible(false)
        .default_width(480.)
        .show(ui.ctx(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut app.ui.quick_access_filter).hint_text(lang.tr("Search commands")));
            let filter = app.ui.quick_access_filter.trim().to_lowercase();
            ui.columns(2, |columns| {
                columns[0].strong(lang.tr("More commands"));
                egui::ScrollArea::vertical().id_salt("available").max_height(270.).show(&mut columns[0], |ui| {
                    for &(id, label, _) in QUICK_COMMANDS {
                        if lang.tr(label).to_lowercase().contains(&filter) || label.to_lowercase().contains(&filter) {
                            quick_checkbox(app, ui, id, label);
                        }
                    }
                });
                columns[1].strong(lang.tr("Quick Access Toolbar"));
                egui::ScrollArea::vertical().id_salt("chosen").max_height(270.).show(&mut columns[1], |ui| {
                    let order = app.ui.quick_access.clone();
                    for (index, id) in order.iter().enumerate() {
                        let Some(&(_, label, _)) = QUICK_COMMANDS.iter().find(|(k, _, _)| k == id) else { continue };
                        ui.horizontal(|ui| {
                            for (target, key, arrow) in
                                [(index.checked_sub(1), "Move Up", "↑"), ((index + 1 < order.len()).then_some(index + 1), "Move Down", "↓")]
                            {
                                let button = ui.add_enabled(target.is_some(), egui::Button::new(arrow));
                                button.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, target.is_some(), format!("{}: {}", lang.tr(key), lang.tr(label)))
                                });
                                if let Some(to) = target
                                    && button.clicked()
                                {
                                    app.ui.quick_access.swap(index, to);
                                }
                            }
                            if ui.button("×").on_hover_text(lang.tr("Remove")).clicked() {
                                app.ui.quick_access.remove(index);
                            }
                            ui.label(lang.tr(label));
                        });
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(lang.tr("Reset")).clicked() {
                    app.ui.quick_access = default_quick_access();
                }
                if ui.button(lang.tr("Close")).clicked() {
                    app.ui.quick_access_editor = false;
                }
            });
        });
    app.ui.quick_access_editor &= open;
}

pub(super) fn tab_actions(app: &mut SheetApp, ui: &mut Ui) {
    let share = small_button(ui, Icon::Share, "Share", "Share: export or save a copy", true);
    egui::Popup::menu(&share).show(|ui| share_choices(app, ui));
    let comments = small_button(ui, Icon::Comment, "Comments", "Comments", false);
    control_keytip(app, ui, &comments, "comments");
    if comments.clicked() {
        app.open_dialog("comments", json!({}));
    }
}

fn share_choices(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    if ui.button(lang.tr("Export as PDF…")).clicked() {
        app.run_or_alert("file.exportPdf", json!({}));
    }
    for (label, fmt) in [("Save a Copy as Excel Workbook (.xlsx)…", "xlsx"), ("Export as CSV…", "csv"), ("Export as Web Page (.html)…", "html")]
    {
        if ui.button(lang.tr(label)).clicked() {
            app.open_dialog("saveCopy", json!({"format": fmt}));
        }
    }
}

fn more_commands(app: &mut SheetApp, ui: &mut Ui) {
    for &(id, label, _) in &QUICK_COMMANDS[5..11] {
        if ui.button(app.ui.language.tr(label)).clicked() {
            run_quick_command(app, id);
        }
    }
}

/// Lay out the title truncated to fit `max_w` together with the unsaved marker (when `dirty`).
fn title_galleys(
    painter: &egui::Painter,
    title: &str,
    dirty: bool,
    max_w: f32,
    color: Color32,
) -> (std::sync::Arc<egui::Galley>, Option<std::sync::Arc<egui::Galley>>) {
    let font = theme::ui_bold(13.0);
    let dot = dirty.then(|| painter.layout_no_wrap(" •".to_string(), font.clone(), color));
    let dot_w = dot.as_ref().map_or(0.0, |g| g.size().x);
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((max_w - dot_w).max(0.0));
    (painter.layout_job(job), dot)
}

/// Gap kept between the title and the controls beside it.
const TITLE_GAP: f32 = 12.0;

/// Keep a gap on both sides of the available title slot.
fn title_max_width(left_end: f32, right_start: f32) -> f32 {
    (right_start - left_end - 2.0 * TITLE_GAP).max(0.0)
}

/// Paint the workbook title from the left edge of its slot, truncated with "…" to `max_w`. The unsaved
/// marker stays visible however short the title gets.
fn paint_title(ui: &Ui, anchor: egui::Pos2, title: &str, dirty: bool, max_w: f32, color: Color32) {
    let (galley, dot) = title_galleys(ui.painter(), title, dirty, max_w, color);
    let left = anchor.x;
    let top = anchor.y - galley.size().y / 2.0;
    let galley_w = galley.size().x;
    ui.painter().galley(pos2(left, top), galley, color);
    if let Some(dot) = dot {
        ui.painter().galley(pos2(left + galley_w, top), dot, color);
    }
}

/// Width of one window-control button on the title bar.
pub const CONTROL_W: f32 = 46.0;
const CONTROL_TITLE_H: f32 = 38.0;
const RESIZE_BAND: f32 = 8.0;
const CORNER: f32 = 16.0;

fn edge_direction(screen: egui::Rect, pos: egui::Pos2) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection::*;
    if !screen.contains(pos) {
        return None;
    }
    let (x, y) = (pos.x - screen.left(), pos.y - screen.top());
    let (right, bottom) = (screen.width() - x, screen.height() - y);
    if x.min(right).min(y).min(bottom) > RESIZE_BAND {
        return None;
    }
    Some(match (x < CORNER, right < CORNER, y < CORNER, bottom < CORNER) {
        (true, _, true, _) => NorthWest,
        (_, true, true, _) => NorthEast,
        (true, _, _, true) => SouthWest,
        (_, true, _, true) => SouthEast,
        (true, _, _, _) => West,
        (_, true, _, _) => East,
        (_, _, true, _) => North,
        _ => South,
    })
}

/// Draw application controls and edge resizing for frameless windows.
pub fn window_frame(app: &mut SheetApp, ctx: &egui::Context) {
    if !app.window_controls {
        return;
    }
    let (maximized, fullscreen) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if fullscreen {
        return;
    }
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let controls = egui::Rect::from_min_size(egui::pos2(screen.max.x - 3.0 * CONTROL_W, screen.min.y), egui::vec2(3.0 * CONTROL_W, CONTROL_TITLE_H));
    egui::Area::new(egui::Id::unique("gc_window_controls")).order(egui::Order::Foreground).fixed_pos(controls.min).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.horizontal(|ui| {
            for kind in ["minimize", "maximize", "close"] {
                let (r, resp) = ui.allocate_exact_size(egui::vec2(CONTROL_W, CONTROL_TITLE_H), egui::Sense::click());
                let label = app.ui.language.tr(match kind {
                    "minimize" => "Minimize",
                    "maximize" if maximized => "Restore Down",
                    "maximize" => "Maximize",
                    _ => "Close",
                });
                let hot = resp.hovered() || resp.is_pointer_button_down_on();
                if hot {
                    ui.painter().rect_filled(
                        r,
                        0.0,
                        if kind == "close" {
                            egui::Color32::from_rgb(0xC4, 0x2B, 0x1C)
                        } else if resp.is_pointer_button_down_on() {
                            t.pressed
                        } else {
                            t.hover
                        },
                    );
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                let m = r.center();
                let stroke = egui::Stroke::new(1.0, if kind == "close" && hot { egui::Color32::WHITE } else { t.text });
                match kind {
                    "minimize" => {
                        ui.painter().line_segment([egui::pos2(m.x - 5.0, m.y), egui::pos2(m.x + 5.0, m.y)], stroke);
                    }
                    "maximize" if maximized => {
                        let front = egui::Rect::from_min_size(egui::pos2(m.x - 5.0, m.y - 3.0), egui::vec2(8.0, 8.0));
                        ui.painter().rect_stroke(front, 0.0, stroke, egui::StrokeKind::Inside);
                        ui.painter().line_segment([egui::pos2(m.x - 3.0, m.y - 5.0), egui::pos2(m.x + 5.0, m.y - 5.0)], stroke);
                        ui.painter().line_segment([egui::pos2(m.x + 5.0, m.y - 5.0), egui::pos2(m.x + 5.0, m.y + 3.0)], stroke);
                    }
                    "maximize" => {
                        ui.painter().rect_stroke(egui::Rect::from_center_size(m, vec2(10.0, 10.0)), 0.0, stroke, StrokeKind::Inside);
                    }
                    _ => {
                        ui.painter().line_segment([m - egui::vec2(5.0, 5.0), m + egui::vec2(5.0, 5.0)], stroke);
                        ui.painter().line_segment([m + egui::vec2(5.0, -5.0), m - egui::vec2(5.0, -5.0)], stroke);
                    }
                }
                if resp.on_hover_text(label).clicked()
                    && (maximized || !ctx.input(|i| i.pointer.interact_pos().and_then(|p| edge_direction(screen, p)).is_some()))
                {
                    match kind {
                        "minimize" => app.run_or_alert("ui.window.minimize", json!({})),
                        "maximize" => app.run_or_alert("ui.window.maximize", json!({"on": !maximized})),
                        "close" => app.run_or_alert("ui.window.close", json!({})),
                        _ => {}
                    }
                }
            }
        });
    });
    if maximized {
        return;
    }
    let (pos, pressed) =
        ctx.input(|i| (if i.pointer.primary_down() { i.pointer.press_origin() } else { i.pointer.hover_pos() }, i.pointer.primary_pressed()));
    if let Some(dir) = pos.and_then(|p| edge_direction(screen, p)) {
        use egui::{CursorIcon, ResizeDirection::*};
        ctx.set_cursor_icon(match dir {
            North | South => CursorIcon::ResizeVertical,
            West | East => CursorIcon::ResizeHorizontal,
            NorthWest | SouthEast => CursorIcon::ResizeNwSe,
            NorthEast | SouthWest => CursorIcon::ResizeNeSw,
        });
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }
}

#[cfg(test)]
mod title_bar_tests {
    use super::*;

    #[test]
    fn frame_edges_cover_all_directions_without_claiming_the_interior() {
        use egui::ResizeDirection::*;
        let rect = egui::Rect::from_min_size(pos2(0., 0.), vec2(900., 600.));
        for (x, y, dir) in [
            (7., 300., West),
            (893., 300., East),
            (450., 7., North),
            (450., 593., South),
            (12., 4., NorthWest),
            (894., 11., NorthEast),
            (5., 590., SouthWest),
            (889., 595., SouthEast),
        ] {
            assert_eq!(edge_direction(rect, pos2(x, y)), Some(dir));
        }
        for p in [pos2(877., 19.), pos2(450., 300.), pos2(-1., 10.)] {
            assert_eq!(edge_direction(rect, p), None);
        }
    }

    #[test]
    fn mac_title_bar_centres_and_clears_the_traffic_lights() {
        // The lights are centred in the bar, and content keeps the same gap after them.
        let margin = (MAC_TITLE_BAR - MAC_LIGHT) / 2.0;
        let lights_end = MAC_LIGHTS_LEFT + 2.0 * MAC_LIGHT_PITCH + MAC_LIGHT;
        assert_eq!(MAC_CONTENT_LEFT - lights_end, margin);
    }

    #[test]
    fn title_fits_between_the_controls() {
        assert_eq!(title_max_width(300.0, 500.0), 200.0 - 2.0 * TITLE_GAP);
        assert_eq!(title_max_width(520.0, 500.0), 0.0);
    }

    /// Lay out a title in a real egui frame, checking baselines and returning (text, width, dot width).
    fn layout_title(title: &str, dirty: bool, max_w: f32) -> (String, f32, f32) {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::font_definitions());
        let mut out = (String::new(), 0.0, 0.0);
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let (galley, dot) = title_galleys(ui.painter(), title, dirty, max_w, Color32::WHITE);
            for row in &galley.rows {
                if let Some(first) = row.glyphs.first() {
                    assert!(row.glyphs.iter().all(|glyph| (glyph.pos.y - first.pos.y).abs() < 0.01), "title glyphs share a baseline: {title:?}");
                }
            }
            // The glyphs actually drawn: `galley.text()` is the untruncated source.
            let shown = galley.rows.iter().flat_map(|r| r.glyphs.iter().map(|g| g.chr)).collect();
            out = (shown, galley.size().x, dot.map_or(0.0, |d| d.size().x));
        });
        frame.textures_delta.clear(); // nothing consumes the atlas in a headless test
        out
    }

    #[test]
    fn long_title_is_truncated_with_an_ellipsis() {
        let long = format!("资产清单2026第4季度-{}-中文 (1).xlsx", "3FMyNTYg2gDaANiAAACq20AAAAQMBqug".repeat(4));
        let (text, w, _) = layout_title(&long, false, 300.0);
        assert!(text.ends_with('…'), "truncated title ends with an ellipsis: {text:?}");
        assert!(text.chars().count() < long.chars().count());
        assert!(w <= 300.0, "title stays within its room: {w}");
    }

    #[test]
    fn short_title_is_left_whole() {
        let (text, _, _) = layout_title("Book1.xlsx", false, 300.0);
        assert_eq!(text, "Book1.xlsx");
    }

    #[test]
    fn unsaved_dot_survives_truncation() {
        let long = "a very long workbook name ".repeat(20);
        let (text, w, dot_w) = layout_title(&long, true, 200.0);
        assert!(dot_w > 0.0, "the unsaved marker is laid out");
        assert!(text.ends_with('…'));
        assert!(w + dot_w <= 200.0, "title and marker fit together: {}", w + dot_w);
    }

    #[test]
    fn no_room_draws_nothing_but_does_not_crash() {
        let (_, w, _) = layout_title("Book1.xlsx", true, 0.0);
        assert!(w <= 20.0, "a zero-width slot leaves at most the ellipsis: {w}");
    }
}

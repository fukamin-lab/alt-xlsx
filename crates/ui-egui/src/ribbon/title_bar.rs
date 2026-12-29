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

/// Draws the title bar: drag/maximize, AutoSave toggle, Home/Save/Undo/Redo/More, search, share, comments and theme controls, with a truncated title beside Quick Access.
pub fn title_bar(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let ch = TITLE_CONTROL_H;
    egui::Panel::top("title_bar").show_separator_line(false).exact_size(TITLE_BAR_H).frame(egui::Frame::NONE.fill(t.window)).show(ui, |ui| {
        let rect = ui.max_rect();
        super::liquid_metal(ui, rect, false);
        // Dragging the empty title area moves the window.
        let bg = ui.interact(rect, ui.scope_id().with("drag_title"), Sense::click_and_drag());
        if bg.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if bg.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(TITLE_LEFT_PAD);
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
            if unified {
                quick_access(app, ui, &t, rect.right());
            } else {
                let __k = icon_button(ui, Icon::Home, t.text_dim, "Home", vec2(26.0, ch));
                control_keytip(app, ui, &__k, "start");
                if __k.clicked() {
                    app.open_dialog("start", json!({}));
                }
                if icon_button(ui, Icon::Save, t.text_dim, "Save", vec2(26.0, ch)).clicked()
                    // File operations must include the cell the user is still editing (as the File > Save menu item already does).
                    && app.commit_edit(0, 0, false, false)
                {
                    app.run_or_alert("file.save", json!({}));
                }
                // The commands' own availability: there must be a step, and no undo group may be open on
                // the document (an action that spans several calls is still running).
                let can_undo = alt_xlsx_engine::cmd::can_undo(&app.session).is_ok();
                let can_redo = alt_xlsx_engine::cmd::can_redo(&app.session).is_ok();
                // Named and marked enabled or not for assistive technology (and the UI tests).
                let undo = icon_button(ui, Icon::Undo, if can_undo { t.text_dim } else { t.text_disabled }, "Undo", vec2(26.0, ch));
                undo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_undo, "Undo"));
                if undo.clicked() && can_undo {
                    app.run_or_alert("edit.undo", json!({}));
                }
                let undo_list = icon_button(ui, Icon::Chevron, t.text_dim, "Undo list", vec2(14.0, ch));
                egui::Popup::menu(&undo_list).show(|ui| {
                    undo_history(app, ui);
                });
                let redo = icon_button(ui, Icon::Redo, if can_redo { t.text_dim } else { t.text_disabled }, "Redo", vec2(26.0, ch));
                redo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_redo, "Redo"));
                if redo.clicked() && can_redo {
                    app.run_or_alert("edit.redo", json!({}));
                }
                let more = icon_button(ui, Icon::More, t.text_dim, "More commands", vec2(26.0, ch));
                egui::Popup::menu(&more).show(|ui| {
                    more_commands(app, ui);
                });
            }
            let left_end = ui.min_rect().right();
            let show_actions = unified && rect.width() >= 1000.0;
            let right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.window_controls {
                    ui.add_space(3.0 * CONTROL_W);
                }
                ui.add_space(8.0);
                if unified {
                    let more = icon_button(ui, Icon::More, t.text_dim, "More commands", vec2(28.0, ch));
                    egui::Popup::menu(&more).show(|ui| window_menu(app, ui));
                    if show_actions {
                        let share = small_button(ui, Icon::Share, "Share", "Share: export or save a copy", true);
                        egui::Popup::menu(&share).show(|ui| share_choices(app, ui));
                        let comments = icon_button(ui, Icon::Comment, t.text_dim, "Comments", vec2(28.0, ch));
                        control_keytip(app, ui, &comments, "comments");
                        if comments.clicked() {
                            app.open_dialog("comments", json!({}));
                        }
                    }
                } else {
                    let __k = icon_button(ui, Icon::Search, t.text_dim, "Search commands", vec2(28.0, ch));
                    control_keytip(app, ui, &__k, "commandSearch");
                    if __k.clicked() {
                        app.open_dialog("commandSearch", json!({}));
                    }
                    let share = small_button(ui, Icon::Share, "Share", "Share: export or save a copy", true);
                    egui::Popup::menu(&share).show(|ui| {
                        share_choices(app, ui);
                    });
                    let __k = icon_button(ui, Icon::Comment, t.text_dim, "Comments", vec2(28.0, ch));
                    control_keytip(app, ui, &__k, "comments");
                    if __k.clicked() {
                        app.open_dialog("comments", json!({}));
                    }
                    // Quick light/dark switch (#194); right-click offers System as well. The same
                    // choice lives in File › Display theme and the View tab.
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
                let half = (rect.center().x - left_end - 160.0).min(right.inner - TITLE_GAP - rect.center().x);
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
        "file.print" => app.print_now(json!({})),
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
    // Leave room for the customization button, the window menu, and an empty drag area.
    let right_reserved = 3.0 * CONTROL_W + 28.0 + 8.0 + 4.0 * ui.spacing().item_spacing.x + 44.0;
    let available = right_edge - ui.next_widget_position().x - right_reserved;
    let visible = ((available / step).floor() as usize).saturating_sub(1);
    let order = app.ui.quick_access.clone();
    for id in order.iter().take(visible) {
        let Some(&(_, label, icon)) = QUICK_COMMANDS.iter().find(|(known, _, _)| known == id) else { continue };
        let enabled = command_enabled(app, id);
        let resp = icon_button(ui, icon, if enabled { t.text_dim } else { t.text_disabled }, label, vec2(26.0, TITLE_CONTROL_H));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, app.ui.language.tr(label)));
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

                ui.label(lang.tr(label));
                for (index, id) in order.iter().enumerate() {
                    let Some(&(_, label, _)) = QUICK_COMMANDS.iter().find(|(known, _, _)| known == id) else { continue };
                    ui.push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            let up = ui.add_enabled(index > 0, egui::Button::new("↑")).on_hover_text(lang.tr("Move Up"));
                            up.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, index > 0, format!("{}: {}", lang.tr("Move Up"), lang.tr(label)))
                            });
                            let down = ui.add_enabled(index + 1 < order.len(), egui::Button::new("↓")).on_hover_text(lang.tr("Move Down"));
                            down.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    index + 1 < order.len(),
                                    format!("{}: {}", lang.tr("Move Down"), lang.tr(label)),
                                )
                            });
                            let mut selected = true;
                            if up.clicked() {
                                app.ui.quick_access.swap(index, index - 1);
                            } else if down.clicked() {
                                app.ui.quick_access.swap(index, index + 1);
                            }
                            if ui.checkbox(&mut selected, lang.tr(label)).changed() {
                                app.ui.quick_access.remove(index);
                            }
                        });
                    });
                }
                if order.len() < QUICK_COMMANDS.len() {
                    ui.separator();
                    for &(id, label, _) in QUICK_COMMANDS.iter().filter(|(id, _, _)| !order.iter().any(|chosen| chosen == id)) {
                        let mut selected = false;
                        if ui.checkbox(&mut selected, lang.tr(label)).changed() {
                            app.ui.quick_access.push(id.into());
                        }
                    }
                }
            });
        },
    );
}

fn window_menu(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    if ui.button(lang.tr("Search commands")).clicked() {
        app.open_dialog("commandSearch", json!({}));
    }
    if ui.button(lang.tr("Comments")).clicked() {
        app.open_dialog("comments", json!({}));
    }
    ui.menu_button(lang.tr("Share"), |ui| share_choices(app, ui));
    ui.menu_button(lang.tr("Display theme"), |ui| theme_choices(app, ui));
    ui.separator();
    more_commands(app, ui);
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
    for &(id, label, _) in &QUICK_COMMANDS[5..] {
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
const RESIZE_BAND: f32 = 5.0;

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
                if resp.on_hover_text(label).clicked() {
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
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let l = pos.x <= screen.min.x + RESIZE_BAND;
    let r = pos.x >= screen.max.x - RESIZE_BAND;
    let top = pos.y <= screen.min.y + RESIZE_BAND;
    let b = pos.y >= screen.max.y - RESIZE_BAND;
    let dir = match (l, r, top, b) {
        (true, false, true, false) => Some(egui::viewport::ResizeDirection::NorthWest),
        (false, true, true, false) => Some(egui::viewport::ResizeDirection::NorthEast),
        (true, false, false, true) => Some(egui::viewport::ResizeDirection::SouthWest),
        (false, true, false, true) => Some(egui::viewport::ResizeDirection::SouthEast),
        (true, false, _, _) => Some(egui::viewport::ResizeDirection::West),
        (false, true, _, _) => Some(egui::viewport::ResizeDirection::East),
        (_, _, true, false) => Some(egui::viewport::ResizeDirection::North),
        (_, _, false, true) => Some(egui::viewport::ResizeDirection::South),
        _ => None,
    };
    if let Some(dir) = dir
        && ctx.input(|i| i.pointer.primary_pressed())
        && !controls.contains(pos)
    {
        let direction = match dir {
            egui::ResizeDirection::North => "north",
            egui::ResizeDirection::South => "south",
            egui::ResizeDirection::East => "east",
            egui::ResizeDirection::West => "west",
            egui::ResizeDirection::NorthEast => "northeast",
            egui::ResizeDirection::NorthWest => "northwest",
            egui::ResizeDirection::SouthEast => "southeast",
            egui::ResizeDirection::SouthWest => "southwest",
        };
        app.run_or_alert("ui.window.beginResize", json!({"direction": direction}));
    }
    app.flush_viewport_commands(ctx);
}

#[cfg(test)]
mod title_bar_tests {
    use super::*;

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

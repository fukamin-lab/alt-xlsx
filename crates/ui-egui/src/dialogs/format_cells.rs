use super::show::ok_cancel;
use super::{Dialog, Json, SheetApp, json, theme};
use alt_xlsx_engine::core::CellRef;
use alt_xlsx_engine::model::{Color, PatternType, Style};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub(super) struct State {
    target: (u64, u64),
    range: String,
    active: CellRef,
    original: Json,
    draft: Style,
    mixed: HashSet<String>,
    unexamined: bool,
    edited: HashSet<String>,
    background: Color,
}

fn background(style: &Style) -> Color {
    match style.fill.pattern {
        PatternType::None => Color::Auto,
        PatternType::Solid => style.fill.fg,
        _ => style.fill.bg,
    }
}

fn snapshot(style: &Style) -> Json {
    let mut value = json!(style);
    value["background"] = json!(background(style));
    value
}

fn differences(base: &Json, other: &Json, path: &str, mixed: &mut HashSet<String>) {
    if base == other {
        return;
    }
    mixed.insert(path.into());
    if let Some(fields) = base.as_object() {
        for (key, value) in fields {
            differences(value, &other[key], &format!("{path}/{key}"), mixed);
        }
    }
}

fn set_leaf(target: &mut Json, path: &str, value: Json) {
    let mut slot = target;
    for key in path.trim_start_matches('/').split('/') {
        slot = &mut slot[key];
    }
    *slot = value;
}

impl State {
    pub(super) fn open(app: &SheetApp) -> Option<Self> {
        let doc = app.session.active()?;
        let sheet = doc.wb.active()?;
        let selection = &doc.selection;
        let active = selection.active;
        let style_id = sheet.style_id(active);
        let draft = doc.wb.styles.get(style_id).clone();
        let original = snapshot(&draft);
        // Bound work by area before iterating, including whole rows and columns.
        let unexamined = selection.ranges.iter().map(|r| r.count()).sum::<u64>() > 8192;
        let mut mixed = HashSet::new();
        if !unexamined {
            let mut seen = HashSet::from([style_id]);
            for cell in selection.ranges.iter().flat_map(|range| range.iter()) {
                let id = sheet.style_id(cell);
                if seen.insert(id) {
                    differences(&original, &snapshot(doc.wb.styles.get(id)), "", &mut mixed);
                }
            }
        }
        let background = background(&draft);
        Some(Self {
            target: (doc.uid, sheet.uid.get()),
            range: selection.a1(),
            active,
            original,
            draft,
            mixed,
            unexamined,
            edited: HashSet::new(),
            background,
        })
    }

    pub(super) fn style(&self) -> Json {
        json!(self.draft)
    }

    fn pending(&self, path: &str) -> bool {
        !self.edited.contains(path) && (self.unexamined || self.mixed.contains(path))
    }

    fn label(&self, path: &str, lang: crate::i18n::Language, label: &str) -> String {
        if self.pending(path) {
            let status = if self.unexamined { "Not summarized" } else { "Mixed" };
            format!("{label} ({})", lang.tr(status))
        } else {
            label.into()
        }
    }

    fn params(&self) -> Option<Json> {
        let mut draft = snapshot(&self.draft);
        draft["background"] = json!(self.background);
        let mut params = json!({"range": self.range, "style": {}});
        for path in &self.edited {
            let value = draft.pointer(path)?;
            if self.unexamined || self.mixed.contains(path) || self.original.pointer(path) != Some(value) {
                if path == "/background" {
                    params["fillBackground"] = value.clone();
                } else {
                    set_leaf(&mut params["style"], path, value.clone());
                }
            }
        }
        (params["style"] != json!({}) || params.get("fillBackground").is_some()).then_some(params)
    }
}

pub(crate) fn apply(app: &mut SheetApp, dialog: &Dialog) -> Result<(), String> {
    let Some(state) = &dialog.format_cells else { return Ok(()) };
    let Some(mut params) = state.params() else { return Ok(()) };
    let target = app.session.active().and_then(|doc| Some((doc.uid, doc.wb.active()?.uid.get())));
    if target != Some(state.target) {
        return Err(app.ui.language.tr("Reopen Format Cells on the original worksheet.").into());
    }
    // Explicit range keeps the dialog tied to the selection it opened on.
    params["sheet"] = json!(app.session.active().map(|doc| doc.wb.active_sheet()));
    app.run("home.formatCells", params).map(|_| ())
}

fn check(ui: &mut egui::Ui, state: &mut State, path: &str, value: &mut bool, label: &str) {
    let lang = crate::i18n::current(ui.ctx());
    let mixed = state.pending(path);
    let mut checked = !mixed && *value;
    let response = ui.add(egui::Checkbox::new(&mut checked, state.label(path, lang, label)).indeterminate(mixed));
    if response.changed() {
        *value = checked;
        state.edited.insert(path.into());
    }
}

/// Draws the six-tab Format Cells editor (number, alignment, font, border, fill, protection); the Number tab shows a sample preview, and the style draft updates.
pub(super) fn format_cells(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let lang = app.ui.language;
    tabs(ui, d, lang);
    ui.separator();
    let body_height = (ui.ctx().content_rect().height() - 160.0).clamp(48.0, 360.0);
    egui::ScrollArea::vertical().id_salt(("format_cells_body", &d.tab)).max_height(body_height).auto_shrink([false, false]).show(ui, |ui| {
        body(app, ui, d);
    });
    ui.separator();
    ok_cancel(ui, confirm, open);
}

const TABS: [(&str, &str); 6] = [
    ("Number", "Format Cells|Number"),
    ("Alignment", "Alignment"),
    ("Font", "Font"),
    ("Border", "Border"),
    ("Fill", "Format Cells|Fill"),
    ("Protection", "Protection"),
];

pub(super) fn initial_tab(request: Option<&str>) -> &'static str {
    TABS.iter().find(|(id, _)| Some(*id) == request).map_or(TABS[0].0, |(id, _)| id)
}

fn tabs(ui: &mut egui::Ui, d: &mut Dialog, lang: crate::i18n::Language) {
    let selected = TABS.iter().position(|(id, _)| *id == d.tab).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        let mut focus = None;
        let responses = TABS.map(|(id, key)| {
            let active = d.tab == id;
            let label = lang.tr(key);
            let mut text = egui::RichText::new(label);
            if active {
                text = text.strong().underline();
            }
            let response = ui.push_id(id, |ui| ui.add(egui::Button::selectable(active, text).min_size(egui::vec2(0.0, 24.0)))).inner;
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, label));
            response
        });
        let focused = ui.memory(|memory| memory.focused());
        if d.focus_first_field {
            // The first Window pass can be invisible while egui measures the dialog.
            if focused == Some(responses[selected].id) {
                d.focus_first_field = false;
            } else {
                focus = Some(selected);
            }
        }
        if let Some(index) = responses.iter().position(egui::Response::clicked) {
            d.tab = TABS[index].0.into();
            d.focus_first_field = false;
            focus = Some(index);
        } else if let Some(index) = responses.iter().position(|response| focused == Some(response.id)) {
            let next = ui.input_mut(|input| {
                if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                    Some((index + TABS.len() - 1) % TABS.len())
                } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                    Some((index + 1) % TABS.len())
                } else {
                    None
                }
            });
            if let Some(next) = next {
                d.tab = TABS[next].0.into();
                focus = Some(next);
            }
        }
        if let Some(index) = focus {
            responses[index].request_focus();
        }
        ui.memory_mut(|memory| {
            if let Some(id) = memory.focused().filter(|id| responses.iter().any(|response| response.id == *id)) {
                memory.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() });
            }
        });
    });
}

fn body(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language;
    let Some(state) = &mut d.format_cells else { return };
    let mut st = state.draft.clone();
    macro_rules! label {
        ($path:expr, $key:expr) => {
            state.label($path, lang, lang.tr($key))
        };
    }
    macro_rules! select {
        ($ui:expr, $field:expr, $value:expr, $path:expr, $name:expr) => {
            if $ui.radio(!state.pending($path) && $field == $value, lang.tr($name)).clicked() {
                $field = $value;
                state.edited.insert($path.into());
            }
        };
    }
    let doc = app.session.active().filter(|doc| doc.wb.active().is_some_and(|sheet| (doc.uid, sheet.uid.get()) == state.target));
    let sample = doc.and_then(|doc| doc.wb.active().map(|sheet| sheet.value(state.active))).unwrap_or_default();
    match d.tab.as_str() {
        "Number" => {
            let path = "/num_fmt";
            let mut edited = false;
            let mut code = if state.pending(path) { String::new() } else { st.num_fmt.as_str().to_string() };
            ui.columns(2, |cols| {
                cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                for name in
                    ["General", "Number", "Currency", "Accounting", "Short Date", "Long Date", "Time", "Percentage", "Fraction", "Scientific", "Text"]
                {
                    let c = alt_xlsx_engine::cmd::format::format_code_for(name).to_string();
                    if cols[0].selectable_label((edited || !state.pending(path)) && code == c, lang.tr(name)).clicked() {
                        code = c;
                        edited = true;
                    }
                }
                let mixed = state.pending(path) && !edited;
                cols[1].label(egui::RichText::new(lang.tr(if mixed { "Active cell sample" } else { "Sample" })).strong());
                let preview_code = if mixed { st.num_fmt.as_str() } else { &code };
                let preview = doc.map(|doc| alt_xlsx_engine::display::format(&sample, preview_code, &doc.wb).text).unwrap_or_default();
                cols[1].group(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(egui::RichText::new(preview).font(theme::ui_font(15.0)));
                });
                cols[1].add_space(8.0);
                let label = cols[1].label(label!(path, "Type (custom format code):"));
                edited |= cols[1].text_edit_singleline(&mut code).labelled_by(label.id).changed();
                cols[1].horizontal_wrapped(|ui| {
                    for c in [
                        "0",
                        "0.00",
                        "#,##0",
                        "#,##0.00",
                        "#,##0;[Red]-#,##0",
                        "0%",
                        "0.00%",
                        "0.00E+00",
                        "# ?/?",
                        "m/d/yyyy",
                        "d-mmm-yy",
                        "mmmm d, yyyy",
                        "h:mm AM/PM",
                        "h:mm:ss",
                        "[h]:mm:ss",
                        "@",
                    ] {
                        if ui.small_button(c).clicked() {
                            code = c.to_string();
                            edited = true;
                        }
                    }
                });
            });
            if edited {
                st.num_fmt = alt_xlsx_engine::model::NumFmt::new(&code);
                state.edited.insert(path.into());
            }
        }
        "Alignment" => {
            use alt_xlsx_engine::model::{HAlign, ReadingOrder, VAlign};
            ui.label(egui::RichText::new(label!("/align/h", "Horizontal")).strong());
            ui.horizontal_wrapped(|ui| {
                for (h, n) in [
                    (HAlign::General, "General"),
                    (HAlign::Left, "Left"),
                    (HAlign::Center, "Center"),
                    (HAlign::Right, "Right"),
                    (HAlign::Fill, "Fill"),
                    (HAlign::Justify, "Justify"),
                    (HAlign::CenterAcross, "Center Across Selection"),
                    (HAlign::Distributed, "Distributed"),
                ] {
                    select!(ui, st.align.h, h, "/align/h", n);
                }
            });
            ui.label(egui::RichText::new(label!("/align/v", "Vertical")).strong());
            ui.horizontal_wrapped(|ui| {
                for (v, n) in [
                    (VAlign::Top, "Top"),
                    (VAlign::Center, "Center"),
                    (VAlign::Bottom, "Bottom"),
                    (VAlign::Justify, "Justify"),
                    (VAlign::Distributed, "Distributed"),
                ] {
                    select!(ui, st.align.v, v, "/align/v", n);
                }
            });
            ui.label(egui::RichText::new(label!("/align/reading_order", "Reading direction")).strong());
            ui.horizontal_wrapped(|ui| {
                for (order, name) in
                    [(ReadingOrder::Context, "Context"), (ReadingOrder::LeftToRight, "Left to right"), (ReadingOrder::RightToLeft, "Right to left")]
                {
                    let selected = !state.pending("/align/reading_order") && st.align.reading_order.unwrap_or_default() == order;
                    if ui.radio(selected, lang.tr(name)).clicked() {
                        st.align.reading_order = if state.original["align"]["reading_order"].is_null()
                            && order == ReadingOrder::Context
                            && !state.mixed.contains("/align/reading_order")
                            && !state.unexamined
                        {
                            None
                        } else {
                            Some(order)
                        };
                        state.edited.insert("/align/reading_order".into());
                    }
                }
            });
            let mut indent = st.align.indent as f32;
            if slider(ui, &mut indent, 0.0..=15.0, label!("/align/indent", "Indent"), state.pending("/align/indent")) {
                st.align.indent = indent as u8;
                state.edited.insert("/align/indent".into());
            }
            let mut rot = if st.align.rotation == 255 { 0.0 } else { st.align.rotation as f32 };
            if slider(ui, &mut rot, -90.0..=90.0, label!("/align/rotation", "Orientation (degrees)"), state.pending("/align/rotation")) {
                st.align.rotation = rot as i16;
                state.edited.insert("/align/rotation".into());
            }
            check(ui, state, "/align/wrap", &mut st.align.wrap, lang.tr("Wrap text"));
            check(ui, state, "/align/shrink", &mut st.align.shrink, lang.tr("Shrink to fit"));
        }
        "Font" => {
            let name = if state.pending("/font/name") { label!("/font/name", "Font") } else { st.font.name.clone() };
            egui::ComboBox::from_label(lang.tr("Font")).selected_text(name).show_ui(ui, |ui| {
                for f in crate::fonts::families() {
                    if ui.selectable_label(!state.pending("/font/name") && st.font.name == *f, f.clone()).clicked() {
                        st.font.name = f.clone();
                        state.edited.insert("/font/name".into());
                    }
                }
            });
            if slider(ui, &mut st.font.size, 6.0..=72.0, label!("/font/size", "Size"), state.pending("/font/size")) {
                state.edited.insert("/font/size".into());
            }
            ui.horizontal_wrapped(|ui| {
                check(ui, state, "/font/bold", &mut st.font.bold, lang.tr("Bold"));
                check(ui, state, "/font/italic", &mut st.font.italic, lang.tr("Italic"));
                check(ui, state, "/font/strike", &mut st.font.strike, lang.tr("Strikethrough"));
            });
            use alt_xlsx_engine::model::{Underline, VertAlign};
            ui.label(label!("/font/underline", "Underline"));
            ui.horizontal_wrapped(|ui| {
                for (u, n) in [
                    (Underline::None, "None"),
                    (Underline::Single, "Single"),
                    (Underline::Double, "Double"),
                    (Underline::SingleAccounting, "Single Accounting"),
                    (Underline::DoubleAccounting, "Double Accounting"),
                ] {
                    select!(ui, st.font.underline, u, "/font/underline", n);
                }
            });
            ui.label(label!("/font/vert", "Font position"));
            ui.horizontal_wrapped(|ui| {
                select!(ui, st.font.vert, VertAlign::Baseline, "/font/vert", "Normal");
                select!(ui, st.font.vert, VertAlign::Superscript, "/font/vert", "Superscript");
                select!(ui, st.font.vert, VertAlign::Subscript, "/font/vert", "Subscript");
            });
            ui.label(label!("/font/color", "Color:"));
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("Automatic")) {
                state.edited.insert("/font/color".into());
                st.font.color =
                    if c == "none" { alt_xlsx_engine::model::Color::Auto } else { alt_xlsx_engine::model::Color::from_hex(&c).unwrap_or_default() };
            }
        }
        "Border" => {
            use alt_xlsx_engine::model::{BorderLine, BorderStyle};
            let line = BorderLine { style: BorderStyle::Thin, color: Color::Auto };
            let (clear, outline) = ui.horizontal(|ui| (ui.button(lang.tr("None")).clicked(), ui.button(lang.tr("Outline")).clicked())).inner;
            for (n, key, slot) in [
                ("Top", "top", &mut st.borders.top),
                ("Bottom", "bottom", &mut st.borders.bottom),
                ("Left", "left", &mut st.borders.left),
                ("Right", "right", &mut st.borders.right),
                ("Diagonal ↘", "diag_down", &mut st.borders.diag_down),
                ("Diagonal ↗", "diag_up", &mut st.borders.diag_up),
            ] {
                let path = format!("/borders/{key}/style");
                let color = format!("/borders/{key}/color");
                if clear || (outline && !key.starts_with("diag")) {
                    *slot = if clear { BorderLine::default() } else { line };
                    state.edited.extend([path.clone(), color.clone()]);
                }
                let status_path = if state.pending(&path) { &path } else { &color };
                let n = state.label(status_path, lang, lang.tr(n));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{n}:"));
                    for (s, label) in [
                        (BorderStyle::None, "none"),
                        (BorderStyle::Thin, "thin"),
                        (BorderStyle::Medium, "medium"),
                        (BorderStyle::Thick, "thick"),
                        (BorderStyle::Dashed, "dashed"),
                        (BorderStyle::Dotted, "dotted"),
                        (BorderStyle::Double, "double"),
                    ] {
                        let label = lang.tr(label);
                        let selected = !state.pending(&path) && slot.style == s;
                        let response = ui.selectable_label(selected, label);
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, format!("{n} {label}")));
                        if response.clicked() {
                            slot.style = s;
                            state.edited.insert(path.clone());
                        }
                    }
                });
            }
            let theme = app.session.active().map(|doc| &doc.wb.theme).cloned().unwrap_or_default();
            crate::border_preview::sample(ui, &st.borders, &theme);
        }
        "Fill" => {
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            ui.label(label!("/background", "Background Color:"));
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("No Color")) {
                state.background = Color::from_hex(&c).unwrap_or_default();
                state.edited.insert("/background".into());
            }
        }
        "Protection" => {
            let protected = doc.and_then(|doc| doc.wb.active()).is_some_and(|sheet| sheet.protection.is_some());
            ui.add_enabled_ui(!protected, |ui| {
                check(ui, state, "/protection/locked", &mut st.protection.locked, lang.tr("Locked"));
                check(ui, state, "/protection/hidden", &mut st.protection.hidden, lang.tr("Hidden"));
            });
            if protected {
                ui.label(lang.tr("Unprotect the sheet to change cell protection."));
            }
            ui.label(
                egui::RichText::new(
                    lang.tr("Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)."),
                )
                .small(),
            );
        }
        _ => {}
    }
    d.values.insert("style".into(), json!(st));
    state.draft = st;
}

fn slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, label: String, pending: bool) -> bool {
    let response = ui.add(egui::Slider::new(value, range).clamping(egui::SliderClamping::Edits).show_value(!pending).text(label));
    response.changed() || (pending && response.clicked())
}

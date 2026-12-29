use super::show::ok_cancel;
use super::{Dialog, Json, SheetApp, json, theme};
use alt_xlsx_engine::cmd::format::{RangeBorder, range_border_positions};
use alt_xlsx_engine::core::CellRef;
use alt_xlsx_engine::model::{BorderLine, BorderStyle, Color, PatternType, Style};
use std::collections::{BTreeMap, HashSet};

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
    pattern: PatternType,
    foreground: Color,
    border_brush: BorderLine,
    border_original: [BorderSummary; 8],
    border_changes: BTreeMap<RangeBorder, BorderLine>,
    font_entry: Option<String>,
    number_category: Option<&'static str>,
    number_region: usize,
    applied_category: Option<&'static str>,
    ranges: Vec<alt_xlsx_engine::core::RangeRef>,
    initially_merged: bool,
    merge_change: Option<bool>,
    pub(super) merge_confirmation: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BorderSummary {
    #[default]
    Unavailable,
    Uniform(BorderLine),
    Mixed,
    Unknown,
}

impl BorderSummary {
    fn add(&mut self, line: BorderLine) {
        let line = if line.is_none() { BorderLine::default() } else { line };
        *self = match *self {
            Self::Unavailable => Self::Uniform(line),
            Self::Uniform(previous) if previous != line => Self::Mixed,
            other => other,
        };
    }
}

fn summarize_borders(doc: &alt_xlsx_engine::DocState, sheet: &alt_xlsx_engine::model::Sheet, unexamined: bool) -> [BorderSummary; 8] {
    let ranges = &doc.selection.ranges;
    let mut summary = [BorderSummary::Unavailable; 8];
    if unexamined {
        summary.fill(BorderSummary::Unknown);
        for (edge, exists) in [
            (RangeBorder::InsideHorizontal, ranges.iter().any(|r| r.height() > 1)),
            (RangeBorder::InsideVertical, ranges.iter().any(|r| r.width() > 1)),
        ] {
            if !exists {
                summary[edge as usize] = BorderSummary::Unavailable;
            }
        }
        return summary;
    }
    for &range in ranges {
        let merges: Vec<_> = sheet.merges.iter().copied().filter(|m| m.intersects(&range)).collect();
        for cell in range.iter() {
            let merged = merges.iter().copied().find(|m| m.contains(cell));
            let borders = &doc.wb.styles.get(sheet.style_id(cell)).borders;
            let lines = [borders.top, borders.bottom, borders.left, borders.right, borders.diag_down, borders.diag_up];
            for (position, line) in range_border_positions(range, cell, merged).into_iter().zip(lines) {
                if let Some(edge) = position {
                    summary[edge as usize].add(line);
                }
            }
        }
    }
    summary
}

fn background(style: &Style) -> Color {
    match style.fill.pattern {
        PatternType::None => Color::Auto,
        PatternType::Solid => style.fill.fg,
        _ => style.fill.bg,
    }
}

fn editable_pattern(pattern: PatternType) -> PatternType {
    if pattern == PatternType::Solid { PatternType::None } else { pattern }
}

fn snapshot(style: &Style) -> Json {
    let mut value = json!(style);
    value["background"] = json!(background(style));
    value["pattern"] = json!(editable_pattern(style.fill.pattern));
    value["foreground"] = json!(match style.fill.pattern {
        PatternType::None | PatternType::Solid => Color::Auto,
        _ => style.fill.fg,
    });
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
            pattern: editable_pattern(draft.fill.pattern),
            foreground: if editable_pattern(draft.fill.pattern) == PatternType::None { Color::Auto } else { draft.fill.fg },
            draft,
            mixed,
            unexamined,
            edited: HashSet::new(),
            background,
            border_brush: BorderLine { style: BorderStyle::Thin, color: Color::Auto },
            border_original: summarize_borders(doc, sheet, unexamined),
            border_changes: BTreeMap::new(),
            font_entry: None,
            number_category: None,
            number_region: 0,
            applied_category: None,
            ranges: selection.ranges.clone(),
            initially_merged: selection.ranges.len() == 1 && sheet.merges.contains(&selection.ranges[0]),
            merge_change: None,
            merge_confirmation: None,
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

    fn border(&self, edge: RangeBorder) -> BorderSummary {
        self.border_changes.get(&edge).copied().map_or(self.border_original[edge as usize], BorderSummary::Uniform)
    }

    fn set_border(&mut self, edge: RangeBorder, line: BorderLine) {
        if self.border_original[edge as usize] == BorderSummary::Uniform(line) {
            self.border_changes.remove(&edge);
        } else {
            self.border_changes.insert(edge, line);
        }
    }

    fn params(&self) -> Option<Json> {
        let mut draft = snapshot(&self.draft);
        draft["background"] = json!(self.background);
        draft["pattern"] = json!(self.pattern);
        draft["foreground"] = json!(self.foreground);
        let mut params = json!({"range": self.range, "style": {}});
        for path in &self.edited {
            let value = draft.pointer(path)?;
            if self.unexamined || self.mixed.contains(path) || self.original.pointer(path) != Some(value) {
                match path.as_str() {
                    "/background" => params["fillBackground"] = value.clone(),
                    "/pattern" => params["fillPattern"] = value.clone(),
                    "/foreground" => params["fillForeground"] = value.clone(),
                    _ => set_leaf(&mut params["style"], path, value.clone()),
                }
            }
        }
        if let Some(on) = self.merge_change {
            params["mergeCells"] = json!(on);
        }
        if !self.border_changes.is_empty() {
            params["rangeBorders"] = json!(self.border_changes);
        }
        (params["style"] != json!({})
            || ["fillBackground", "fillPattern", "fillForeground"].iter().any(|key| params.get(key).is_some())
            || self.merge_change.is_some()
            || !self.border_changes.is_empty())
        .then_some(params)
    }
}

pub(crate) fn confirmation(dialog: &Dialog) -> Option<usize> {
    dialog.format_cells.as_ref().and_then(|state| state.merge_confirmation)
}

pub(crate) fn reset_confirmation(dialog: &mut Dialog) {
    if let Some(state) = &mut dialog.format_cells {
        state.merge_confirmation = None;
    }
}

pub(crate) fn apply(app: &mut SheetApp, dialog: &mut Dialog) -> Result<bool, String> {
    let Some(state) = &mut dialog.format_cells else { return Ok(true) };
    let Some(mut params) = state.params() else { return Ok(true) };
    let lang = app.ui.language;
    let doc = app.session.active().ok_or_else(|| lang.tr("Reopen Format Cells on the original worksheet.").to_owned())?;
    let sheet = doc
        .wb
        .active()
        .filter(|sheet| (doc.uid, sheet.uid.get()) == state.target)
        .ok_or_else(|| lang.tr("Reopen Format Cells on the original worksheet.").to_owned())?;
    if let Some(on) = state.merge_change {
        let count = alt_xlsx_engine::cmd::format::format_merge_loss(sheet, &state.ranges, on).map_err(|e| e.to_string())?;
        if count > 0 {
            if state.merge_confirmation != Some(count) {
                state.merge_confirmation = Some(count);
                return Ok(false);
            }
            params["confirmMergeLoss"] = json!(count);
        }
    }
    params["sheet"] = json!(doc.wb.active_sheet());
    app.run("home.formatCells", params).map(|_| true)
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
    if let Some(count) = d.format_cells.as_ref().and_then(|state| state.merge_confirmation) {
        ui.label(format!("{} {count}", lang.tr("Merging will remove values or formulas from this many cells:")));
        ok_cancel(ui, confirm, open);
        return;
    }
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
    let doc = app.session.active().filter(|doc| doc.wb.active().is_some_and(|sheet| (doc.uid, sheet.uid.get()) == state.target));
    let sample = doc.and_then(|doc| doc.wb.active().map(|sheet| sheet.value(state.active))).unwrap_or_default();
    match d.tab.as_str() {
        "Number" => {
            let path = "/num_fmt";
            let mut edited = false;
            let current = st.num_fmt.as_str();
            let mut code = current.to_owned();
            ui.columns(2, |cols| {
                cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                const CATEGORIES: &[&str] = &[
                    "General",
                    "Number",
                    "Currency",
                    "Accounting",
                    "Date",
                    "Time",
                    "Percentage",
                    "Fraction",
                    "Scientific",
                    "Text",
                    "Special",
                    "Custom",
                ];
                let mut category = state.number_category.unwrap_or_else(|| number_category(current));
                for &name in CATEGORIES {
                    if cols[0].selectable_label(category == name, lang.tr(name)).clicked() {
                        category = name;
                        state.number_category = Some(name);
                    }
                }
                let mixed = state.pending(path);
                let browsing = category != "Custom" && (mixed || (category != state.applied_category.unwrap_or_else(|| number_category(current))));
                if browsing {
                    code = number_default(category).to_owned();
                } else if category == "Custom" && mixed {
                    code.clear();
                }
                let sample_position = cols[1].cursor();
                cols[1].allocate_space(egui::vec2(cols[1].available_width(), 64.0));
                if browsing && !matches!(category, "Date" | "Time" | "Fraction" | "Special") && cols[1].button(lang.tr("Use this format")).clicked() {
                    edited = true;
                }
                edited |= number_options(&mut cols[1], state, doc.map(|doc| doc.wb.as_ref()), category, &mut code);
                if edited {
                    state.applied_category = Some(category);
                }
                let mixed = state.pending(path) && !edited;
                let preview_code = if mixed && category == "Custom" { current } else { &code };
                let example = sample.is_empty();
                let value = if example {
                    use alt_xlsx_engine::core::Value;
                    match category {
                        "Date" => Value::Number(45_654.0),
                        "Time" | "Fraction" => Value::Number(0.625),
                        "Percentage" => Value::Number(0.1234),
                        "Special" => Value::Number(12345.0),
                        "Text" => Value::Text("Sample".into()),
                        _ => Value::Number(1234.56),
                    }
                } else {
                    sample
                };
                let preview = doc.map(|doc| alt_xlsx_engine::display::format(&value, preview_code, &doc.wb)).unwrap_or_default();
                let mut sample_ui = cols[1].new_child(egui::UiBuilder::new().id_salt("number_sample").max_rect(sample_position));
                sample_ui.label(
                    egui::RichText::new(lang.tr(if example {
                        "Example value"
                    } else if mixed {
                        "Active cell sample"
                    } else {
                        "Sample"
                    }))
                    .strong(),
                );
                sample_ui.group(|ui| {
                    ui.set_min_width(ui.available_width());
                    let text = egui::RichText::new(preview.text).font(theme::ui_font(15.0));
                    let text = if let Some(color) = preview.color { text.color(crate::grid::numfmt_color(color)) } else { text };
                    ui.add(egui::Label::new(text).truncate());
                });
                if category == "Custom" && !mixed {
                    let trimmed = code.trim();
                    if trimmed.is_empty() {
                        sample_ui.label(lang.tr("Enter a format code to preview it."));
                    } else if !trimmed.eq_ignore_ascii_case("General")
                        && !trimmed.eq_ignore_ascii_case("checkbox")
                        && alt_xlsx_engine::display::number_format(trimmed).is_general()
                    {
                        sample_ui.label(lang.tr("The preview uses General for this code."));
                    }
                }
            });
            if edited {
                st.num_fmt = alt_xlsx_engine::model::NumFmt::new(&code);
                state.edited.insert(path.into());
            }
        }
        "Alignment" => {
            use alt_xlsx_engine::model::{HAlign, ReadingOrder, VAlign};
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.group(|ui| {
                    ui.strong(lang.tr("Text alignment"));
                    for (path, title, options) in [
                        (
                            "/align/h",
                            "Horizontal",
                            &["General", "Left", "Center", "Right", "Fill", "Justify", "Center Across Selection", "Distributed"][..],
                        ),
                        ("/align/v", "Vertical", &["Top", "Center", "Bottom", "Justify", "Distributed"][..]),
                    ] {
                        if path == "/align/h" {
                            let values = [
                                HAlign::General,
                                HAlign::Left,
                                HAlign::Center,
                                HAlign::Right,
                                HAlign::Fill,
                                HAlign::Justify,
                                HAlign::CenterAcross,
                                HAlign::Distributed,
                            ];
                            choose(ui, state, path, title, &mut st.align.h, values.into_iter().zip(options.iter().copied()));
                        } else {
                            let values = [VAlign::Top, VAlign::Center, VAlign::Bottom, VAlign::Justify, VAlign::Distributed];
                            choose(ui, state, path, title, &mut st.align.v, values.into_iter().zip(options.iter().copied()));
                        }
                    }
                    integer(ui, state, "/align/indent", "Indent", &mut st.align.indent, 0..=15);
                });
                ui.group(|ui| {
                    ui.strong(lang.tr("Text control"));
                    check(ui, state, "/align/wrap", &mut st.align.wrap, lang.tr("Wrap text"));
                    check(ui, state, "/align/shrink", &mut st.align.shrink, lang.tr("Shrink to fit"));
                    if let Some(sheet) = doc.and_then(|doc| doc.wb.active()) {
                        let mut merged = state.merge_change.unwrap_or(state.initially_merged);
                        let can_toggle =
                            state.merge_change.is_some() || alt_xlsx_engine::cmd::format::format_merge_loss(sheet, &state.ranges, !merged).is_ok();
                        let mixed = !merged && state.ranges.iter().any(|range| sheet.merges.iter().any(|m| m.intersects(range)));
                        let label = if mixed { lang.tr("Merge cells (Mixed)") } else { lang.tr("Merge cells") };
                        if ui.add_enabled(can_toggle, egui::Checkbox::new(&mut merged, label).indeterminate(mixed)).changed() {
                            state.merge_change = (merged != state.initially_merged).then_some(merged);
                        }
                    }
                });
                let mut order = st.align.reading_order.unwrap_or_default();
                if choose(
                    ui,
                    state,
                    "/align/reading_order",
                    "Reading direction",
                    &mut order,
                    [(ReadingOrder::Context, "Context"), (ReadingOrder::LeftToRight, "Left to right"), (ReadingOrder::RightToLeft, "Right to left")],
                ) {
                    let implicit_context = state.original["align"]["reading_order"].is_null()
                        && order == ReadingOrder::Context
                        && !state.mixed.contains("/align/reading_order")
                        && !state.unexamined;
                    st.align.reading_order = (!implicit_context).then_some(order);
                }
                cols[1].group(|ui| {
                    ui.strong(lang.tr("Orientation"));
                    let path = "/align/rotation";
                    let mixed = state.pending(path);
                    let mut stacked = !mixed && st.align.rotation == 255;
                    if ui
                        .add(egui::Checkbox::new(&mut stacked, state.label(path, lang, lang.tr("Stack text vertically"))).indeterminate(mixed))
                        .changed()
                    {
                        st.align.rotation = if stacked { 255 } else { 0 };
                        state.edited.insert(path.into());
                    }
                    ui.add_enabled_ui(!stacked, |ui| orientation(ui, state, &mut st.align.rotation));
                });
                alignment_sample(&mut cols[1], &st.align);
            });
        }
        "Font" => {
            use alt_xlsx_engine::model::{Underline, VertAlign};
            ui.columns(3, |cols| {
                let ui = &mut cols[0];
                let path = "/font/name";
                let title = ui.label(label!(path, "Font"));
                let mut name = state.font_entry.clone().unwrap_or_else(|| if state.pending(path) { String::new() } else { st.font.name.clone() });
                if ui.text_edit_singleline(&mut name).labelled_by(title.id).changed() {
                    state.font_entry = Some(name.clone());
                    if !name.trim().is_empty() {
                        st.font.name.clone_from(&name);
                        st.font.minor = false;
                        state.edited.extend([path.into(), "/font/minor".into()]);
                    }
                }
                egui::ComboBox::from_id_salt("font_candidates").selected_text(lang.tr("Font list")).show_ui(ui, |ui| {
                    let query = name.to_lowercase();
                    let filter = !crate::fonts::families().iter().any(|family| family.eq_ignore_ascii_case(&name));
                    for family in crate::fonts::families().into_iter().filter(|family| !filter || family.to_lowercase().contains(&query)) {
                        if ui.selectable_label(!state.pending(path) && st.font.name == family, &family).clicked() {
                            st.font.name = family;
                            state.font_entry = None;
                            st.font.minor = false;
                            state.edited.extend([path.into(), "/font/minor".into()]);
                        }
                    }
                });
                if let Some(doc) = doc
                    && ui.button(lang.tr("Reset to workbook font")).clicked()
                {
                    st.font = doc.wb.styles.get(alt_xlsx_engine::model::StyleId::DEFAULT).font.clone();
                    state.font_entry = None;
                    if let Some(fields) = json!(st.font).as_object() {
                        state.edited.extend(fields.keys().map(|key| format!("/font/{key}")));
                    }
                }
                let ui = &mut cols[1];
                let mut style = (st.font.bold, st.font.italic);
                if choose(
                    ui,
                    state,
                    "/font/style",
                    "Font style",
                    &mut style,
                    [((false, false), "Normal"), ((false, true), "Italic"), ((true, false), "Bold"), ((true, true), "Bold Italic")],
                ) {
                    (st.font.bold, st.font.italic) = style;
                    state.edited.extend(["/font/bold".into(), "/font/italic".into()]);
                }
                ui.horizontal_wrapped(|ui| {
                    check(ui, state, "/font/bold", &mut st.font.bold, lang.tr("Bold"));
                    check(ui, state, "/font/italic", &mut st.font.italic, lang.tr("Italic"));
                });
                let ui = &mut cols[2];
                integer(ui, state, "/font/size", "Size", &mut st.font.size, 6.0..=72.0);
                egui::ComboBox::from_id_salt("font_sizes").selected_text(lang.tr("Size list")).show_ui(ui, |ui| {
                    for size in [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0] {
                        if ui.selectable_label(!state.pending("/font/size") && st.font.size == size, size.to_string()).clicked() {
                            st.font.size = size;
                            state.edited.insert("/font/size".into());
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                choose(
                    ui,
                    state,
                    "/font/underline",
                    "Underline",
                    &mut st.font.underline,
                    [
                        (Underline::None, "None"),
                        (Underline::Single, "Single"),
                        (Underline::Double, "Double"),
                        (Underline::SingleAccounting, "Single Accounting"),
                        (Underline::DoubleAccounting, "Double Accounting"),
                    ],
                );
                let workbook_theme = doc.map(|doc| doc.wb.theme.clone()).unwrap_or_default();
                if let Some(color) = palette(ui, &workbook_theme, label!("/font/color", "Color:"), st.font.color, state.pending("/font/color")) {
                    st.font.color = color;
                    state.edited.insert("/font/color".into());
                }
                let ui = &mut cols[1];
                ui.group(|ui| {
                    ui.strong(lang.tr("Effects"));
                    check(ui, state, "/font/strike", &mut st.font.strike, lang.tr("Strikethrough"));
                    for (value, key) in [(VertAlign::Superscript, "Superscript"), (VertAlign::Subscript, "Subscript")] {
                        let mut selected = st.font.vert == value;
                        check(ui, state, "/font/vert", &mut selected, lang.tr(key));
                        if selected != (st.font.vert == value) {
                            st.font.vert = if selected { value } else { VertAlign::Baseline };
                        }
                    }
                });
            });
            ui.add_space(8.0);
            font_sample(ui, &st.font, &doc.map(|doc| doc.wb.theme.clone()).unwrap_or_default());
        }
        "Border" => {
            border_tab(ui, state, &doc.map(|doc| doc.wb.theme.clone()).unwrap_or_default());
        }
        "Fill" => {
            fill_tab(ui, state, &doc.map(|doc| doc.wb.theme.clone()).unwrap_or_default());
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

fn choose<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    state: &mut State,
    path: &str,
    title: &str,
    value: &mut T,
    options: impl IntoIterator<Item = (T, &'static str)>,
) -> bool {
    let lang = crate::i18n::current(ui.ctx());
    let mixed = if path == "/font/style" { state.pending("/font/bold") || state.pending("/font/italic") } else { state.pending(path) };
    let options: Vec<_> = options.into_iter().collect();
    let label = ui.label(lang.tr(title));
    let selected = options.iter().find(|(option, _)| option == value).map_or("", |(_, key)| lang.tr(key));
    let mut changed = false;
    egui::ComboBox::from_id_salt(path)
        .selected_text(if mixed { lang.tr(if state.unexamined { "Not summarized" } else { "Mixed" }) } else { selected })
        .show_ui(ui, |ui| {
            for (option, key) in options {
                if ui.selectable_label(!mixed && *value == option, lang.tr(key)).clicked() {
                    *value = option;
                    changed = true;
                }
            }
        })
        .response
        .labelled_by(label.id);
    if changed && path != "/font/style" {
        state.edited.insert(path.into());
    }
    changed
}

fn integer<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    state: &mut State,
    path: &str,
    title: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
) {
    let lang = crate::i18n::current(ui.ctx());
    let label = ui.label(state.label(path, lang, lang.tr(title)));
    let response = ui.add(egui::DragValue::new(value).range(range).clamp_existing_to_range(false)).labelled_by(label.id);
    if response.changed() {
        state.edited.insert(path.into());
    }
}

fn number_default(category: &str) -> &str {
    alt_xlsx_engine::cmd::format::format_code_for(match category {
        "Date" => "Short Date",
        "Special" => "00000",
        other => other,
    })
}

fn number_category(code: &str) -> &'static str {
    ["General", "Number", "Currency", "Accounting", "Date", "Time", "Percentage", "Fraction", "Scientific", "Text", "Special"]
        .into_iter()
        .find(|name| code == number_default(name))
        .unwrap_or("Custom")
}

fn number_options(
    ui: &mut egui::Ui,
    state: &mut State,
    workbook: Option<&alt_xlsx_engine::model::Workbook>,
    category: &str,
    code: &mut String,
) -> bool {
    let lang = crate::i18n::current(ui.ctx());
    match category {
        "Custom" => {
            let label = ui.label(state.label("/num_fmt", lang, lang.tr("Type (custom format code):")));
            let edited = ui.text_edit_singleline(code).labelled_by(label.id).changed();
            let mut codes = vec![
                "General",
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
            ];
            if let Some(wb) = workbook {
                codes.extend(wb.styles.iter().map(|(_, style)| style.num_fmt.as_str()));
            }
            codes.sort_unstable();
            codes.dedup();
            let mut selected = false;
            egui::ComboBox::from_id_salt("custom_codes").selected_text(lang.tr("Format codes")).show_ui(ui, |ui| {
                for candidate in codes {
                    if ui.selectable_label(code == candidate, candidate).clicked() {
                        *code = candidate.to_owned();
                        selected = true;
                    }
                }
            });
            return edited || selected;
        }
        "Date" | "Time" | "Fraction" | "Special" => {
            if matches!(category, "Date" | "Time" | "Special") {
                let regions = ["United States", "Japan", "United Kingdom"];
                let label = ui.label(lang.tr("Region"));
                egui::ComboBox::from_id_salt("number_region")
                    .selected_text(lang.tr(regions[state.number_region]))
                    .show_ui(ui, |ui| {
                        for (index, region) in regions.into_iter().enumerate() {
                            ui.selectable_value(&mut state.number_region, index, lang.tr(region));
                        }
                    })
                    .response
                    .labelled_by(label.id);
            }
            let options: &[&str] = match category {
                "Date" => match state.number_region {
                    1 => &["yyyy/mm/dd", "yyyy-mm-dd", "yyyy\"年\"m\"月\"d\"日\""],
                    2 => &["dd/mm/yyyy", "d mmmm yyyy", "d-mmm-yy"],
                    _ => &[number_default("Date"), number_default("Long Date"), "yyyy-mm-dd", "d-mmm-yy"],
                },
                "Time" if state.number_region != 0 => &["hh:mm", "hh:mm:ss", "[h]:mm:ss"],
                "Time" => &[number_default("Time"), "h:mm AM/PM", "hh:mm", "hh:mm:ss", "[h]:mm:ss"],
                "Fraction" => &["# ?/?", "# ??/??", "# ???/???", "# ?/2", "# ?/4", "# ?/8", "# ??/16"],
                "Special" if state.number_region == 1 => &["000-0000"],
                "Special" if state.number_region == 2 => &[],
                _ => &["00000", "00000-0000"],
            };
            if options.is_empty() {
                ui.label(lang.tr("No presets for this region"));
                return false;
            }
            let label = ui.label(lang.tr("Type"));
            let mut selected = false;
            egui::ComboBox::from_id_salt("number_type")
                .selected_text(code.as_str())
                .show_ui(ui, |ui| {
                    for &option in options {
                        if ui.selectable_label(code == option, option).clicked() {
                            *code = option.to_owned();
                            selected = true;
                        }
                    }
                })
                .response
                .labelled_by(label.id);
            return selected;
        }
        "Number" | "Currency" | "Accounting" | "Percentage" | "Scientific" => {
            let positive = code.split(';').next().unwrap_or_default();
            let mut decimals = positive.split_once('.').map_or(0, |(_, tail)| tail.bytes().take_while(|&ch| ch == b'0').count());
            let label = ui.label(lang.tr("Decimal places"));
            let mut changed = ui.add(egui::DragValue::new(&mut decimals).range(0..=15)).labelled_by(label.id).changed();
            let mut grouping = positive.contains("#,##");
            if category == "Number" {
                changed |= ui.checkbox(&mut grouping, lang.tr("Use thousands separator")).changed();
            }
            let mut symbol = positive.split('"').nth(1).unwrap_or("").to_owned();
            if matches!(category, "Currency" | "Accounting") {
                let label = ui.label(lang.tr("Currency symbol"));
                egui::ComboBox::from_id_salt("currency_symbol")
                    .selected_text(if symbol.is_empty() { lang.tr("None") } else { &symbol })
                    .show_ui(ui, |ui| {
                        for option in ["", "$", "¥", "€", "£"] {
                            if ui.selectable_label(symbol == option, if option.is_empty() { lang.tr("None") } else { option }).clicked() {
                                symbol = option.to_owned();
                                changed = true;
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
            }
            let negative_code = code.split(';').nth(1).unwrap_or_default();
            let mut negative = (negative_code.contains("[Red]"), negative_code.contains('('));
            if matches!(category, "Number" | "Currency") {
                let label = ui.label(lang.tr("Negative numbers"));
                let options = [((false, false), "-123"), ((true, false), "[Red]-123"), ((false, true), "(123)"), ((true, true), "[Red](123)")];
                let current = options.iter().find(|(value, _)| *value == negative).map_or("-123", |(_, text)| *text);
                egui::ComboBox::from_id_salt("negative_number")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (value, text) in options {
                            if ui.selectable_label(negative == value, text).clicked() {
                                negative = value;
                                changed = true;
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
            }
            if changed {
                let integer = if grouping || matches!(category, "Accounting" | "Currency") { "#,##0" } else { "0" };
                let fraction = if decimals == 0 { String::new() } else { format!(".{}", "0".repeat(decimals)) };
                let prefix = if symbol.is_empty() { String::new() } else { format!("\"{symbol}\"") };
                let amount = format!("{integer}{fraction}");
                let positive = format!("{prefix}{amount}");
                *code = match category {
                    "Percentage" => format!("{positive}%"),
                    "Scientific" => format!("{positive}E+00"),
                    "Accounting" => format!("_({prefix}* {amount}_);_({prefix}* ({amount});_({prefix}* \"-\"_);_(@_)"),
                    _ => match negative {
                        (false, false) => positive,
                        (true, false) => format!("{positive};[Red]-{positive}"),
                        (false, true) => format!("{positive};({positive})"),
                        (true, true) => format!("{positive};[Red]({positive})"),
                    },
                };
            }
            return changed;
        }
        _ => {}
    }
    false
}

fn orientation(ui: &mut egui::Ui, state: &mut State, rotation: &mut i16) {
    let lang = crate::i18n::current(ui.ctx());
    let path = "/align/rotation";
    let mut angle = if *rotation == 255 { 0 } else { *rotation };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(150.0, 128.0), egui::Sense::click_and_drag());
    let center = rect.left_center() + egui::vec2(19.0, 0.0);
    let radius = 54.0;
    if (response.clicked() || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let delta = pointer - center;
        angle = (-delta.y).atan2(delta.x.max(0.0)).to_degrees().round() as i16;
        state.edited.insert(path.into());
        *rotation = angle;
    }
    let edited_before = state.edited.contains(path);
    let angle_before = angle;
    integer(ui, state, path, "Orientation (degrees)", &mut angle, -90..=90);
    if angle != angle_before || (!edited_before && state.edited.contains(path)) {
        *rotation = angle;
    }
    let mixed = state.pending(path);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lang.tr("Orientation")));
    let tokens = theme::Tokens::get(ui.ctx());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
    let point = |degrees: f32, r: f32| {
        let theta = degrees.to_radians();
        center + egui::vec2(theta.cos(), -theta.sin()) * r
    };
    for tick in (-90..=90).step_by(15) {
        painter.line_segment([point(tick as f32, radius), point(tick as f32, radius + 5.0)], egui::Stroke::new(1.0, tokens.text));
    }
    if !mixed {
        painter.line_segment([center, point(f32::from(angle), radius)], egui::Stroke::new(2.0, tokens.text));
    }
    painter.circle_filled(center, 3.0, tokens.text);
}

fn alignment_sample(ui: &mut egui::Ui, align: &alt_xlsx_engine::model::Alignment) {
    use alt_xlsx_engine::model::{HAlign, ReadingOrder, VAlign};
    let lang = crate::i18n::current(ui.ctx());
    let sample = if align.rotation == 255 { "Ab字" } else { lang.tr("Sample text for this cell") };
    let text =
        if align.rotation == 255 { alt_xlsx_engine::display::stacked_graphemes(sample).collect::<Vec<_>>().join("\n") } else { sample.to_owned() };
    ui.strong(lang.tr("Sample"));
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 88.0), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, sample));
    let tokens = theme::Tokens::get(ui.ctx());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, tokens.grid_bg);
    painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
    let cell = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width().min(116.0), rect.height() - 16.0));
    painter.rect_stroke(cell, 0.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
    let inset = cell.shrink(4.0);
    let indent = (f32::from(align.indent) * 4.0).min(inset.width() / 2.0);
    let h = match align.h {
        HAlign::Right => egui::Align::Max,
        HAlign::Center | HAlign::CenterAcross => egui::Align::Center,
        HAlign::General if align.reading_order == Some(ReadingOrder::RightToLeft) => egui::Align::Max,
        _ => egui::Align::Min,
    };
    let v = match align.v {
        VAlign::Top => egui::Align::Min,
        VAlign::Bottom => egui::Align::Max,
        _ => egui::Align::Center,
    };
    let mut inner = inset;
    if h == egui::Align::Max {
        inner.max.x -= indent;
    } else if h == egui::Align::Min {
        inner.min.x += indent;
    }
    let painter = painter.with_clip_rect(cell.intersect(ui.clip_rect()));
    let color = egui::Color32::BLACK;
    let font = theme::ui_font(13.0);
    let wrap = if align.wrap { inner.width() } else { f32::INFINITY };
    let mut galley = painter.layout(text.clone(), font, color, wrap);
    if align.shrink && !align.wrap && galley.size().x > inner.width() {
        galley = painter.layout_no_wrap(text, theme::ui_font(13.0 * inner.width() / galley.size().x), color);
    }
    let angle = if align.rotation == 255 { 0.0 } else { -f32::from(align.rotation).to_radians() };
    let pos = egui::Align2([h, v]).align_size_within_rect(galley.size(), inner).min;
    let mut shape = egui::epaint::TextShape::new(pos, galley, color);
    shape.angle = angle;
    painter.add(shape);
}

fn fill_tab(ui: &mut egui::Ui, state: &mut State, theme: &alt_xlsx_engine::model::Theme) {
    let lang = crate::i18n::current(ui.ctx());
    let tokens = crate::theme::Tokens::get(ui.ctx());
    for (path, label, none_label, color) in
        [("/background", "Background Color:", "No Color", state.background), ("/foreground", "Pattern Color:", "Automatic", state.foreground)]
    {
        let enabled = path == "/background" || state.pattern != PatternType::None || state.pending("/pattern");
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                let mut color = color;
                let button = ui.button(state.label(path, lang, lang.tr(label)));
                let response = egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    let choice = crate::widgets::color_palette_typed(ui, theme, lang.tr(none_label));
                    if choice.is_some() {
                        ui.close();
                    }
                    choice
                });
                if let Some(choice) = response.and_then(|popup| popup.inner) {
                    if path == "/background" {
                        state.background = choice;
                    } else {
                        state.foreground = choice;
                    }
                    state.edited.insert(path.into());
                    color = choice;
                }
                if !state.pending(path) {
                    ui.label(color.hex(theme).unwrap_or_else(|| lang.tr(none_label).into()));
                }
            });
        });
    }
    let label = ui.label(state.label("/pattern", lang, lang.tr("Pattern Style:")));
    let name = |pattern| crate::fill_pattern::PATTERNS.iter().find(|entry| entry.0 == pattern).map_or("No Pattern", |entry| entry.1);
    egui::ComboBox::from_id_salt("fill-pattern")
        .selected_text(if state.pending("/pattern") {
            state.label("/pattern", lang, lang.tr(name(state.pattern)))
        } else {
            lang.tr(name(state.pattern)).into()
        })
        .show_ui(ui, |ui| {
            for &(pattern, title) in crate::fill_pattern::PATTERNS {
                if ui.selectable_label(!state.pending("/pattern") && state.pattern == pattern, lang.tr(title)).clicked() {
                    state.pattern = pattern;
                    state.edited.insert("/pattern".into());
                }
            }
        })
        .response
        .labelled_by(label.id);
    let mut preview = state.draft.fill;
    preview.edit_pattern(Some(state.pattern), Some(state.foreground), Some(state.background));
    let mixed = ["/pattern", "/foreground", "/background"].iter().any(|path| state.pending(path));
    ui.label(if mixed { lang.tr("Active Cell Sample") } else { lang.tr("Sample") });
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, tokens.grid_bg);
    crate::fill_pattern::paint(ui.painter(), rect, preview, theme, 1.0, tokens.text);
    ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, tokens.separator), egui::StrokeKind::Inside);
}

fn palette(ui: &mut egui::Ui, workbook_theme: &alt_xlsx_engine::model::Theme, title: String, color: Color, mixed: bool) -> Option<Color> {
    let lang = crate::i18n::current(ui.ctx());
    let mut result = None;
    ui.menu_button(title, |ui| {
        result = crate::widgets::color_palette_fixed(ui, &workbook_theme.colors, lang.tr("Automatic"))
            .map(|value| Color::from_hex(&value).unwrap_or_default());
        if result.is_some() {
            ui.close();
        }
    });
    if !mixed {
        if let Some(rgb) = color.resolve(workbook_theme) {
            ui.colored_label(theme::color32(rgb), "■");
            let [r, g, b] = rgb;
            ui.label(format!("#{r:02X}{g:02X}{b:02X}"));
        } else {
            ui.label(lang.tr("Automatic"));
        }
    }
    result
}

fn font_sample(ui: &mut egui::Ui, font: &alt_xlsx_engine::model::Font, workbook_theme: &alt_xlsx_engine::model::Theme) {
    use alt_xlsx_engine::model::{Underline, VertAlign};
    let lang = crate::i18n::current(ui.ctx());
    let sample = lang.tr("AaBbYyZz");
    ui.strong(lang.tr("Sample"));
    let color = font.color.resolve(workbook_theme).map(theme::color32).unwrap_or(egui::Color32::BLACK);
    let mut format = egui::TextFormat {
        font_id: egui::FontId::new(font.size * 4.0 / 3.0, theme::cell_family(&font.name, font.bold, font.italic)),
        color,
        ..Default::default()
    };
    let offset = match font.vert {
        VertAlign::Baseline => 0.0,
        VertAlign::Superscript => -0.2 * format.font_id.size,
        VertAlign::Subscript => 0.2 * format.font_id.size,
    };
    if font.vert != VertAlign::Baseline {
        format.font_id.size *= 0.7;
    }
    let mut job = egui::text::LayoutJob::default();
    let height = (format.font_id.size + 18.0 + 2.0 * offset.abs()).max(64.0);
    job.append(sample, 0.0, format);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, sample));
    let painter = ui.painter_at(rect);
    let tokens = theme::Tokens::get(ui.ctx());
    painter.rect_filled(rect, 4.0, tokens.grid_bg);
    painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
    let galley = painter.layout_job(job);
    let origin = rect.center() - galley.size() / 2.0 + egui::vec2(0.0, offset);
    let width = galley.size().x;
    let bottom = origin.y + galley.size().y;
    painter.galley(origin, galley, color);
    let line = |y: f32| painter.line_segment([egui::pos2(origin.x, y), egui::pos2(origin.x + width, y)], egui::Stroke::new(1.0, color));
    if font.strike {
        line((origin.y + bottom) / 2.0);
    }
    if font.underline != Underline::None {
        let y = bottom + if matches!(font.underline, Underline::SingleAccounting | Underline::DoubleAccounting) { 3.0 } else { 0.0 };
        line(y);
        if matches!(font.underline, Underline::Double | Underline::DoubleAccounting) {
            line(y + 2.0);
        }
    }
}

fn border_tab(ui: &mut egui::Ui, state: &mut State, workbook_theme: &alt_xlsx_engine::model::Theme) {
    let lang = crate::i18n::current(ui.ctx());
    let mut brush = state.border_brush;
    let t = theme::Tokens::get(ui.ctx());
    ui.columns(2, |cols| {
        cols[0].strong(lang.tr("Line style"));
        if let Some(color) = palette(&mut cols[0], workbook_theme, lang.tr("Color:").into(), brush.color, false) {
            brush.color = color;
        }
        for (style, name) in [
            (BorderStyle::Thin, "thin"),
            (BorderStyle::Medium, "medium"),
            (BorderStyle::Thick, "thick"),
            (BorderStyle::Dashed, "dashed"),
            (BorderStyle::Dotted, "dotted"),
            (BorderStyle::Double, "double"),
            (BorderStyle::Hair, "Hairline"),
            (BorderStyle::MediumDashed, "Medium dashed"),
            (BorderStyle::DashDot, "Dash dot"),
            (BorderStyle::MediumDashDot, "Medium dash dot"),
            (BorderStyle::DashDotDot, "Dash dot dot"),
            (BorderStyle::MediumDashDotDot, "Medium dash dot dot"),
            (BorderStyle::SlantDashDot, "Slanted dash dot"),
        ] {
            let left = &mut cols[0];
            let label = lang.tr(name);
            let response = left.add(egui::Button::selectable(brush.style == style, "").min_size(egui::vec2(left.available_width(), 24.0)));
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, brush.style == style, label));
            let rect = response.rect;
            let y = rect.center().y;
            let points = [egui::pos2(rect.left() + 8.0, y), egui::pos2(rect.left() + 40.0, y)];
            let painter = left.painter_at(rect);
            crate::grid::paint_border(&painter, points, style, t.text);
            painter.text(egui::pos2(rect.left() + 48.0, y), egui::Align2::LEFT_CENTER, label, theme::ui_font(12.0), t.text);
            if response.clicked() {
                brush.style = style;
            }
        }
        let ui = &mut cols[1];
        border_edges(ui, state, brush, workbook_theme);
    });
    state.border_brush = brush;
}

fn border_edges(ui: &mut egui::Ui, state: &mut State, brush: BorderLine, workbook_theme: &alt_xlsx_engine::model::Theme) {
    use RangeBorder::{DiagonalDown, DiagonalUp, InsideHorizontal, InsideVertical};
    let lang = crate::i18n::current(ui.ctx());
    let available = state.border_original.map(|value| value != BorderSummary::Unavailable);
    let has_inside = available[InsideHorizontal as usize] || available[InsideVertical as usize];
    let (clear, outline, inside) = ui
        .horizontal_wrapped(|ui| {
            (
                ui.button(lang.tr("None")).clicked(),
                ui.button(lang.tr("Outline")).clicked(),
                ui.add_enabled(has_inside, egui::Button::new(lang.tr("Inside Borders"))).clicked(),
            )
        })
        .inner;
    let preview = crate::border_preview::interactive_sample(ui, available);
    let clicked_edge = preview.clicked_edge();
    let names = ["Top", "Bottom", "Left", "Right", "Diagonal ↘", "Diagonal ↗", "Inside Horizontal", "Inside Vertical"];
    egui::Grid::new("format_border_edges").num_columns(2).show(ui, |ui| {
        for (edge, name) in RangeBorder::ALL.into_iter().zip(names) {
            let index = edge as usize;
            let value = state.border(edge);
            let label = lang.tr(name);
            let title = match value {
                BorderSummary::Unknown => format!("{label} ({})", lang.tr("Not summarized")),
                BorderSummary::Mixed => format!("{label} ({})", lang.tr("Mixed")),
                _ => label.into(),
            };
            let selected = matches!(value, BorderSummary::Uniform(line) if !line.is_none());
            let pressed = ui.add_enabled(available[index], egui::Button::selectable(selected, title)).clicked() || clicked_edge == Some(index);
            if available[index] && (clear || (outline && index < 4) || (inside && index >= 6) || pressed) {
                let line = if clear || (pressed && value == BorderSummary::Uniform(brush)) { BorderLine::default() } else { brush };
                state.set_border(edge, line);
                // Match the XLSX stroke shared by both direction flags in the preview.
                let other = match edge {
                    DiagonalDown => Some(DiagonalUp),
                    DiagonalUp => Some(DiagonalDown),
                    _ => None,
                };
                if !line.is_none()
                    && let Some(other) = other
                    && matches!(state.border(other), BorderSummary::Uniform(other_line) if !other_line.is_none())
                {
                    state.set_border(other, line);
                }
            }
            if index % 2 == 1 {
                ui.end_row();
            }
        }
    });
    let lines = RangeBorder::ALL.map(|edge| match state.border(edge) {
        BorderSummary::Uniform(line) => Some(line),
        BorderSummary::Mixed | BorderSummary::Unknown => None,
        BorderSummary::Unavailable => Some(BorderLine::default()),
    });
    preview.paint(ui, lines, workbook_theme);
}

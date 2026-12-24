use super::show::ok_cancel;
use super::{Dialog, SheetApp, json, theme};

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
    if *open
        && *confirm
        && let Some(style) = d.values.get("style").cloned()
    {
        app.run_or_alert("home.formatCells", json!({"style": style}));
    }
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
    let mut st: alt_xlsx_engine::model::Style = d.values.get("style").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let sample = app.session.active().and_then(|doc| doc.wb.active().map(|s| s.value(doc.selection.active))).unwrap_or_default();
    match d.tab.as_str() {
        "Number" => {
            let mut code = st.num_fmt.as_str().to_string();
            ui.columns(2, |cols| {
                cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                for name in
                    ["General", "Number", "Currency", "Accounting", "Short Date", "Long Date", "Time", "Percentage", "Fraction", "Scientific", "Text"]
                {
                    let c = alt_xlsx_engine::cmd::format::format_code_for(name).to_string();
                    if cols[0].selectable_label(code == c, lang.tr(name)).clicked() {
                        code = c;
                    }
                }
                cols[1].label(egui::RichText::new(lang.tr("Sample")).strong());
                let preview = app.session.active().map(|doc| alt_xlsx_engine::display::format(&sample, &code, &doc.wb).text).unwrap_or_default();
                cols[1].group(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(egui::RichText::new(preview).font(theme::ui_font(15.0)));
                });
                cols[1].add_space(8.0);
                let label = cols[1].label(lang.tr("Type (custom format code):"));
                cols[1].text_edit_singleline(&mut code).labelled_by(label.id);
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
                        }
                    }
                });
            });
            st.num_fmt = alt_xlsx_engine::model::NumFmt::new(&code);
        }
        "Alignment" => {
            use alt_xlsx_engine::model::{HAlign, ReadingOrder, VAlign};
            ui.label(egui::RichText::new(lang.tr("Horizontal")).strong());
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
                    ui.radio_value(&mut st.align.h, h, lang.tr(n));
                }
            });
            ui.label(egui::RichText::new(lang.tr("Vertical")).strong());
            ui.horizontal_wrapped(|ui| {
                for (v, n) in [
                    (VAlign::Top, "Top"),
                    (VAlign::Center, "Center"),
                    (VAlign::Bottom, "Bottom"),
                    (VAlign::Justify, "Justify"),
                    (VAlign::Distributed, "Distributed"),
                ] {
                    ui.radio_value(&mut st.align.v, v, lang.tr(n));
                }
            });
            ui.label(egui::RichText::new(lang.tr("Reading direction")).strong());
            ui.horizontal_wrapped(|ui| {
                for (order, name) in
                    [(ReadingOrder::Context, "Context"), (ReadingOrder::LeftToRight, "Left to right"), (ReadingOrder::RightToLeft, "Right to left")]
                {
                    let selected = st.align.reading_order.unwrap_or_default() == order;
                    if ui.radio(selected, lang.tr(name)).clicked() {
                        st.align.reading_order = Some(order);
                    }
                }
            });
            let mut indent = st.align.indent as f32;
            ui.add(egui::Slider::new(&mut indent, 0.0..=15.0).text(lang.tr("Indent")));
            st.align.indent = indent as u8;
            let mut rot = if st.align.rotation == 255 { 0.0 } else { st.align.rotation as f32 };
            if ui.add(egui::Slider::new(&mut rot, -90.0..=90.0).text(lang.tr("Orientation (degrees)"))).changed() {
                st.align.rotation = rot as i16;
            }
            ui.checkbox(&mut st.align.wrap, lang.tr("Wrap text"));
            ui.checkbox(&mut st.align.shrink, lang.tr("Shrink to fit"));
        }
        "Font" => {
            egui::ComboBox::from_label(lang.tr("Font")).selected_text(st.font.name.clone()).show_ui(ui, |ui| {
                for f in crate::fonts::families() {
                    ui.selectable_value(&mut st.font.name, f.clone(), f.clone());
                }
            });
            ui.add(egui::Slider::new(&mut st.font.size, 6.0..=72.0).text(lang.tr("Size")));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut st.font.bold, lang.tr("Bold"));
                ui.checkbox(&mut st.font.italic, lang.tr("Italic"));
                ui.checkbox(&mut st.font.strike, lang.tr("Strikethrough"));
            });
            use alt_xlsx_engine::model::{Underline, VertAlign};
            ui.horizontal_wrapped(|ui| {
                for (u, n) in [
                    (Underline::None, "None"),
                    (Underline::Single, "Single"),
                    (Underline::Double, "Double"),
                    (Underline::SingleAccounting, "Single Accounting"),
                    (Underline::DoubleAccounting, "Double Accounting"),
                ] {
                    ui.radio_value(&mut st.font.underline, u, lang.tr(n));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut st.font.vert, VertAlign::Baseline, lang.tr("Normal"));
                ui.radio_value(&mut st.font.vert, VertAlign::Superscript, lang.tr("Superscript"));
                ui.radio_value(&mut st.font.vert, VertAlign::Subscript, lang.tr("Subscript"));
            });
            ui.label(lang.tr("Color:"));
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("Automatic")) {
                st.font.color =
                    if c == "none" { alt_xlsx_engine::model::Color::Auto } else { alt_xlsx_engine::model::Color::from_hex(&c).unwrap_or_default() };
            }
        }
        "Border" => {
            use alt_xlsx_engine::model::{BorderLine, BorderStyle};
            let line = BorderLine { style: BorderStyle::Thin, color: alt_xlsx_engine::model::Color::Auto };
            ui.horizontal(|ui| {
                if ui.button(lang.tr("None")).clicked() {
                    st.borders = Default::default();
                }
                if ui.button(lang.tr("Outline")).clicked() {
                    st.borders.top = line;
                    st.borders.bottom = line;
                    st.borders.left = line;
                    st.borders.right = line;
                }
            });
            for (n, slot) in [
                ("Top", &mut st.borders.top),
                ("Bottom", &mut st.borders.bottom),
                ("Left", &mut st.borders.left),
                ("Right", &mut st.borders.right),
                ("Diagonal ↘", &mut st.borders.diag_down),
                ("Diagonal ↗", &mut st.borders.diag_up),
            ] {
                let n = lang.tr(n);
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
                        let response = ui.selectable_label(slot.style == s, label);
                        let selected = slot.style == s;
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, format!("{n} {label}")));
                        if response.clicked() {
                            slot.style = s;
                        }
                    }
                });
            }
            let theme = app.session.active().map(|doc| &doc.wb.theme).cloned().unwrap_or_default();
            crate::border_preview::sample(ui, &st.borders, &theme);
        }
        "Fill" => {
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            ui.label(lang.tr("Background Color:"));
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("No Color")) {
                st.fill = if c == "none" {
                    Default::default()
                } else {
                    alt_xlsx_engine::model::Fill::solid(alt_xlsx_engine::model::Color::from_hex(&c).unwrap_or_default())
                };
            }
        }
        "Protection" => {
            ui.checkbox(&mut st.protection.locked, lang.tr("Locked"));
            ui.checkbox(&mut st.protection.hidden, lang.tr("Hidden"));
            ui.label(
                egui::RichText::new(
                    lang.tr("Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)."),
                )
                .small(),
            );
        }
        _ => {}
    }
    if let Ok(v) = serde_json::to_value(&st) {
        d.values.insert("style".into(), v);
    }
}

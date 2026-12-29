//! Fixed dialog placement across opening, title-bar dragging, and reopening.

use alt_xlsx_engine::Session;
use alt_xlsx_ui_egui::SheetApp;
use egui::{Event, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = crate::common::builder().with_size(vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(6);
    h
}

/// Returns the remembered egui area rect for a named dialog.
fn dialog_rect(h: &Harness, name: &str) -> egui::Rect {
    h.ctx.memory(|m| m.area_rect(egui::Id::unique("dialog").with(name))).unwrap()
}

fn button(h: &mut Harness, pos: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn drag_title_bar(h: &mut Harness, name: &str, by: egui::Vec2) {
    let start = dialog_rect(h, name).center_top() + vec2(0.0, 10.0);
    h.input_mut().events.push(Event::PointerMoved(start));
    h.run_steps(2);
    button(h, start, true);
    for step in 1..=4 {
        h.input_mut().events.push(Event::PointerMoved(start + by * (step as f32 / 4.0)));
        h.run_steps(1);
    }
    button(h, start + by, false);
}

#[test]
fn dialogs_keep_the_same_top_edge_when_dragged_or_reopened() {
    let mut h = harness();
    let expected_top = h.ctx.content_rect().top() + 20.0;

    for name in ["find", "goTo", "formatCells", "sort"] {
        h.state_mut().open_dialog(name, json!({}));
        h.run_steps(6);
        let before = dialog_rect(&h, name);
        if name == "formatCells" {
            assert!((before.center() - h.ctx.content_rect().center()).length() <= 4.0, "format editor must open centered");
        } else {
            assert_eq!(before.top(), expected_top, "{name} top");
        }

        drag_title_bar(&mut h, name, vec2(120.0, 80.0));
        h.run_steps(6);
        assert_eq!(dialog_rect(&h, name), before, "{name} moved after the drag");
        assert!(h.state().dialog.is_some(), "{name} closed after the drag");

        h.state_mut().dialog = None;
        h.run_steps(3);
        h.state_mut().open_dialog(name, json!({}));
        h.run_steps(6);
        assert_eq!(dialog_rect(&h, name).min, before.min, "{name} moved on reopen");
        h.state_mut().dialog = None;
        h.run_steps(3);
    }
}

#[test]
fn format_cells_arrow_keys_switch_tabs_without_applying_style() {
    let mut h = harness();
    let journal = h.state().session.journal.len();
    h.state_mut().open_dialog("formatCells", json!({"tab": "Protection"}));
    h.run_steps(6);
    let lang = h.state().ui.language;
    for key in ["Format Cells|Number", "Alignment", "Font", "Border", "Format Cells|Fill", "Protection"] {
        h.get_by_role_and_label(egui::accesskit::Role::Tab, lang.tr(key));
    }

    h.key_press(egui::Key::ArrowRight);
    h.run_steps(4);
    assert_eq!(h.state().dialog.as_ref().unwrap().tab, "Number");
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(4);
    assert_eq!(h.state().dialog.as_ref().unwrap().tab, "Protection");

    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().session.journal.len(), journal);
}

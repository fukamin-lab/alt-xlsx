//! The installed-font picker runs in a separate test process. Its host font scan and
//! workbook font bindings are process-wide and would affect the pinned-font tests.

#![cfg(target_os = "windows")]

use alt_xlsx_engine::{Session, core::CellRef};
use alt_xlsx_ui_egui::SheetApp;
use egui::{Event, Key, Modifiers, Shape, accesskit::Role};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

#[test]
fn installed_meiryo_ui_can_be_picked_or_typed_in_the_font_name_box() {
    let _ = alt_xlsx_ui_egui::fonts::catalog();
    if alt_xlsx_ui_egui::fonts::faces_of("Meiryo UI").is_empty() {
        eprintln!("Meiryo UI is not installed");
        return;
    }
    for click_row in [true, false] {
        let mut session = Session::new();
        // Start from a different font so both selection paths must change the cell.
        session.prefs.default_font = "Calibri".into();
        session.new_workbook();
        session.execute("cell.set", json!({"cell": "A1", "input": "日本語 ABC"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SheetApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            SheetApp::new(session, Default::default()),
        );
        h.run_steps(8);
        h.get_by_role_and_label(Role::Button, "Calibri").click();
        h.run_steps(3);
        h.input_mut().events.push(Event::Text("Meiryo UI".into()));
        h.run_steps(3);
        if click_row {
            h.get_by_role_and_label(Role::Button, "Meiryo UI").click();
        } else {
            h.input_mut().events.extend([
                Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE },
                Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE },
            ]);
            h.run_steps(2);
        }
        h.run_steps(4);
        let doc = h.state().session.active().unwrap();
        let sheet = doc.wb.active().unwrap();
        let style = doc.wb.styles.get(sheet.style_id(CellRef::parse("A1").unwrap()));
        assert_eq!(style.font.name, "Meiryo UI");
        let family = egui::FontFamily::Name(alt_xlsx_ui_egui::fonts::role_key("Meiryo UI", false, false).into());
        assert!(
            h.output().shapes.iter().any(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text.starts_with("日本語") => {
                    text.galley.job.sections.iter().any(|section| section.format.font_id.family == family)
                }
                _ => false,
            }),
            "cell text is painted with the installed Meiryo UI family"
        );
    }
}

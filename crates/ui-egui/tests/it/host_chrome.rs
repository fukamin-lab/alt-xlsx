//! A host that embeds the sheet in its own window can turn off the app's title bar and File tab.

use alt_xlsx_engine::Session;
use alt_xlsx_ui_egui::{Chrome, Services, SheetApp, backstage::Page};
use egui_kittest::kittest::Queryable as _;

fn harness(chrome: Chrome) -> egui_kittest::Harness<'static, SheetApp> {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = crate::common::prepare(SheetApp::new(session, Services::default()));
    app.chrome = chrome;
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

#[test]
fn the_title_bar_and_file_tab_are_drawn_by_default() {
    let h = harness(Chrome::default());
    assert!(h.query_by_label("AutoSave").is_some(), "the title bar is drawn");
    assert!(h.query_by_label("File").is_some(), "the File tab is drawn");
    let title = h.get_by_label("AutoSave").rect();
    let tab = h.get_by_role_and_label(egui::Role::Tab, "Insert").rect();
    let card = h.get_by_label("Paste").rect();
    assert!(title.max.y < tab.center().y, "tabs are below the title bar");
    assert!(tab.max.y < card.min.y, "the command card is below the tabs");
}

#[test]
fn a_host_can_leave_out_the_title_bar_and_the_file_tab() {
    let full = harness(Chrome::default());
    let h = harness(Chrome { title_bar: false, file_tab: false });
    assert!(h.query_by_label("AutoSave").is_none(), "no title bar");
    assert!(h.query_by_label("File").is_none(), "no File tab");
    // Tabs still occupy a band when the host supplies its own title bar.
    let (with_bar, without) = (full.get_by_label("Paste").rect(), h.get_by_label("Paste").rect());
    let moved = with_bar.min.y - without.min.y;
    assert!(moved > 20.0, "omitting the title band moves the card up, moved {moved}");
    assert_eq!(with_bar.min.x, without.min.x, "the card keeps its horizontal position");
    assert!(h.get_by_role_and_label(egui::Role::Tab, "Insert").rect().max.y < without.min.y, "tabs stay above the card");
}

#[test]
fn without_the_file_tab_the_backstage_view_never_opens() {
    let mut h = harness(Chrome { title_bar: true, file_tab: false });
    h.state_mut().open_backstage(Page::Home);
    h.run_steps(3);
    assert!(h.state().backstage.is_none(), "opening Backstage directly is ignored");
    h.state_mut().open_backstage(Page::Print);
    h.run_steps(3);
    assert!(h.state().backstage.is_none(), "so is every page, Print and Save As included");
    assert!(h.query_by_label("AutoSave").is_some(), "the title bar can stay on its own");
}

#[test]
fn turning_the_file_tab_off_closes_an_open_backstage() {
    let mut h = harness(Chrome::default());
    h.state_mut().open_backstage(Page::Home);
    h.run_steps(3);
    assert!(h.state().backstage.is_some(), "Backstage opens with the File tab on");
    h.state_mut().chrome.file_tab = false;
    h.run_steps(3);
    assert!(h.state().backstage.is_none(), "and closes when the host turns the File tab off");
}

#[cfg(target_os = "windows")]
#[test]
fn unified_title_bar_customizes_and_restores_quick_access() {
    let mut h = harness(Chrome::default());
    h.state_mut().window_controls = true;
    h.run_steps(4);

    let customize = "Quick access settings";
    h.get_by_label(customize).click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::CheckBox, "New Workbook").click();
    h.run_steps(4);

    h.get_by_role_and_label(egui::Role::CheckBox, "Home").click();
    h.run_steps(4);

    h.get_by_role_and_label(egui::Role::Button, "More commands").click();
    h.run_steps(4);
    h.get_by_label("Move Up: New Workbook").click();
    h.run_steps(4);
    let edited = &h.state().ui;
    let restarted: alt_xlsx_ui_egui::UiState = serde_json::from_value(serde_json::to_value(edited).unwrap()).unwrap();
    let restarted = restarted.at_startup();
    assert_eq!(restarted.quick_access, ["file.save", "edit.undo", "undoList", "file.new", "edit.redo"]);
    let old: alt_xlsx_ui_egui::UiState = serde_json::from_value(serde_json::json!({"autosave": true})).unwrap();
    assert_eq!(old.at_startup().quick_access, ["start", "file.save", "edit.undo", "undoList", "edit.redo"]);
}

#[cfg(target_os = "windows")]
#[test]
fn empty_title_bar_space_requests_os_drag_at_minimum_width() {
    let mut h = harness(Chrome::default());
    h.state_mut().window_controls = true;
    h.set_size(egui::vec2(640.0, 480.0));
    h.run_steps(4);

    let from = egui::pos2(405.0, 19.0);
    let to = egui::pos2(427.0, 19.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    h.hover_at(to);
    h.run_steps(1);
    assert!(h.output().viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::StartDrag));
    h.drop_at(to);
}

#[cfg(target_os = "windows")]
#[test]
fn quick_access_moves_below_the_card_and_back() {
    let mut h = harness(Chrome::default());
    h.state_mut().window_controls = true;
    h.run_steps(4);
    for (label, below) in [("Show Below the Ribbon", true), ("Show Above the Ribbon", false)] {
        h.get_by_label("Quick access settings").click();
        h.run_steps(4);
        h.get_by_label(label).click();
        h.run_steps(4);
        assert_eq!(h.state().ui.quick_access_below, below);
        assert_eq!(h.get_by_label("Quick access settings").rect().center().y > h.get_by_label("Paste").rect().center().y, below);
        let saved: alt_xlsx_ui_egui::UiState = serde_json::from_value(serde_json::to_value(&h.state().ui).unwrap()).unwrap();
        assert_eq!(saved.at_startup().quick_access_below, below);
    }
}

#[cfg(target_os = "windows")]
#[test]
fn frame_sends_native_resize_instead_of_dragging_title() {
    let mut h = harness(Chrome::default());
    h.state_mut().window_controls = true;
    h.run_steps(4);
    let p = egui::pos2(1196., 4.);
    h.hover_at(p);
    h.run_steps(2);
    assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::ResizeNeSw);
    h.drag_at(p);
    h.run_steps(1);
    let commands = &h.output().viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(commands.contains(&egui::ViewportCommand::BeginResize(egui::ResizeDirection::NorthEast)));
    assert!(!commands.contains(&egui::ViewportCommand::StartDrag));
    h.drop_at(p);
}

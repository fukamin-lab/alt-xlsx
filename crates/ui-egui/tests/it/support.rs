//! Constructors for the suite's usual harness shapes.
//!
//! The strict font and lifecycle setup stays in `crate::common`; these wrap it at the sizes and
//! step timings the `it` tests share. Keeping them here (rather than in `common`) leaves the
//! `keytips` test binary's copy of `common` free of helpers only this binary uses.

use crate::common::{Harness, app, builder, harness_with, prepare};
use alt_xlsx_engine::Session;
use alt_xlsx_ui_egui::{Services, SheetApp};

/// A blank workbook session, as most integration tests start.
pub fn blank_session() -> Session {
    let mut session = Session::new();
    session.new_workbook();
    session
}

/// The suite's usual 1200×800 harness around `session`, warmed for `steps` frames.
pub fn harness(session: Session, steps: usize) -> Harness {
    harness_with(builder().with_size(egui::vec2(1200.0, 800.0)), app(session), steps)
}

/// A blank workbook in the suite's usual 1200×800 harness.
pub fn blank_harness(steps: usize) -> Harness {
    harness(blank_session(), steps)
}

/// A 1200×800 harness advancing in 1/60 s frames, for drags and hover sequences.
pub fn stepped_harness(session: Session) -> Harness {
    harness_with(builder().with_step_dt(1.0 / 60.0).with_size(egui::vec2(1200.0, 800.0)), app(session), 4)
}

/// A harness around an app built with the caller's `Services` (e.g. a test inbox).
pub fn services_harness(services: Services, steps: usize) -> Harness {
    harness_with(builder().with_size(egui::vec2(1200.0, 800.0)), prepare(SheetApp::new(blank_session(), services)), steps)
}

/// Render native error messages and extended Latin text without starting
/// the process-wide workbook font scanner in this parallel test binary.
pub fn multilingual_harness(session: Session, services: Services) -> Harness {
    let builder = egui_kittest::Harness::builder().with_context_setup(|ctx| {
        alt_xlsx_ui_egui::framework::install_headless(ctx);
        let mut fonts = alt_xlsx_ui_egui::theme::pinned_font_definitions();
        if !alt_xlsx_ui_egui::theme::craft_fonts_loaded() {
            // Append only fallback faces. The usual measurements and missing-glyph
            // checks remain in force, including when these files are unavailable.
            #[cfg(windows)]
            let paths = {
                let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
                [dir.join("segoeui.ttf"), dir.join("meiryo.ttc"), dir.join("arial.ttf")]
            };
            #[cfg(not(windows))]
            let paths = [
                std::path::PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                std::path::PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
            ];
            for path in paths {
                let Ok(bytes) = std::fs::read(&path) else { continue };
                let key = path.to_string_lossy().into_owned();
                fonts.font_data.insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                for chain in fonts.families.values_mut() {
                    chain.push(key.clone());
                }
            }
        }
        craft_ui::fonts::load(ctx, fonts);
        alt_xlsx_ui_egui::theme::apply(ctx, false);
    });
    harness_with(builder.with_size(egui::vec2(1200.0, 800.0)), prepare(SheetApp::new(session, services)), 4)
}

/// A harness around an already-prepared `app`, at the suite's usual 1200×800 size.
pub fn app_harness(app: SheetApp, steps: usize) -> Harness {
    harness_with(builder().with_size(egui::vec2(1200.0, 800.0)), app, steps)
}

/// Runs `n` frames as the desktop and web shells do: the app hands the runtime its frame input
/// (theme mode, interface scale) before each one.
pub fn frames(h: &mut Harness, n: usize) {
    for _ in 0..n {
        let ctx = h.ctx.clone();
        h.state_mut().before_input(&ctx);
        h.step();
    }
}

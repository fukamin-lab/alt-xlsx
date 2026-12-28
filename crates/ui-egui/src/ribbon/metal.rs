//! Light chrome only. Keep the palette independent of workbook and grid colors.
use egui::{Color32, Rect, Stroke, Ui, vec2};

const NAVY: [u8; 3] = [16, 39, 84];
const GOLD: [u8; 3] = [244, 187, 75];
const AQUA: [u8; 3] = [99, 228, 212];
const TAB_TINT: f32 = 0.30;
const FORMULA_TINT: f32 = 0.15;

/// Static studio reflections, restricted to the two outer bars.
pub(crate) fn liquid_metal(ui: &Ui, rect: Rect, lower: bool) {
    if !rect.is_positive() || ui.visuals().dark_mode {
        return;
    }
    let id = ui.scope_id().with(("metal-bar", lower));
    let cached = ui.ctx().data_mut(|data| data.get_temp::<(Rect, egui::Shape)>(id));
    let shape = match cached {
        Some((bounds, shape)) if bounds == rect => shape,
        _ => {
            let shape = bar_mesh(rect, lower);
            ui.ctx().data_mut(|data| data.insert_temp(id, (rect, shape.clone())));
            shape
        }
    };
    let painter = ui.painter().with_clip_rect(rect);
    painter.add(shape);
    painter.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1., Color32::from_rgba_unmultiplied(GOLD[0], GOLD[1], GOLD[2], 210)));
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1., Color32::from_rgba_unmultiplied(NAVY[0], NAVY[1], NAVY[2], 110)));
}

fn bar_mesh(rect: Rect, lower: bool) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    let nx = (rect.width() / 3.).ceil().clamp(48., 680.) as u32;
    let ny = 32u32;
    for j in 0..=ny {
        let y = j as f32 / ny as f32;
        for i in 0..=nx {
            let u = i as f32 / nx as f32;
            let x = if lower { 1. - u + 0.14 } else { u };
            let phase = x * 15. + 1.;
            let sweep = phase + 0.67 * (phase * 0.63).sin();
            let curve = 0.46 + 0.32 * sweep.sin() + 0.14 * (phase * 1.72 + 0.6).cos();
            let z = (y - curve) / (0.8 + 0.42 * (phase + 0.8).sin());
            let peak = |v: f32, w: f32| (-(v / w).powi(2)).exp();
            let reflection = 0.67 * peak(z + 0.14, 0.14) + 0.24 * peak(z - 0.38, 0.29);
            let blend = (0.48 + 0.52 * (phase * 0.52 + y * 1.4).sin()).clamp(0., 1.);
            let channel = |k: usize| {
                let metal = f32::from(NAVY[k]);
                let tint = f32::from(AQUA[k]);
                let shine = f32::from(GOLD[k]);

                // Keep the central label lane bright against dark navy reflections.
                let seam = peak(z - 0.04, 0.12);
                let gold = 0.5 + 0.5 * (phase * 0.73 + y * 1.6).cos();
                let base = metal + (shine - metal) * gold;
                let reflected = base + (tint - base) * (0.16 + 0.36 * blend);
                let value = reflected * (1. - 0.48 * seam) + metal * 0.48 * seam;
                let polish = (0.20 + 0.32 * peak(y - 0.5, 0.32) + 0.66 * reflection - 0.16 * seam).clamp(0., 0.96);
                (value + (255. - value) * polish) as u8
            };
            let point = rect.min + vec2(u * rect.width(), y * rect.height());
            mesh.colored_vertex(point, Color32::from_rgb(channel(0), channel(1), channel(2)));
            if i > 0 && j > 0 {
                let k = j * (nx + 1) + i;
                mesh.add_triangle(k - nx - 2, k - nx - 1, k);
                mesh.add_triangle(k - nx - 2, k, k - 1);
            }
        }
    }
    egui::Shape::mesh(mesh)
}

/// A diffuse tint behind the controls, without the sharp metal glints.
pub(crate) fn soft_band(ui: &Ui, rect: Rect, formula: bool) {
    if ui.visuals().dark_mode || !rect.is_positive() {
        return;
    }
    let strength: f32 = if formula { FORMULA_TINT } else { TAB_TINT };
    let mut mesh = egui::Mesh::default();
    for i in 0..=96u32 {
        let x = i as f32 / 96.;
        let phase = x * 15. + 1.;
        for y in [0., 1.] {
            let mix = 0.5 + 0.5 * (phase * 0.52 + 1.4 + y * 0.36).sin();
            let sheen = 0.46 + 0.12 * (phase * 1.18 + 2. + y * 0.6).cos() + 0.1 * y;
            let ch = |k: usize| {
                let base = NAVY[k] as f32 * (1. - mix) + AQUA[k] as f32 * mix;
                (base * (1. - sheen) + GOLD[k] as f32 * sheen) as u8
            };
            let color = Color32::from_rgba_unmultiplied(ch(0), ch(1), ch(2), (255. * strength).round() as u8);
            mesh.colored_vertex(rect.min + vec2(x * rect.width(), y * rect.height()), color);
        }
        if i > 0 {
            let k = 2 * i;
            mesh.add_triangle(k - 2, k, k + 1);
            mesh.add_triangle(k - 2, k + 1, k - 1);
        }
    }
    ui.painter().with_clip_rect(rect).add(egui::Shape::mesh(mesh));
}

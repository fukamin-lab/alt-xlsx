//! Original border diagrams, painted with the same strokes as worksheet cells.

use alt_xlsx_engine::model::{BorderLine, BorderStyle, Theme};
use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::grid::paint_border;
use crate::theme::{self, Tokens};

/// A labelled menu button with a two-by-two diagram to distinguish inside edges
/// from the selection outline. Labels stay available to accessibility tools.
pub(crate) fn preset_button(ui: &mut Ui, label: &str, preset: &str) -> Response {
    let response = ui.add(egui::Button::new("").frame(false).min_size(vec2(254.0, 26.0)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let t = Tokens::get(ui.ctx());
    let rect = Rect::from_center_size(pos2(response.rect.left() + 16.0, response.rect.center().y), vec2(20.0, 16.0));
    let edges = [
        [rect.left_top(), rect.right_top()],
        [rect.left_bottom(), rect.right_bottom()],
        [rect.left_top(), rect.left_bottom()],
        [rect.right_top(), rect.right_bottom()],
        [rect.left_center(), rect.right_center()],
        [rect.center_top(), rect.center_bottom()],
    ];
    use BorderStyle::{Double, None, Thick, Thin};
    let styles = match preset {
        "bottom" => [None, Thin, None, None, None, None],
        "top" => [Thin, None, None, None, None, None],
        "left" => [None, None, Thin, None, None, None],
        "right" => [None, None, None, Thin, None, None],
        "all" => [Thin; 6],
        "outside" => [Thin, Thin, Thin, Thin, None, None],
        "thickOutside" => [Thick, Thick, Thick, Thick, None, None],
        "doubleBottom" => [None, Double, None, None, None, None],
        "thickBottom" => [None, Thick, None, None, None, None],
        "topBottom" => [Thin, Thin, None, None, None, None],
        "topThickBottom" => [Thin, Thick, None, None, None, None],
        "topDoubleBottom" => [Thin, Double, None, None, None, None],
        "inside" => [None, None, None, None, Thin, Thin],
        _ => [None; 6],
    };
    for (points, style) in edges.into_iter().zip(styles) {
        if style == None {
            ui.painter().extend(egui::Shape::dotted_line(&points, t.text_disabled, 3.0, 0.45));
        } else {
            paint_border(ui.painter(), points, style, t.text);
        }
    }
    ui.painter().text(pos2(response.rect.left() + 36.0, response.rect.center().y), Align2::LEFT_CENTER, label, theme::ui_font(12.5), t.text);
    response
}

pub(crate) struct InteractiveSample {
    response: Response,
    edges: [Vec<[egui::Pos2; 2]>; 8],
}

pub(crate) fn interactive_sample(ui: &mut Ui, available: [bool; 8]) -> InteractiveSample {
    let lang = crate::i18n::current(ui.ctx());
    ui.label(lang.tr("Preview"));
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width().min(248.0), 104.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lang.tr("Border preview")));
    let rect = area.shrink2(vec2(16.0, 14.0));
    let mut edges = [
        vec![[rect.left_top(), rect.right_top()]],
        vec![[rect.left_bottom(), rect.right_bottom()]],
        vec![[rect.left_top(), rect.left_bottom()]],
        vec![[rect.right_top(), rect.right_bottom()]],
        vec![],
        vec![],
        vec![[rect.left_center(), rect.right_center()]],
        vec![[rect.center_top(), rect.center_bottom()]],
    ];
    let cols = if available[7] { 2 } else { 1 };
    let rows = if available[6] { 2 } else { 1 };
    let step = vec2(rect.width() / cols as f32, rect.height() / rows as f32);
    for row in 0..rows {
        for col in 0..cols {
            let cell = Rect::from_min_size(rect.min + vec2(col as f32 * step.x, row as f32 * step.y), step);
            edges[4].push([cell.left_top(), cell.right_bottom()]);
            edges[5].push([cell.left_bottom(), cell.right_top()]);
        }
    }
    for (segments, enabled) in edges.iter_mut().zip(available) {
        if !enabled {
            segments.clear();
        }
    }
    InteractiveSample { response, edges }
}

impl InteractiveSample {
    pub(crate) fn clicked_edge(&self) -> Option<usize> {
        if !self.response.clicked() {
            return None;
        }
        let pointer = self.response.interact_pointer_pos()?;
        self.edges
            .iter()
            .enumerate()
            .flat_map(|(index, lines)| lines.iter().map(move |line| (index, line)))
            .filter_map(|(index, &[start, end])| {
                let vector = end - start;
                let projection = ((pointer - start).dot(vector) / vector.length_sq()).clamp(0.0, 1.0);
                let distance = pointer.distance(start + projection * vector);
                (distance <= 9.0).then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    pub(crate) fn paint(&self, ui: &Ui, lines: [Option<BorderLine>; 8], workbook_theme: &Theme) {
        let area = self.response.rect;
        let t = Tokens::get(ui.ctx());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 4.0, t.grid_bg);
        painter.rect_stroke(area, 4.0, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
        for (index, (line, segments)) in lines.into_iter().zip(&self.edges).enumerate() {
            for &points in segments {
                match line {
                    Some(line) if !line.is_none() => {
                        let color = line.color.resolve(workbook_theme).map(theme::color32).unwrap_or(Color32::BLACK);
                        paint_border(&painter, points, line.style, color);
                    }
                    None => painter.extend(egui::Shape::dashed_line(&points, Stroke::new(1.5, t.text), 4.0, 4.0)),
                    _ if index != 4 && index != 5 => {
                        painter.extend(egui::Shape::dotted_line(&points, Color32::from_gray(150), 4.0, 0.6));
                    }
                    _ => {}
                }
            }
        }
    }
}

use alt_xlsx_engine::model::{Fill, PatternType, Theme};
use egui::{Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, pos2};

pub(crate) const PATTERNS: &[(PatternType, &str)] = {
    use PatternType::*;
    &[
        (None, "No Pattern"),
        (Gray75, "75% Gray"),
        (Gray50, "50% Gray"),
        (Gray25, "25% Gray"),
        (Gray125, "12.5% Gray"),
        (Gray0625, "6.25% Gray"),
        (DarkHorizontal, "Dark Horizontal"),
        (DarkVertical, "Dark Vertical"),
        (DarkDown, "Dark Downward Diagonal"),
        (DarkUp, "Dark Upward Diagonal"),
        (DarkGrid, "Dark Grid"),
        (DarkTrellis, "Dark Diagonal Grid"),
        (LightHorizontal, "Light Horizontal"),
        (LightVertical, "Light Vertical"),
        (LightDown, "Light Downward Diagonal"),
        (LightUp, "Light Upward Diagonal"),
        (LightGrid, "Light Grid"),
        (LightTrellis, "Light Diagonal Grid"),
    ]
};

fn mask(pattern: PatternType, x: usize, y: usize) -> bool {
    use PatternType::*;
    let down = (x + 8 - y) % 8;
    let up = (x + y) % 8;
    match pattern {
        None => false,
        Solid => true,
        Gray50 => (x + y).is_multiple_of(2),
        Gray75 => x.is_multiple_of(2) || y.is_multiple_of(2),
        Gray25 => x.is_multiple_of(2) && y.is_multiple_of(2),
        Gray125 => y.is_multiple_of(2) && (x + y).is_multiple_of(4),
        Gray0625 => x.is_multiple_of(4) && y.is_multiple_of(4),
        DarkHorizontal => y % 4 < 2,
        DarkVertical => x % 4 < 2,
        DarkDown => down % 4 < 2,
        DarkUp => up % 4 < 2,
        DarkGrid => x % 4 < 2 || y % 4 < 2,
        DarkTrellis => down % 4 < 2 || up % 4 < 2,
        LightHorizontal => y.is_multiple_of(4),
        LightVertical => x.is_multiple_of(4),
        LightDown => down.is_multiple_of(4),
        LightUp => up.is_multiple_of(4),
        LightGrid => x.is_multiple_of(4) || y.is_multiple_of(4),
        LightTrellis => down == 0 || up == 0,
    }
}

fn texture(painter: &Painter, pattern: PatternType) -> TextureHandle {
    let ctx = painter.ctx();
    let id = Id::unique(("cell_fill_mask", pattern));
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let pixels = (0..64).map(|i| if mask(pattern, i % 8, i / 8) { Color32::WHITE } else { Color32::TRANSPARENT }).collect();
    let texture = ctx.load_texture("Cell fill mask", ColorImage::new([8, 8], pixels), TextureOptions::NEAREST_REPEAT);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// Paint one clipped, repeating mask over the resolved background. Transparent mask
/// pixels reveal the sheet when the pattern has no explicit background.
pub(crate) fn paint(painter: &Painter, rect: Rect, fill: Fill, theme: &Theme, scale: f32, ink: Color32) {
    if fill.pattern == PatternType::None {
        return;
    }
    let resolve = |color: alt_xlsx_engine::model::Color| color.resolve(theme).map(crate::theme::color32);
    if fill.pattern == PatternType::Solid {
        if let Some(color) = resolve(fill.fg) {
            painter.rect_filled(rect, 0.0, color);
        }
        return;
    }
    let clipped = rect.intersect(painter.clip_rect());
    if !clipped.is_positive() {
        return;
    }
    if let Some(background) = resolve(fill.bg) {
        painter.rect_filled(clipped, 0.0, background);
    }
    let tile = 8.0 * scale.max(1.0 / painter.ctx().pixels_per_point());
    let uv = |point: Pos2| {
        let offset = (point - rect.min) / tile;
        pos2(offset.x, offset.y)
    };
    painter.image(
        texture(painter, fill.pattern).id(),
        clipped,
        Rect::from_min_max(uv(clipped.min), uv(clipped.max)),
        resolve(fill.fg).unwrap_or(ink),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_has_a_distinct_mask_with_foreground_and_background() {
        let masks: std::collections::HashSet<_> =
            PATTERNS[1..].iter().map(|&(pattern, _)| (0..64).fold(0u64, |bits, i| bits | (u64::from(mask(pattern, i % 8, i / 8)) << i))).collect();
        assert_eq!(masks.len(), PATTERNS.len() - 1);
        assert!(masks.iter().all(|&bits| bits != 0 && bits != u64::MAX));
        for (pattern, pixels) in
            [(PatternType::Gray75, 48), (PatternType::Gray50, 32), (PatternType::Gray25, 16), (PatternType::Gray125, 8), (PatternType::Gray0625, 4)]
        {
            assert_eq!((0..64).filter(|i| mask(pattern, i % 8, i / 8)).count(), pixels);
        }
    }
}

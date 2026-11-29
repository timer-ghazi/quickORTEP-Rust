use super::canvas::Canvas;
use super::color::Color;
use super::config::RenderConfig;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effects3DMode {
    Off,
    Highlights,
    Shadows,
    Both,
}

impl Effects3DMode {
    pub fn next(self) -> Self {
        match self {
            Effects3DMode::Off => Effects3DMode::Highlights,
            Effects3DMode::Highlights => Effects3DMode::Shadows,
            Effects3DMode::Shadows => Effects3DMode::Both,
            Effects3DMode::Both => Effects3DMode::Off,
        }
    }

    pub fn has_shadows(self) -> bool {
        matches!(self, Effects3DMode::Shadows | Effects3DMode::Both)
    }

    pub fn has_highlights(self) -> bool {
        matches!(self, Effects3DMode::Highlights | Effects3DMode::Both)
    }
}

/// Zoom at which the configured shadow offsets apply as given (px).
const SHADOW_REFERENCE_SCALE: f64 = 100.0;
/// Fills darker than this (BT.601 luma, 0-255) get a pure white highlight.
const HIGHLIGHT_WHITE_BELOW_LUMINANCE: f64 = 70.0;
/// Share of white blended into the atom colour for the highlight.
const HIGHLIGHT_WHITE_SHARE: f64 = 0.6;

/// Shadow offset in pixels at `scale`: the configured offset (pixels at
/// 100 px/Angstrom) scaled with zoom, keeping its sign; a non-zero offset is
/// at least 1 px in magnitude, a zero offset stays zero.
pub fn shadow_offset(configured: f64, scale: f64) -> f64 {
    if configured == 0.0 {
        return 0.0;
    }
    let v = configured * scale / SHADOW_REFERENCE_SCALE;
    v.signum() * v.abs().max(1.0)
}

/// Drop shadow behind an atom, as in the Python original: the configured
/// offset is in pixels at 100 px/Angstrom and scales with zoom (see `shadow_offset`).
pub fn draw_shadow(canvas: &mut dyn Canvas, cx: f64, cy: f64, radius: f64, scale: f64, config: &RenderConfig) {
    canvas.draw_filled_circle(
        cx + shadow_offset(config.shadow_offset_x, scale),
        cy + shadow_offset(config.shadow_offset_y, scale),
        radius * config.shadow_radius_factor,
        Color::new(config.shadow_darkness, config.shadow_darkness, config.shadow_darkness),
    );
}

/// Colour of the specular highlight for an atom fill, as in the Python
/// original: white on dark atoms, otherwise the fill blended 60% towards white.
pub fn highlight_color(atom_color: Color) -> Color {
    if atom_color.luminance() < HIGHLIGHT_WHITE_BELOW_LUMINANCE {
        Color::WHITE
    } else {
        atom_color.lerp(Color::WHITE, HIGHLIGHT_WHITE_SHARE)
    }
}

/// Highlight disc in the upper-left quadrant: radius `size_ratio * R` (at
/// least 2 px), centre offset by `offset_ratio * R` to the left and up.
pub fn draw_highlight(canvas: &mut dyn Canvas, cx: f64, cy: f64, radius: f64, atom_color: Color, config: &RenderConfig) {
    let highlight_size = (radius * config.highlight_size_ratio).max(2.0);
    let highlight_offset = radius * config.highlight_offset_ratio;
    canvas.draw_filled_circle(
        cx - highlight_offset,
        cy - highlight_offset,
        highlight_size,
        highlight_color(atom_color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effects_cycle() {
        assert_eq!(Effects3DMode::Off.next(), Effects3DMode::Highlights);
        assert_eq!(Effects3DMode::Highlights.next(), Effects3DMode::Shadows);
        assert_eq!(Effects3DMode::Shadows.next(), Effects3DMode::Both);
        assert_eq!(Effects3DMode::Both.next(), Effects3DMode::Off);
    }

    #[test]
    fn test_has_shadows() {
        assert!(!Effects3DMode::Off.has_shadows());
        assert!(!Effects3DMode::Highlights.has_shadows());
        assert!(Effects3DMode::Shadows.has_shadows());
        assert!(Effects3DMode::Both.has_shadows());
    }

    #[test]
    fn test_has_highlights() {
        assert!(!Effects3DMode::Off.has_highlights());
        assert!(Effects3DMode::Highlights.has_highlights());
        assert!(!Effects3DMode::Shadows.has_highlights());
        assert!(Effects3DMode::Both.has_highlights());
    }

    #[test]
    fn test_shadow_offset_keeps_sign_and_zero() {
        assert_eq!(shadow_offset(2.0, 100.0), 2.0);
        assert_eq!(shadow_offset(2.0, 300.0), 6.0);
        assert_eq!(shadow_offset(-3.0, 200.0), -6.0);
        assert_eq!(shadow_offset(0.0, 500.0), 0.0);
        // small non-zero offsets are at least 1 px, in their own direction
        assert_eq!(shadow_offset(2.0, 10.0), 1.0);
        assert_eq!(shadow_offset(-2.0, 10.0), -1.0);
    }

    struct CircleRecorder(Vec<(f64, f64)>);
    impl Canvas for CircleRecorder {
        fn draw_filled_circle(&mut self, cx: f64, cy: f64, _r: f64, _c: Color) { self.0.push((cx, cy)); }
        fn draw_circle_border(&mut self, _: f64, _: f64, _: f64, _: Color, _: f64) {}
        fn draw_line(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: Color) {}
        fn draw_dashed_line(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: Color, _: f64, _: f64) {}
        fn draw_arc(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: Color) {}
        fn draw_filled_triangle(&mut self, _: [(f64, f64); 3], _: Color) {}
        fn draw_text(&mut self, _: f64, _: f64, _: &str, _: Color, _: f64) {}
        fn draw_filled_rect(&mut self, _: f64, _: f64, _: f64, _: f64, _: Color) {}
        fn get_text_dimensions(&self, _: &str, _: f64) -> (f64, f64) { (0.0, 0.0) }
        fn clear(&mut self, _: Color) {}
        fn flush(&mut self) {}
        fn size(&self) -> (u32, u32) { (0, 0) }
    }

    #[test]
    fn test_draw_shadow_uses_signed_offsets() {
        let config = RenderConfig { shadow_offset_x: -4.0, shadow_offset_y: 0.0, ..RenderConfig::default() };
        let mut c = CircleRecorder(Vec::new());
        draw_shadow(&mut c, 50.0, 60.0, 10.0, 100.0, &config);
        assert_eq!(c.0, vec![(46.0, 60.0)]);
    }

    #[test]
    fn test_dark_atom_gets_white_highlight() {
        assert_eq!(highlight_color(Color::new(0, 0, 100)), Color::WHITE);
    }

    #[test]
    fn test_saturated_atom_gets_tinted_highlight() {
        // Oxygen red (240,0,0): luma 71.8, so 40% colour + 60% white.
        assert_eq!(highlight_color(Color::new(240, 0, 0)), Color::new(249, 153, 153));
        // Chlorine green stays visible (a 1.5x brightening would leave it unchanged).
        let cl = Color::new(0, 255, 0);
        assert_ne!(highlight_color(cl), cl);
    }
}

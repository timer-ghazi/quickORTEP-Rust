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

pub fn draw_shadow(canvas: &mut dyn Canvas, cx: f64, cy: f64, radius: f64, config: &RenderConfig) {
    canvas.draw_filled_circle(
        cx + config.shadow_offset_x,
        cy + config.shadow_offset_y,
        radius * config.shadow_radius_factor,
        Color::new(config.shadow_darkness, config.shadow_darkness, config.shadow_darkness),
    );
}

pub fn draw_highlight(canvas: &mut dyn Canvas, cx: f64, cy: f64, radius: f64, atom_color: Color, config: &RenderConfig) {
    let highlight_size = radius * config.highlight_size_ratio;
    let highlight_offset = radius * config.highlight_offset_ratio;
    let hx = cx - highlight_offset * 0.7;
    let hy = cy - highlight_offset * 0.7;

    let lum = atom_color.luminance();
    let highlight_color = if lum < 128.0 {
        Color::WHITE
    } else {
        Color::new(
            ((atom_color.r as f64 * config.highlight_brightness_factor).min(255.0)) as u8,
            ((atom_color.g as f64 * config.highlight_brightness_factor).min(255.0)) as u8,
            ((atom_color.b as f64 * config.highlight_brightness_factor).min(255.0)) as u8,
        )
    };

    canvas.draw_filled_circle(hx, hy, highlight_size, highlight_color);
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
    fn test_dark_atom_highlight() {
        let color = Color::new(0, 0, 100);
        assert!(color.luminance() < 128.0);
    }

    #[test]
    fn test_light_atom_highlight() {
        assert!(Color::WHITE.luminance() >= 128.0);
    }
}

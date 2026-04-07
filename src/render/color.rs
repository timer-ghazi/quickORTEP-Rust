use serde::Deserialize;

/// RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_pixel(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim_start_matches('#');
        if hex.len() != 6 { return None; }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub const fn from_rgb(rgb: [u8; 3]) -> Self {
        Self { r: rgb[0], g: rgb[1], b: rgb[2] }
    }

    pub fn lerp(self, other: Color, t: f64) -> Color {
        let t = t.clamp(0.0, 1.0);
        Color {
            r: (self.r as f64 + (other.r as f64 - self.r as f64) * t) as u8,
            g: (self.g as f64 + (other.g as f64 - self.g as f64) * t) as u8,
            b: (self.b as f64 + (other.b as f64 - self.b as f64) * t) as u8,
        }
    }

    pub fn luminance(self) -> f64 {
        0.299 * self.r as f64 + 0.587 * self.g as f64 + 0.114 * self.b as f64
    }

    /// Dim the color by a factor (0.0 = black, 1.0 = unchanged).
    pub fn dim(self, factor: f64) -> Color {
        let factor = factor.clamp(0.0, 1.0);
        Color {
            r: (self.r as f64 * factor) as u8,
            g: (self.g as f64 * factor) as u8,
            b: (self.b as f64 * factor) as u8,
        }
    }

    pub const BLACK: Color = Color::new(0, 0, 0);
    pub const WHITE: Color = Color::new(255, 255, 255);
    pub const RED: Color = Color::new(255, 0, 0);
    pub const GREEN: Color = Color::new(0, 255, 0);
    pub const BLUE: Color = Color::new(0, 0, 255);
    pub const GRAY: Color = Color::new(128, 128, 128);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let c = Color::new(255, 128, 0);
        assert_eq!(c.r, 255);
        assert_eq!(c.g, 128);
        assert_eq!(c.b, 0);
    }

    #[test]
    fn test_to_pixel() {
        assert_eq!(Color::WHITE.to_pixel(), 0x00FFFFFF);
        assert_eq!(Color::BLACK.to_pixel(), 0x00000000);
        assert_eq!(Color::RED.to_pixel(), 0x00FF0000);
        assert_eq!(Color::new(0x12, 0x34, 0x56).to_pixel(), 0x00123456);
    }

    #[test]
    fn test_from_hex() {
        assert_eq!(Color::from_hex("#FF0000"), Some(Color::RED));
        assert_eq!(Color::from_hex("00FF00"), Some(Color::GREEN));
        assert_eq!(Color::from_hex("#ffffff"), Some(Color::WHITE));
        assert_eq!(Color::from_hex("bad"), None);
    }

    #[test]
    fn test_from_rgb() {
        assert_eq!(Color::from_rgb([255, 0, 0]), Color::RED);
    }

    #[test]
    fn test_lerp() {
        let c = Color::BLACK.lerp(Color::WHITE, 0.5);
        assert!((c.r as i32 - 127).abs() <= 1);
        assert!((c.g as i32 - 127).abs() <= 1);
        assert_eq!(Color::RED.lerp(Color::BLUE, 0.0), Color::RED);
        assert_eq!(Color::RED.lerp(Color::BLUE, 1.0), Color::BLUE);
    }

    #[test]
    fn test_luminance() {
        assert!((Color::WHITE.luminance() - 255.0).abs() < 0.1);
        assert!((Color::BLACK.luminance() - 0.0).abs() < 0.1);
        assert!((Color::RED.luminance() - 76.245).abs() < 0.1);
    }

    #[test]
    fn test_dim() {
        let c = Color::new(200, 100, 50);
        let d = c.dim(0.5);
        assert_eq!(d.r, 100);
        assert_eq!(d.g, 50);
        assert_eq!(d.b, 25);
    }

    #[test]
    fn test_dim_clamps() {
        assert_eq!(Color::WHITE.dim(0.0), Color::BLACK);
        assert_eq!(Color::RED.dim(1.0), Color::RED);
    }
}

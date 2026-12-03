use super::canvas::Canvas;
use super::color::Color;
use std::io::Write;

pub struct SvgCanvas {
    elements: Vec<String>,
    width: u32,
    height: u32,
    background: Option<Color>,
}

impl SvgCanvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { elements: Vec::new(), width, height, background: None }
    }

    pub fn to_svg_string(&self) -> String {
        let mut svg = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
            self.width, self.height, self.width, self.height
        );
        if let Some(bg) = self.background {
            svg.push_str(&format!("<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", self.width, self.height, hex(bg)));
        }
        for elem in &self.elements {
            svg.push_str(elem);
            svg.push('\n');
        }
        svg.push_str("</svg>\n");
        svg
    }

    pub fn write_to_file(&self, path: &str) -> std::io::Result<()> {
        let mut file = std::fs::File::create(path)?;
        file.write_all(self.to_svg_string().as_bytes())
    }
}

fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// ` name="0.45"` for a translucent element; nothing when it is opaque.
fn opacity_attr(name: &str, opacity: f64) -> String {
    let o = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
    if o >= 0.995 {
        String::new()
    } else {
        format!(" {}=\"{:.2}\"", name, o)
    }
}

impl Canvas for SvgCanvas {
    fn draw_filled_circle(&mut self, cx: f64, cy: f64, radius: f64, color: Color) {
        self.elements.push(format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"/>",
            cx, cy, radius, hex(color)
        ));
    }

    fn draw_circle_border(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64) {
        self.elements.push(format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"/>",
            cx, cy, radius, hex(color), thickness
        ));
    }

    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color) {
        self.elements.push(format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>",
            x1, y1, x2, y2, hex(color), thickness
        ));
    }

    fn draw_dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64,
                         thickness: f64, color: Color, dash_on: f64, dash_off: f64) {
        self.elements.push(format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-dasharray=\"{:.0},{:.0}\" stroke-linecap=\"round\"/>",
            x1, y1, x2, y2, hex(color), thickness, dash_on, dash_off
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_arc(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, angle_start: f64, angle_end: f64, thickness: f64, color: Color) {
        let start_rad = angle_start.to_radians();
        let end_rad = angle_end.to_radians();
        let x1 = cx + rx * start_rad.cos();
        let y1 = cy - ry * start_rad.sin();
        let x2 = cx + rx * end_rad.cos();
        let y2 = cy - ry * end_rad.sin();
        let sweep = if angle_end - angle_start > 0.0 { 0 } else { 1 };
        let large_arc = if (angle_end - angle_start).abs() > 180.0 { 1 } else { 0 };
        self.elements.push(format!(
            "<path d=\"M {:.2} {:.2} A {:.2} {:.2} 0 {} {} {:.2} {:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"/>",
            x1, y1, rx, ry, large_arc, sweep, x2, y2, hex(color), thickness
        ));
    }

    fn draw_filled_triangle(&mut self, points: [(f64, f64); 3], color: Color) {
        self.elements.push(format!(
            "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\"/>",
            points[0].0, points[0].1, points[1].0, points[1].1, points[2].0, points[2].1, hex(color)
        ));
    }

    fn draw_text(&mut self, x: f64, y: f64, text: &str, color: Color, font_size: f64) {
        let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        self.elements.push(format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\" font-family=\"monospace\" font-size=\"{:.0}\">{}</text>",
            x, y, hex(color), font_size, escaped
        ));
    }

    fn draw_filled_rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: Color) {
        self.elements.push(format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
            x, y, width, height, hex(color)
        ));
    }

    fn get_text_dimensions(&self, text: &str, font_size: f64) -> (f64, f64) {
        (text.len() as f64 * font_size * 0.6, font_size)
    }

    fn draw_line_alpha(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color, opacity: f64) {
        self.elements.push(format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\"{}/>",
            x1, y1, x2, y2, hex(color), thickness, opacity_attr("stroke-opacity", opacity)
        ));
    }

    fn draw_filled_circle_alpha(&mut self, cx: f64, cy: f64, radius: f64, color: Color, opacity: f64) {
        self.elements.push(format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"{}/>",
            cx, cy, radius, hex(color), opacity_attr("fill-opacity", opacity)
        ));
    }

    fn draw_circle_border_alpha(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64, opacity: f64) {
        self.elements.push(format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"{}/>",
            cx, cy, radius, hex(color), thickness, opacity_attr("stroke-opacity", opacity)
        ));
    }

    fn clear(&mut self, color: Color) {
        self.elements.clear();
        self.background = Some(color);
    }

    fn flush(&mut self) {}

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_svg_canvas() {
        let c = SvgCanvas::new(700, 700);
        assert_eq!(c.size(), (700, 700));
    }

    #[test]
    fn test_clear_sets_background() {
        let mut c = SvgCanvas::new(100, 100);
        c.clear(Color::WHITE);
        let svg = c.to_svg_string();
        assert!(svg.contains("fill=\"#ffffff\""));
    }

    #[test]
    fn test_draw_filled_circle() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_filled_circle(50.0, 50.0, 10.0, Color::RED);
        let svg = c.to_svg_string();
        assert!(svg.contains("<circle"));
        assert!(svg.contains("fill=\"#ff0000\""));
    }

    #[test]
    fn test_coordinates_have_two_decimals() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_filled_circle(12.3456, 7.891, 3.13789, Color::RED);
        c.draw_line(0.004, 1.0, 2.5, 3.333, 1.2345, Color::BLACK);
        let svg = c.to_svg_string();
        assert!(svg.contains("cx=\"12.35\" cy=\"7.89\" r=\"3.14\""), "{}", svg);
        assert!(svg.contains("x1=\"0.00\" y1=\"1.00\" x2=\"2.50\" y2=\"3.33\""), "{}", svg);
        assert!(svg.contains("stroke-width=\"1.23\""), "{}", svg);
    }

    #[test]
    fn test_translucent_primitives_carry_their_opacity() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_line_alpha(0.0, 0.0, 10.0, 10.0, 0.8, Color::BLACK, 0.456);
        c.draw_filled_circle_alpha(5.0, 5.0, 2.0, Color::RED, 0.3);
        c.draw_circle_border_alpha(5.0, 5.0, 4.0, Color::BLUE, 1.5, 0.25);
        c.draw_filled_circle_alpha(5.0, 5.0, 2.0, Color::GREEN, 1.0);
        let svg = c.to_svg_string();
        assert!(svg.contains("stroke-width=\"0.80\" stroke-opacity=\"0.46\"/>"), "{}", svg);
        assert!(!svg.contains("stroke-opacity=\"0.46\" stroke-linecap"), "translucent lines have flat ends");
        assert!(svg.contains("fill=\"#ff0000\" fill-opacity=\"0.30\"/>"), "{}", svg);
        assert!(svg.contains("stroke=\"#0000ff\" stroke-width=\"1.50\" stroke-opacity=\"0.25\"/>"), "{}", svg);
        // opaque: no opacity attribute at all
        assert!(svg.contains("fill=\"#00ff00\"/>"), "{}", svg);
    }

    #[test]
    fn test_draw_line() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_line(0.0, 0.0, 100.0, 100.0, 2.0, Color::BLACK);
        let svg = c.to_svg_string();
        assert!(svg.contains("<line"));
        assert!(svg.contains("stroke=\"#000000\""));
    }

    #[test]
    fn test_draw_text() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_text(10.0, 20.0, "Hello", Color::BLACK, 14.0);
        let svg = c.to_svg_string();
        assert!(svg.contains("<text"));
        assert!(svg.contains("Hello"));
    }

    #[test]
    fn test_draw_text_escapes_html() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_text(10.0, 20.0, "a < b & c > d", Color::BLACK, 14.0);
        let svg = c.to_svg_string();
        assert!(svg.contains("a &lt; b &amp; c &gt; d"));
    }

    #[test]
    fn test_draw_filled_triangle() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_filled_triangle([(10.0, 10.0), (20.0, 10.0), (15.0, 20.0)], Color::GREEN);
        let svg = c.to_svg_string();
        assert!(svg.contains("<polygon"));
        assert!(svg.contains("fill=\"#00ff00\""));
    }

    #[test]
    fn test_complete_svg_structure() {
        let mut c = SvgCanvas::new(700, 700);
        c.clear(Color::WHITE);
        c.draw_filled_circle(350.0, 350.0, 20.0, Color::RED);
        let svg = c.to_svg_string();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
        assert!(svg.contains("width=\"700\""));
    }

    #[test]
    fn test_get_text_dimensions() {
        let c = SvgCanvas::new(100, 100);
        let (w, h) = c.get_text_dimensions("Hello", 14.0);
        assert!((w - 42.0).abs() < 0.1);
        assert_eq!(h, 14.0);
    }

    #[test]
    fn test_circle_border() {
        let mut c = SvgCanvas::new(100, 100);
        c.draw_circle_border(50.0, 50.0, 20.0, Color::BLACK, 2.0);
        let svg = c.to_svg_string();
        assert!(svg.contains("fill=\"none\""));
        assert!(svg.contains("stroke=\"#000000\""));
    }

    #[test]
    fn test_write_to_file() {
        let mut c = SvgCanvas::new(100, 100);
        c.clear(Color::WHITE);
        c.draw_filled_circle(50.0, 50.0, 10.0, Color::RED);
        let path = format!("{}/test_data/test_export.svg", env!("CARGO_MANIFEST_DIR"));
        c.write_to_file(&path).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("<svg"));
        std::fs::remove_file(&path).unwrap();
    }
}

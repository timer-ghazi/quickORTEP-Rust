//! Dimming: parts of a molecule drawn faded towards the background, so that
//! the eye goes to the rest.
//!
//! An atom is dimmed by its `OrtepAtom::dimmed` flag. The renderer passes the
//! flag on to everything drawn for that atom (`ZObject::dimmed`): the atom
//! itself, its half of each bond and its normal-mode arrow. A bond between a
//! dimmed and an undimmed atom is cut into segments exactly as it would be
//! undimmed; the segment across the point half way between the two atom
//! spheres becomes two pieces with that segment's depth and width, so dimming
//! changes no geometry. Where the halves meet, the nearer half is drawn over
//! the other (in the screen plane, the bright half), ending in a round cap as
//! every segment does. A dashed bond keeps its dashes: each dash follows the
//! half its middle lies in, and a dash centred on that point stays bright
//! (`molecule_renderer::render`).
//!
//! When a dimmed object is painted, every colour of it (fill, outline,
//! meridians, shadow, highlight, label box and text) is blended
//! `RenderConfig::dim_strength` of the way towards the background colour, by
//! painting it through `Faded`. A dimmed atom so looks like the whole atom
//! seen through a veil of background colour: it stays opaque and still hides
//! what is behind it, and since it needs no alpha channel the X11 window shows
//! it exactly like the SVG. Selection rings are not faded. With fog, a dimmed
//! atom is fogged as well: fog first, then the fading, both towards the
//! background colour.

use super::canvas::Canvas;
use super::color::Color;

/// Built-in `RenderConfig::dim_strength` (`[dim] strength` in the config file).
pub const DEFAULT_STRENGTH: f64 = 0.65;

/// A canvas that draws on `inner` with every colour blended `amount` of the
/// way towards `toward` (`Color::lerp`); geometry and opacity are passed on
/// unchanged, and so is `clear`.
pub struct Faded<'a> {
    inner: &'a mut dyn Canvas,
    toward: Color,
    amount: f64,
}

impl<'a> Faded<'a> {
    pub fn new(inner: &'a mut dyn Canvas, toward: Color, amount: f64) -> Self {
        Self { inner, toward, amount }
    }

    fn fade(&self, c: Color) -> Color {
        c.lerp(self.toward, self.amount)
    }
}

impl Canvas for Faded<'_> {
    fn draw_filled_circle(&mut self, cx: f64, cy: f64, radius: f64, color: Color) {
        let c = self.fade(color);
        self.inner.draw_filled_circle(cx, cy, radius, c);
    }

    fn draw_circle_border(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64) {
        let c = self.fade(color);
        self.inner.draw_circle_border(cx, cy, radius, c, thickness);
    }

    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color) {
        let c = self.fade(color);
        self.inner.draw_line(x1, y1, x2, y2, thickness, c);
    }

    fn draw_dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64,
                        thickness: f64, color: Color, dash_on: f64, dash_off: f64) {
        let c = self.fade(color);
        self.inner.draw_dashed_line(x1, y1, x2, y2, thickness, c, dash_on, dash_off);
    }

    fn draw_arc(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, angle_start: f64, angle_end: f64, thickness: f64, color: Color) {
        let c = self.fade(color);
        self.inner.draw_arc(cx, cy, rx, ry, angle_start, angle_end, thickness, c);
    }

    fn draw_filled_triangle(&mut self, points: [(f64, f64); 3], color: Color) {
        let c = self.fade(color);
        self.inner.draw_filled_triangle(points, c);
    }

    fn draw_text(&mut self, x: f64, y: f64, text: &str, color: Color, font_size: f64) {
        let c = self.fade(color);
        self.inner.draw_text(x, y, text, c, font_size);
    }

    fn draw_filled_rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: Color) {
        let c = self.fade(color);
        self.inner.draw_filled_rect(x, y, width, height, c);
    }

    fn get_text_dimensions(&self, text: &str, font_size: f64) -> (f64, f64) {
        self.inner.get_text_dimensions(text, font_size)
    }

    fn clear(&mut self, color: Color) {
        self.inner.clear(color);
    }

    fn flush(&mut self) {
        self.inner.flush();
    }

    fn size(&self) -> (u32, u32) {
        self.inner.size()
    }

    fn draw_line_alpha(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color, opacity: f64) {
        let c = self.fade(color);
        self.inner.draw_line_alpha(x1, y1, x2, y2, thickness, c, opacity);
    }

    fn draw_filled_circle_alpha(&mut self, cx: f64, cy: f64, radius: f64, color: Color, opacity: f64) {
        let c = self.fade(color);
        self.inner.draw_filled_circle_alpha(cx, cy, radius, c, opacity);
    }

    fn draw_circle_border_alpha(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64, opacity: f64) {
        let c = self.fade(color);
        self.inner.draw_circle_border_alpha(cx, cy, radius, c, thickness, opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::svg::SvgCanvas;

    #[test]
    fn faded_canvas_blends_every_colour_towards_the_target() {
        let mut svg = SvgCanvas::new(100, 100);
        {
            let mut f = Faded::new(&mut svg, Color::WHITE, 0.5);
            f.draw_filled_circle(10.0, 10.0, 5.0, Color::BLACK);
            f.draw_line(0.0, 0.0, 10.0, 10.0, 2.0, Color::new(200, 0, 0));
            f.draw_text(1.0, 1.0, "C1", Color::BLACK, 12.0);
            f.draw_filled_rect(0.0, 0.0, 4.0, 4.0, Color::new(240, 240, 240));
        }
        let s = svg.to_svg_string();
        // half way to white; Color::lerp truncates (127.5 -> 127)
        assert!(s.contains("r=\"5.00\" fill=\"#7f7f7f\"/>"), "{}", s);
        assert!(s.contains("stroke=\"#e37f7f\""), "{}", s);
        assert!(s.contains("fill=\"#7f7f7f\" font-family"), "{}", s);
        assert!(s.contains("height=\"4.00\" fill=\"#f7f7f7\"/>"), "{}", s);
    }

    #[test]
    fn faded_canvas_keeps_geometry_and_opacity() {
        let mut plain = SvgCanvas::new(100, 100);
        plain.draw_line_alpha(1.0, 2.0, 30.0, 40.0, 1.5, Color::WHITE, 0.4);
        plain.draw_arc(50.0, 50.0, 10.0, 4.0, 180.0, 360.0, 2.0, Color::WHITE);
        let mut faded_svg = SvgCanvas::new(100, 100);
        {
            let mut f = Faded::new(&mut faded_svg, Color::BLACK, 0.25);
            f.draw_line_alpha(1.0, 2.0, 30.0, 40.0, 1.5, Color::WHITE, 0.4);
            f.draw_arc(50.0, 50.0, 10.0, 4.0, 180.0, 360.0, 2.0, Color::WHITE);
        }
        // 255 * 0.75 = 191.25 -> 191 = bf: same elements, only the colour differs
        let expected = plain.to_svg_string().replace("#ffffff", "#bfbfbf");
        assert_eq!(faded_svg.to_svg_string(), expected);
        assert!(expected.contains("stroke-opacity=\"0.40\""), "the opacity is kept");
    }

    #[test]
    fn faded_canvas_with_zero_amount_draws_unchanged() {
        let mut plain = SvgCanvas::new(100, 100);
        plain.draw_filled_triangle([(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)], Color::new(255, 50, 50));
        plain.draw_dashed_line(0.0, 0.0, 9.0, 9.0, 1.0, Color::new(10, 20, 30), 3.0, 2.0);
        let mut faded_svg = SvgCanvas::new(100, 100);
        {
            let mut f = Faded::new(&mut faded_svg, Color::WHITE, 0.0);
            f.draw_filled_triangle([(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)], Color::new(255, 50, 50));
            f.draw_dashed_line(0.0, 0.0, 9.0, 9.0, 1.0, Color::new(10, 20, 30), 3.0, 2.0);
        }
        assert_eq!(faded_svg.to_svg_string(), plain.to_svg_string());
    }
}

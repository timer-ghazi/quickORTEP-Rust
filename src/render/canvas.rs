use super::color::Color;

/// Abstract drawing surface. All coordinates are in pixel space.
pub trait Canvas {
    fn draw_filled_circle(&mut self, cx: f64, cy: f64, radius: f64, color: Color);
    fn draw_circle_border(&mut self, cx: f64, cy: f64, radius: f64, color: Color, thickness: f64);
    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color);
    #[allow(clippy::too_many_arguments)]
    fn draw_dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64,
                         thickness: f64, color: Color, dash_on: f64, dash_off: f64);
    #[allow(clippy::too_many_arguments)]
    fn draw_arc(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, angle_start: f64, angle_end: f64, thickness: f64, color: Color);
    fn draw_filled_triangle(&mut self, points: [(f64, f64); 3], color: Color);
    fn draw_text(&mut self, x: f64, y: f64, text: &str, color: Color, font_size: f64);
    fn draw_filled_rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: Color);
    fn get_text_dimensions(&self, text: &str, font_size: f64) -> (f64, f64);
    fn clear(&mut self, color: Color);
    fn flush(&mut self);
    fn size(&self) -> (u32, u32);
}

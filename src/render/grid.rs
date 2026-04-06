use super::canvas::Canvas;
use super::config::RenderConfig;
use super::projection::ViewState;

pub fn draw_grid(canvas: &mut dyn Canvas, view: &ViewState, config: &RenderConfig) {
    let (w, h) = canvas.size();
    let w = w as f64;
    let h = h as f64;

    let major_spacing = config.grid_major_spacing;
    let minor_divisions = config.grid_minor_divisions;
    let minor_spacing = major_spacing / minor_divisions as f64;

    let px_per_ang = view.scale;
    let major_px = major_spacing * px_per_ang;
    let minor_px = minor_spacing * px_per_ang;

    if major_px < 5.0 { return; }

    let origin_x = view.offset_x;
    let origin_y = view.offset_y;

    let minor_color = config.grid_minor_color;
    let minor_thickness = config.grid_minor_thickness;
    if minor_px > 3.0 {
        let start_x = origin_x % minor_px;
        let mut x = start_x;
        while x < w { canvas.draw_line(x, 0.0, x, h, minor_thickness, minor_color); x += minor_px; }
        let start_y = origin_y % minor_px;
        let mut y = start_y;
        while y < h { canvas.draw_line(0.0, y, w, y, minor_thickness, minor_color); y += minor_px; }
    }

    let major_color = config.grid_major_color;
    let major_thickness = config.grid_major_thickness;
    let start_x = origin_x % major_px;
    let mut x = start_x;
    while x < w { canvas.draw_line(x, 0.0, x, h, major_thickness, major_color); x += major_px; }
    let start_y = origin_y % major_px;
    let mut y = start_y;
    while y < h { canvas.draw_line(0.0, y, w, y, major_thickness, major_color); y += major_px; }
}

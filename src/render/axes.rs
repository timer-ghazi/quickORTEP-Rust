use super::canvas::Canvas;
use super::config::RenderConfig;
use super::projection::ViewState;
use nalgebra::Vector3;

pub fn draw_axes(canvas: &mut dyn Canvas, view: &ViewState, config: &RenderConfig) {
    let rot = view.rotation_matrix();
    let length = config.axes_length;
    let thickness = 2.0;

    let origin = Vector3::new(0.0, 0.0, 0.0);
    let axes = [
        (Vector3::new(length, 0.0, 0.0), config.axes_x_color, "X"),
        (Vector3::new(0.0, length, 0.0), config.axes_y_color, "Y"),
        (Vector3::new(0.0, 0.0, length), config.axes_z_color, "Z"),
    ];

    let o = rot * origin;
    let ox = o.x * view.scale + view.offset_x;
    let oy = o.y * view.scale + view.offset_y;

    for (dir, color, label) in &axes {
        let p = rot * dir;
        let px = p.x * view.scale + view.offset_x;
        let py = p.y * view.scale + view.offset_y;

        canvas.draw_line(ox, oy, px, py, thickness, *color);
        canvas.draw_text(px + 5.0, py - 5.0, label, *color, 12.0);
    }
}

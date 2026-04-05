use super::canvas::Canvas;
use super::color::Color;
use super::projection::ViewState;
use nalgebra::Vector3;

pub fn draw_axes(canvas: &mut dyn Canvas, view: &ViewState) {
    let rot = view.rotation_matrix();
    let length = 2.0;
    let thickness = 2.0;

    let origin = Vector3::new(0.0, 0.0, 0.0);
    let axes = [
        (Vector3::new(length, 0.0, 0.0), Color::RED, "X"),
        (Vector3::new(0.0, length, 0.0), Color::GREEN, "Y"),
        (Vector3::new(0.0, 0.0, length), Color::BLUE, "Z"),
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

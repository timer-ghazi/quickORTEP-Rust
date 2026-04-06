use super::canvas::Canvas;
use super::config::RenderConfig;
use super::projection::ViewState;
use nalgebra::Vector3;

pub fn draw_axes(canvas: &mut dyn Canvas, view: &ViewState, config: &RenderConfig) {
    let rot = view.rotation_matrix();
    let length = config.axes_length;
    let shaft_thickness = (config.vector_thickness * config.axes_thickness_multiplier * view.scale).max(1.0);

    let origin = rot * Vector3::new(0.0, 0.0, 0.0);
    let ox = origin.x * view.scale + view.offset_x;
    let oy = origin.y * view.scale + view.offset_y;

    let axes = [
        (Vector3::new(length, 0.0, 0.0), config.axes_x_color, "X"),
        (Vector3::new(0.0, length, 0.0), config.axes_y_color, "Y"),
        (Vector3::new(0.0, 0.0, length), config.axes_z_color, "Z"),
    ];

    for (dir, color, label) in &axes {
        let end_3d = rot * dir;
        let ex = end_3d.x * view.scale + view.offset_x;
        let ey = end_3d.y * view.scale + view.offset_y;

        // Draw shaft line
        canvas.draw_line(ox, oy, ex, ey, shaft_thickness, *color);

        // Arrowhead: compute 3D perpendicular
        let d = if end_3d.norm() > 1e-6 { end_3d.normalize() } else { Vector3::new(1.0, 0.0, 0.0) };
        let perp_3d = if d.z.abs() < 0.9 {
            let p = Vector3::new(d.y, -d.x, 0.0);
            if p.norm() > 1e-6 { p.normalize() } else { Vector3::new(1.0, 0.0, 0.0) }
        } else {
            let p = Vector3::new(1.0, 0.0, if d.z.abs() > 1e-6 { -d.x / d.z } else { 0.0 });
            if p.norm() > 1e-6 { p.normalize() } else { Vector3::new(0.0, 1.0, 0.0) }
        };

        // Arrowhead base in 3D (offset back along axis by arrowhead length)
        let base_3d = end_3d - d * config.vector_arrowhead_length;
        let half_w = config.vector_arrowhead_length * config.vector_arrowhead_width_ratio * 0.5;
        let c1_3d = base_3d + perp_3d * half_w;
        let c2_3d = base_3d - perp_3d * half_w;

        let c1 = (c1_3d.x * view.scale + view.offset_x, c1_3d.y * view.scale + view.offset_y);
        let c2 = (c2_3d.x * view.scale + view.offset_x, c2_3d.y * view.scale + view.offset_y);

        canvas.draw_filled_triangle([(ex, ey), c1, c2], *color);

        // Label offset 0.2 A beyond tip
        let label_3d = end_3d + d * 0.2;
        let lx = label_3d.x * view.scale + view.offset_x + 3.0;
        let ly = label_3d.y * view.scale + view.offset_y - 3.0;
        canvas.draw_text(lx, ly, label, *color, 12.0);
    }
}

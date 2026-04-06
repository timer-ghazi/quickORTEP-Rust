use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::config::RenderConfig;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphMode {
    Off,
    Energy,
    BondLength,
    Angle,
    Dihedral,
}

impl GraphMode {
    pub fn next(self) -> Self {
        match self {
            GraphMode::Off => GraphMode::Energy,
            GraphMode::Energy => GraphMode::BondLength,
            GraphMode::BondLength => GraphMode::Angle,
            GraphMode::Angle => GraphMode::Dihedral,
            GraphMode::Dihedral => GraphMode::Off,
        }
    }
}

pub struct GraphState {
    pub mode: GraphMode,
}

impl Default for GraphState {
    fn default() -> Self { Self { mode: GraphMode::Off } }
}

pub fn draw_energy_graph(
    canvas: &mut dyn Canvas,
    energies: &[Option<f64>],
    current_frame: usize,
    config: &RenderConfig,
) {
    if energies.is_empty() { return; }

    let axis_color = config.graph_axis_color;
    let data_color = config.graph_data_color;
    let indicator_color = config.graph_indicator_color;

    let (cw, ch) = canvas.size();
    let margin = config.graph_margin;
    let gw = config.graph_width;
    let gh = config.graph_height;
    let gx = cw as f64 - gw - margin;
    let gy = ch as f64 - gh - margin - 60.0;

    canvas.draw_filled_rect(gx - 5.0, gy - 5.0, gw + 10.0, gh + 10.0, Color::new(0, 0, 0));

    let valid: Vec<(usize, f64)> = energies.iter().enumerate()
        .filter_map(|(i, e)| e.map(|v| (i, v))).collect();

    if valid.is_empty() {
        canvas.draw_text(gx + 10.0, gy + gh / 2.0, "No energy data", axis_color, 12.0);
        return;
    }

    let min_e = valid.iter().map(|(_, e)| *e).fold(f64::INFINITY, f64::min);
    let max_e = valid.iter().map(|(_, e)| *e).fold(f64::NEG_INFINITY, f64::max);
    let e_range = (max_e - min_e).max(1e-10);
    let n_frames = energies.len();

    let frame_to_x = |f: usize| -> f64 {
        if n_frames <= 1 { gx + gw / 2.0 }
        else { gx + (f as f64 / (n_frames - 1) as f64) * gw }
    };

    let energy_to_y = |e: f64| -> f64 {
        gy + gh - ((e - min_e) / e_range) * gh
    };

    canvas.draw_line(gx, gy, gx, gy + gh, 1.0, axis_color);
    canvas.draw_line(gx, gy + gh, gx + gw, gy + gh, 1.0, axis_color);

    for i in 1..valid.len() {
        let (f1, e1) = valid[i - 1];
        let (f2, e2) = valid[i];
        canvas.draw_line(frame_to_x(f1), energy_to_y(e1), frame_to_x(f2), energy_to_y(e2), 1.0, data_color);
    }

    if let Some(current_energy) = energies.get(current_frame).copied().flatten() {
        let ix = frame_to_x(current_frame);
        let iy = energy_to_y(current_energy);
        canvas.draw_filled_circle(ix, iy, 4.0, indicator_color);
    }

    let e_range_kcal = e_range * 627.509;
    canvas.draw_text(gx, gy - 3.0, &format!("{:.1} kcal", e_range_kcal), axis_color, 10.0);
}

/// Generic graph drawing: plots `data` values vs frame index.
pub fn draw_graph(
    canvas: &mut dyn Canvas,
    data: &[Option<f64>],
    current_frame: usize,
    y_label: &str,
    config: &RenderConfig,
) {
    if data.is_empty() { return; }

    let axis_color = config.graph_axis_color;
    let data_color = config.graph_data_color;
    let indicator_color = config.graph_indicator_color;

    let (cw, ch) = canvas.size();
    let margin = config.graph_margin;
    let gw = config.graph_width;
    let gh = config.graph_height;
    let gx = cw as f64 - gw - margin;
    let gy = ch as f64 - gh - margin - 60.0;

    canvas.draw_filled_rect(gx - 5.0, gy - 5.0, gw + 10.0, gh + 10.0, Color::new(0, 0, 0));

    let valid: Vec<(usize, f64)> = data.iter().enumerate()
        .filter_map(|(i, v)| v.map(|val| (i, val))).collect();

    if valid.is_empty() {
        canvas.draw_text(gx + 10.0, gy + gh / 2.0, "No data", axis_color, 12.0);
        return;
    }

    let min_v = valid.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
    let max_v = valid.iter().map(|(_, v)| *v).fold(f64::NEG_INFINITY, f64::max);
    let v_range = (max_v - min_v).max(1e-10);
    let n_frames = data.len();

    let frame_to_x = |f: usize| -> f64 {
        if n_frames <= 1 { gx + gw / 2.0 }
        else { gx + (f as f64 / (n_frames - 1) as f64) * gw }
    };
    let val_to_y = |v: f64| -> f64 {
        gy + gh - ((v - min_v) / v_range) * gh
    };

    canvas.draw_line(gx, gy, gx, gy + gh, 1.0, axis_color);
    canvas.draw_line(gx, gy + gh, gx + gw, gy + gh, 1.0, axis_color);

    for i in 1..valid.len() {
        let (f1, v1) = valid[i - 1];
        let (f2, v2) = valid[i];
        canvas.draw_line(frame_to_x(f1), val_to_y(v1), frame_to_x(f2), val_to_y(v2), 1.0, data_color);
    }

    if let Some(current_val) = data.get(current_frame).copied().flatten() {
        let ix = frame_to_x(current_frame);
        let iy = val_to_y(current_val);
        canvas.draw_filled_circle(ix, iy, 4.0, indicator_color);
    }

    canvas.draw_text(gx, gy - 3.0, y_label, axis_color, 10.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graph_mode_cycle() {
        assert_eq!(GraphMode::Off.next(), GraphMode::Energy);
        assert_eq!(GraphMode::Energy.next(), GraphMode::BondLength);
        assert_eq!(GraphMode::BondLength.next(), GraphMode::Angle);
        assert_eq!(GraphMode::Angle.next(), GraphMode::Dihedral);
        assert_eq!(GraphMode::Dihedral.next(), GraphMode::Off);
    }

    #[test]
    fn test_graph_state_default() {
        assert_eq!(GraphState::default().mode, GraphMode::Off);
    }
}

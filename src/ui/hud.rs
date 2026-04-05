use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::effects::Effects3DMode;
use crate::render::fog::FogState;
use crate::ui::graph::GraphMode;
use crate::ui::selection::SelectionState;
use crate::chem::normal_modes::FrequencyData;

/// HUD display info passed from AppState.
pub struct HudInfo<'a> {
    pub frame: usize,
    pub total_frames: usize,
    pub atom_count: usize,
    pub bond_count: usize,
    pub scale: f64,
    pub energy: Option<f64>,
    pub show_hydrogens: bool,
    pub show_axes: bool,
    pub show_grid: bool,
    pub effects_3d: Effects3DMode,
    pub fog: &'a FogState,
    pub graph_mode: GraphMode,
    pub selection: &'a SelectionState,
    pub mode_visible: bool,
    pub mode_index: usize,
    pub mode_scale: f64,
    pub freq_data: Option<&'a FrequencyData>,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_hud(canvas: &mut dyn Canvas, info: &HudInfo, hud_color: Color) {
    let (_w, h) = canvas.size();
    let x = 10.0;
    let line_height = 15.0;

    // Start from a position that leaves room for all lines
    let mut y = h as f64 - 220.0;

    // Help hint
    canvas.draw_text(x, y, "Press '?' for help.", hud_color, 14.0);
    y += line_height;

    // Graph mode
    let graph_str = match info.graph_mode {
        GraphMode::Off => "Graph: Off".to_string(),
        GraphMode::Energy => "Graph: Rel. Energy (kcal/mol)".to_string(),
        GraphMode::BondLength => "Graph: Bond Length".to_string(),
        GraphMode::Angle => "Graph: Angle".to_string(),
        GraphMode::Dihedral => "Graph: Dihedral".to_string(),
    };
    canvas.draw_text(x, y, &graph_str, hud_color, 14.0);
    y += line_height;

    // Display flags
    let h_str = if info.show_hydrogens { "H" } else { "no H" };
    let axes_str = if info.show_axes { "axes" } else { "no axes" };
    let grid_str = if info.show_grid { "grid" } else { "no grid" };
    canvas.draw_text(x, y, &format!("Display: {}, {}, {}", h_str, axes_str, grid_str), hud_color, 14.0);
    y += line_height;

    // Normal mode info
    if info.mode_visible {
        if let Some(freq) = info.freq_data {
            if info.mode_index < freq.modes.len() {
                let mode = &freq.modes[info.mode_index];
                canvas.draw_text(x, y, "Press ',' / '.' to cycle modes, '<' / '>' to adjust scale", hud_color, 14.0);
                y += line_height;
                canvas.draw_text(x, y, &format!("IR intensity: {:.1} KM/mol | Scale: {:.1}", mode.ir_intensity, info.mode_scale), hud_color, 14.0);
                y += line_height;
                let imag = if mode.is_imaginary() { " (imaginary)" } else { "" };
                let freq_str = format!("Normal mode {}/{}: {:.1} cm-1{}", info.mode_index + 1, freq.mode_count(), mode.frequency, imag);
                let freq_color = if mode.is_imaginary() { Color::new(255, 50, 50) } else { hud_color };
                canvas.draw_text(x, y, &freq_str, freq_color, 14.0);
                y += line_height;
            }
        }
    }

    // Energy
    if let Some(e) = info.energy {
        let e_kcal = e * 627.5094740631;
        canvas.draw_text(x, y, &format!("Energy: {:.6} Ha ({:.2} kcal/mol)", e, e_kcal), hud_color, 14.0);
        y += line_height;
    }

    // 3D effects + fog
    let effects_str = match info.effects_3d {
        Effects3DMode::Off => "Off",
        Effects3DMode::Highlights => "Highlights",
        Effects3DMode::Shadows => "Shadows",
        Effects3DMode::Both => "Both",
    };
    let fog_str = if info.fog.enabled {
        format!("Fog: {:.1}", info.fog.density)
    } else {
        "Fog: off".to_string()
    };
    canvas.draw_text(x, y, &format!("3D: {} | {}", effects_str, fog_str), hud_color, 14.0);
    y += line_height;

    // Frame
    canvas.draw_text(x, y, &format!("Frame: {}/{} | Atoms: {} | Bonds: {}", info.frame + 1, info.total_frames, info.atom_count, info.bond_count), hud_color, 14.0);
    y += line_height;

    // Zoom
    canvas.draw_text(x, y, &format!("Zoom: {:.1}", info.scale), hud_color, 14.0);
    y += line_height;

    // Selection hint
    canvas.draw_text(x, y, "Click to select an atom: Shift-click to multi-select.", hud_color, 14.0);
    y += line_height;

    // Selection info
    if info.selection.atom_count() > 0 || info.selection.bond_count() > 0 {
        canvas.draw_text(x, y, &format!("Selected: {} atoms, {} bonds", info.selection.atom_count(), info.selection.bond_count()), Color::new(255, 200, 0), 14.0);
    } else {
        canvas.draw_text(x, y, "No object selected.", hud_color, 14.0);
    }
}

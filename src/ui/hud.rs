use crate::animation::{AnimationKind, PlayDirection};
use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::config::RenderConfig;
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
    pub relative_energy_kcal: Option<f64>,
    pub show_hydrogens: bool,
    pub show_axes: bool,
    pub show_grid: bool,
    pub effects_3d: Effects3DMode,
    pub fog: &'a FogState,
    /// Number of dimmed atoms (`z`, `Z`).
    pub dimmed: usize,
    pub graph_mode: GraphMode,
    pub selection: &'a SelectionState,
    pub mode_visible: bool,
    pub mode_index: usize,
    pub mode_scale: f64,
    pub freq_data: Option<&'a FrequencyData>,
    pub message_count: usize,
    pub animation_active: bool,
    pub animation_kind: AnimationKind,
    pub animation_speed: f64,
    pub animation_direction: PlayDirection,
}

/// Draw HUD. Returns the Y position of the topmost HUD line (for layout).
pub fn draw_hud(canvas: &mut dyn Canvas, info: &HudInfo, config: &RenderConfig) {
    let (_w, h) = canvas.size();
    let hud_color = config.hud_color;
    let x = config.hud_x;
    let line_height = config.hud_line_spacing;

    // Build all HUD lines first, then position them
    let mut lines: Vec<(String, Color)> = Vec::new();

    lines.push(("Press '?' for help.".to_string(), hud_color));

    // Graph mode
    let graph_str = match info.graph_mode {
        GraphMode::Off => "Graph: Off",
        GraphMode::Energy => "Graph: Rel. Energy (kcal/mol)",
        GraphMode::BondLength => "Graph: Bond Length",
        GraphMode::Angle => "Graph: Angle",
        GraphMode::Dihedral => "Graph: Dihedral",
    };
    lines.push((graph_str.to_string(), hud_color));

    // Display flags
    let h_str = if info.show_hydrogens { "H" } else { "no H" };
    let axes_str = if info.show_axes { "axes" } else { "no axes" };
    let grid_str = if info.show_grid { "grid" } else { "no grid" };
    lines.push((format!("Display: {}, {}, {}", h_str, axes_str, grid_str), hud_color));

    // Animation status (conditional — only when active)
    if info.animation_active {
        let kind_str = match info.animation_kind {
            AnimationKind::Trajectory => "Trajectory",
            AnimationKind::NormalMode => "Normal Mode",
        };
        let dir_str = match info.animation_direction {
            PlayDirection::Forward => ">>",
            PlayDirection::Backward => "<<",
        };
        let anim_color = Color::new(0, 200, 255);
        lines.push((
            format!("Animation: {} {} {:.1}x  (1/2=speed, 4/5=amplitude, Space/V=stop)", kind_str, dir_str, info.animation_speed),
            anim_color,
        ));
    }

    // Normal mode info (conditional — only when visible)
    if info.mode_visible {
        if let Some(freq) = info.freq_data {
            if info.mode_index < freq.modes.len() {
                let mode = &freq.modes[info.mode_index];
                lines.push(("Press ',' / '.' to cycle modes, '<' / '>' to adjust scale".to_string(), hud_color));
                lines.push((format!("IR intensity: {:.1} KM/mol | Scale: {:.1}", mode.ir_intensity, info.mode_scale), hud_color));
                let imag = if mode.is_imaginary() { " (imaginary)" } else { "" };
                let freq_color = if mode.is_imaginary() { Color::new(255, 50, 50) } else { hud_color };
                lines.push((format!("Normal mode {}/{}: {:.1} cm-1{}", info.mode_index + 1, freq.mode_count(), mode.frequency, imag), freq_color));
            }
        }
    }

    // Energy — show relative kcal/mol if available, else absolute Ha
    if let Some(rel_e) = info.relative_energy_kcal {
        lines.push((format!("Energy: {:.2} kcal/mol (rel. to min)", rel_e), hud_color));
    } else if let Some(e) = info.energy {
        let e_kcal = e * 627.5094740631;
        lines.push((format!("Energy: {:.6} Ha ({:.2} kcal/mol)", e, e_kcal), hud_color));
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
    if info.dimmed > 0 {
        lines.push((format!("3D: {} | {} | Dimmed: {}", effects_str, fog_str, info.dimmed), hud_color));
    } else {
        lines.push((format!("3D: {} | {}", effects_str, fog_str), hud_color));
    }

    // Frame
    lines.push((format!("Frame: {}/{} | Atoms: {} | Bonds: {}", info.frame + 1, info.total_frames, info.atom_count, info.bond_count), hud_color));

    // Zoom
    lines.push((format!("Zoom: {:.1}", info.scale), hud_color));

    // Selection hint
    lines.push(("Click to select an atom: Shift-click to multi-select.".to_string(), hud_color));

    // Selection info
    if info.selection.atom_count() > 0 || info.selection.bond_count() > 0 {
        lines.push((format!("Selected: {} atoms, {} bonds", info.selection.atom_count(), info.selection.bond_count()), Color::new(255, 200, 0)));
    } else {
        lines.push(("No object selected.".to_string(), hud_color));
    }

    // Position: draw from bottom up, leaving room for messages below
    let message_space = (info.message_count as f64 + 1.0) * line_height;
    let hud_height = lines.len() as f64 * line_height;
    let start_y = h as f64 - message_space - hud_height - 5.0;

    let mut y = start_y;
    for (text, color) in &lines {
        canvas.draw_text(x, y, text, *color, config.hud_font_size);
        y += line_height;
    }
}

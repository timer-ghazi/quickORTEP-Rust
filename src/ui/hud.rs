use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::ui::selection::SelectionState;

#[allow(clippy::too_many_arguments)]
pub fn draw_hud(
    canvas: &mut dyn Canvas,
    frame: usize,
    total_frames: usize,
    atom_count: usize,
    bond_count: usize,
    scale: f64,
    energy: Option<f64>,
    show_hydrogens: bool,
    selection: &SelectionState,
    hud_color: Color,
) {
    let (_w, h) = canvas.size();
    let base_y = h as f64 - 75.0;
    let x = 10.0;
    let line_height = 15.0;
    let mut y = base_y;

    let frame_str = format!("Frame {}/{} | Atoms: {} | Bonds: {}", frame + 1, total_frames, atom_count, bond_count);
    canvas.draw_text(x, y, &frame_str, hud_color, 14.0);
    y += line_height;

    if let Some(e) = energy {
        canvas.draw_text(x, y, &format!("E = {:.6} Ha", e), hud_color, 14.0);
        y += line_height;
    }

    canvas.draw_text(x, y, &format!("Zoom: {:.0} px/A", scale), hud_color, 14.0);
    y += line_height;

    if selection.atom_count() > 0 || selection.bond_count() > 0 {
        canvas.draw_text(x, y, &format!("Selected: {} atoms, {} bonds", selection.atom_count(), selection.bond_count()), Color::new(255, 200, 0), 14.0);
        y += line_height;
    }

    if !show_hydrogens {
        canvas.draw_text(x, y, "[H hidden]", Color::new(200, 200, 0), 14.0);
    }
}

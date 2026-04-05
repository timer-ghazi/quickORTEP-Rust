use std::time::{Duration, Instant};

use crate::backend::x11::X11Backend;
use crate::chem::bond_detection;
use crate::chem::molecule::Molecule;
use crate::chem::trajectory::Trajectory;
use crate::command::{Axis, Command};
use crate::input::keyboard;
use crate::input::mouse::{self, MouseState};
use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::config::RenderConfig;
use crate::render::molecule_renderer;
use crate::render::ortep::OrtepMolecule;
use crate::render::projection::ViewState;
use crate::render::zobjects::ZObject;

use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;

pub struct AppState {
    pub trajectory: Trajectory,
    pub current_frame: usize,
    pub molecule: OrtepMolecule,
    pub view: ViewState,
    pub config: RenderConfig,
    pub show_hydrogens: bool,
    pub show_labels: bool,
    pub zobjects: Vec<ZObject>,
    pub needs_redraw: bool,
    pub file_path: String,
}

impl AppState {
    pub fn new(
        mut trajectory: Trajectory,
        file_path: &str,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let frame_count = trajectory.frame_count();
        let last_frame = if frame_count > 0 { frame_count - 1 } else { 0 };

        let mut molecule = trajectory.get_frame_cloned(last_frame)?;
        bond_detection::analyze_bonds(&mut molecule, bond_detection::DEFAULT_TOLERANCE);

        let ortep = OrtepMolecule::from_molecule(&molecule);
        let config = RenderConfig::default();
        let mut view = ViewState::new(width, height);
        fit_view(&ortep, &mut view, width, height);

        Ok(Self {
            trajectory,
            current_frame: last_frame,
            molecule: ortep,
            view,
            config,
            show_hydrogens: true,
            show_labels: false,
            zobjects: Vec::new(),
            needs_redraw: true,
            file_path: file_path.to_string(),
        })
    }

    pub fn dispatch(&mut self, cmd: Command) {
        match cmd {
            Command::Rotate { axis, degrees } => {
                match axis {
                    Axis::X => self.view.rotate(degrees, 0.0, 0.0),
                    Axis::Y => self.view.rotate(0.0, degrees, 0.0),
                    Axis::Z => self.view.rotate(0.0, 0.0, degrees),
                }
                self.needs_redraw = true;
            }
            Command::Pan { dx, dy } => {
                self.view.pan(dx, dy);
                self.needs_redraw = true;
            }
            Command::Zoom { factor } => {
                self.view.zoom(factor);
                self.needs_redraw = true;
            }
            Command::FitToWindow => {
                fit_view(&self.molecule, &mut self.view, 700, 700);
                self.needs_redraw = true;
            }
            Command::ResetView => {
                self.view.reset(700, 700);
                fit_view(&self.molecule, &mut self.view, 700, 700);
                self.needs_redraw = true;
            }
            Command::ToggleHydrogens => {
                self.show_hydrogens = !self.show_hydrogens;
                self.rebuild_molecule();
                self.needs_redraw = true;
            }
            Command::ToggleLabels => {
                self.show_labels = !self.show_labels;
                self.needs_redraw = true;
            }
            Command::NextFrame => self.go_to_frame(self.current_frame.saturating_add(1)),
            Command::PrevFrame => self.go_to_frame(self.current_frame.saturating_sub(1)),
            Command::FirstFrame => self.go_to_frame(0),
            Command::LastFrame => {
                let last = self.trajectory.frame_count().saturating_sub(1);
                self.go_to_frame(last);
            }
            Command::GoToMinEnergy => {
                if let Some(idx) = self.trajectory.min_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::GoToMaxEnergy => {
                if let Some(idx) = self.trajectory.max_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::Quit | Command::Redraw => {}
        }
    }

    fn go_to_frame(&mut self, index: usize) {
        let max = self.trajectory.frame_count().saturating_sub(1);
        let clamped = index.min(max);
        if clamped == self.current_frame {
            return;
        }
        if let Ok(mut mol) = self.trajectory.get_frame_cloned(clamped) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
            self.current_frame = clamped;
            self.needs_redraw = true;
        }
    }

    fn rebuild_molecule(&mut self) {
        if let Ok(mut mol) = self.trajectory.get_frame_cloned(self.current_frame) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
        }
    }

    pub fn render(&mut self, canvas: &mut dyn Canvas) {
        canvas.clear(self.config.background);

        let mut zobjects = molecule_renderer::render(&self.molecule, &self.view, &self.config);

        if self.show_labels {
            for obj in &mut zobjects {
                if let ZObject::Atom { atom_index, label, .. } = obj {
                    let atom = &self.molecule.atoms[*atom_index];
                    *label = Some(format!("{}{}", atom.symbol, atom.index));
                }
            }
        }

        molecule_renderer::draw_all(&zobjects, canvas, &self.config, self.view.scale);

        if self.show_labels {
            for obj in &zobjects {
                if let ZObject::Atom { cx, cy, radius, label: Some(text), .. } = obj {
                    let (tw, th) = canvas.get_text_dimensions(text, 12.0);
                    let lx = cx - tw / 2.0;
                    let ly = cy + radius + th + 2.0;
                    canvas.draw_filled_rect(lx - 1.0, ly - th, tw + 2.0, th + 2.0, Color::new(0, 0, 0));
                    canvas.draw_text(lx, ly, text, self.config.border_color, 12.0);
                }
            }
        }

        // HUD
        let frame_info = format!(
            "Frame {}/{} | Atoms: {} | Bonds: {}",
            self.current_frame + 1,
            self.trajectory.frame_count(),
            self.molecule.atoms.len(),
            self.molecule.bonds.len(),
        );
        canvas.draw_text(10.0, 690.0, &frame_info, self.config.border_color, 12.0);

        if let Some(energy) = self.trajectory.energy(self.current_frame) {
            let energy_str = format!("E = {:.6} Ha", energy);
            canvas.draw_text(10.0, 675.0, &energy_str, self.config.border_color, 12.0);
        }

        if !self.show_hydrogens {
            canvas.draw_text(10.0, 660.0, "[H hidden]", Color::new(200, 200, 0), 12.0);
        }

        canvas.flush();
        self.zobjects = zobjects;
    }
}

fn fit_view(molecule: &OrtepMolecule, view: &mut ViewState, width: u32, height: u32) {
    if molecule.atoms.is_empty() {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for atom in &molecule.atoms {
        min_x = min_x.min(atom.x);
        max_x = max_x.max(atom.x);
        min_y = min_y.min(atom.y);
        max_y = max_y.max(atom.y);
    }
    let span = (max_x - min_x).max(max_y - min_y).max(1.0);
    let usable = (width.min(height) as f64) * 0.85;
    view.scale = usable / (span + 2.0);
    let cx = (min_x + max_x) / 2.0;
    let cy = (min_y + max_y) / 2.0;
    view.offset_x = width as f64 / 2.0 - cx * view.scale;
    view.offset_y = height as f64 / 2.0 - cy * view.scale;
}

fn strip_hydrogens(mol: &mut Molecule) {
    let keep: Vec<usize> = mol.atoms.iter().enumerate()
        .filter(|(_, a)| a.symbol != "H")
        .map(|(i, _)| i)
        .collect();

    let new_atoms: Vec<_> = keep.iter().map(|&i| mol.atoms[i].clone()).collect();
    let n = new_atoms.len();
    let mut new_bond_matrix = vec![vec![0.0; n]; n];
    for (new_i, &old_i) in keep.iter().enumerate() {
        for (new_j, &old_j) in keep.iter().enumerate() {
            if old_i < mol.bond_matrix.len() && old_j < mol.bond_matrix[old_i].len() {
                new_bond_matrix[new_i][new_j] = mol.bond_matrix[old_i][old_j];
            }
        }
    }
    mol.atoms = new_atoms;
    mol.bond_matrix = new_bond_matrix;
}

pub fn run(mut app: AppState, mut window: X11Backend) {
    let target_fps = 60;
    let frame_duration = Duration::from_secs_f64(1.0 / target_fps as f64);
    let mut mouse_state = MouseState::default();

    app.render(&mut window);

    loop {
        let frame_start = Instant::now();

        while let Ok(Some(event)) = window.poll_event() {
            match event {
                Event::KeyPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    let keysym = window.keycode_to_keysym(e.detail);
                    if let Some(cmd) = keyboard::keysym_to_command(keysym, shift) {
                        if matches!(cmd, Command::Quit) {
                            return;
                        }
                        app.dispatch(cmd);
                    }
                }
                Event::ButtonPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    if let Some(cmd) = mouse::handle_button_press(
                        &mut mouse_state, e.event_x, e.event_y, e.detail, shift,
                    ) {
                        app.dispatch(cmd);
                    }
                }
                Event::ButtonRelease(_) => {
                    if let Some(cmd) = mouse::handle_button_release(&mut mouse_state) {
                        app.dispatch(cmd);
                    }
                }
                Event::MotionNotify(ref e) => {
                    if let Some(cmd) = mouse::handle_motion(&mut mouse_state, e.event_x, e.event_y) {
                        app.dispatch(cmd);
                    }
                }
                Event::Expose(_) => {
                    app.needs_redraw = true;
                }
                _ => {}
            }
        }

        if app.needs_redraw {
            app.render(&mut window);
            app.needs_redraw = false;
        }

        let elapsed = frame_start.elapsed();
        if elapsed < frame_duration {
            std::thread::sleep(frame_duration - elapsed);
        }
    }
}

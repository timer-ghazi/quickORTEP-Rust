use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::animation::{AnimationKind, AnimationState};
use crate::app_message::{AnimationControl, AppMessage};
use crate::backend::x11::X11Backend;
use crate::chem::bond_detection;
use crate::chem::geometry;
use crate::chem::molecule::Molecule;
use crate::chem::nci;
use crate::chem::orientation;
use crate::chem::trajectory::Trajectory;
use crate::command::{Axis, Command};
use crate::input::keyboard;
use crate::input::mouse::{self, MouseState};
use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::svg::SvgCanvas;
use crate::render::config::RenderConfig;
use crate::render::molecule_renderer;
use crate::render::ortep::OrtepMolecule;
use crate::render::projection::ViewState;
use crate::render::zobjects::ZObject;
use crate::render::effects::Effects3DMode;
use crate::render::fog::{self, FogState};
use crate::chem::normal_modes::FrequencyData;
use crate::ui::bond_edit::{BondEdit, BondEditTracker};
use crate::ui::graph::{self, GraphMode, GraphState};
use crate::ui::hud;
use crate::ui::message::MessagePanel;
use crate::ui::selection::{self, HitResult, SelectionState};
use crate::render::grid;
#[allow(unused_imports)]
use crate::render::axes;

use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;

pub struct ModeViewerState {
    pub current_mode: usize,
    pub scale: f64,
    pub visible: bool,
}

impl Default for ModeViewerState {
    fn default() -> Self {
        Self { current_mode: 0, scale: 1.0, visible: false }
    }
}

#[allow(dead_code)]
pub struct AppState {
    pub trajectory: Trajectory,
    pub current_frame: usize,
    pub molecule: OrtepMolecule,
    pub view: ViewState,
    pub config: RenderConfig,
    pub show_hydrogens: bool,
    pub show_labels: bool,
    pub show_help: bool,
    pub effects_3d: Effects3DMode,
    pub fog: FogState,
    pub graph: GraphState,
    pub selection: SelectionState,
    pub messages: MessagePanel,
    pub show_grid: bool,
    pub show_axes: bool,
    pub mode_viewer: ModeViewerState,
    pub bond_edits: BondEditTracker,
    pub zobjects: Vec<ZObject>,
    pub needs_redraw: bool,
    pub file_path: String,
    pub animation: AnimationState,
    pub animation_control: Option<AnimationControl>,
}

impl AppState {
    pub fn new(
        mut trajectory: Trajectory,
        file_path: &str,
        config: RenderConfig,
    ) -> Result<Self, String> {
        let frame_count = trajectory.frame_count();
        let last_frame = if frame_count > 0 { frame_count - 1 } else { 0 };

        let mut molecule = trajectory.get_frame_cloned(last_frame)?;
        bond_detection::analyze_bonds(&mut molecule, bond_detection::DEFAULT_TOLERANCE);
        nci::detect_hydrogen_bonds(&mut molecule);
        nci::detect_sigma_hole_bonds(&mut molecule);

        let ortep = OrtepMolecule::from_molecule(&molecule);
        let mut view = ViewState::new(config.window_width, config.window_height);
        fit_view(&ortep, &mut view, config.window_width, config.window_height);

        let mut messages = MessagePanel::new_with_max(config.messages_max);
        messages.info(&format!(
            "Loaded {} ({} atoms, {} frames)",
            std::path::Path::new(file_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(file_path),
            molecule.atom_count(),
            frame_count,
        ));

        let fog_density = config.fog_density;
        let animation = {
            let mut anim = AnimationState::default();
            anim.speed = config.animation_default_speed;
            anim
        };
        Ok(Self {
            trajectory,
            current_frame: last_frame,
            molecule: ortep,
            view,
            config,
            show_hydrogens: true,
            show_labels: false,
            show_help: false,
            effects_3d: Effects3DMode::Off,
            fog: FogState { enabled: false, density: fog_density },
            graph: GraphState {
                mode: if frame_count > 1 { GraphMode::Energy } else { GraphMode::Off },
                display: graph::GraphDisplayMode::Minimal,
            },
            selection: SelectionState::new(),
            messages,
            show_grid: true,
            show_axes: false,
            mode_viewer: ModeViewerState::default(),
            bond_edits: BondEditTracker::new(),
            zobjects: Vec::new(),
            needs_redraw: true,
            file_path: file_path.to_string(),
            animation,
            animation_control: None,
        })
    }

    fn stop_trajectory_animation(&mut self) {
        if self.animation.active && self.animation.kind == crate::animation::AnimationKind::Trajectory {
            self.animation.stop();
            if let Some(ref ctrl) = self.animation_control {
                ctrl.stop();
            }
        }
    }

    fn reset_mode_animation_for_new_mode(&mut self) {
        if self.animation.active && self.animation.kind == AnimationKind::NormalMode {
            if let Some(ref eq_pos) = self.animation.equilibrium_positions {
                for (i, atom) in self.molecule.atoms.iter_mut().enumerate() {
                    if let Some(&(x, y, z)) = eq_pos.get(i) {
                        atom.x = x;
                        atom.y = y;
                        atom.z = z;
                    }
                }
            }
            self.animation.equilibrium_positions = Some(
                self.molecule.atoms.iter().map(|a| (a.x, a.y, a.z)).collect()
            );
            self.animation.phase = 0.0;
        }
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
                fit_view(&self.molecule, &mut self.view, self.config.window_width, self.config.window_height);
                self.needs_redraw = true;
            }
            Command::ResetView => {
                self.view.reset(self.config.window_width, self.config.window_height);
                fit_view(&self.molecule, &mut self.view, self.config.window_width, self.config.window_height);
                self.needs_redraw = true;
            }
            Command::ToggleHydrogens => {
                self.show_hydrogens = !self.show_hydrogens;
                self.selection.clear();
                self.rebuild_molecule();
                let msg = if self.show_hydrogens { "Hydrogens shown" } else { "Hydrogens hidden" };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::ToggleLabels => {
                self.show_labels = !self.show_labels;
                self.needs_redraw = true;
            }
            Command::ToggleHelp => {
                self.show_help = !self.show_help;
                self.needs_redraw = true;
            }
            Command::Select { x, y, mode } => {
                self.handle_select(x, y, mode);
                self.needs_redraw = true;
            }
            Command::ClearSelection => {
                self.selection.clear();
                self.messages.info("Selection cleared");
                self.needs_redraw = true;
            }
            Command::NextFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(self.current_frame.saturating_add(1));
            }
            Command::PrevFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(self.current_frame.saturating_sub(1));
            }
            Command::FirstFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(0);
            }
            Command::LastFrame => {
                self.stop_trajectory_animation();
                let last = self.trajectory.frame_count().saturating_sub(1);
                self.go_to_frame(last);
            }
            Command::GoToMinEnergy => {
                self.stop_trajectory_animation();
                if let Some(idx) = self.trajectory.min_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::GoToMaxEnergy => {
                self.stop_trajectory_animation();
                if let Some(idx) = self.trajectory.max_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::ToggleFog => {
                self.fog.enabled = !self.fog.enabled;
                let msg = if self.fog.enabled {
                    format!("Fog on (density {:.1})", self.fog.density)
                } else {
                    "Fog off".to_string()
                };
                self.messages.info(&msg);
                self.needs_redraw = true;
            }
            Command::AdjustFogDensity { delta } => {
                self.fog.density = (self.fog.density + delta).clamp(0.1, 5.0);
                self.messages.info(&format!("Fog density: {:.1}", self.fog.density));
                self.needs_redraw = true;
            }
            Command::Cycle3DEffects => {
                self.effects_3d = self.effects_3d.next();
                let msg = match self.effects_3d {
                    Effects3DMode::Off => "3D effects: Off",
                    Effects3DMode::Highlights => "3D effects: Highlights",
                    Effects3DMode::Shadows => "3D effects: Shadows",
                    Effects3DMode::Both => "3D effects: Both",
                };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::CycleTheme => {
                self.config.cycle_theme();
                self.messages.info("Theme changed");
                self.needs_redraw = true;
            }
            Command::CycleGraph => {
                if self.selection.selected_atoms.len() >= 4 {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::Dihedral;
                        let (a, b, c, d) = (
                            self.selection.selected_atoms[0],
                            self.selection.selected_atoms[1],
                            self.selection.selected_atoms[2],
                            self.selection.selected_atoms[3],
                        );
                        self.messages.info(&format!(
                            "Showing dihedral plot for {}{}-{}{}-{}{}-{}{}",
                            self.atom_symbol(a), a+1, self.atom_symbol(b), b+1,
                            self.atom_symbol(c), c+1, self.atom_symbol(d), d+1,
                        ));
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.selection.selected_atoms.len() >= 3 {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::Angle;
                        let (a, b, c) = (
                            self.selection.selected_atoms[0],
                            self.selection.selected_atoms[1],
                            self.selection.selected_atoms[2],
                        );
                        self.messages.info(&format!(
                            "Showing angle plot for {}{}-{}{}-{}{}",
                            self.atom_symbol(a), a+1, self.atom_symbol(b), b+1,
                            self.atom_symbol(c), c+1,
                        ));
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.bond_length_atoms().is_some() {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::BondLength;
                        if let Some((a1, a2)) = self.bond_length_atoms() {
                            self.messages.info(&format!(
                                "Showing bond length for {}{}-{}{}",
                                self.atom_symbol(a1), a1+1, self.atom_symbol(a2), a2+1,
                            ));
                        }
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.graph.mode != GraphMode::Energy && self.graph.mode != GraphMode::Off {
                    self.graph.mode = GraphMode::Energy;
                    self.messages.info("Showing energy plot");
                } else {
                    self.messages.info("Select bonds to create angle/dihedral or single bond for length plot");
                }
                self.needs_redraw = true;
            }
            Command::ToggleGraphSize => {
                self.graph.display = match self.graph.display {
                    graph::GraphDisplayMode::Minimal => graph::GraphDisplayMode::Full,
                    graph::GraphDisplayMode::Full => graph::GraphDisplayMode::Minimal,
                };
                self.needs_redraw = true;
            }
            Command::ExportSvg => {
                self.export_svg();
            }
            Command::ExportXyz => {
                self.export_xyz();
            }
            Command::ExportGraphData => {
                self.export_graph_data();
            }
            Command::StandardOrientation => {
                if let Ok(mut mol) = self.trajectory.get_frame_cloned(self.current_frame) {
                    orientation::standard_orientation(&mut mol);
                    bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
                    nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
                    if !self.show_hydrogens {
                        strip_hydrogens(&mut mol);
                    }
                    self.molecule = OrtepMolecule::from_molecule(&mol);
                    self.messages.info("Standard orientation applied");
                    self.needs_redraw = true;
                }
            }
            Command::StandardOrientationAllFrames => {
                if let Ok(mut mol) = self.trajectory.get_frame_cloned(self.current_frame) {
                    orientation::standard_orientation(&mut mol);
                    bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
                    nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
                    if !self.show_hydrogens {
                        strip_hydrogens(&mut mol);
                    }
                    self.molecule = OrtepMolecule::from_molecule(&mol);
                    fit_view(&self.molecule, &mut self.view, self.config.window_width, self.config.window_height);
                    self.messages.info("Standard orientation (all frames) applied");
                    self.needs_redraw = true;
                }
            }
            Command::CycleBondType => {
                self.cycle_selected_bond_type();
            }
            Command::ToggleBond => {
                self.toggle_bond();
            }
            Command::ToggleBondPropagation => {
                self.bond_edits.toggle_propagation();
                let msg = if self.bond_edits.propagate { "Bond propagation: ON" } else { "Bond propagation: OFF" };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::ClearBondEdits => {
                self.bond_edits.clear();
                self.rebuild_molecule();
                self.messages.info("Bond edits cleared");
                self.needs_redraw = true;
            }
            Command::ToggleGrid => {
                self.show_grid = !self.show_grid;
                self.needs_redraw = true;
            }
            Command::ToggleAxes => {
                self.show_axes = !self.show_axes;
                self.needs_redraw = true;
            }
            Command::ReloadFile => {
                self.reload_file();
            }
            Command::ToggleVectors => {
                self.mode_viewer.visible = !self.mode_viewer.visible;
                self.update_vectors();
                self.needs_redraw = true;
            }
            Command::NextMode => {
                if let Some(freq) = self.find_freq_data_frame() {
                    if freq.mode_count() > 0 {
                        self.mode_viewer.current_mode = (self.mode_viewer.current_mode + 1) % freq.mode_count();
                        self.update_vectors();
                        self.needs_redraw = true;
                        self.reset_mode_animation_for_new_mode();
                    }
                }
            }
            Command::PrevMode => {
                if let Some(freq) = self.find_freq_data_frame() {
                    if freq.mode_count() > 0 {
                        self.mode_viewer.current_mode = if self.mode_viewer.current_mode == 0 {
                            freq.mode_count() - 1
                        } else {
                            self.mode_viewer.current_mode - 1
                        };
                        self.update_vectors();
                        self.needs_redraw = true;
                        self.reset_mode_animation_for_new_mode();
                    }
                }
            }
            Command::AdjustVectorScale { delta } => {
                self.mode_viewer.scale = (self.mode_viewer.scale + delta).clamp(0.2, 10.0);
                self.update_vectors();
                self.messages.info(&format!("Vector scale: {:.1}", self.mode_viewer.scale));
                self.needs_redraw = true;
            }
            Command::ToggleTrajectoryAnimation => {
                if self.animation.active && self.animation.kind == AnimationKind::Trajectory {
                    self.animation.stop();
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.stop();
                    }
                    self.messages.info("Trajectory animation stopped");
                } else {
                    if self.trajectory.frame_count() <= 1 {
                        self.messages.info("Need multiple frames for animation");
                        return;
                    }
                    self.animation.stop();
                    self.animation.active = true;
                    self.animation.kind = AnimationKind::Trajectory;
                    self.animation.direction = crate::animation::PlayDirection::Forward;
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.start();
                    }
                    self.messages.info("Trajectory animation started (Space to stop)");
                }
                self.needs_redraw = true;
            }
            Command::ToggleModeAnimation => {
                if self.animation.active && self.animation.kind == AnimationKind::NormalMode {
                    if let Some(ref eq_pos) = self.animation.equilibrium_positions {
                        for (i, atom) in self.molecule.atoms.iter_mut().enumerate() {
                            if let Some(&(x, y, z)) = eq_pos.get(i) {
                                atom.x = x;
                                atom.y = y;
                                atom.z = z;
                            }
                        }
                    }
                    self.animation.stop();
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.stop();
                    }
                    self.messages.info("Mode animation stopped");
                } else {
                    if self.find_freq_data_frame().is_none() {
                        self.messages.info("No frequency data available");
                        return;
                    }
                    if !self.mode_viewer.visible {
                        self.mode_viewer.visible = true;
                        self.update_vectors();
                    }
                    self.animation.stop();
                    self.animation.equilibrium_positions = Some(
                        self.molecule.atoms.iter().map(|a| (a.x, a.y, a.z)).collect()
                    );
                    self.animation.active = true;
                    self.animation.kind = AnimationKind::NormalMode;
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.start();
                    }
                    self.messages.info("Mode animation started (V to stop)");
                }
                self.needs_redraw = true;
            }
            Command::AnimationFaster => {
                self.animation.speed_up();
                self.messages.info(&format!("Animation speed: {:.1}x", self.animation.speed));
                self.needs_redraw = true;
            }
            Command::AnimationSlower => {
                self.animation.slow_down();
                self.messages.info(&format!("Animation speed: {:.1}x", self.animation.speed));
                self.needs_redraw = true;
            }
            Command::AnimationAmplitudeUp => {
                self.config.animation_mode_amplitude = (self.config.animation_mode_amplitude + 0.2).min(5.0);
                self.messages.info(&format!("Mode amplitude: {:.1}", self.config.animation_mode_amplitude));
                self.needs_redraw = true;
            }
            Command::AnimationAmplitudeDown => {
                self.config.animation_mode_amplitude = (self.config.animation_mode_amplitude - 0.2).max(0.1);
                self.messages.info(&format!("Mode amplitude: {:.1}", self.config.animation_mode_amplitude));
                self.needs_redraw = true;
            }
            Command::Quit | Command::Redraw => {}
        }
    }

    fn handle_select(&mut self, x: f64, y: f64, mode: selection::SelectMode) {
        let hit = selection::hit_test(x, y, &self.zobjects, 3.0);

        match hit {
            Some(result) => {
                self.selection.apply_hit(result.clone(), mode);
                match result {
                    HitResult::Atom(idx) => {
                        if idx < self.molecule.atoms.len() {
                            let atom = &self.molecule.atoms[idx];
                            self.messages.info(&format!(
                                "Selected {}{} ({:.3}, {:.3}, {:.3})",
                                atom.symbol, atom.index, atom.x, atom.y, atom.z,
                            ));
                        }
                    }
                    HitResult::Bond(a1, a2) => {
                        if a1 < self.molecule.atoms.len() && a2 < self.molecule.atoms.len() {
                            let sym1 = &self.molecule.atoms[a1].symbol;
                            let idx1 = self.molecule.atoms[a1].index;
                            let sym2 = &self.molecule.atoms[a2].symbol;
                            let idx2 = self.molecule.atoms[a2].index;
                            self.messages.info(&format!("Selected bond {}{}-{}{}", sym1, idx1, sym2, idx2));
                        }
                    }
                }
                self.show_measurements();
            }
            None => {
                if mode == selection::SelectMode::Replace {
                    self.selection.clear();
                }
            }
        }
    }

    fn show_measurements(&mut self) {
        let atoms = &self.selection.selected_atoms;
        let mol = &self.molecule;

        match atoms.len() {
            2 => {
                if atoms[0] < mol.atoms.len() && atoms[1] < mol.atoms.len() {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let dist = geometry::distance(&aa, &ba);
                    self.messages.info(&format!(
                        "Distance {}{}-{}{}: {:.4} A",
                        a.symbol, a.index, b.symbol, b.index, dist,
                    ));
                }
            }
            3 => {
                if atoms.iter().all(|&i| i < mol.atoms.len()) {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let c = &mol.atoms[atoms[2]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let ca = crate::chem::atom::Atom::new(&c.symbol, c.x, c.y, c.z);
                    let ang = geometry::angle(&aa, &ba, &ca);
                    self.messages.info(&format!(
                        "Angle {}{}-{}{}-{}{}: {:.2} deg",
                        a.symbol, a.index, b.symbol, b.index, c.symbol, c.index, ang,
                    ));
                }
            }
            4 => {
                if atoms.iter().all(|&i| i < mol.atoms.len()) {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let c = &mol.atoms[atoms[2]];
                    let d = &mol.atoms[atoms[3]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let ca = crate::chem::atom::Atom::new(&c.symbol, c.x, c.y, c.z);
                    let da = crate::chem::atom::Atom::new(&d.symbol, d.x, d.y, d.z);
                    let dihed = geometry::dihedral(&aa, &ba, &ca, &da);
                    self.messages.info(&format!(
                        "Dihedral {}{}-{}{}-{}{}-{}{}: {:.2} deg",
                        a.symbol, a.index, b.symbol, b.index,
                        c.symbol, c.index, d.symbol, d.index, dihed,
                    ));
                }
            }
            _ => {}
        }
    }

    fn export_svg(&mut self) {
        let filename = format!("quickORTEP_export_frame_{:03}.svg", self.current_frame + 1);

        let mut svg = SvgCanvas::new(self.config.window_width, self.config.window_height);
        let print_config = RenderConfig::print();

        svg.clear(print_config.background);

        let zobjects = molecule_renderer::render(&self.molecule, &self.view, &print_config);

        molecule_renderer::draw_all(
            &zobjects, &mut svg, &print_config, self.view.scale,
            None,
            Effects3DMode::Off,
        );

        match svg.write_to_file(&filename) {
            Ok(()) => self.messages.info(&format!("SVG exported: {}", filename)),
            Err(e) => self.messages.error(&format!("SVG export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    fn export_xyz(&mut self) {
        let filename = format!("quickORTEP_frame_{:03}.xyz", self.current_frame + 1);

        let mut content = String::new();
        let atoms = &self.molecule.atoms;

        content.push_str(&format!("{}\n", atoms.len()));
        content.push_str(&format!("Exported from quickORTEP frame {}\n", self.current_frame + 1));

        for atom in atoms {
            content.push_str(&format!(
                "{:2}  {:12.6}  {:12.6}  {:12.6}\n",
                atom.symbol, atom.x, atom.y, atom.z
            ));
        }

        match std::fs::write(&filename, &content) {
            Ok(()) => self.messages.info(&format!("XYZ exported: {}", filename)),
            Err(e) => self.messages.error(&format!("XYZ export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    fn export_graph_data(&mut self) {
        let energies = self.trajectory.energy_trajectory(
            crate::chem::trajectory::EnergyUnit::KcalPerMol,
        );
        if energies.iter().all(|e| e.is_none()) {
            self.messages.info("No graph data to export");
            return;
        }
        let filename = "quickORTEP_graph_data.txt";
        let mut content = String::new();
        content.push_str("# Frame  Energy(kcal/mol)\n");
        for (i, e) in energies.iter().enumerate() {
            if let Some(val) = e {
                content.push_str(&format!("{:6}  {:12.4}\n", i + 1, val));
            }
        }
        match std::fs::write(filename, &content) {
            Ok(()) => self.messages.info(&format!("Graph data exported: {}", filename)),
            Err(e) => self.messages.error(&format!("Export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    /// Build graph data for the current mode, falling back to energy if the
    /// active mode's selection requirements aren't met.
    /// Returns (data, title, x_axis_label, y_axis_label).
    fn build_graph_data(&mut self) -> Option<(Vec<Option<f64>>, String, String, String)> {
        match self.graph.mode {
            GraphMode::Off => None,
            GraphMode::Energy => {
                let energies = self.trajectory.energy_trajectory(
                    crate::chem::trajectory::EnergyUnit::KcalPerMol,
                );
                if energies.iter().any(|e| e.is_some()) {
                    Some((energies, "Energy".to_string(), "Frame".to_string(), "kcal/mol".to_string()))
                } else {
                    None
                }
            }
            GraphMode::BondLength => {
                if let Some((a1, a2)) = self.bond_length_atoms() {
                    let data = self.trajectory.bond_length_trajectory(a1, a2);
                    let title = format!(
                        "{}{}-{}{}",
                        self.atom_symbol(a1), a1 + 1,
                        self.atom_symbol(a2), a2 + 1,
                    );
                    Some((data, title, "Frame".to_string(), "\u{00c5}".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
            GraphMode::Angle => {
                if self.selection.selected_atoms.len() >= 3 {
                    let (a, b, c) = (
                        self.selection.selected_atoms[0],
                        self.selection.selected_atoms[1],
                        self.selection.selected_atoms[2],
                    );
                    let data = self.trajectory.angle_trajectory(a, b, c);
                    let title = format!(
                        "{}{}-{}{}-{}{}",
                        self.atom_symbol(a), a + 1,
                        self.atom_symbol(b), b + 1,
                        self.atom_symbol(c), c + 1,
                    );
                    Some((data, title, "Frame".to_string(), "deg".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
            GraphMode::Dihedral => {
                if self.selection.selected_atoms.len() >= 4 {
                    let (a, b, c, d) = (
                        self.selection.selected_atoms[0],
                        self.selection.selected_atoms[1],
                        self.selection.selected_atoms[2],
                        self.selection.selected_atoms[3],
                    );
                    let data = self.trajectory.dihedral_trajectory(a, b, c, d);
                    let title = format!(
                        "{}{}-{}{}-{}{}-{}{}",
                        self.atom_symbol(a), a + 1,
                        self.atom_symbol(b), b + 1,
                        self.atom_symbol(c), c + 1,
                        self.atom_symbol(d), d + 1,
                    );
                    Some((data, title, "Frame".to_string(), "deg".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
        }
    }

    /// Get the two atom indices for bond length mode.
    fn bond_length_atoms(&self) -> Option<(usize, usize)> {
        if self.selection.selected_atoms.len() == 2 {
            Some((self.selection.selected_atoms[0], self.selection.selected_atoms[1]))
        } else if self.selection.selected_bonds.len() == 1 {
            let (a1, a2) = self.selection.selected_bonds[0];
            Some((a1, a2))
        } else {
            None
        }
    }

    /// Get the element symbol for an atom index, or "?" if out of range.
    fn atom_symbol(&self, idx: usize) -> &str {
        self.molecule
            .atoms
            .get(idx)
            .map(|a| a.symbol.as_str())
            .unwrap_or("?")
    }

    fn cycle_selected_bond_type(&mut self) {
        if self.selection.selected_bonds.is_empty() {
            self.messages.info("No bond selected");
            return;
        }
        for &(a1, a2) in &self.selection.selected_bonds {
            if let Some(bond) = self.molecule.bonds.iter_mut().find(|b| {
                (b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1)
            }) {
                bond.kind = bond.kind.next();
                let kind_name = match bond.kind {
                    crate::render::ortep::BondKind::Covalent => "Covalent",
                    crate::render::ortep::BondKind::Nci => "NCI",
                    crate::render::ortep::BondKind::Ts => "TS",
                    crate::render::ortep::BondKind::Distance => "Distance",
                };
                self.messages.info(&format!("Bond type: {}", kind_name));
                self.bond_edits.record(BondEdit::ChangeType { atom1: a1, atom2: a2, kind: bond.kind });
            }
        }
        self.needs_redraw = true;
    }

    fn toggle_bond(&mut self) {
        if self.selection.selected_atoms.len() == 2 {
            let a1 = self.selection.selected_atoms[0];
            let a2 = self.selection.selected_atoms[1];
            let existing = self.molecule.bonds.iter().position(|b| {
                (b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1)
            });
            if let Some(pos) = existing {
                self.molecule.bonds.remove(pos);
                self.bond_edits.record(BondEdit::Remove { atom1: a1, atom2: a2 });
                self.messages.info("Bond deleted");
            } else {
                self.molecule.bonds.push(crate::render::ortep::Bond {
                    atom1: a1, atom2: a2, kind: crate::render::ortep::BondKind::Covalent,
                });
                self.bond_edits.record(BondEdit::Add {
                    atom1: a1, atom2: a2, kind: crate::render::ortep::BondKind::Covalent,
                });
                self.messages.info("Bond created");
            }
            self.needs_redraw = true;
            return;
        }
        if self.selection.selected_bonds.len() == 1 {
            let (a1, a2) = self.selection.selected_bonds[0];
            self.molecule.bonds.retain(|b| {
                !((b.atom1 == a1 && b.atom2 == a2) || (b.atom1 == a2 && b.atom2 == a1))
            });
            self.bond_edits.record(BondEdit::Remove { atom1: a1, atom2: a2 });
            self.selection.clear();
            self.messages.info("Bond deleted");
            self.needs_redraw = true;
            return;
        }
        self.messages.info("Select 2 atoms or 1 bond to toggle");
    }

    fn reload_file(&mut self) {
        let result = match crate::parsers::load_file(&self.file_path) {
            Ok(r) => r,
            Err(e) => {
                self.messages.error(&format!("Reload failed: {}", e));
                return;
            }
        };
        let mut trajectory = Trajectory::new(result.raw_frames, result.metadata, &self.file_path);
        let frame = self.current_frame.min(trajectory.frame_count().saturating_sub(1));
        if let Ok(mut mol) = trajectory.get_frame_cloned(frame) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
            self.trajectory = trajectory;
            self.current_frame = frame;
            self.messages.info(&format!("Reloaded ({} frames)", self.trajectory.frame_count()));
            self.needs_redraw = true;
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
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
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
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
        }
    }

    fn find_freq_data_frame(&self) -> Option<&FrequencyData> {
        let freq_map = &self.trajectory.metadata.freq_data;
        if freq_map.is_empty() {
            return None;
        }
        if let Some(fd) = freq_map.get(&self.current_frame) {
            return Some(fd);
        }
        freq_map.values().next()
    }

    fn update_vectors(&mut self) {
        if !self.mode_viewer.visible {
            self.molecule.vectors.clear();
            self.molecule.vector_scale = 1.0;
            return;
        }
        // Extract mode data while borrowing freq, then apply mutations after.
        let mode_info = self.find_freq_data_frame().and_then(|freq| {
            let idx = self.mode_viewer.current_mode;
            if idx < freq.modes.len() {
                let mode = &freq.modes[idx];
                let displacements = mode.displacements.clone();
                let imag = if mode.is_imaginary() { " (imaginary)" } else { "" };
                let msg = format!(
                    "Mode {}/{}: {:.1} cm-1{} | IR: {:.1} KM/mol",
                    idx + 1, freq.mode_count(), mode.frequency, imag, mode.ir_intensity,
                );
                Some((displacements, msg))
            } else {
                None
            }
        });
        if let Some((displacements, msg)) = mode_info {
            self.molecule.vectors = displacements;
            self.molecule.vector_scale = self.mode_viewer.scale;
            self.messages.info(&msg);
        } else if self.find_freq_data_frame().is_none() {
            self.messages.info("No frequency data available");
            self.mode_viewer.visible = false;
        }
    }

    pub fn handle_animation_tick(&mut self) {
        if !self.animation.active {
            return;
        }

        match self.animation.kind {
            AnimationKind::NormalMode => {
                let amplitude = self.animation.advance_phase();
                let mode_amp = self.config.animation_mode_amplitude;
                if let Some(ref eq_pos) = self.animation.equilibrium_positions {
                    let displacements = &self.molecule.vectors;
                    let scale = self.molecule.vector_scale;
                    for (i, atom) in self.molecule.atoms.iter_mut().enumerate() {
                        if let (Some(&(ex, ey, ez)), Some(&(dx, dy, dz))) =
                            (eq_pos.get(i), displacements.get(i))
                        {
                            atom.x = ex + dx * scale * mode_amp * amplitude;
                            atom.y = ey + dy * scale * mode_amp * amplitude;
                            atom.z = ez + dz * scale * mode_amp * amplitude;
                        }
                    }
                }
                self.needs_redraw = true;
            }
            AnimationKind::Trajectory => {
                if self.animation.advance_trajectory_tick() {
                    let next = self.animation.next_trajectory_frame(
                        self.current_frame,
                        self.trajectory.frame_count(),
                    );
                    self.go_to_frame(next);
                }
            }
        }
    }

    pub fn render(&mut self, canvas: &mut dyn Canvas) {
        canvas.clear(self.config.background);

        // Grid (behind everything)
        if self.show_grid {
            grid::draw_grid(canvas, &self.view, &self.config);
        }

        let mut zobjects = molecule_renderer::render(&self.molecule, &self.view, &self.config);

        if self.show_labels {
            for obj in &mut zobjects {
                if let ZObject::Atom { atom_index, label, .. } = obj {
                    let atom = &self.molecule.atoms[*atom_index];
                    *label = Some(format!("{}{}", atom.symbol, atom.index));
                }
            }
        }

        // Apply fog
        if self.fog.enabled {
            fog::apply_fog(&mut zobjects, self.config.background, self.fog.density);
        }

        molecule_renderer::draw_all(
            &zobjects, canvas, &self.config, self.view.scale,
            Some((&self.selection, self.config.selection_color)),
            self.effects_3d,
        );

        // Labels on top
        if self.show_labels {
            let zoom_ratio = self.view.scale / 100.0;
            let off_x = self.config.label_offset_x * zoom_ratio;
            let off_y = self.config.label_offset_y * zoom_ratio;
            let fs = self.config.label_font_size;
            let pad = self.config.label_padding;
            for obj in &zobjects {
                if let ZObject::Atom { cx, cy, label: Some(text), .. } = obj {
                    let (tw, th) = canvas.get_text_dimensions(text, fs);
                    let lx = cx + off_x;
                    let ly = cy + off_y;
                    canvas.draw_filled_rect(lx - pad, ly - th - pad, tw + 2.0 * pad, th + 2.0 * pad, self.config.label_bg_color);
                    canvas.draw_text(lx, ly, text, self.config.hud_color, fs);
                }
            }
        }

        // HUD
        let relative_energy_kcal = {
            let energies = self.trajectory.energy_trajectory(
                crate::chem::trajectory::EnergyUnit::KcalPerMol,
            );
            energies.get(self.current_frame).copied().flatten()
        };
        let hud_info = hud::HudInfo {
            frame: self.current_frame,
            total_frames: self.trajectory.frame_count(),
            atom_count: self.molecule.atoms.len(),
            bond_count: self.molecule.bonds.len(),
            scale: self.view.scale,
            energy: self.trajectory.energy(self.current_frame),
            relative_energy_kcal,
            show_hydrogens: self.show_hydrogens,
            show_axes: self.show_axes,
            show_grid: self.show_grid,
            effects_3d: self.effects_3d,
            fog: &self.fog,
            graph_mode: self.graph.mode,
            selection: &self.selection,
            mode_visible: self.mode_viewer.visible,
            mode_index: self.mode_viewer.current_mode,
            mode_scale: self.mode_viewer.scale,
            freq_data: self.find_freq_data_frame(),
            message_count: self.messages.len(),
            animation_active: self.animation.active,
            animation_kind: self.animation.kind,
            animation_speed: self.animation.speed,
            animation_direction: self.animation.direction,
        };
        hud::draw_hud(canvas, &hud_info, &self.config);

        // Messages
        self.messages.draw(canvas, &self.config);

        // Graph
        if self.trajectory.frame_count() > 1 {
            let graph_data = self.build_graph_data();
            if let Some((data, title, x_label, y_label)) = graph_data {
                let viewer = graph::GraphViewer {
                    data: &data,
                    current_frame: self.current_frame,
                    title: &title,
                    x_axis_label: &x_label,
                    y_axis_label: &y_label,
                    display: self.graph.display,
                };
                viewer.draw(canvas, &self.config);
            }
        }

        // Help overlay
        if self.show_help {
            draw_help(canvas);
        }

        canvas.flush();
        self.zobjects = zobjects;
    }
}

fn draw_help(canvas: &mut dyn Canvas) {
    let (_w, _h) = canvas.size();
    let c = Color::new(0, 255, 170); // SciFi green-cyan
    let x = 30.0;
    let mut y = 60.0;
    let lh = 16.0;

    // Semi-transparent background
    canvas.draw_filled_rect(0.0, 0.0, _w as f64, _h as f64, Color::new(8, 12, 20));

    let lines: &[(&str, Color)] = &[
        ("==================================== quickORTEP HELP ====================================", c),
        ("", c),
        ("NAVIGATION & VIEWING", c),
        ("  Rotation:          h/l => Y axis       j/k => X axis       u/o => Z axis", c),
        ("  Mouse Rotation:    Left drag => X/Y    Middle drag => Z", c),
        ("  Panning:           H/L => X axis       J/K => Y axis       Right drag => pan", c),
        ("  Zooming:           n/m => zoom in/out  Mouse wheel => zoom", c),
        ("  View Operations:   F => fit molecule   r => reset view     Shift+Dbl-Click => reset", c),
        ("", c),
        ("SELECTION & BOND EDITING", c),
        ("  Selection:         Left click => select      Shift+click => multi-select", c),
        ("  Bond Types:        b => cycle bond types     B => toggle bond on/off", c),
        ("  Bond Management:   P => toggle bond propagation across frames", c),
        ("                     c => clear all bond edits", c),
        ("  Visualization:     p => toggle energy/bond length plot", c),
        ("", c),
        ("DISPLAY OPTIONS", c),
        ("  Atom Display:      d => toggle hydrogens     3 => toggle 3D effects", c),
        ("                     # => toggle atom labels", c),
        ("  References:        g => toggle grid          a => toggle axes", c),
        ("  Fog Effects:       f => toggle fog           ( / ) => adjust fog density", c),
        ("  Theme Cycling:     C => cycle themes (Sci-Fi/Light/Dark/Matrix/Print)", c),
        ("", c),
        ("TRAJECTORY & NORMAL MODES", c),
        ("  Frame Navigation:  [ / ] => prev/next frame  { / } => first/last frame", c),
        ("                     = / - => highest/lowest energy frame", c),
        ("  Orientation:       t => std. orientation     T => std. orient. all frames", c),
        ("  Normal Modes:      v => toggle vectors       , / . => prev/next mode", c),
        ("                     < / > => scale mode vectors", c),
        ("", c),
        ("ANIMATION", c),
        ("  Playback:          Space => play/pause trajectory    V => play/pause vibration", c),
        ("  Speed:             1 => slow down    2 => speed up", c),
        ("  Amplitude:         4 => decrease     5 => increase", c),
        ("", c),
        ("EXPORT & FILE", c),
        ("  Export:            s => export SVG           x => export XYZ", c),
        ("                     w => export graph data", c),
        ("  File Operations:   R => reload current file", c),
        ("", c),
        ("GENERAL", c),
        ("  Help & Exit:       ? => toggle this help     q/Esc => quit", c),
        ("", c),
        ("=========================================================================================", c),
    ];

    for (text, color) in lines {
        canvas.draw_text(x, y, text, *color, 12.0);
        y += lh;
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

    // Create the application message channel and spawn the animation timer.
    let (sender, receiver) = mpsc::channel::<AppMessage>();
    let animation_control = crate::app_message::spawn_animation_timer(sender.clone(), app.config.animation_tick_rate);
    app.animation_control = Some(animation_control);

    app.render(&mut window);

    loop {
        let frame_start = Instant::now();

        while let Ok(Some(event)) = window.poll_event() {
            match event {
                Event::KeyPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    let keysym = window.keycode_to_keysym(e.detail, shift);
                    if let Some(cmd) = keyboard::keysym_to_command(
                        keysym, shift,
                        app.config.rotation_increment_deg,
                        app.config.pan_increment,
                        app.config.key_zoom_factor,
                    ) {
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
                        app.config.mouse_zoom_factor,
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
                    if let Some(cmd) = mouse::handle_motion(
                        &mut mouse_state, e.event_x, e.event_y,
                        app.config.mouse_rotation_sensitivity,
                    ) {
                        app.dispatch(cmd);
                    }
                }
                Event::Expose(_) => {
                    app.needs_redraw = true;
                }
                _ => {}
            }
        }

        // Drain the application message channel.
        while let Ok(msg) = receiver.try_recv() {
            match msg {
                AppMessage::AnimationTick => {
                    app.handle_animation_tick();
                }
                AppMessage::UserCommand(cmd) => {
                    if matches!(cmd, Command::Quit) {
                        return;
                    }
                    app.dispatch(cmd);
                }
            }
        }

        // Prune expired messages
        let had_messages = !app.messages.is_empty();
        app.messages.prune();
        if had_messages && app.messages.is_empty() {
            app.needs_redraw = true;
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

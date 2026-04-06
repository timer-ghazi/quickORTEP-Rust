mod dispatch;
mod render;
mod export;
mod frame_nav;
mod bond_ops;
mod mode_ops;
pub mod event_loop;

pub(super) use std::sync::mpsc;
pub(super) use std::time::{Duration, Instant};

pub(super) use crate::animation::{AnimationKind, AnimationState};
pub(super) use crate::app_message::{AnimationControl, AppMessage};
pub(super) use crate::backend::x11::X11Backend;
pub(super) use crate::chem::bond_detection;
pub(super) use crate::chem::geometry;
pub(super) use crate::chem::molecule::Molecule;
pub(super) use crate::chem::nci;
pub(super) use crate::chem::orientation;
pub(super) use crate::chem::trajectory::Trajectory;
pub(super) use crate::command::{Axis, Command};
pub(super) use crate::input::keyboard;
pub(super) use crate::input::mouse::{self, MouseState};
pub(super) use crate::render::canvas::Canvas;
pub(super) use crate::render::color::Color;
pub(super) use crate::render::svg::SvgCanvas;
pub(super) use crate::render::config::RenderConfig;
pub(super) use crate::render::molecule_renderer;
pub(super) use crate::render::ortep::OrtepMolecule;
pub(super) use crate::render::projection::ViewState;
pub(super) use crate::render::zobjects::ZObject;
pub(super) use crate::render::effects::Effects3DMode;
pub(super) use crate::render::fog::{self, FogState};
pub(super) use crate::chem::normal_modes::FrequencyData;
pub(super) use crate::ui::bond_edit::{BondEdit, BondEditTracker};
pub(super) use crate::ui::graph::{self, GraphMode, GraphState};
pub(super) use crate::ui::hud;
pub(super) use crate::ui::message::MessagePanel;
pub(super) use crate::ui::selection::{self, HitResult, SelectionState};
pub(super) use crate::render::grid;
#[allow(unused_imports)]
pub(super) use crate::render::axes;

pub(super) use x11rb::protocol::xproto::*;
pub(super) use x11rb::protocol::Event;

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
}

pub(super) fn fit_view(molecule: &OrtepMolecule, view: &mut ViewState, width: u32, height: u32) {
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

pub(super) fn strip_hydrogens(mol: &mut Molecule) {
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

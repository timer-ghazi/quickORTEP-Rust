mod dispatch;
mod render;
mod export;
mod frame_nav;
mod bond_ops;
mod manip_ops;
mod mode_ops;
pub mod event_loop;

pub(super) use std::sync::mpsc;
pub(super) use std::time::{Duration, Instant};

pub(super) use crate::animation::{AnimationKind, AnimationState};
pub(super) use crate::app_message::{AnimationControl, AppMessage};
pub(super) use crate::backend::x11::X11Backend;
pub(super) use crate::chem::geometry;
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
pub(super) use crate::ui::bond_edit::BondEdit;
pub(super) use crate::ui::bond_manip::{self, BondManipState};
pub(super) use crate::ui::graph::{self, GraphMode, GraphState};
pub(super) use crate::ui::hud;
pub(super) use crate::ui::message::MessagePanel;
pub(super) use crate::ui::selection::{self, HitResult, SelectionState};
pub(super) use crate::render::grid;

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

pub struct AppState {
    pub doc: crate::document::Document,
    pub snapshot: OrtepMolecule,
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
    pub manip: Option<BondManipState>,
    /// Atoms drawn dimmed (0-based), kept across frames (`z`, `Z`).
    pub dimmed_atoms: std::collections::BTreeSet<usize>,
    pub zobjects: Vec<ZObject>,
    pub needs_redraw: bool,
    pub file_path: String,
    pub animation: AnimationState,
    pub animation_control: Option<AnimationControl>,
}

impl AppState {
    pub fn new(
        trajectory: Trajectory,
        file_path: &str,
        config: RenderConfig,
    ) -> Result<Self, String> {
        let frame_count = trajectory.frame_count();
        let last_frame = if frame_count > 0 { frame_count - 1 } else { 0 };

        let doc = crate::document::Document::new(trajectory, last_frame)?;
        let snapshot = doc.snapshot(true);

        let mut view = ViewState::new(config.window_width, config.window_height);
        fit_view(&snapshot, &mut view, config.window_width, config.window_height);

        let mut messages = MessagePanel::new_with_max(config.messages_max);
        messages.info(&format!(
            "Loaded {} ({} atoms, {} frames)",
            std::path::Path::new(file_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(file_path),
            snapshot.atoms.len(),
            doc.frame_count(),
        ));

        let fog_density = config.fog_density;
        let animation = {
            let mut anim = AnimationState::default();
            anim.speed = config.animation_default_speed;
            anim
        };

        Ok(Self {
            doc,
            snapshot,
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
            manip: None,
            dimmed_atoms: std::collections::BTreeSet::new(),
            zobjects: Vec::new(),
            needs_redraw: true,
            file_path: file_path.to_string(),
            animation,
            animation_control: None,
        })
    }

    pub(crate) fn refresh_snapshot(&mut self) {
        self.snapshot = self.doc.snapshot(self.show_hydrogens);
        self.apply_dimming();
    }

    /// Mark the snapshot's atoms that are in `dimmed_atoms`.
    pub(crate) fn apply_dimming(&mut self) {
        for (i, atom) in self.snapshot.atoms.iter_mut().enumerate() {
            atom.dimmed = self.dimmed_atoms.contains(&i);
        }
    }

    /// Drawn atoms that are dimmed (hidden hydrogens are not counted).
    pub fn dimmed_drawn_count(&self) -> usize {
        self.snapshot.atoms.iter().filter(|a| a.visible && a.dimmed).count()
    }

    /// The selected atoms, with both atoms of every selected bond (0-based).
    pub(crate) fn selected_atom_set(&self) -> std::collections::BTreeSet<usize> {
        let mut atoms: std::collections::BTreeSet<usize> = self.selection.selected_atoms.iter().copied().collect();
        for &(i, j) in &self.selection.selected_bonds {
            atoms.insert(i);
            atoms.insert(j);
        }
        atoms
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


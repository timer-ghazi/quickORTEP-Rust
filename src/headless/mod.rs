//! Headless (no-display) rendering: `quickortep render` and `quickortep info`.
//!
//! The contract (flags, conventions, JSON shapes, exit codes) is
//! `docs/headless-render.md`. This module never touches X11. Everything that
//! decides how a molecule looks is the viewer's shared code
//! (`render::molecule_renderer`, `render::fog`, `render::effects`, the
//! config and themes); this module only chooses the view, the scale and the
//! canvas, and writes the results.
//!
//! Library use: fill a [`RenderRequest`] and call [`render`] (writes the
//! files) or [`compose`] (in memory: SVG strings, layout and summary).

pub mod cli;
pub mod config;
pub mod error;
pub mod layout;
pub mod mesh;
pub mod orient;
pub mod output;
pub mod scene;
pub mod surface;
pub mod syntax;
pub mod write;

use std::path::PathBuf;

use nalgebra::Matrix3;

use crate::render::config::RenderConfig;
use crate::render::effects::Effects3DMode;
use crate::render::molecule_renderer;
use crate::render::ortep::BondKind;
use crate::render::svg::SvgCanvas;
use crate::render::canvas::Canvas;
use crate::render::zobjects::ZObject;

pub use error::HeadlessError;
use layout::{Placement, Scene, Style};
use orient::V3;
use output::{
    BondCounts, Info, InfoAtom, InfoBond, InfoEnergies, InfoFrequencies, InfoImaginary, Meta, MetaAtom,
    MetaBond, MetaSurfacePoint, OutputEntry, RenderEntry, Summary, SurfaceEntry,
};
use scene::{DrawOptions, Loader, Structure};
use surface::{Surface, SurfaceOptions};
use syntax::{Axis, AtomList, Dims, FrameSpec, InputSpec, OutputFormat, OutputTemplate};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Base view of the reference structure.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewSpec {
    /// Principal axes of the heavy atoms.
    Auto,
    /// The file's own axes.
    File,
    /// Row-major rotation, `camera = M * (r - centre)`.
    Matrix([f64; 9]),
    /// Best plane through these atoms (1-based), first -> second pointing right.
    Plane(Vec<usize>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasMode {
    /// Fit every structure in `WxH`, then crop each canvas to its content.
    Fit(Dims),
    /// Exact canvas for every output, content centred.
    Size(Dims),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PngSize {
    /// Pixels per SVG unit.
    Scale(f64),
    /// Width in pixels.
    Width(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Print,
    Light,
    Dark,
    Scifi,
    Matrix,
    /// The config file's `[theme]` table (the viewer's own look).
    Config,
}

impl ThemeChoice {
    pub fn name(self) -> &'static str {
        match self {
            ThemeChoice::Print => "print",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Scifi => "scifi",
            ThemeChoice::Matrix => "matrix",
            ThemeChoice::Config => "config",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigChoice {
    /// The viewer's search: ./quickortep.toml, ~/.config/quickortep/config.toml, next to the binary.
    Search,
    File(PathBuf),
    /// Built-in defaults only.
    Disabled,
}

/// Everything `quickortep render` can be asked to do.
#[derive(Debug, Clone)]
pub struct RenderRequest {
    pub inputs: Vec<InputSpec>,
    /// Frame for inputs without `@SPEC`.
    pub default_frame: FrameSpec,
    pub outputs: Vec<OutputTemplate>,
    pub meta: Option<OutputTemplate>,
    pub png: PngSize,
    pub transparent: bool,
    pub canvas: CanvasMode,
    /// Fixed scale in px/Angstrom instead of fitting.
    pub scale: Option<f64>,
    pub pad: f64,
    /// 1-based atoms whose centroid is put at the centre of a `Size` canvas
    /// (a zoomed detail, with `scale`); `None`: the drawing is centred.
    pub center_atoms: Option<AtomList>,
    pub view: ViewSpec,
    pub rotations: Vec<(Axis, f64)>,
    /// 1-based input position of the reference structure.
    pub reference: usize,
    /// 1-based atoms used for superposition (all if `None`).
    pub align_atoms: Option<AtomList>,
    pub no_align: bool,
    pub draw: DrawOptions,
    pub theme: ThemeChoice,
    pub config: ConfigChoice,
    /// `None`: no fog; `Some(None)`: configured density; `Some(Some(d))`: density d.
    pub fog: Option<Option<f64>>,
    /// `--dim-strength`; `None`: the configured strength.
    pub dim_strength: Option<f64>,
    pub effects: Effects3DMode,
    /// `--surface...`: a point-cloud surface drawn with the molecule.
    pub surface: SurfaceOptions,
}

impl Default for RenderRequest {
    fn default() -> Self {
        Self {
            inputs: Vec::new(),
            default_frame: FrameSpec::Last,
            outputs: Vec::new(),
            meta: None,
            png: PngSize::Scale(2.0),
            transparent: false,
            canvas: CanvasMode::Fit(Dims { w: 800, h: 800 }),
            scale: None,
            pad: 16.0,
            center_atoms: None,
            view: ViewSpec::Auto,
            rotations: Vec::new(),
            reference: 1,
            align_atoms: None,
            no_align: false,
            draw: DrawOptions::default(),
            theme: ThemeChoice::Print,
            config: ConfigChoice::Search,
            fog: None,
            dim_strength: None,
            effects: Effects3DMode::Off,
            surface: SurfaceOptions::default(),
        }
    }
}

/// One planned output file of a figure.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedOutput {
    pub path: String,
    pub format: OutputFormat,
    /// PNG pixel size and pixels per SVG unit.
    pub png: Option<([u32; 2], f64)>,
}

/// One rendered structure, in memory.
#[derive(Debug, Clone)]
pub struct Figure {
    pub svg: String,
    /// Background colour of the canvas (`None` with `--transparent`).
    pub background: Option<crate::render::color::Color>,
    pub meta: Meta,
    pub outputs: Vec<PlannedOutput>,
    pub meta_path: Option<String>,
}

/// Result of [`compose`]: the figures and the summary that [`render`] prints.
#[derive(Debug, Clone)]
pub struct Composition {
    pub figures: Vec<Figure>,
    pub summary: Summary,
    /// The config file that was read, if any (no output may replace it).
    pub config_path: Option<std::path::PathBuf>,
}

fn kind_name(kind: BondKind) -> &'static str {
    match kind {
        BondKind::Covalent => "covalent",
        BondKind::Ts => "ts",
        BondKind::Nci => "nci",
        BondKind::Distance => "distance",
    }
}

fn heavy_or_all(s: &Structure) -> Vec<V3> {
    let heavy: Vec<V3> = s
        .positions
        .iter()
        .zip(&s.symbols)
        .filter(|(_, sym)| sym.as_str() != "H")
        .map(|(p, _)| *p)
        .collect();
    if heavy.len() >= 3 {
        heavy
    } else {
        s.positions.clone()
    }
}

/// The base view by the request's rule, plus rotations, for one structure.
fn own_view(req: &RenderRequest, s: &Structure) -> Result<Matrix3<f64>, HeadlessError> {
    let base = match &req.view {
        ViewSpec::Auto => orient::auto_view(&heavy_or_all(s)),
        ViewSpec::File => Matrix3::identity(),
        ViewSpec::Matrix(m) => Matrix3::from_row_slice(m),
        ViewSpec::Plane(atoms) => {
            let n = s.positions.len();
            if let Some(&bad) = atoms.iter().find(|&&a| a == 0 || a > n) {
                return Err(HeadlessError::usage(format!(
                    "--plane: atom {} out of range ('{}' has {} atoms: 1-{})",
                    bad, s.input, n, n
                )));
            }
            let idx: Vec<usize> = atoms.iter().map(|a| a - 1).collect();
            orient::plane_view(&s.positions, &idx)
                .map_err(|e| HeadlessError::usage(format!("{} ('{}')", e, s.label())))?
        }
    };
    Ok(orient::apply_rotations(base, &req.rotations))
}

/// View matrix of every structure, with (aligned_to, rmsd) where superposed.
#[allow(clippy::type_complexity)]
fn views(
    req: &RenderRequest,
    structures: &[Structure],
    warnings: &mut Vec<String>,
) -> Result<Vec<(Matrix3<f64>, Option<usize>, Option<f64>)>, HeadlessError> {
    let r = req.reference - 1;
    let reference = &structures[r];
    let m_ref = own_view(req, reference)?;
    let fit_atoms: Vec<usize> = match &req.align_atoms {
        Some(list) => {
            let n = reference.positions.len();
            if let Some(bad) = list.max().filter(|&m| m > n) {
                return Err(HeadlessError::usage(format!(
                    "--align-atoms: atom {} out of range (reference '{}' has {} atoms: 1-{})",
                    bad, reference.input, n, n
                )));
            }
            let atoms = list.atoms(n);
            if atoms.len() < 3 {
                return Err(HeadlessError::usage(format!(
                    "--align-atoms needs at least 3 different atoms for a superposition, got {}",
                    atoms.len()
                )));
            }
            atoms.iter().map(|a| a - 1).collect()
        }
        None => (0..reference.positions.len()).collect(),
    };
    let mut out = Vec::with_capacity(structures.len());
    for (k, s) in structures.iter().enumerate() {
        if k == r {
            out.push((m_ref, None, None));
            continue;
        }
        if s.symbols == reference.symbols {
            if req.no_align {
                out.push((m_ref, None, None));
            } else {
                let mobile: Vec<V3> = fit_atoms.iter().map(|&i| s.positions[i]).collect();
                let target: Vec<V3> = fit_atoms.iter().map(|&i| reference.positions[i]).collect();
                let (rot, rmsd) = orient::kabsch(&mobile, &target);
                out.push((m_ref * rot, Some(req.reference), Some(output::round(rmsd, 4))));
            }
        } else {
            warnings.push(format!(
                "input {} ('{}') does not have the same atoms in the same order as the reference (input {}, '{}'); it is drawn in its own view, not superposed",
                k + 1,
                s.label(),
                req.reference,
                reference.label()
            ));
            out.push((own_view(req, s)?, None, None));
        }
    }
    Ok(out)
}

/// Apply the view: camera coordinates (right-handed) for every atom, and the
/// renderer-frame scene. A surface goes through the same matrix and the same
/// origin as the atoms (`Surface::cloud`).
fn make_scene(
    s: &Structure,
    m: &Matrix3<f64>,
    mode_scale: f64,
    surface: Option<(&Surface, Option<f64>, crate::render::surface::SurfaceSide)>,
) -> (Scene, Vec<V3>) {
    let centre = orient::centroid(&s.positions);
    let camera: Vec<V3> = s.positions.iter().map(|p| m * (p - centre)).collect();
    let mut molecule = s.molecule.clone();
    for (atom, cam) in molecule.atoms.iter_mut().zip(&camera) {
        let p = orient::camera_to_renderer(*cam);
        atom.x = p.x;
        atom.y = p.y;
        atom.z = p.z;
    }
    if let Some(vectors) = &s.vectors {
        molecule.vectors = vectors
            .iter()
            .map(|d| {
                let v = orient::camera_to_renderer(m * d);
                (v.x, v.y, v.z)
            })
            .collect();
        molecule.vector_scale = mode_scale;
    }
    let surface = surface.map(|(sf, value_scale, side)| sf.cloud(m, &centre, value_scale, side));
    let scene = Scene { molecule, labels: s.labels.clone(), selection: s.selection.clone(), surface };
    (scene, camera)
}

/// A number for a message: plain, or in scientific notation when extreme.
fn fmt_num(v: f64) -> String {
    if v != 0.0 && v.is_finite() && !(1e-4..1e6).contains(&v.abs()) {
        format!("{:e}", v)
    } else {
        format!("{}", v)
    }
}

fn validate(req: &RenderRequest) -> Result<(), HeadlessError> {
    if req.inputs.is_empty() {
        return Err(HeadlessError::usage("no input files given"));
    }
    if req.reference == 0 || req.reference > req.inputs.len() {
        return Err(HeadlessError::usage(format!(
            "--ref {}: out of range ({} input{} given: 1-{})",
            req.reference,
            req.inputs.len(),
            if req.inputs.len() == 1 { "" } else { "s" },
            req.inputs.len()
        )));
    }
    let n_inputs = req.inputs.len();
    for b in &req.draw.bonds {
        if let Some(bad) = b.inputs.iter().flatten().find(|&&k| k == 0 || k > n_inputs) {
            return Err(HeadlessError::usage(format!(
                "--bond {}-{}@{}: input {} out of range ({} input{} given: 1-{})",
                b.i,
                b.j,
                bad,
                bad,
                n_inputs,
                if n_inputs == 1 { "" } else { "s" },
                n_inputs
            )));
        }
    }
    for (flag, lists) in [("--dim", &req.draw.dim), ("--focus", &req.draw.focus)] {
        for l in lists {
            if let Some(bad) = l.inputs.iter().flatten().find(|&&k| k == 0 || k > n_inputs) {
                return Err(HeadlessError::usage(format!(
                    "{} {}: input {} out of range ({} input{} given: 1-{})",
                    flag,
                    l.text,
                    bad,
                    n_inputs,
                    if n_inputs == 1 { "" } else { "s" },
                    n_inputs
                )));
            }
        }
    }
    if let Some(f) = req.dim_strength {
        if !(f.is_finite() && (0.0..=1.0).contains(&f)) {
            return Err(HeadlessError::usage(format!(
                "--dim-strength {}: must be a number from 0 to 1 (0 = not dimmed, 1 = the background colour)",
                f
            )));
        }
        if !req.draw.dimming() {
            return Err(HeadlessError::usage(
                "--dim-strength needs --dim LIST or --focus LIST (the atoms to dim)",
            ));
        }
    }
    if !(req.pad.is_finite() && (0.0..=MAX_PAD).contains(&req.pad)) {
        return Err(HeadlessError::usage(format!("--pad {}: must be a number from 0 to {} (px)", req.pad, MAX_PAD)));
    }
    if let Some(s) = req.scale {
        if !(s.is_finite() && s > 0.0 && s <= layout::MAX_SCALE) {
            return Err(HeadlessError::usage(format!(
                "--scale {}: must be a number > 0 and at most {} (px per Angstrom)",
                fmt_num(s),
                layout::MAX_SCALE
            )));
        }
    }
    let (CanvasMode::Fit(d) | CanvasMode::Size(d)) = req.canvas;
    for side in [d.w, d.h] {
        if !(syntax::MIN_CANVAS_SIDE..=syntax::MAX_CANVAS_SIDE).contains(&side) {
            return Err(HeadlessError::usage(format!(
                "canvas {}x{}: each side must be {} to {} px",
                d.w,
                d.h,
                syntax::MIN_CANVAS_SIDE,
                syntax::MAX_CANVAS_SIDE
            )));
        }
    }
    match req.png {
        PngSize::Scale(f) if !(f.is_finite() && f > 0.0) => {
            return Err(HeadlessError::usage(format!("--png-scale {}: must be a number > 0", f)))
        }
        PngSize::Width(w) if !(1..=MAX_PNG_SIDE).contains(&w) => {
            return Err(HeadlessError::usage(format!("--png-width {}: must be 1 to {} px", w, MAX_PNG_SIDE)))
        }
        _ => {}
    }
    let ms = req.draw.mode_scale;
    if !(ms.is_finite() && ms != 0.0 && ms.abs() <= scene::MAX_MODE_SCALE) {
        return Err(HeadlessError::usage(format!(
            "--mode-scale {}: its magnitude must be greater than 0 and at most {} (negative reverses the arrows)",
            fmt_num(ms),
            scene::MAX_MODE_SCALE
        )));
    }
    if let Some(Some(d)) = req.fog {
        if !(d.is_finite() && d >= 0.0) {
            return Err(HeadlessError::usage(format!("--fog {}: density must be a number >= 0", d)));
        }
    }
    if let ViewSpec::Matrix(m) = &req.view {
        orient::check_proper_rotation(&Matrix3::from_row_slice(m)).map_err(HeadlessError::usage)?;
    }
    if let ViewSpec::Plane(atoms) = &req.view {
        if atoms.len() < 3 {
            return Err(HeadlessError::usage(format!(
                "--plane needs at least 3 atoms (I,J,K[,...]), got {}",
                atoms.len()
            )));
        }
    }
    if let Some(list) = &req.center_atoms {
        if list.is_empty() {
            return Err(HeadlessError::usage("--center-atoms needs at least one atom"));
        }
        if !matches!(req.canvas, CanvasMode::Size(_)) {
            return Err(HeadlessError::usage(
                "--center-atoms needs --size WxH (the canvas whose centre the atoms are put at); add --scale S to zoom in",
            ));
        }
    }
    req.surface.validate(n_inputs)?;
    Ok(())
}

/// A group name as JSON: a number where it is a whole number, else the text.
fn group_json(group: Option<&str>) -> serde_json::Value {
    match group {
        None => serde_json::Value::Null,
        Some(g) => g.parse::<i64>().map(serde_json::Value::from).unwrap_or_else(|_| serde_json::Value::from(g)),
    }
}

/// Largest `--pad` (px).
pub const MAX_PAD: f64 = 5000.0;
/// Largest side of a PNG (px).
pub const MAX_PNG_SIDE: u32 = 30000;

fn png_size(png: PngSize, width: u32, height: u32) -> ([u32; 2], f64) {
    match png {
        PngSize::Scale(f) => {
            let w = ((width as f64 * f).round() as u32).max(1);
            let h = ((height as f64 * f).round() as u32).max(1);
            ([w, h], f)
        }
        PngSize::Width(n) => {
            let f = n as f64 / width as f64;
            let h = ((height as f64 * f).round() as u32).max(1);
            ([n, h], f)
        }
    }
}

/// Pixel geometry of every atom (drawn or not) from the renderer itself: the
/// scene is rendered once more with all atoms visible and nothing else.
fn atom_pixels(scene: &Scene, view: &crate::render::projection::ViewState, config: &RenderConfig) -> Vec<(f64, f64, f64)> {
    let mut all = scene.molecule.clone();
    for a in &mut all.atoms {
        a.visible = true;
    }
    all.bonds.clear();
    all.vectors.clear();
    let mut px = vec![(0.0, 0.0, 0.0); all.atoms.len()];
    for obj in molecule_renderer::render(&all, view, config) {
        if let ZObject::Atom { cx, cy, radius, atom_index, .. } = obj {
            px[atom_index] = (cx, cy, radius);
        }
    }
    px
}

/// Gaps (radians) closer than this count as equal when choosing the largest.
const GAP_TIE: f64 = 1e-9;

/// Per atom, a hint for where its label fits (unit vector, pixel coordinates,
/// y down): the bisector of the largest angle between its drawn bonds as seen
/// in the picture (one bond: straight opposite it; equal largest gaps: the
/// bisector closest to "up"); with no drawn bond (or only bonds seen end-on),
/// away from the centroid of the drawn atoms; otherwise straight up, [0, -1].
fn label_dirs(px: &[(f64, f64, f64)], drawn: &[bool], bonds: &[crate::render::ortep::Bond]) -> Vec<[f64; 2]> {
    use std::f64::consts::{PI, TAU};
    let drawn_pts: Vec<(f64, f64)> = (0..px.len()).filter(|&i| drawn[i]).map(|i| (px[i].0, px[i].1)).collect();
    let centroid = (!drawn_pts.is_empty()).then(|| {
        let n = drawn_pts.len() as f64;
        (drawn_pts.iter().map(|p| p.0).sum::<f64>() / n, drawn_pts.iter().map(|p| p.1).sum::<f64>() / n)
    });
    // angular distance from "up" (-pi/2 in y-down pixel coordinates)
    let from_up = |a: f64| {
        let d = (a + PI / 2.0).rem_euclid(TAU);
        d.min(TAU - d)
    };
    (0..px.len())
        .map(|i| {
            let mut angles: Vec<f64> = bonds
                .iter()
                .filter(|b| b.atom1 == i || b.atom2 == i)
                .map(|b| if b.atom1 == i { b.atom2 } else { b.atom1 })
                .filter_map(|o| {
                    let (dx, dy) = (px[o].0 - px[i].0, px[o].1 - px[i].1);
                    (dx.hypot(dy) > 1e-9).then(|| dy.atan2(dx))
                })
                .collect();
            if !angles.is_empty() {
                angles.sort_by(|a, b| a.total_cmp(b));
                let n = angles.len();
                let gaps: Vec<(f64, f64)> = (0..n)
                    .map(|k| {
                        let start = angles[k];
                        let gap = if k + 1 < n { angles[k + 1] - start } else { angles[0] + TAU - start };
                        (gap, start + gap / 2.0)
                    })
                    .collect();
                let largest = gaps.iter().map(|g| g.0).fold(0.0, f64::max);
                let bisector = gaps
                    .iter()
                    .filter(|g| g.0 >= largest - GAP_TIE)
                    .map(|g| g.1)
                    .min_by(|a, b| from_up(*a).total_cmp(&from_up(*b)))
                    .unwrap_or(-PI / 2.0);
                let (sin, cos) = bisector.sin_cos();
                return [cos + 0.0, sin + 0.0];
            }
            if let Some((cx, cy)) = centroid {
                let (dx, dy) = (px[i].0 - cx, px[i].1 - cy);
                let len = dx.hypot(dy);
                if len > 1e-6 {
                    return [dx / len, dy / len];
                }
            }
            [0.0, -1.0]
        })
        .collect()
}

/// Per atom, the pixel position of the tip of its own normal-mode arrow,
/// projected exactly as the renderer projects the shaft end; None where the
/// renderer draws no arrow (hidden atom, or too short: `vector_is_drawn`).
fn vector_tips(scene: &Scene, view: &crate::render::projection::ViewState) -> Vec<Option<(f64, f64)>> {
    let m = &scene.molecule;
    if m.vectors.len() != m.atoms.len() {
        return vec![None; m.atoms.len()];
    }
    let s = m.vector_scale;
    m.atoms
        .iter()
        .zip(&m.vectors)
        .map(|(a, &(dx, dy, dz))| {
            if !a.visible || !molecule_renderer::vector_is_drawn((dx, dy, dz), s) {
                return None;
            }
            let p = crate::render::projection::project_point(a.x + dx * s, a.y + dy * s, a.z + dz * s, view);
            Some((p.screen_x, p.screen_y))
        })
        .collect()
}

/// Build every figure in memory. Reads inputs and the config file; writes nothing.
pub fn compose(req: &RenderRequest) -> Result<Composition, HeadlessError> {
    validate(req)?;
    let loaded = config::load(&req.config)?;
    let mut warnings = loaded.warnings;
    let config_report = loaded.report;
    let config_path = loaded.path;
    let mut config = config::render_config(loaded.file, req.theme, &mut warnings);
    surface::apply_style(&mut config.surface, &req.surface.style)?;
    if let Some(f) = req.dim_strength {
        config.dim_strength = f;
    }
    let style = Style {
        fog: req.fog.map(|d| d.unwrap_or(config.fog_density)),
        effects: req.effects,
    };

    let mut loader = Loader::new();
    let mut structures = Vec::with_capacity(req.inputs.len());
    for (k, input) in req.inputs.iter().enumerate() {
        let spec = input.frame.unwrap_or(req.default_frame);
        let s = scene::build_structure(&mut loader, k + 1, &input.path, spec, &req.draw)?;
        warnings.extend(s.warnings.iter().cloned());
        structures.push(s);
    }

    // ── surfaces: one points file per input, read in the frame of its structure ──
    let mut surfaces: Vec<Option<Surface>> = Vec::with_capacity(structures.len());
    for s in &structures {
        let surface = match req.surface.file_for(s.position) {
            Some(spec) => Some(Surface::load(
                &spec.path,
                s.position,
                &s.input,
                &s.positions,
                &req.surface,
                config.surface.wire_cutoff,
                &mut warnings,
            )?),
            None => None,
        };
        surfaces.push(surface);
    }
    // one value scale for every surface of the call
    let surface_value_scale = req.surface.value.as_ref().map(|_| {
        req.surface
            .value_max
            .unwrap_or_else(|| surfaces.iter().flatten().filter_map(|s| s.largest_value()).fold(0.0, f64::max))
    });
    if let (Some(limit), Some(scale)) = (req.surface.value_max, surface_value_scale) {
        for (s, sf) in structures.iter().zip(&surfaces) {
            let above = sf.iter().flat_map(|sf| sf.values.iter().flatten()).filter(|v| v.abs() > scale).count();
            if above > 0 {
                warnings.push(format!(
                    "input {} ('{}'): {} point{} of the surface exceed --surface-value-max {}; their dots have the largest size",
                    s.position,
                    s.label(),
                    above,
                    if above == 1 { "" } else { "s" },
                    limit
                ));
            }
        }
    }
    if let Some(list) = &req.center_atoms {
        for s in &structures {
            let n = s.positions.len();
            if let Some(bad) = list.max().filter(|&m| m > n) {
                return Err(HeadlessError::usage(format!(
                    "--center-atoms: atom {} out of range ('{}' has {} atoms: 1-{})",
                    bad, s.input, n, n
                )));
            }
        }
    }

    let views = views(req, &structures, &mut warnings)?;
    let scenes: Vec<(Scene, Vec<V3>)> = structures
        .iter()
        .zip(&views)
        .zip(&surfaces)
        .map(|((s, (m, _, _)), sf)| {
            let surface = sf.as_ref().map(|sf| (sf, surface_value_scale, req.surface.side));
            make_scene(s, m, req.draw.mode_scale, surface)
        })
        .collect();

    let scale = match (req.scale, req.canvas) {
        (Some(s), _) => s,
        (None, CanvasMode::Fit(d)) | (None, CanvasMode::Size(d)) => {
            let refs: Vec<&Scene> = scenes.iter().map(|(s, _)| s).collect();
            layout::fit_scale(&refs, &config, &style, d.w as f64, d.h as f64, req.pad).map_err(|k| {
                HeadlessError::usage(format!(
                    "input {} ('{}') does not fit in {}x{} with --pad {} even at the smallest scale; use a larger canvas or a smaller --pad",
                    k + 1,
                    structures[k].label(),
                    d.w,
                    d.h,
                    req.pad
                ))
            })?
        }
    };

    let mut figures = Vec::with_capacity(structures.len());
    let mut entries = Vec::with_capacity(structures.len());
    for (k, ((s, (scene, camera)), (m, aligned_to, rmsd))) in structures.iter().zip(&scenes).zip(&views).enumerate() {
        let bbox = layout::measure(scene, &config, &style, scale);
        let needed = (bbox.width() + 2.0 * req.pad, bbox.height() + 2.0 * req.pad);
        let limit = syntax::MAX_CANVAS_SIDE as f64;
        if !(needed.0.is_finite() && needed.1.is_finite() && bbox.min_x.is_finite() && bbox.min_y.is_finite()) {
            return Err(HeadlessError::usage(format!(
                "input {} ('{}'): the drawing has no finite size at scale {}; lower --mode-scale or --scale",
                k + 1,
                s.label(),
                scale
            )));
        }
        if matches!(req.canvas, CanvasMode::Fit(_)) && (needed.0 > limit || needed.1 > limit) {
            return Err(HeadlessError::usage(format!(
                "input {} ('{}'): the canvas would be {:.0}x{:.0} px at scale {}; each side may be at most {} px: lower --scale or --mode-scale, or let --fit choose the scale",
                k + 1,
                s.label(),
                needed.0.ceil(),
                needed.1.ceil(),
                scale,
                syntax::MAX_CANVAS_SIDE
            )));
        }
        let place: Placement = match (req.canvas, &req.center_atoms) {
            (CanvasMode::Fit(_), _) => layout::place_tight(&bbox, req.pad),
            // a detail: the centroid of the listed atoms at the centre of the canvas;
            // what does not fit is meant to be cut off
            (CanvasMode::Size(d), Some(list)) => {
                let atoms = list.atoms(s.positions.len());
                let n = atoms.len() as f64;
                let (cx, cy) = atoms.iter().fold((0.0, 0.0), |(x, y), &a| {
                    let atom = &scene.molecule.atoms[a - 1];
                    (x + atom.x, y + atom.y)
                });
                Placement {
                    width: d.w,
                    height: d.h,
                    offset_x: d.w as f64 / 2.0 - cx / n * scale,
                    offset_y: d.h as f64 / 2.0 - cy / n * scale,
                }
            }
            (CanvasMode::Size(d), None) => {
                if bbox.width() > d.w as f64 || bbox.height() > d.h as f64 {
                    warnings.push(format!(
                        "input {} ('{}'): the drawing ({:.0}x{:.0}) at --scale {} overflows the {}x{} canvas and is clipped",
                        k + 1,
                        s.label(),
                        bbox.width(),
                        bbox.height(),
                        scale,
                        d.w,
                        d.h
                    ));
                }
                layout::place_centred(&bbox, d.w, d.h)
            }
        };
        let view = layout::view_state(scale, place.offset_x, place.offset_y);

        let mut svg = SvgCanvas::new(place.width, place.height);
        if !req.transparent {
            svg.clear(config.background);
        }
        layout::draw_scene(scene, &view, &config, &style, &mut svg);
        svg.flush();
        let svg_string = svg.to_svg_string();

        // outputs
        let frame1 = s.frame + 1;
        let mut planned = Vec::new();
        for t in &req.outputs {
            let path = t.expand(s.position, &s.name, frame1);
            let format = syntax::output_format(&path).map_err(HeadlessError::usage)?;
            let png = (format == OutputFormat::Png).then(|| png_size(req.png, place.width, place.height));
            planned.push(PlannedOutput { path, format, png });
        }
        let meta_path = req.meta.as_ref().map(|t| t.expand(s.position, &s.name, frame1));
        for o in &planned {
            let too_big = |px: &[u32; 2]| {
                px[0] > MAX_PNG_SIDE || px[1] > MAX_PNG_SIDE || (px[0] as u64) * (px[1] as u64) > output::MAX_PNG_PIXELS
            };
            if let Some((px, _)) = o.png.filter(|(px, _)| too_big(px)) {
                return Err(HeadlessError::usage(format!(
                    "-o {}: the PNG would be {}x{} px; each side must be at most {} and the area at most {} pixels (lower --png-scale or --png-width)",
                    o.path,
                    px[0],
                    px[1],
                    MAX_PNG_SIDE,
                    output::MAX_PNG_PIXELS
                )));
            }
        }
        // layout JSON
        let px = atom_pixels(scene, &view, &config);
        let drawn: Vec<bool> = scene.molecule.atoms.iter().map(|a| a.visible).collect();
        let dirs = label_dirs(&px, &drawn, &scene.molecule.bonds);
        let tips = req.draw.mode.map(|_| vector_tips(scene, &view));
        let meta_atoms: Vec<MetaAtom> = (0..s.positions.len())
            .map(|i| MetaAtom {
                index: i + 1,
                element: s.symbols[i].clone(),
                drawn: scene.molecule.atoms[i].visible,
                dimmed: req.draw.dimming().then(|| scene.molecule.atoms[i].visible && scene.molecule.atoms[i].dimmed),
                x: output::round(px[i].0, 2),
                y: output::round(px[i].1, 2),
                r: output::round(px[i].2, 2),
                depth: output::round(camera[i].z, 4),
                label_dir: [output::round(dirs[i][0], 4), output::round(dirs[i][1], 4)],
                vector_tip: tips.as_ref().map(|t| t[i].map(|(x, y)| [output::round(x, 2), output::round(y, 2)])),
            })
            .collect();
        let mut counts = BondCounts::default();
        let meta_bonds: Vec<MetaBond> = scene
            .molecule
            .bonds
            .iter()
            .map(|b| {
                match b.kind {
                    BondKind::Covalent => counts.covalent += 1,
                    BondKind::Ts => counts.ts += 1,
                    BondKind::Nci => counts.nci += 1,
                    BondKind::Distance => counts.distance += 1,
                }
                let (p1, p2) = (px[b.atom1], px[b.atom2]);
                MetaBond {
                    atoms: [b.atom1 + 1, b.atom2 + 1],
                    kind: kind_name(b.kind).to_string(),
                    length_angstrom: output::round((s.positions[b.atom1] - s.positions[b.atom2]).norm(), 4),
                    x1: output::round(p1.0, 2),
                    y1: output::round(p1.1, 2),
                    x2: output::round(p2.0, 2),
                    y2: output::round(p2.1, 2),
                    mid: [output::round((p1.0 + p2.0) / 2.0, 2), output::round((p1.1 + p2.1) / 2.0, 2)],
                }
            })
            .collect();
        // the surface, from the code that draws it
        let mut meta_surface = None;
        let mut surface_entry = None;
        if let (Some(cloud), Some(sf)) = (&scene.surface, &surfaces[k]) {
            let dots = crate::render::surface::dot_geometry(cloud, &view, &config.surface);
            let elements = crate::render::surface::elements(cloud, &view, &config.surface, config.background);
            let (sticks_drawn, points_drawn) = crate::render::surface::count(&elements);
            let hidden_marks: Vec<String> = dots
                .iter()
                .enumerate()
                .filter(|(i, d)| sf.marked[*i] && !d.drawn)
                .map(|(i, _)| sf.ids[i].to_string())
                .collect();
            if !hidden_marks.is_empty() {
                warnings.push(format!(
                    "input {} ('{}'): --surface-mark: point{} {} {} on the side that --surface-side leaves out, so {} not drawn",
                    k + 1,
                    s.label(),
                    if hidden_marks.len() == 1 { "" } else { "s" },
                    hidden_marks.join(", "),
                    if hidden_marks.len() == 1 { "is" } else { "are" },
                    if hidden_marks.len() == 1 { "it is" } else { "they are" }
                ));
            }
            meta_surface = Some(
                dots.iter()
                    .enumerate()
                    .filter(|(_, d)| d.drawn)
                    .map(|(i, d)| MetaSurfacePoint {
                        point: sf.ids[i],
                        group: group_json(sf.groups.as_ref().map(|g| g[i].as_str())),
                        x: output::round(d.x, 2),
                        y: output::round(d.y, 2),
                        r: output::round(d.radius, 2),
                        depth: output::round(d.depth, 4),
                        value: sf.values.as_ref().map(|v| v[i]),
                        side: if d.front { "front" } else { "back" }.to_string(),
                    })
                    .collect(),
            );
            surface_entry = Some(SurfaceEntry {
                file: sf.path.clone(),
                points: sf.positions.len(),
                points_drawn,
                sticks: sf.sticks.len(),
                sticks_drawn,
                mesh: sf.mesh.name().to_string(),
                group_column: sf.group_column.clone(),
                groups: sf.group_count,
                value_column: sf.value_column.clone(),
                value_range: sf.value_range(),
                fade_column: sf.fade_column.clone(),
                marked: sf.ids.iter().zip(&sf.marked).filter(|(_, m)| **m).map(|(id, _)| *id).collect(),
            });
        }

        let rows = output::matrix_rows(m);
        let meta = Meta {
            input: s.input.clone(),
            frame: frame1,
            canvas: [place.width, place.height],
            scale_px_per_angstrom: scale,
            view_matrix: rows,
            atoms: meta_atoms,
            bonds: meta_bonds,
            surface: meta_surface,
        };

        if !meta.is_finite() || rows.iter().flatten().any(|v| !v.is_finite()) || rmsd.is_some_and(|r| !r.is_finite()) {
            return Err(HeadlessError::failure(format!(
                "input {} ('{}'): the layout has non-finite values; nothing is written",
                k + 1,
                s.label()
            )));
        }
        entries.push(RenderEntry {
            input: s.input.clone(),
            frame: frame1,
            frame_count: s.frame_count,
            energy_hartree: s.energy,
            atoms: s.positions.len(),
            atoms_drawn: s.atoms_drawn(),
            atoms_dimmed: req.draw.dimming().then(|| s.atoms_dimmed()),
            bonds: counts,
            canvas: [place.width, place.height],
            outputs: planned
                .iter()
                .map(|o| OutputEntry {
                    path: o.path.clone(),
                    format: o.format.name().to_string(),
                    pixels: o.png.map(|(p, _)| p),
                })
                .collect(),
            meta: meta_path.clone(),
            view_matrix: rows,
            aligned_to: *aligned_to,
            align_rmsd_angstrom: *rmsd,
            surface: surface_entry,
        });
        let background = (!req.transparent).then_some(config.background);
        figures.push(Figure { svg: svg_string, background, meta, outputs: planned, meta_path });
    }

    let summary = Summary {
        quickortep: VERSION.to_string(),
        theme: req.theme.name().to_string(),
        config: config_report,
        scale_px_per_angstrom: scale,
        surface_value_scale,
        renders: entries,
        warnings,
    };
    Ok(Composition { figures, summary, config_path })
}

/// Compose and write every output file; returns the summary. All or
/// nothing: every file is produced in memory and every destination checked
/// (no output may replace an input, the config file or another output) before
/// anything is written; see `write`.
pub fn render(req: &RenderRequest) -> Result<Summary, HeadlessError> {
    if req.outputs.is_empty() {
        return Err(HeadlessError::usage(
            "no output given: add -o FILE.svg and/or -o FILE.png (with several inputs use {n} or {name} in the path)",
        ));
    }
    let comp = compose(req)?;
    let mut files = Vec::new();
    for (k, fig) in comp.figures.iter().enumerate() {
        for out in &fig.outputs {
            let bytes = match (out.format, out.png) {
                (OutputFormat::Png, Some((px, scale))) => output::rasterize_png(&fig.svg, px[0], px[1], scale, fig.background)?,
                _ => fig.svg.as_bytes().to_vec(),
            };
            files.push(write::PendingFile { path: out.path.clone(), bytes, input: k + 1 });
        }
        if let Some(path) = &fig.meta_path {
            files.push(write::PendingFile { path: path.clone(), bytes: output::to_json(&fig.meta).into_bytes(), input: k + 1 });
        }
    }
    let mut reads: Vec<write::ReadFile> = comp
        .summary
        .renders
        .iter()
        .enumerate()
        .map(|(k, r)| write::ReadFile { path: r.input.clone().into(), what: format!("input {}", k + 1) })
        .collect();
    for (k, r) in comp.summary.renders.iter().enumerate() {
        if let Some(sf) = &r.surface {
            reads.push(write::ReadFile { path: sf.file.clone().into(), what: format!("the surface file of input {}", k + 1) });
        }
    }
    if let Some(p) = &comp.config_path {
        reads.push(write::ReadFile { path: p.clone(), what: "the config file".into() });
    }
    write::check_destinations(&files, &reads)?;
    write::write_all(&files)?;
    Ok(comp.summary)
}

/// `quickortep info`: one JSON object describing a file and one of its frames.
pub fn info(input: &InputSpec, default_frame: FrameSpec) -> Result<Info, HeadlessError> {
    let mut loader = Loader::new();
    let spec = input.frame.unwrap_or(default_frame);
    let (mut doc, frame) = scene::load_document(&mut loader, &input.path, spec)?;
    let mut warnings = Vec::new();
    let bond_changes = bond_changes(&mut doc.trajectory, frame, &mut warnings);
    let traj = &doc.trajectory;

    // non-finite energies (any parser) count as absent
    let has_energies = traj.metadata.energies.iter().any(|e| e.is_some_and(|v| v.is_finite()));
    let energies = InfoEnergies {
        available: has_energies,
        min_frame: traj.min_energy_frame().map(|f| f + 1),
        max_frame: traj.max_energy_frame().map(|f| f + 1),
    };

    let freq = &traj.metadata.freq_data;
    let freq_frame = if freq.contains_key(&frame) { Some(frame) } else { freq.keys().max().copied() };
    let frequencies = match freq_frame.and_then(|f| freq.get(&f).map(|fd| (f, fd))) {
        None => InfoFrequencies { available: false, frame: None, modes: 0, imaginary: vec![], lowest: vec![] },
        Some((f, fd)) => {
            let imaginary = fd
                .modes
                .iter()
                .enumerate()
                .filter(|(_, m)| m.is_imaginary())
                .map(|(k, m)| InfoImaginary { mode: k + 1, wavenumber: m.frequency })
                .collect();
            let mut all: Vec<f64> = fd.modes.iter().map(|m| m.frequency).filter(|f| f.is_finite()).collect();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            all.truncate(3);
            InfoFrequencies { available: true, frame: Some(f + 1), modes: fd.mode_count(), imaginary, lowest: all }
        }
    };

    let atoms_src = &doc.molecule.atoms;
    let atoms = atoms_src
        .iter()
        .enumerate()
        .map(|(i, a)| InfoAtom {
            index: i + 1,
            element: a.symbol.clone(),
            x: output::round(a.x, 6),
            y: output::round(a.y, 6),
            z: output::round(a.z, 6),
        })
        .collect();
    let n = atoms_src.len();
    let mut bonds = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if let Some(kind) = scene::kind_at(&doc, i, j) {
                bonds.push(InfoBond {
                    atoms: [i + 1, j + 1],
                    kind: kind_name(kind).to_string(),
                    length_angstrom: output::round(atoms_src[i].distance_to(&atoms_src[j]), 4),
                });
            }
        }
    }

    Ok(Info {
        input: input.path.clone(),
        format: traj.metadata.format.clone(),
        frame_count: traj.frame_count(),
        energies,
        frequencies,
        frame: frame + 1,
        energy_hartree: traj.energy(frame).filter(|e| e.is_finite()),
        atoms,
        bonds,
        bond_changes,
        warnings,
    })
}

/// Pairs whose covalent-bonded status (the viewer's bond detection) differs
/// among the first, the selected and the last frame, sorted by atom numbers.
/// `None` for a single frame; also `None`, with a warning, if those frames
/// cannot be read or do not have the same atoms.
fn bond_changes(
    traj: &mut crate::chem::trajectory::Trajectory,
    selected: usize,
    warnings: &mut Vec<String>,
) -> Option<Vec<output::BondChange>> {
    use crate::chem::bond_detection;
    let n_frames = traj.frame_count();
    if n_frames < 2 {
        return None;
    }
    let frames = [0, selected, n_frames - 1];
    let mut mols = Vec::with_capacity(3);
    for &f in &frames {
        match traj.get_frame_cloned(f) {
            Ok(mut mol) => {
                bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
                mols.push(mol);
            }
            Err(e) => {
                warnings.push(format!("bond_changes not computed: frame {} cannot be read: {}", f + 1, e));
                return None;
            }
        }
    }
    for (m, &f) in mols.iter().zip(&frames) {
        if let Some(k) = m.atoms.iter().position(|a| !(a.x.is_finite() && a.y.is_finite() && a.z.is_finite())) {
            warnings.push(format!(
                "bond_changes not computed: frame {} has a non-finite coordinate (atom {})",
                f + 1,
                k + 1
            ));
            return None;
        }
    }
    let counts: Vec<usize> = mols.iter().map(|m| m.atoms.len()).collect();
    let same_atoms = counts.iter().all(|&c| c == counts[0])
        && mols.iter().all(|m| m.atoms.iter().zip(&mols[0].atoms).all(|(a, b)| a.symbol == b.symbol));
    if !same_atoms {
        warnings.push(format!(
            "bond_changes not computed: frames {}, {} and {} do not have the same atoms (atom counts {}, {}, {})",
            frames[0] + 1,
            frames[1] + 1,
            frames[2] + 1,
            counts[0],
            counts[1],
            counts[2]
        ));
        return None;
    }
    let n = counts[0];
    let state = |k: usize, i: usize, j: usize| output::BondState {
        frame: frames[k] + 1,
        length_angstrom: output::round(mols[k].atoms[i].distance_to(&mols[k].atoms[j]), 4),
        bonded: BondKind::from_matrix_value(mols[k].bond_matrix[i][j]) == Some(BondKind::Covalent),
    };
    let mut out = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let (a, b, c) = (state(0, i, j), state(1, i, j), state(2, i, j));
            if !(a.bonded == b.bonded && b.bonded == c.bonded) {
                out.push(output::BondChange { atoms: [i + 1, j + 1], first: a, selected: b, last: c });
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ortep::{Bond, BondKind};

    fn bond(a: usize, b: usize) -> Bond {
        Bond { atom1: a, atom2: b, kind: BondKind::Covalent }
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn label_dir_one_bond_points_straight_away() {
        let px = [(0.0, 0.0, 5.0), (10.0, 0.0, 5.0), (0.0, 10.0, 5.0)];
        let d = label_dirs(&px, &[true, true, true], &[bond(0, 1)]);
        assert!(close(d[0], [-1.0, 0.0]), "{:?}", d[0]);
        assert!(close(d[1], [1.0, 0.0]), "{:?}", d[1]);
    }

    #[test]
    fn label_dir_bisects_the_largest_gap() {
        // bonds right (0 deg) and down (90 deg, y down): largest gap 270 deg, bisector up-left
        let px = [(0.0, 0.0, 5.0), (10.0, 0.0, 5.0), (0.0, 10.0, 5.0)];
        let d = label_dirs(&px, &[true, true, true], &[bond(0, 1), bond(0, 2)]);
        let s = 1.0 / 2f64.sqrt();
        assert!(close(d[0], [-s, -s]), "{:?}", d[0]);
        // three bonds at 0, 120 and 200 deg: gaps 120, 80, 160; bisector of 200..360 = 280 deg
        let at = |deg: f64, len: f64| {
            let r = deg.to_radians();
            (len * r.cos(), len * r.sin(), 5.0)
        };
        let px = [(0.0, 0.0, 5.0), at(0.0, 10.0), at(120.0, 10.0), at(200.0, 10.0)];
        let d = label_dirs(&px, &[true; 4], &[bond(0, 1), bond(0, 2), bond(0, 3)]);
        let r = 280f64.to_radians();
        assert!(close(d[0], [r.cos(), r.sin()]), "{:?}", d[0]);
    }

    #[test]
    fn label_dir_of_a_tetrahedral_centre_misses_its_bonds() {
        // three bonds at 30, 150, 270 deg and a fourth nearly towards the viewer
        // (short, at 90 deg): the negated mean of the unit vectors is 270 deg,
        // exactly onto a bond; the largest-gap bisector keeps 60 deg away
        let at = |deg: f64, len: f64| {
            let r = deg.to_radians();
            (len * r.cos(), len * r.sin(), 5.0)
        };
        let bonds_deg = [30.0, 150.0, 270.0, 90.0];
        let mut px = vec![(0.0, 0.0, 5.0)];
        px.extend(bonds_deg.iter().zip([10.0, 10.0, 10.0, 2.0]).map(|(&a, l)| at(a, l)));
        let bonds: Vec<_> = (1..=4).map(|k| bond(0, k)).collect();
        let d = label_dirs(&px, &[true; 5], &bonds);
        let dir = d[0][1].atan2(d[0][0]).to_degrees().rem_euclid(360.0);
        for b in bonds_deg {
            let diff = (dir - b).rem_euclid(360.0);
            assert!(diff.min(360.0 - diff) > 59.0, "label at {} deg is near the bond at {} deg", dir, b);
        }
    }

    #[test]
    fn label_dir_equal_gaps_prefer_up() {
        // a linear centre: two gaps of 180 deg, the bisector nearer "up" wins
        let px = [(0.0, 0.0, 5.0), (10.0, 0.0, 5.0), (20.0, 0.0, 5.0)];
        let d = label_dirs(&px, &[true; 3], &[bond(0, 1), bond(1, 2)]);
        assert!(close(d[1], [0.0, -1.0]), "{:?}", d[1]);
    }

    #[test]
    fn label_dir_without_bonds_uses_the_centroid_then_up() {
        let px = [(0.0, 0.0, 5.0), (10.0, 0.0, 5.0), (5.0, 30.0, 5.0)];
        let d = label_dirs(&px, &[true; 3], &[bond(0, 1)]);
        assert!(close(d[2], [0.0, 1.0]), "{:?}", d[2]); // centroid (5, 10) is above atom 2
        let d = label_dirs(&[(4.0, 4.0, 5.0)], &[true], &[]);
        assert!(close(d[0], [0.0, -1.0]));
        // a bond seen end-on (neighbour on the same pixel) counts as no bond
        let px = [(0.0, 0.0, 5.0), (0.0, 0.0, 5.0), (0.0, 20.0, 5.0)];
        let d = label_dirs(&px, &[true; 3], &[bond(0, 1)]);
        assert!(d[0][1] < 0.0, "{:?}", d[0]);
    }

    #[test]
    fn vector_tips_use_each_atom_s_own_vector() {
        use crate::chem::{atom::Atom, molecule::Molecule};
        // two atoms on the same line of sight (same screen point), different vectors
        let mol = Molecule::from_atoms(
            "t",
            vec![Atom::new("H", 0.0, 0.0, 1.0), Atom::new("H", 0.0, 0.0, -1.0), Atom::new("C", 2.0, 0.0, 0.0)],
        );
        let mut molecule = crate::render::ortep::OrtepMolecule::from_molecule(&mol);
        molecule.vectors = vec![(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 0.0)];
        molecule.vector_scale = 2.0;
        let scene = Scene { molecule, labels: vec![false; 3], selection: Default::default(), surface: None };
        let view = layout::view_state(10.0, 50.0, 50.0);
        let t = vector_tips(&scene, &view);
        assert_eq!(t[0], Some((70.0, 50.0)));
        assert_eq!(t[1], Some((50.0, 70.0)));
        assert_eq!(t[2], None, "no arrow for a zero vector");
        // the renderer draws its shafts to exactly these points
        let objects = molecule_renderer::render(&scene.molecule, &view, &RenderConfig::default());
        let ends: Vec<(f64, f64)> = objects
            .iter()
            .filter_map(|o| match o {
                ZObject::Segment { x2, y2, bond_id, .. } if *bond_id == crate::render::zobjects::ARROW_SHAFT => Some((*x2, *y2)),
                _ => None,
            })
            .collect();
        assert!(ends.contains(&(70.0, 50.0)) && ends.contains(&(50.0, 70.0)), "{:?}", ends);
    }
}

//! Loading inputs and building what is drawn: frame choice, the viewer's bond
//! and non-covalent detection (`document::Document`), bond edits through the
//! viewer's `BondEditTracker`, hydrogen and atom hiding, selection, labels
//! and normal-mode vectors. Coordinates stay in the file frame here; the view
//! is applied by `headless::orient`.

use std::collections::HashMap;
use std::path::Path;

use crate::chem::normal_modes::FrequencyData;
use crate::chem::trajectory::Trajectory;
use crate::document::Document;
use crate::parsers::{self, TrajectoryMetadata};
use crate::render::ortep::{BondKind, OrtepMolecule};
use crate::ui::bond_edit::BondEdit;
use crate::render::molecule_renderer::{vector_is_drawn, MIN_DRAWN_VECTOR};
use crate::ui::selection::SelectionState;

use super::error::HeadlessError;
use super::orient::V3;
use super::syntax::{AtomList, BondKindSpec, BondSpec, FrameSpec, InputAtomList, LabelSel};

/// `--hydrogens`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hydrogens {
    All,
    /// Hide hydrogens bonded to carbon only.
    Polar,
    None,
}

/// What to draw, independent of the input (atom numbers 1-based).
#[derive(Debug, Clone)]
pub struct DrawOptions {
    pub hydrogens: Hydrogens,
    pub hide: AtomList,
    pub bonds: Vec<BondSpec>,
    pub no_nci: bool,
    /// 1-based normal mode.
    pub mode: Option<usize>,
    pub mode_scale: f64,
    pub labels: Option<LabelSel>,
    pub select_atoms: AtomList,
    pub select_bonds: Vec<(usize, usize)>,
    /// `--dim`: atoms drawn faded (see `render::dim`).
    pub dim: Vec<InputAtomList>,
    /// `--focus`: every atom not listed is dimmed.
    pub focus: Vec<InputAtomList>,
}

impl DrawOptions {
    /// Does the call ask for dimming (`--dim` or `--focus`, for any input)?
    pub fn dimming(&self) -> bool {
        !self.dim.is_empty() || !self.focus.is_empty()
    }
}

impl Default for DrawOptions {
    fn default() -> Self {
        Self {
            hydrogens: Hydrogens::All,
            hide: AtomList::default(),
            bonds: Vec::new(),
            no_nci: false,
            mode: None,
            mode_scale: 1.0,
            labels: None,
            select_atoms: AtomList::default(),
            select_bonds: Vec::new(),
            dim: Vec::new(),
            focus: Vec::new(),
        }
    }
}

/// One input structure (one frame of one file), in file coordinates.
pub struct Structure {
    /// 1-based position on the command line.
    pub position: usize,
    /// Path as given (without `@SPEC`).
    pub input: String,
    /// File stem, for `{name}`.
    pub name: String,
    pub format: String,
    /// 0-based frame index.
    pub frame: usize,
    pub frame_count: usize,
    pub energy: Option<f64>,
    pub symbols: Vec<String>,
    pub positions: Vec<V3>,
    /// Visibility applied, bonds filtered to visible atoms; file coordinates.
    pub molecule: OrtepMolecule,
    /// Displacement vectors (file frame) for `--mode`, one per atom.
    pub vectors: Option<Vec<V3>>,
    pub labels: Vec<bool>,
    pub selection: SelectionState,
    pub warnings: Vec<String>,
}

impl Structure {
    pub fn atoms_drawn(&self) -> usize {
        self.molecule.atoms.iter().filter(|a| a.visible).count()
    }

    /// Drawn atoms that are dimmed.
    pub fn atoms_dimmed(&self) -> usize {
        self.molecule.atoms.iter().filter(|a| a.visible && a.dimmed).count()
    }

    /// Short description for messages: `file@frame` (1-based).
    pub fn label(&self) -> String {
        format!("{}@{}", self.input, self.frame + 1)
    }
}

/// Parses each file once even if it is given several times.
#[derive(Default)]
pub struct Loader {
    cache: HashMap<String, (Vec<String>, TrajectoryMetadata)>,
}

const ACCEPTED_FORMATS: &str = ".xyz, .trj (XYZ, single or multi-frame), .log / .out (Gaussian), .out (ORCA)";

impl Loader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load (or reuse) a file and build a fresh trajectory for it.
    pub fn trajectory(&mut self, path: &str) -> Result<Trajectory, HeadlessError> {
        if !self.cache.contains_key(path) {
            let p = Path::new(path);
            if !p.exists() {
                return Err(HeadlessError::failure(format!("cannot read '{}': no such file", path)));
            }
            if p.is_dir() {
                return Err(HeadlessError::failure(format!("cannot read '{}': it is a directory", path)));
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "xyz" | "trj" | "log" | "out") {
                return Err(HeadlessError::usage(format!(
                    "'{}': unsupported file type '.{}' (accepted: {})",
                    path, ext, ACCEPTED_FORMATS
                )));
            }
            let parsed = parsers::load_file(path)
                .map_err(|e| HeadlessError::failure(format!("cannot parse '{}': {}", path, e)))?;
            if parsed.raw_frames.is_empty() {
                return Err(HeadlessError::failure(format!("'{}' contains no structures", path)));
            }
            self.cache.insert(path.to_string(), (parsed.raw_frames, parsed.metadata));
        }
        let (frames, meta) = &self.cache[path];
        Ok(Trajectory::new(frames.clone(), meta.clone(), path))
    }
}

/// Resolve a frame spec to a 0-based index.
pub fn resolve_frame(traj: &Trajectory, spec: FrameSpec, path: &str) -> Result<usize, HeadlessError> {
    let n = traj.frame_count();
    let no_energies = |what: &str| {
        HeadlessError::usage(format!(
            "'{}@{}': the file has no energies, so the {} frame is undefined (use a frame number, first or last)",
            path, what, if what == "min" { "lowest-energy" } else { "highest-energy" }
        ))
    };
    match spec {
        FrameSpec::First => Ok(0),
        FrameSpec::Last => Ok(n - 1),
        FrameSpec::Number(k) if k >= 1 && k <= n => Ok(k - 1),
        FrameSpec::Number(k) => Err(HeadlessError::usage(format!(
            "'{}@{}': frame {} out of range (file has {} frame{}: 1-{})",
            path, k, k, n, if n == 1 { "" } else { "s" }, n
        ))),
        FrameSpec::Min => traj.min_energy_frame().ok_or_else(|| no_energies("min")),
        FrameSpec::Max => traj.max_energy_frame().ok_or_else(|| no_energies("max")),
    }
}

/// Load one input, choose its frame and run the viewer's bond detection.
pub fn load_document(
    loader: &mut Loader,
    path: &str,
    spec: FrameSpec,
) -> Result<(Document, usize), HeadlessError> {
    let traj = loader.trajectory(path)?;
    let frame = resolve_frame(&traj, spec, path)?;
    let doc = Document::new(traj, frame)
        .map_err(|e| HeadlessError::failure(format!("cannot read frame {} of '{}': {}", frame + 1, path, e)))?;
    if let Some((k, a)) = doc
        .molecule
        .atoms
        .iter()
        .enumerate()
        .find(|(_, a)| !(a.x.is_finite() && a.y.is_finite() && a.z.is_finite()))
    {
        return Err(HeadlessError::failure(format!(
            "'{}' frame {}: atom {} ({}) has a non-finite coordinate ({}, {}, {}); nothing is drawn",
            path,
            frame + 1,
            k + 1,
            a.symbol,
            a.x,
            a.y,
            a.z
        )));
    }
    Ok((doc, frame))
}

/// The bond kind stored in a bond-matrix entry, if any.
pub fn kind_at(doc: &Document, i: usize, j: usize) -> Option<BondKind> {
    BondKind::from_matrix_value(doc.molecule.bond_matrix[i][j])
}

fn check_atom(n_atoms: usize, atom: usize, flag: &str, what: &str, input: &str) -> Result<(), HeadlessError> {
    if atom == 0 || atom > n_atoms {
        return Err(HeadlessError::usage(format!(
            "{} {}: atom {} out of range ('{}' has {} atoms: 1-{})",
            flag, what, atom, input, n_atoms, n_atoms
        )));
    }
    Ok(())
}

/// Largest |--mode-scale|.
pub const MAX_MODE_SCALE: f64 = 1000.0;

/// Every number of an atom list must be an atom of this input.
fn check_list(n_atoms: usize, list: &AtomList, flag: &str, input: &str) -> Result<(), HeadlessError> {
    // the parser refuses 0; a list built in code can still hold it
    if list.min() == Some(0) {
        return Err(HeadlessError::usage(format!("{}: atom 0: atom numbers are 1-based", flag)));
    }
    match list.max() {
        Some(max) if max > n_atoms => Err(HeadlessError::usage(format!(
            "{}: atom {} out of range ('{}' has {} atoms: 1-{})",
            flag, max, input, n_atoms, n_atoms
        ))),
        _ => Ok(()),
    }
}

/// Frequency data attached to `frame`, or a usage error saying where it is.
pub fn mode_data<'a>(doc: &'a Document, frame: usize, path: &str, mode: usize) -> Result<&'a FrequencyData, HeadlessError> {
    let freq = &doc.trajectory.metadata.freq_data;
    if let Some(fd) = freq.get(&frame) {
        if mode == 0 || mode > fd.mode_count() {
            return Err(HeadlessError::usage(format!(
                "--mode {}: '{}' has {} normal modes (1-{})",
                mode, path, fd.mode_count(), fd.mode_count()
            )));
        }
        return Ok(fd);
    }
    if freq.is_empty() {
        return Err(HeadlessError::usage(format!(
            "--mode {}: '{}' has no frequency data (normal modes come from Gaussian or ORCA frequency jobs)",
            mode, path
        )));
    }
    let mut frames: Vec<usize> = freq.keys().map(|k| k + 1).collect();
    frames.sort_unstable();
    let list: Vec<String> = frames.iter().map(|f| f.to_string()).collect();
    Err(HeadlessError::usage(format!(
        "--mode {}: '{}' has no frequency data for frame {}; it has them for frame {} (use {}@{})",
        mode,
        path,
        frame + 1,
        list.join(", "),
        path,
        frames[frames.len() - 1]
    )))
}

/// Build one structure: detection, edits, visibility, labels, selection, vectors.
pub fn build_structure(
    loader: &mut Loader,
    position: usize,
    path: &str,
    spec: FrameSpec,
    opts: &DrawOptions,
) -> Result<Structure, HeadlessError> {
    let (mut doc, frame) = load_document(loader, path, spec)?;
    let n = doc.molecule.atoms.len();
    let mut warnings = Vec::new();

    // only the --bond edits meant for this input (all, or those with @position)
    let bonds: Vec<&BondSpec> = opts.bonds.iter().filter(|b| b.applies_to(position)).collect();

    // ── validate atom numbers against this input ──
    for b in &bonds {
        let what = format!("{}-{}", b.i, b.j);
        check_atom(n, b.i, "--bond", &what, path)?;
        check_atom(n, b.j, "--bond", &what, path)?;
    }
    check_list(n, &opts.hide, "--hide", path)?;
    if let Some(LabelSel::List(list)) = &opts.labels {
        check_list(n, list, "--labels", path)?;
    }
    check_list(n, &opts.select_atoms, "--select-atoms", path)?;
    // only the --dim / --focus lists meant for this input
    let dim_lists: Vec<&InputAtomList> = opts.dim.iter().filter(|l| l.applies_to(position)).collect();
    let focus_lists: Vec<&InputAtomList> = opts.focus.iter().filter(|l| l.applies_to(position)).collect();
    for l in &dim_lists {
        check_list(n, &l.atoms, "--dim", path)?;
    }
    for l in &focus_lists {
        check_list(n, &l.atoms, "--focus", path)?;
    }
    // only now, with every number known to be in range, expand the lists
    let hide = opts.hide.atoms(n);
    let select_atoms = opts.select_atoms.atoms(n);
    for &(i, j) in &opts.select_bonds {
        let what = format!("{}-{}", i, j);
        check_atom(n, i, "--select-bonds", &what, path)?;
        check_atom(n, j, "--select-bonds", &what, path)?;
    }

    // ── bonds: viewer detection (done by Document::new), then edits ──
    let mut detected_nci: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if kind_at(&doc, i, j) == Some(BondKind::Nci) {
                detected_nci.push((i, j));
            }
        }
    }
    if opts.no_nci {
        for &(i, j) in &detected_nci {
            doc.bond_edits.record(BondEdit::Remove { atom1: i, atom2: j });
        }
    }
    for b in &bonds {
        let (i, j) = (b.i - 1, b.j - 1);
        let kind = match b.kind {
            BondKindSpec::Covalent => Some(BondKind::Covalent),
            BondKindSpec::Ts => Some(BondKind::Ts),
            BondKindSpec::Nci => Some(BondKind::Nci),
            BondKindSpec::Distance => Some(BondKind::Distance),
            BondKindSpec::None => None,
        };
        let edit = match kind {
            None => BondEdit::Remove { atom1: i, atom2: j },
            Some(kind) if kind_at(&doc, i, j).is_some() => BondEdit::ChangeType { atom1: i, atom2: j, kind },
            Some(kind) => BondEdit::Add { atom1: i, atom2: j, kind },
        };
        doc.bond_edits.record(edit);
    }
    if !doc.bond_edits.edits.is_empty() {
        doc.rebuild_current()
            .map_err(|e| HeadlessError::failure(format!("cannot rebuild '{}': {}", path, e)))?;
    }

    // ── visibility ──
    let mut molecule = doc.snapshot(opts.hydrogens != Hydrogens::None);
    if opts.hydrogens == Hydrogens::Polar {
        let mut keep = vec![false; n];
        for b in &bonds {
            keep[b.i - 1] = true;
            keep[b.j - 1] = true;
        }
        for &(i, j) in &detected_nci {
            keep[i] = true;
            keep[j] = true;
        }
        // contacts in the final bond set (detected, or requested with --bond I-J:nci)
        for (i, kept) in keep.iter_mut().enumerate() {
            if (0..n).any(|j| j != i && kind_at(&doc, i, j) == Some(BondKind::Nci)) {
                *kept = true;
            }
        }
        for (h, &kept) in keep.iter().enumerate() {
            if doc.molecule.atoms[h].symbol != "H" || kept {
                continue;
            }
            let neighbours: Vec<usize> = (0..n)
                .filter(|&j| j != h && kind_at(&doc, h, j) == Some(BondKind::Covalent))
                .collect();
            if !neighbours.is_empty() && neighbours.iter().all(|&j| doc.molecule.atoms[j].symbol == "C") {
                molecule.atoms[h].visible = false;
            }
        }
    }
    for &a in &hide {
        molecule.atoms[a - 1].visible = false;
    }
    let visible: Vec<bool> = molecule.atoms.iter().map(|a| a.visible).collect();
    molecule.bonds.retain(|b| visible[b.atom1] && visible[b.atom2]);

    for b in &bonds {
        let hidden: Vec<usize> = [b.i, b.j].into_iter().filter(|&a| !visible[a - 1]).collect();
        if !hidden.is_empty() && b.kind != BondKindSpec::None {
            warnings.push(format!(
                "{}: --bond {}-{}: atom {} is hidden, so the bond is not drawn",
                path,
                b.i,
                b.j,
                hidden.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(" and ")
            ));
        }
    }

    // ── dimming: --dim lists dimmed atoms, --focus the atoms that are not ──
    if !dim_lists.is_empty() || !focus_lists.is_empty() {
        let mut dimmed = vec![false; n];
        for l in &dim_lists {
            for a in l.atoms.atoms(n) {
                dimmed[a - 1] = true;
            }
        }
        if !focus_lists.is_empty() {
            let mut kept = vec![false; n];
            for l in &focus_lists {
                for a in l.atoms.atoms(n) {
                    kept[a - 1] = true;
                }
            }
            for (d, k) in dimmed.iter_mut().zip(&kept) {
                *d |= !*k;
            }
        }
        for (atom, d) in molecule.atoms.iter_mut().zip(dimmed) {
            atom.dimmed = d;
        }
        let flags = match (dim_lists.is_empty(), focus_lists.is_empty()) {
            (false, true) => "--dim",
            (true, false) => "--focus",
            _ => "--dim and --focus",
        };
        let drawn = molecule.atoms.iter().filter(|a| a.visible).count();
        let drawn_dimmed = molecule.atoms.iter().filter(|a| a.visible && a.dimmed).count();
        if drawn_dimmed == 0 {
            warnings.push(format!("{}: {}: no drawn atom is dimmed", path, flags));
        } else if drawn_dimmed == drawn {
            warnings.push(format!("{}: {}: every drawn atom is dimmed, so nothing stands out", path, flags));
        }
    }

    // ── labels and selection ──
    let labels: Vec<bool> = match &opts.labels {
        None => vec![false; n],
        Some(LabelSel::All) => visible.clone(),
        Some(LabelSel::List(list)) => {
            let mut l = vec![false; n];
            for a in list.atoms(n) {
                if visible[a - 1] {
                    l[a - 1] = true;
                } else {
                    warnings.push(format!("{}: --labels: atom {} is hidden, so it has no label", path, a));
                }
            }
            l
        }
    };
    let mut selection = SelectionState::new();
    for &a in &select_atoms {
        if !visible[a - 1] {
            warnings.push(format!("{}: --select-atoms: atom {} is hidden", path, a));
        }
        selection.selected_atoms.push(a - 1);
    }
    for &(i, j) in &opts.select_bonds {
        let drawn = molecule
            .bonds
            .iter()
            .any(|b| (b.atom1, b.atom2) == (i - 1, j - 1) || (b.atom1, b.atom2) == (j - 1, i - 1));
        if !drawn {
            warnings.push(format!(
                "{}: --select-bonds {}-{}: no bond is drawn between these atoms, nothing to highlight",
                path, i, j
            ));
        }
        selection.selected_bonds.push((i - 1, j - 1));
    }

    // ── normal-mode vectors ──
    let vectors = match opts.mode {
        None => None,
        Some(mode) => {
            let fd = mode_data(&doc, frame, path, mode)?;
            let wavenumber = fd.modes[mode - 1].frequency;
            if !wavenumber.is_finite() {
                return Err(HeadlessError::failure(format!(
                    "--mode {}: the wavenumber of mode {} in '{}' is not a number ({}); the frequency section is damaged",
                    mode, mode, path, wavenumber
                )));
            }
            let disp = &fd.modes[mode - 1].displacements;
            if disp.len() != n {
                return Err(HeadlessError::failure(format!(
                    "--mode {}: '{}' frame {} has {} atoms but the mode has {} displacement vectors",
                    mode,
                    path,
                    frame + 1,
                    n,
                    disp.len()
                )));
            }
            let vectors: Vec<V3> = disp.iter().map(|&(x, y, z)| V3::new(x, y, z)).collect();
            if vectors.iter().any(|v| !(v.x.is_finite() && v.y.is_finite() && v.z.is_finite())) {
                return Err(HeadlessError::failure(format!(
                    "--mode {}: '{}' has non-finite displacements for this mode",
                    mode, path
                )));
            }
            // the renderer draws an arrow only if |d| x |scale| reaches
            // MIN_DRAWN_VECTOR; a mode is accepted only if at least one is drawn
            let drawn = |v: &V3| vector_is_drawn((v.x, v.y, v.z), opts.mode_scale);
            let longest = vectors.iter().map(|v| v.norm()).fold(0.0, f64::max);
            if !vectors.iter().zip(&visible).any(|(v, &vis)| vis && drawn(v)) {
                return Err(if longest == 0.0 {
                    HeadlessError::failure(format!(
                        "--mode {}: every displacement of mode {} in '{}' is zero, so there are no arrows to draw; \
                         the file's normal-mode table may be missing or cut off",
                        mode, mode, path
                    ))
                } else if vectors.iter().any(drawn) {
                    HeadlessError::usage(format!(
                        "--mode {}: only hidden atoms move enough to draw an arrow; show them (--hydrogens, --hide)",
                        mode
                    ))
                } else {
                    HeadlessError::usage(format!(
                        "--mode {}: no arrow would be drawn: the longest displacement ({:.2e} A) times |--mode-scale| ({}) is below {} A; \
                         use a larger --mode-scale (up to {})",
                        mode,
                        longest,
                        opts.mode_scale.abs(),
                        MIN_DRAWN_VECTOR,
                        MAX_MODE_SCALE
                    ))
                });
            }
            Some(vectors)
        }
    };

    let name = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("structure")
        .to_string();
    Ok(Structure {
        position,
        input: path.to_string(),
        name,
        format: doc.trajectory.metadata.format.clone(),
        frame,
        frame_count: doc.frame_count(),
        energy: doc.trajectory.energy(frame).filter(|e| e.is_finite()),
        symbols: doc.molecule.atoms.iter().map(|a| a.symbol.clone()).collect(),
        positions: doc.molecule.atoms.iter().map(|a| V3::new(a.x, a.y, a.z)).collect(),
        molecule,
        vectors,
        labels,
        selection,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atom_zero_in_a_list_is_a_usage_error() {
        // the command line never makes one, but a RenderRequest built in code can
        let e = check_list(9, &AtomList::from_atoms(&[0, 3]), "--dim", "x.xyz").unwrap_err();
        assert!(matches!(e, HeadlessError::Usage(_)), "{:?}", e);
        assert!(e.to_string().contains("atom numbers are 1-based"), "{}", e);
        assert!(check_list(9, &AtomList::from_atoms(&[1, 9]), "--dim", "x.xyz").is_ok());
    }
}

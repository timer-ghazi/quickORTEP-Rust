use nalgebra::{Rotation3, Unit, Vector3};

use crate::chem::atom::Atom;
use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::projection::{ViewState, project_point};

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GestureMode {
    None,
    RotatePlane,
    RotateEndpoint,
    StretchBond,
    TwistTorsion,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragResult {
    NoChange,
    PlaneChanged,
    AtomsChanged,
}

// ---------------------------------------------------------------------------
// BondManipState
// ---------------------------------------------------------------------------

pub struct BondManipState {
    pub bond: (usize, usize),
    pub bond_axis: Vector3<f64>,
    pub bond_length: f64,
    pub plane_angle: f64,
    pub plane_v: Vector3<f64>,
    pub plane_w: Vector3<f64>,
    pub frag_a: Vec<usize>,
    pub frag_b: Vec<usize>,
    pub gesture: GestureMode,
    pub dragged_side: Side,
    pub dragged_substituent: Option<usize>,
    pub coord_snapshot: Vec<(f64, f64, f64)>,
    pub snap_enabled: bool,
    pub snap_threshold: f64,
    pub snapped: bool,
    /// Nearest snap plane: (label_atom_indices, deviation_degrees).
    /// One atom for direct neighbor planes, two for bisectors.
    pub nearest_plane: Option<(Vec<usize>, f64)>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build two vectors (v, w) perpendicular to `u` and to each other.
/// `u` must be a unit vector.
pub fn build_perpendicular_basis(u: &Vector3<f64>) -> (Vector3<f64>, Vector3<f64>) {
    // Pick the world axis least parallel to u.
    let ax = u.x.abs();
    let ay = u.y.abs();
    let az = u.z.abs();
    let seed = if ax <= ay && ax <= az {
        Vector3::x()
    } else if ay <= ax && ay <= az {
        Vector3::y()
    } else {
        Vector3::z()
    };

    let v = u.cross(&seed).normalize();
    let w = u.cross(&v).normalize();
    (v, w)
}

// ---------------------------------------------------------------------------
// Rigid-body transform
// ---------------------------------------------------------------------------

/// Apply a rigid-body transform (rotation about pivot, then translation) to
/// every atom whose index appears in `fragment`.
///
/// For each atom: `p_new = rotation * (p - pivot) + pivot + translation`
pub fn apply_rigid_transform(
    atoms: &mut [Atom],
    fragment: &[usize],
    pivot: Vector3<f64>,
    rotation: &Rotation3<f64>,
    translation: &Vector3<f64>,
) {
    for &idx in fragment {
        let p = Vector3::new(atoms[idx].x, atoms[idx].y, atoms[idx].z);
        let p_new = rotation * (p - pivot) + pivot + translation;
        atoms[idx].x = p_new.x;
        atoms[idx].y = p_new.y;
        atoms[idx].z = p_new.z;
    }
}

impl BondManipState {
    /// Create a new manipulation state for the given bond.
    ///
    /// * `bond` — (atom_a_index, atom_b_index)
    /// * `atoms` — current atom list (positions read from here)
    /// * `frag_a`, `frag_b` — atom indices belonging to each fragment
    /// * `snap_enabled`, `snap_threshold` — snapping parameters
    pub fn new(
        bond: (usize, usize),
        atoms: &[Atom],
        frag_a: Vec<usize>,
        frag_b: Vec<usize>,
        snap_enabled: bool,
        snap_threshold: f64,
    ) -> Self {
        let pa = Vector3::new(atoms[bond.0].x, atoms[bond.0].y, atoms[bond.0].z);
        let pb = Vector3::new(atoms[bond.1].x, atoms[bond.1].y, atoms[bond.1].z);

        let diff = pb - pa;
        let bond_length = diff.norm();
        let bond_axis = if bond_length > 1e-12 {
            diff.normalize()
        } else {
            Vector3::x()
        };

        let (plane_v, plane_w) = build_perpendicular_basis(&bond_axis);

        let coord_snapshot: Vec<(f64, f64, f64)> =
            atoms.iter().map(|a| (a.x, a.y, a.z)).collect();

        Self {
            bond,
            bond_axis,
            bond_length,
            plane_angle: 0.0,
            plane_v,
            plane_w,
            frag_a,
            frag_b,
            gesture: GestureMode::None,
            dragged_side: Side::A,
            dragged_substituent: None,
            coord_snapshot,
            snap_enabled,
            snap_threshold,
            snapped: false,
            nearest_plane: None,
        }
    }

    /// Restore atom positions from the snapshot.
    pub fn restore_snapshot(&self, atoms: &mut [Atom]) {
        for (i, &(x, y, z)) in self.coord_snapshot.iter().enumerate() {
            if i < atoms.len() {
                atoms[i].x = x;
                atoms[i].y = y;
                atoms[i].z = z;
            }
        }
    }

    /// Position of bond endpoint A.
    pub fn pos_a(&self, atoms: &[Atom]) -> Vector3<f64> {
        let a = &atoms[self.bond.0];
        Vector3::new(a.x, a.y, a.z)
    }

    /// Position of bond endpoint B.
    pub fn pos_b(&self, atoms: &[Atom]) -> Vector3<f64> {
        let b = &atoms[self.bond.1];
        Vector3::new(b.x, b.y, b.z)
    }

    /// Recompute bond_axis and bond_length from current atom positions,
    /// and re-orthogonalize the plane basis vectors against the new axis.
    pub fn refresh_bond(&mut self, atoms: &[Atom]) {
        let pa = self.pos_a(atoms);
        let pb = self.pos_b(atoms);
        let diff = pb - pa;
        self.bond_length = diff.norm();
        if self.bond_length > 1e-10 {
            self.bond_axis = diff / self.bond_length;
            // Re-orthogonalize plane basis against new axis
            let proj = self.plane_v - self.bond_axis * self.plane_v.dot(&self.bond_axis);
            if proj.norm() > 1e-10 {
                self.plane_v = proj.normalize();
                self.plane_w = self.bond_axis.cross(&self.plane_v).normalize();
            } else {
                let (v, w) = build_perpendicular_basis(&self.bond_axis);
                self.plane_v = v;
                self.plane_w = w;
            }
        }
    }

    /// Rotate the manipulation plane vectors (v, w) around the bond axis by
    /// `dphi` radians. This changes which plane the user drags in without
    /// moving any atoms.
    pub fn rotate_plane(&mut self, dphi: f64) {
        let rot = Rotation3::from_axis_angle(
            &Unit::new_normalize(self.bond_axis),
            dphi,
        );
        self.plane_v = rot * self.plane_v;
        self.plane_w = rot * self.plane_w;
        self.plane_angle += dphi;
    }
}

// ---------------------------------------------------------------------------
// Gesture operations
// ---------------------------------------------------------------------------

/// Minimum allowed bond length (angstroms) to prevent atom overlap.
pub const MIN_BOND_LENGTH: f64 = 0.2;

/// Stretch the bond by translating one fragment along the bond axis.
///
/// `delta` > 0 pushes the chosen side away from the other; < 0 pulls it
/// closer. The resulting bond length is clamped to [`MIN_BOND_LENGTH`].
pub fn stretch_bond(
    atoms: &mut [Atom],
    state: &mut BondManipState,
    side: Side,
    delta: f64,
) {
    // Determine actual delta after clamping.
    let new_len = (state.bond_length + delta).max(MIN_BOND_LENGTH);
    let actual_delta = new_len - state.bond_length;

    let (fragment, sign) = match side {
        // Side A moves in the -bond_axis direction to stretch (away from B).
        Side::A => (&state.frag_a as &[usize], -1.0),
        // Side B moves in the +bond_axis direction to stretch.
        Side::B => (&state.frag_b as &[usize], 1.0),
    };

    let translation = state.bond_axis * (sign * actual_delta);
    let pivot = Vector3::zeros(); // translation-only, pivot irrelevant
    let rot = Rotation3::identity();
    apply_rigid_transform(atoms, fragment, pivot, &rot, &translation);

    state.refresh_bond(atoms);
}

/// Twist (rotate) one fragment around the bond axis by `dtheta` radians.
///
/// The pivot is the bond endpoint on the *opposite* side, so that endpoint
/// stays fixed while the chosen fragment rotates.
pub fn twist_torsion(
    atoms: &mut [Atom],
    state: &mut BondManipState,
    side: Side,
    dtheta: f64,
) {
    let (fragment, pivot) = match side {
        Side::A => (&state.frag_a as &[usize], state.pos_b(atoms)),
        Side::B => (&state.frag_b as &[usize], state.pos_a(atoms)),
    };

    let rot = Rotation3::from_axis_angle(
        &Unit::new_normalize(state.bond_axis),
        dtheta,
    );
    let translation = Vector3::zeros();
    apply_rigid_transform(atoms, fragment, pivot, &rot, &translation);

    state.refresh_bond(atoms);
}

/// Rotate one fragment in the manipulation plane (around `plane_w` axis)
/// by `dangle` radians.
///
/// The pivot is the opposite endpoint, so the bond length is preserved
/// while the chosen fragment's endpoint sweeps an arc.
pub fn rotate_endpoint(
    atoms: &mut [Atom],
    state: &mut BondManipState,
    side: Side,
    dangle: f64,
) {
    let (fragment, pivot) = match side {
        // When rotating side A, pivot at A's endpoint; the endpoint of A
        // stays put and the rest of the fragment (including A's endpoint)
        // rotates. Actually: pivot at the *opposite* endpoint so the bond
        // length is preserved. The opposite endpoint stays fixed and this
        // fragment's endpoint sweeps an arc.
        Side::A => (&state.frag_a as &[usize], state.pos_b(atoms)),
        Side::B => (&state.frag_b as &[usize], state.pos_a(atoms)),
    };

    let rot = Rotation3::from_axis_angle(
        &Unit::new_normalize(state.plane_w),
        dangle,
    );
    let translation = Vector3::zeros();
    apply_rigid_transform(atoms, fragment, pivot, &rot, &translation);

    state.refresh_bond(atoms);
}

// ---------------------------------------------------------------------------
// Snap-to-bonds logic
// ---------------------------------------------------------------------------

/// Info about the nearest snap plane.
pub struct NearestPlaneInfo {
    pub snap_angle: f64,
    pub deviation_deg: f64,
    /// For a direct neighbor plane: one atom. For a bisector: two atoms.
    pub label_atoms: Vec<usize>,
}

/// Normalize an angle difference to [-pi, pi].
fn angle_diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    ((d + std::f64::consts::PI) % (2.0 * std::f64::consts::PI)
        + 2.0 * std::f64::consts::PI)
        % (2.0 * std::f64::consts::PI)
        - std::f64::consts::PI
}

/// Find the nearest snap plane by examining neighbor bonds of both endpoints.
///
/// Candidates include:
/// - Direct neighbor-bond planes (each neighbor defines a plane with the bond axis)
/// - Bisector planes (midpoint between each pair of neighbors at the same endpoint)
pub fn find_nearest_plane(
    state: &BondManipState,
    positions: &[(f64, f64, f64)],
    bond_matrix: &[Vec<f64>],
) -> Option<NearestPlaneInfo> {
    let (ba, bb) = state.bond;
    let n = positions.len();
    let pa = Vector3::new(positions[ba].0, positions[ba].1, positions[ba].2);
    let pb = Vector3::new(positions[bb].0, positions[bb].1, positions[bb].2);

    let (v0, w0) = build_perpendicular_basis(&state.bond_axis);

    // Collect (snap_angle, label_atoms) candidates
    let mut candidates: Vec<(f64, Vec<usize>)> = Vec::new();

    let endpoints = [(ba, pa), (bb, pb)];
    for &(ep_idx, ep_pos) in &endpoints {
        if ep_idx >= bond_matrix.len() {
            continue;
        }

        // Collect projected angles for each neighbor of this endpoint
        let mut nbr_angles: Vec<(usize, f64)> = Vec::new(); // (atom_idx, angle)

        for nbr in 0..n {
            if nbr == ba || nbr == bb { continue; }
            if nbr >= bond_matrix[ep_idx].len() { continue; }
            if bond_matrix[ep_idx][nbr] <= 0.0 { continue; }

            let nbr_pos = Vector3::new(positions[nbr].0, positions[nbr].1, positions[nbr].2);
            let dir = (nbr_pos - ep_pos).normalize();

            let proj = dir - state.bond_axis * dir.dot(&state.bond_axis);
            if proj.norm() < 1e-12 { continue; }
            let proj_n = proj.normalize();

            let angle = proj_n.dot(&w0).atan2(proj_n.dot(&v0));
            nbr_angles.push((nbr, angle));

            // Direct neighbor plane candidate
            candidates.push((angle, vec![nbr]));
        }

        // Bisector candidates: for each pair of neighbors at this endpoint
        for i in 0..nbr_angles.len() {
            for j in (i + 1)..nbr_angles.len() {
                let (nbr_i, angle_i) = nbr_angles[i];
                let (nbr_j, angle_j) = nbr_angles[j];
                // Bisector = average of the two angles (handling wraparound)
                let diff = angle_diff(angle_j, angle_i);
                let bisector = angle_i + diff / 2.0;
                candidates.push((bisector, vec![nbr_i, nbr_j]));
            }
        }
    }

    // Find the candidate closest to current plane_angle
    let mut best: Option<(f64, f64, Vec<usize>)> = None;
    for (snap_angle, label_atoms) in candidates {
        let diff = angle_diff(state.plane_angle, snap_angle).abs();
        if best.is_none() || diff < best.as_ref().unwrap().1 {
            best = Some((snap_angle, diff, label_atoms));
        }
    }

    best.map(|(snap_angle, diff, label_atoms)| NearestPlaneInfo {
        snap_angle,
        deviation_deg: diff.to_degrees(),
        label_atoms,
    })
}

impl BondManipState {
    /// Try to snap the manipulation plane to a nearby neighbor-bond plane.
    ///
    /// If snap is not enabled, sets `snapped = false` and returns.
    /// Otherwise, finds the nearest snap candidate and snaps if within
    /// threshold (in degrees).
    /// Update nearest plane info, snap indicator, and optionally lock to snap.
    pub fn update_plane_info(
        &mut self,
        positions: &[(f64, f64, f64)],
        bond_matrix: &[Vec<f64>],
        lock_snap: bool,
    ) {
        if let Some(info) = find_nearest_plane(self, positions, bond_matrix) {
            self.nearest_plane = Some((info.label_atoms.clone(), info.deviation_deg));
            let is_close = self.snap_enabled && info.deviation_deg < self.snap_threshold;
            self.snapped = is_close;

            if lock_snap && is_close {
                let diff = {
                    let d = self.plane_angle - info.snap_angle;
                    ((d + std::f64::consts::PI) % (2.0 * std::f64::consts::PI)
                        + 2.0 * std::f64::consts::PI)
                        % (2.0 * std::f64::consts::PI)
                        - std::f64::consts::PI
                };
                self.rotate_plane(-diff);
            }
        } else {
            self.nearest_plane = None;
            self.snapped = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Gesture classification and drag processing
// ---------------------------------------------------------------------------

use crate::ui::selection;

/// Classify a mouse hit into a gesture mode, side, and optional substituent.
///
/// Returns `None` if the hit does not correspond to a valid manipulation
/// gesture for the given bond manipulation state.
pub fn classify_gesture(
    hit: &Option<selection::HitResult>,
    button: u8,
    state: &BondManipState,
    bond_matrix: &[Vec<f64>],
) -> Option<(GestureMode, Side, Option<usize>)> {
    let hit = hit.as_ref()?;
    match hit {
        selection::HitResult::Bond(a1, a2) => {
            let (ba, bb) = state.bond;
            if (*a1 == ba && *a2 == bb) || (*a1 == bb && *a2 == ba) {
                Some((GestureMode::RotatePlane, Side::A, None))
            } else {
                None
            }
        }
        selection::HitResult::Atom(idx) => {
            let (ba, bb) = state.bond;
            if *idx == ba {
                match button {
                    1 => Some((GestureMode::RotateEndpoint, Side::A, None)),
                    3 => Some((GestureMode::StretchBond, Side::A, None)),
                    _ => None,
                }
            } else if *idx == bb {
                match button {
                    1 => Some((GestureMode::RotateEndpoint, Side::B, None)),
                    3 => Some((GestureMode::StretchBond, Side::B, None)),
                    _ => None,
                }
            } else if button == 1 && bond_matrix.len() > *idx {
                if bond_matrix[*idx][ba] > 0.0 {
                    Some((GestureMode::TwistTorsion, Side::A, Some(*idx)))
                } else if bond_matrix[*idx][bb] > 0.0 {
                    Some((GestureMode::TwistTorsion, Side::B, Some(*idx)))
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}

/// Process a drag event in manipulation mode. Returns what changed.
pub fn process_drag(
    atoms: &mut [Atom],
    state: &mut BondManipState,
    dx: f64,
    dy: f64,
    sensitivity: f64,
    bond_matrix: &[Vec<f64>],
) -> DragResult {
    match state.gesture {
        GestureMode::None => DragResult::NoChange,
        GestureMode::RotatePlane => {
            let dphi = dy * sensitivity * 0.02;
            state.rotate_plane(dphi);
            let positions: Vec<(f64, f64, f64)> = atoms.iter()
                .map(|a| (a.x, a.y, a.z)).collect();
            state.update_plane_info(&positions, bond_matrix, false);
            DragResult::PlaneChanged
        }
        GestureMode::RotateEndpoint => {
            let dangle = dx * sensitivity * 0.02;
            rotate_endpoint(atoms, state, state.dragged_side, dangle);
            DragResult::AtomsChanged
        }
        GestureMode::StretchBond => {
            let delta = dx * sensitivity * 0.01;
            stretch_bond(atoms, state, state.dragged_side, delta);
            DragResult::AtomsChanged
        }
        GestureMode::TwistTorsion => {
            let dtheta = dx * sensitivity * 0.02;
            twist_torsion(atoms, state, state.dragged_side, dtheta);
            DragResult::AtomsChanged
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering overlays
// ---------------------------------------------------------------------------

/// Draw an orange status bar at the top of the window showing the current mode.
/// Draw the manipulation-mode HUD (replaces normal HUD while in manip mode).
/// Uses a warm amber tint and shows only edit-relevant information.
#[allow(clippy::too_many_arguments)]
pub fn draw_manip_hud(
    canvas: &mut dyn Canvas,
    state: &BondManipState,
    atoms: &[Atom],
    atom_symbols: &dyn Fn(usize) -> String,
    message_count: usize,
    font_size: f64,
    line_height: f64,
    hud_x: f64,
    dimmed: usize,
) {
    let (_w, h) = canvas.size();
    let hud_color = Color::new(255, 190, 100); // warm amber for edit mode
    let (a, b) = state.bond;
    let sym_a = atom_symbols(a);
    let sym_b = atom_symbols(b);

    // Bold = draw twice with 1px offset (bitmap font has no bold variant)
    let mut bold_lines: Vec<(String, Color)> = Vec::new();
    let mut lines: Vec<(String, Color)> = Vec::new();

    // Header (bold, on its own line)
    bold_lines.push(("BOND EDIT MODE".to_string(), hud_color));
    // dimmed atoms are counted as in the normal HUD
    let keys = "Enter: apply | Esc: cancel | ?: help";
    lines.push((if dimmed > 0 { format!("{} | Dimmed: {}", keys, dimmed) } else { keys.to_string() }, hud_color));

    // Bond line: "AX-BY: x.xxx A" + gesture-specific suffix
    let bond_line = match state.gesture {
        GestureMode::StretchBond => {
            let orig_a = &state.coord_snapshot[a];
            let orig_b = &state.coord_snapshot[b];
            let orig_len = ((orig_b.0 - orig_a.0).powi(2)
                + (orig_b.1 - orig_a.1).powi(2)
                + (orig_b.2 - orig_a.2).powi(2))
            .sqrt();
            format!(
                "{}-{}: {:.3} A  [was {:.3} A]",
                sym_a, sym_b, state.bond_length, orig_len
            )
        }
        GestureMode::RotateEndpoint => {
            let orig_pa = &state.coord_snapshot[a];
            let orig_pb = &state.coord_snapshot[b];
            let orig_dir = Vector3::new(
                orig_pb.0 - orig_pa.0,
                orig_pb.1 - orig_pa.1,
                orig_pb.2 - orig_pa.2,
            )
            .normalize();
            let dot = orig_dir.dot(&state.bond_axis).clamp(-1.0, 1.0);
            let angle_deg = dot.acos().to_degrees();
            // If snapped, show angle with atom labels
            let angle_label = if let Some((ref nbr_atoms, _)) = state.nearest_plane {
                if state.snapped && nbr_atoms.len() == 1 {
                    let sym_nbr = atom_symbols(nbr_atoms[0]);
                    format!("  angle {}-{}-{}: {:.1} deg", sym_nbr, sym_a, sym_b, angle_deg)
                } else if state.snapped && nbr_atoms.len() == 2 {
                    // Bisector plane — show both neighbors
                    let sym_n1 = atom_symbols(nbr_atoms[0]);
                    let sym_n2 = atom_symbols(nbr_atoms[1]);
                    format!("  angle bisec({},{})-{}-{}: {:.1} deg", sym_n1, sym_n2, sym_a, sym_b, angle_deg)
                } else {
                    format!("  angle: {:.1} deg", angle_deg)
                }
            } else {
                format!("  angle: {:.1} deg", angle_deg)
            };
            format!(
                "{}-{}: {:.3} A{}",
                sym_a, sym_b, state.bond_length, angle_label
            )
        }
        GestureMode::TwistTorsion => {
            let torsion_str = if let Some(sub_idx) = state.dragged_substituent {
                let ep_idx = match state.dragged_side {
                    Side::A => a,
                    Side::B => b,
                };
                let other_ep = if ep_idx == a { b } else { a };
                let ep = Vector3::new(atoms[ep_idx].x, atoms[ep_idx].y, atoms[ep_idx].z);
                let sub = Vector3::new(atoms[sub_idx].x, atoms[sub_idx].y, atoms[sub_idx].z);
                let sub_dir = (sub - ep).normalize();
                let proj = sub_dir - state.bond_axis * sub_dir.dot(&state.bond_axis);
                if proj.norm() > 1e-12 {
                    let proj_n = proj.normalize();
                    let dot = proj_n.dot(&state.plane_v).clamp(-1.0, 1.0);
                    let angle_deg = dot.acos().to_degrees();
                    let sym_sub = atom_symbols(sub_idx);
                    let sym_ep = atom_symbols(ep_idx);
                    let sym_other = atom_symbols(other_ep);
                    // If snapped, show full dihedral with reference atom(s)
                    if let Some((ref nbr_atoms, _)) = state.nearest_plane {
                        if state.snapped && nbr_atoms.len() == 1 {
                            let sym_nbr = atom_symbols(nbr_atoms[0]);
                            format!("  dihedral {}-{}-{}-{}: {:.1} deg",
                                sym_sub, sym_ep, sym_other, sym_nbr, angle_deg)
                        } else if state.snapped && nbr_atoms.len() == 2 {
                            let sym_n1 = atom_symbols(nbr_atoms[0]);
                            let sym_n2 = atom_symbols(nbr_atoms[1]);
                            format!("  dihedral {}-{}-{}-bisec({},{}): {:.1} deg",
                                sym_sub, sym_ep, sym_other, sym_n1, sym_n2, angle_deg)
                        } else {
                            format!("  torsion {}-{}-{}: {:.1} deg",
                                sym_sub, sym_ep, sym_other, angle_deg)
                        }
                    } else {
                        format!("  torsion {}-{}-{}: {:.1} deg",
                            sym_sub, sym_ep, sym_other, angle_deg)
                    }
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            format!(
                "{}-{}: {:.3} A{}",
                sym_a, sym_b, state.bond_length, torsion_str
            )
        }
        _ => {
            format!("{}-{}: {:.3} A", sym_a, sym_b, state.bond_length)
        }
    };
    lines.push((bond_line, hud_color));

    // Plane info with atom identification
    let plane_line = if let Some((ref nbr_atoms, dev_deg)) = state.nearest_plane {
        let nbr_label = if nbr_atoms.len() == 1 {
            atom_symbols(nbr_atoms[0])
        } else if nbr_atoms.len() == 2 {
            format!("bisec({},{})", atom_symbols(nbr_atoms[0]), atom_symbols(nbr_atoms[1]))
        } else {
            "?".to_string()
        };
        if state.snapped {
            format!("Plane: snapped to {}-{}-{}", sym_a, sym_b, nbr_label)
        } else {
            format!(
                "Plane: nearest {}-{}-{}, {:.1} deg off",
                sym_a, sym_b, nbr_label, dev_deg
            )
        }
    } else {
        "Plane: no neighbor bonds".to_string()
    };
    lines.push((plane_line, hud_color));

    // Fragment info
    lines.push((
        format!(
            "Frag A: {} atoms | Frag B: {} atoms",
            state.frag_a.len(),
            state.frag_b.len()
        ),
        hud_color,
    ));

    // Compute total height: bold lines + normal lines
    let total_lines = bold_lines.len() + lines.len();
    let message_space = (message_count as f64 + 1.0) * line_height;
    let hud_height = total_lines as f64 * line_height;
    let start_y = h as f64 - message_space - hud_height - 5.0;

    let mut y = start_y;
    // Draw bold lines (double-strike: draw at x and x+1 for faux bold)
    for (text, color) in &bold_lines {
        canvas.draw_text(hud_x, y, text, *color, font_size);
        canvas.draw_text(hud_x + 1.0, y, text, *color, font_size);
        y += line_height;
    }
    // Draw normal lines
    for (text, color) in &lines {
        canvas.draw_text(hud_x, y, text, *color, font_size);
        y += line_height;
    }
}

/// Draw a wireframe rectangle representing the manipulation plane.
pub fn draw_manipulation_plane(
    canvas: &mut dyn Canvas,
    state: &BondManipState,
    atoms: &[Atom],
    view: &ViewState,
) {
    let pa = state.pos_a(atoms);
    let pb = state.pos_b(atoms);
    let mid = (pa + pb) * 0.5;

    // Half-extents: long axis 1.5x bond length along bond_axis,
    // short axis 1.0x along plane_v.
    let half_long = state.bond_length * 0.75;
    let half_short = state.bond_length * 0.5;

    let long_dir = state.bond_axis;
    let short_dir = state.plane_v;

    // 4 corners in 3D
    let c0 = mid + long_dir * half_long + short_dir * half_short;
    let c1 = mid + long_dir * half_long - short_dir * half_short;
    let c2 = mid - long_dir * half_long - short_dir * half_short;
    let c3 = mid - long_dir * half_long + short_dir * half_short;

    // Project to screen
    let p0 = project_point(c0.x, c0.y, c0.z, view);
    let p1 = project_point(c1.x, c1.y, c1.z, view);
    let p2 = project_point(c2.x, c2.y, c2.z, view);
    let p3 = project_point(c3.x, c3.y, c3.z, view);

    // Plane color: yellow when near a snap angle, blue otherwise.
    // Thicker lines while actively rotating.
    let (t, draw_color) = if state.gesture == GestureMode::RotatePlane {
        let c = if state.snapped {
            Color::new(255, 255, 0)   // yellow — near snap angle
        } else {
            Color::new(140, 200, 255) // bright cyan — actively rotating
        };
        (3.0, c)
    } else {
        let c = if state.snapped {
            Color::new(255, 255, 0)   // yellow — snapped
        } else {
            Color::new(80, 140, 255)  // blue — idle
        };
        (1.5, c)
    };

    canvas.draw_line(p0.screen_x, p0.screen_y, p1.screen_x, p1.screen_y, t, draw_color);
    canvas.draw_line(p1.screen_x, p1.screen_y, p2.screen_x, p2.screen_y, t, draw_color);
    canvas.draw_line(p2.screen_x, p2.screen_y, p3.screen_x, p3.screen_y, t, draw_color);
    canvas.draw_line(p3.screen_x, p3.screen_y, p0.screen_x, p0.screen_y, t, draw_color);
}


// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::atom::Atom;

    const EPS: f64 = 1e-10;

    // ----- Task 3 tests -----

    #[test]
    fn test_perpendicular_basis_orthogonality() {
        let dirs = [
            Vector3::x(),
            Vector3::y(),
            Vector3::z(),
            Vector3::new(1.0, 1.0, 0.0).normalize(),
            Vector3::new(1.0, 1.0, 1.0).normalize(),
            Vector3::new(0.3, -0.7, 0.5).normalize(),
        ];
        for u in &dirs {
            let (v, w) = build_perpendicular_basis(u);
            // v and w are unit vectors
            assert!((v.norm() - 1.0).abs() < EPS, "v not unit for u={u:?}");
            assert!((w.norm() - 1.0).abs() < EPS, "w not unit for u={u:?}");
            // v perp u, w perp u, v perp w
            assert!(v.dot(u).abs() < EPS, "v not perp u for u={u:?}");
            assert!(w.dot(u).abs() < EPS, "w not perp u for u={u:?}");
            assert!(v.dot(&w).abs() < EPS, "v not perp w for u={u:?}");
        }
    }

    #[test]
    fn test_new_state_fields() {
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 1.5, 0.0, 0.0),
            Atom::new("H", -0.5, 0.5, 0.0),
            Atom::new("H", 2.0, 0.5, 0.0),
        ];
        let state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0, 2],
            vec![1, 3],
            true,
            5.0,
        );

        assert_eq!(state.bond, (0, 1));
        assert!((state.bond_length - 1.5).abs() < EPS);
        // bond_axis should be along +X
        assert!((state.bond_axis.x - 1.0).abs() < EPS);
        assert!(state.bond_axis.y.abs() < EPS);
        assert!(state.bond_axis.z.abs() < EPS);
        assert_eq!(state.frag_a, vec![0, 2]);
        assert_eq!(state.frag_b, vec![1, 3]);
        assert_eq!(state.gesture, GestureMode::None);
        assert_eq!(state.dragged_side, Side::A);
        assert!(state.snap_enabled);
        assert!((state.snap_threshold - 5.0).abs() < EPS);
        assert!(!state.snapped);
        assert_eq!(state.gesture, GestureMode::None);
        assert_eq!(state.coord_snapshot.len(), 4);
        // plane vectors must be perpendicular to bond axis
        assert!(state.plane_v.dot(&state.bond_axis).abs() < EPS);
        assert!(state.plane_w.dot(&state.bond_axis).abs() < EPS);
    }

    #[test]
    fn test_restore_snapshot() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 1.5, 0.0, 0.0),
        ];
        let state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            false,
            0.0,
        );

        // Mutate positions
        atoms[0].x = 99.0;
        atoms[1].y = -42.0;

        state.restore_snapshot(&mut atoms);
        assert!((atoms[0].x - 0.0).abs() < EPS);
        assert!((atoms[1].y - 0.0).abs() < EPS);
        assert!((atoms[1].x - 1.5).abs() < EPS);
    }

    #[test]
    fn test_pos_a_and_pos_b() {
        let atoms = vec![
            Atom::new("C", 1.0, 2.0, 3.0),
            Atom::new("O", 4.0, 5.0, 6.0),
        ];
        let state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            false,
            0.0,
        );
        let pa = state.pos_a(&atoms);
        let pb = state.pos_b(&atoms);
        assert!((pa.x - 1.0).abs() < EPS);
        assert!((pb.z - 6.0).abs() < EPS);
    }

    #[test]
    fn test_refresh_bond() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 1.0, 0.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            false,
            0.0,
        );
        assert!((state.bond_length - 1.0).abs() < EPS);

        // Move atom 1 farther away
        atoms[1].x = 3.0;
        state.refresh_bond(&atoms);
        assert!((state.bond_length - 3.0).abs() < EPS);
        assert!((state.bond_axis.x - 1.0).abs() < EPS);
    }

    // ----- Task 4 tests -----

    #[test]
    fn test_apply_rigid_rotation_90_z() {
        // Rotate (1,0,0) by 90 deg around Z -> (0,1,0)
        let mut atoms = vec![
            Atom::new("H", 1.0, 0.0, 0.0),
        ];
        let pivot = Vector3::new(0.0, 0.0, 0.0);
        let rot = Rotation3::from_axis_angle(
            &Unit::new_normalize(Vector3::z()),
            std::f64::consts::FRAC_PI_2,
        );
        let translation = Vector3::zeros();
        apply_rigid_transform(&mut atoms, &[0], pivot, &rot, &translation);
        assert!((atoms[0].x - 0.0).abs() < 1e-9, "x={}", atoms[0].x);
        assert!((atoms[0].y - 1.0).abs() < 1e-9, "y={}", atoms[0].y);
        assert!((atoms[0].z - 0.0).abs() < 1e-9, "z={}", atoms[0].z);
    }

    #[test]
    fn test_apply_rigid_translation() {
        let mut atoms = vec![
            Atom::new("C", 1.0, 2.0, 3.0),
            Atom::new("O", 4.0, 5.0, 6.0),
        ];
        let pivot = Vector3::zeros();
        let rot = Rotation3::identity();
        let t = Vector3::new(0.5, 0.0, 0.0);
        // Only translate fragment [0]
        apply_rigid_transform(&mut atoms, &[0], pivot, &rot, &t);
        assert!((atoms[0].x - 1.5).abs() < EPS);
        assert!((atoms[0].y - 2.0).abs() < EPS);
        // Atom 1 unchanged
        assert!((atoms[1].x - 4.0).abs() < EPS);
    }

    #[test]
    fn test_rigid_transform_preserves_internal_distances() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("H", 1.0, 0.0, 0.0),
            Atom::new("H", 0.0, 1.0, 0.0),
        ];
        let d01 = atoms[0].distance_to(&atoms[1]);
        let d02 = atoms[0].distance_to(&atoms[2]);
        let d12 = atoms[1].distance_to(&atoms[2]);

        let pivot = Vector3::new(0.5, 0.5, 0.0);
        let rot = Rotation3::from_axis_angle(
            &Unit::new_normalize(Vector3::new(1.0, 1.0, 1.0)),
            1.23,
        );
        let t = Vector3::new(0.3, -0.7, 0.1);
        apply_rigid_transform(&mut atoms, &[0, 1, 2], pivot, &rot, &t);

        assert!((atoms[0].distance_to(&atoms[1]) - d01).abs() < 1e-9);
        assert!((atoms[0].distance_to(&atoms[2]) - d02).abs() < 1e-9);
        assert!((atoms[1].distance_to(&atoms[2]) - d12).abs() < 1e-9);
    }

    #[test]
    fn test_rotate_plane() {
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 1.0, 0.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            false,
            0.0,
        );
        let v_before = state.plane_v;
        let w_before = state.plane_w;

        state.rotate_plane(std::f64::consts::FRAC_PI_4);

        // v and w should have changed
        assert!((state.plane_v - v_before).norm() > 1e-6);
        assert!((state.plane_w - w_before).norm() > 1e-6);
        // But they must still be perpendicular to bond_axis and to each other
        assert!(state.plane_v.dot(&state.bond_axis).abs() < EPS);
        assert!(state.plane_w.dot(&state.bond_axis).abs() < EPS);
        assert!(state.plane_v.dot(&state.plane_w).abs() < EPS);
        // And still unit vectors
        assert!((state.plane_v.norm() - 1.0).abs() < EPS);
        assert!((state.plane_w.norm() - 1.0).abs() < EPS);
    }

    // ----- Task 5 tests -----

    #[test]
    fn test_stretch_bond_moves_fragment_along_axis() {
        // Bond along X: atom 0 at origin, atom 1 at (2,0,0), atom 2 at (3,1,0)
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 3.0, 1.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1, 2],
            false,
            0.0,
        );

        let x1_before = atoms[1].x;
        let x2_before = atoms[2].x;

        stretch_bond(&mut atoms, &mut state, Side::B, 0.5);

        // Side B moved +0.5 along +X
        assert!((atoms[1].x - (x1_before + 0.5)).abs() < 1e-9);
        assert!((atoms[2].x - (x2_before + 0.5)).abs() < 1e-9);
        // Side A unchanged
        assert!((atoms[0].x - 0.0).abs() < 1e-9);
        // Bond length updated
        assert!((state.bond_length - 2.5).abs() < 1e-9);
    }

    #[test]
    fn test_stretch_clamps_to_minimum() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 0.5, 0.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            false,
            0.0,
        );
        // Try to compress by 10 angstroms — way past minimum
        stretch_bond(&mut atoms, &mut state, Side::B, -10.0);
        assert!(state.bond_length >= MIN_BOND_LENGTH - 1e-9);
    }

    #[test]
    fn test_twist_torsion_on_axis_atom_stays() {
        // Bond along X. Atom 2 is directly on the bond axis extension.
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 3.0, 0.0, 0.0), // on-axis
            Atom::new("H", 2.0, 1.0, 0.0), // off-axis
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1, 2, 3],
            false,
            0.0,
        );

        let x2_before = atoms[2].x;
        let y2_before = atoms[2].y;
        let z2_before = atoms[2].z;

        twist_torsion(&mut atoms, &mut state, Side::B, std::f64::consts::FRAC_PI_2);

        // On-axis atom: should stay in place (pivot is pos_a = origin,
        // rotating around X axis, atom at (3,0,0) stays at (3,0,0))
        assert!((atoms[2].x - x2_before).abs() < 1e-9);
        assert!((atoms[2].y - y2_before).abs() < 1e-9);
        assert!((atoms[2].z - z2_before).abs() < 1e-9);

        // Off-axis atom at (2,1,0): rotating 90 deg around X with pivot at
        // origin -> (2, 0, 1)
        assert!((atoms[3].x - 2.0).abs() < 1e-9, "x={}", atoms[3].x);
        assert!((atoms[3].y - 0.0).abs() < 1e-9, "y={}", atoms[3].y);
        assert!((atoms[3].z - 1.0).abs() < 1e-9, "z={}", atoms[3].z);
    }

    #[test]
    fn test_rotate_endpoint_preserves_bond_length() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 3.0, 0.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1, 2],
            false,
            0.0,
        );
        let original_length = state.bond_length;

        rotate_endpoint(&mut atoms, &mut state, Side::B, 0.3);

        // Bond length preserved
        assert!(
            (state.bond_length - original_length).abs() < 1e-9,
            "bond length changed: {} -> {}",
            original_length,
            state.bond_length,
        );

        // Pivot atom (side A endpoint) unchanged
        assert!((atoms[0].x - 0.0).abs() < 1e-9);
        assert!((atoms[0].y - 0.0).abs() < 1e-9);
        assert!((atoms[0].z - 0.0).abs() < 1e-9);
    }

    // ----- Task 8 tests: classify_gesture -----

    fn make_test_state() -> BondManipState {
        // Bond 0-1, atom 2 bonded to 0, atom 3 bonded to 1
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", -1.0, 0.0, 0.0),
            Atom::new("H", 3.0, 0.0, 0.0),
        ];
        BondManipState::new(
            (0, 1),
            &atoms,
            vec![0, 2],
            vec![1, 3],
            false,
            0.0,
        )
    }

    fn make_test_bond_matrix() -> Vec<Vec<f64>> {
        // 0-1, 0-2, 1-3
        let mut m = vec![vec![0.0; 4]; 4];
        m[0][1] = 1.0; m[1][0] = 1.0;
        m[0][2] = 1.0; m[2][0] = 1.0;
        m[1][3] = 1.0; m[3][1] = 1.0;
        m
    }

    #[test]
    fn test_classify_bond_hit_rotate_plane() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        let hit = Some(selection::HitResult::Bond(0, 1));
        let result = classify_gesture(&hit, 1, &state, &bm);
        assert!(matches!(result, Some((GestureMode::RotatePlane, Side::A, None))));
    }

    #[test]
    fn test_classify_endpoint_a_left_click_rotate() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        let hit = Some(selection::HitResult::Atom(0));
        let result = classify_gesture(&hit, 1, &state, &bm);
        assert!(matches!(result, Some((GestureMode::RotateEndpoint, Side::A, None))));
    }

    #[test]
    fn test_classify_endpoint_b_right_click_stretch() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        let hit = Some(selection::HitResult::Atom(1));
        let result = classify_gesture(&hit, 3, &state, &bm);
        assert!(matches!(result, Some((GestureMode::StretchBond, Side::B, None))));
    }

    #[test]
    fn test_classify_substituent_bonded_to_b_twist() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        // Atom 3 is bonded to atom 1 (endpoint B)
        let hit = Some(selection::HitResult::Atom(3));
        let result = classify_gesture(&hit, 1, &state, &bm);
        assert!(matches!(result, Some((GestureMode::TwistTorsion, Side::B, Some(3)))));
    }

    #[test]
    fn test_classify_no_hit_returns_none() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        let result = classify_gesture(&None, 1, &state, &bm);
        assert!(result.is_none());
    }

    #[test]
    fn test_classify_unrelated_bond_returns_none() {
        let state = make_test_state();
        let bm = make_test_bond_matrix();
        let hit = Some(selection::HitResult::Bond(2, 3));
        let result = classify_gesture(&hit, 1, &state, &bm);
        assert!(result.is_none());
    }

    // ----- Task 10 tests: snap logic -----

    #[test]
    fn test_find_nearest_plane_with_neighbors() {
        // Bond along X: atom 0 at origin, atom 1 at (2,0,0).
        // Neighbor atom 2 at (0,1,0) is bonded to atom 0.
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 0.0, 1.0, 0.0),
        ];
        let state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0, 2],
            vec![1],
            true,
            5.0,
        );
        let positions: Vec<(f64, f64, f64)> = atoms.iter()
            .map(|a| (a.x, a.y, a.z)).collect();
        let mut bm = vec![vec![0.0; 3]; 3];
        bm[0][1] = 1.0; bm[1][0] = 1.0;
        bm[0][2] = 1.0; bm[2][0] = 1.0;

        let info = find_nearest_plane(&state, &positions, &bm);
        assert!(info.is_some(), "should find nearest plane from neighbor");
        assert_eq!(info.unwrap().label_atoms, vec![2]);
    }

    #[test]
    fn test_find_nearest_plane_no_neighbors() {
        // Bond with no other neighbors — should return None.
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
        ];
        let state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1],
            true,
            5.0,
        );
        let positions: Vec<(f64, f64, f64)> = atoms.iter()
            .map(|a| (a.x, a.y, a.z)).collect();
        let bm = vec![vec![0.0; 2]; 2];

        let info = find_nearest_plane(&state, &positions, &bm);
        assert!(info.is_none(), "no neighbors means no nearest plane");
    }

    #[test]
    fn test_update_plane_info_disabled() {
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 0.0, 1.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0, 2],
            vec![1],
            false, // snap disabled
            5.0,
        );
        let positions: Vec<(f64, f64, f64)> = atoms.iter()
            .map(|a| (a.x, a.y, a.z)).collect();
        let mut bm = vec![vec![0.0; 3]; 3];
        bm[0][1] = 1.0; bm[1][0] = 1.0;
        bm[0][2] = 1.0; bm[2][0] = 1.0;

        state.update_plane_info(&positions, &bm, false);
        assert!(!state.snapped, "snap should not engage when disabled");
        // nearest_plane should still be populated
        assert!(state.nearest_plane.is_some());
    }

    #[test]
    fn test_refresh_bond_reorthogonalizes_plane() {
        let mut atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 1.0, 0.0, 0.0),
            Atom::new("H", 2.0, 0.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0],
            vec![1, 2],
            false,
            10.0,
        );
        // Rotate endpoint by 45 degrees
        rotate_endpoint(&mut atoms, &mut state, Side::B, std::f64::consts::FRAC_PI_4);
        state.refresh_bond(&atoms);
        // plane_v and plane_w should still be perpendicular to the new bond_axis
        assert!(state.bond_axis.dot(&state.plane_v).abs() < 1e-8);
        assert!(state.bond_axis.dot(&state.plane_w).abs() < 1e-8);
        assert!(state.plane_v.dot(&state.plane_w).abs() < 1e-8);
    }

    #[test]
    fn test_update_plane_info_within_threshold() {
        // Bond along X, neighbor at (0,1,0). If we set plane_angle close to
        // the snap angle, update_plane_info should set snapped = true.
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("O", 2.0, 0.0, 0.0),
            Atom::new("H", 0.0, 1.0, 0.0),
        ];
        let mut state = BondManipState::new(
            (0, 1),
            &atoms,
            vec![0, 2],
            vec![1],
            true,
            10.0, // 10 degree threshold
        );
        let positions: Vec<(f64, f64, f64)> = atoms.iter()
            .map(|a| (a.x, a.y, a.z)).collect();
        let mut bm = vec![vec![0.0; 3]; 3];
        bm[0][1] = 1.0; bm[1][0] = 1.0;
        bm[0][2] = 1.0; bm[2][0] = 1.0;

        // Find the nearest plane info
        let info = find_nearest_plane(&state, &positions, &bm).unwrap();

        // Set plane_angle close to snap_angle (within threshold)
        let small_offset = 3.0_f64.to_radians(); // 3 degrees
        let dphi = (info.snap_angle + small_offset) - state.plane_angle;
        state.rotate_plane(dphi);

        state.update_plane_info(&positions, &bm, false);
        assert!(state.snapped, "should indicate snap when within threshold");
        assert!(state.nearest_plane.is_some());
        let (ref atoms_vec, _) = state.nearest_plane.as_ref().unwrap();
        assert!(atoms_vec.contains(&2)); // neighbor atom 2 is in the label
    }
}

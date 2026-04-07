use nalgebra::Vector3;

use crate::chem::atom::Atom;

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
    pub confirming: bool,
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
            confirming: false,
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

    /// Recompute bond_axis and bond_length from current atom positions.
    pub fn refresh_bond(&mut self, atoms: &[Atom]) {
        let pa = self.pos_a(atoms);
        let pb = self.pos_b(atoms);
        let diff = pb - pa;
        self.bond_length = diff.norm();
        if self.bond_length > 1e-12 {
            self.bond_axis = diff.normalize();
        }
    }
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
        assert!(!state.confirming);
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
}

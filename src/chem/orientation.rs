//! Standard orientation: align a molecule to its principal axes of inertia.
//!
//! Algorithm (blueprint 4.4):
//! 1. Compute weighted center using atomic numbers as weights
//! 2. Translate molecule so weighted center is at origin
//! 3. Build 3x3 inertia tensor
//! 4. Eigendecompose with nalgebra::SymmetricEigen
//! 5. Sort eigenvectors by eigenvalue descending (largest moment -> X)
//! 6. Build rotation matrix from sorted eigenvectors
//! 7. Ensure right-handed system: if det(R) < 0, negate third column
//! 8. Apply rotation to all atom coordinates

use nalgebra::{Matrix3, SymmetricEigen, Vector3};
use super::elements;
use super::molecule::Molecule;

/// Align the molecule to its principal axes of inertia (standard orientation).
///
/// Uses atomic numbers as weights. After this call:
/// - The weighted center is at the origin
/// - The axes are aligned with principal moments (largest moment along X)
pub fn standard_orientation(mol: &mut Molecule) {
    let n = mol.atoms.len();
    if n == 0 {
        return;
    }

    // Step 1: Compute weighted center using atomic numbers as weights
    let mut total_weight = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;

    let weights: Vec<f64> = mol
        .atoms
        .iter()
        .map(|a| {
            elements::lookup(&a.symbol)
                .map(|e| e.atomic_number as f64)
                .unwrap_or(1.0)
        })
        .collect();

    for (i, atom) in mol.atoms.iter().enumerate() {
        let w = weights[i];
        total_weight += w;
        cx += w * atom.x;
        cy += w * atom.y;
        cz += w * atom.z;
    }

    if total_weight == 0.0 {
        return;
    }

    cx /= total_weight;
    cy /= total_weight;
    cz /= total_weight;

    // Step 2: Translate so weighted center is at origin
    for atom in &mut mol.atoms {
        atom.x -= cx;
        atom.y -= cy;
        atom.z -= cz;
    }

    // For a single atom, no rotation needed
    if n == 1 {
        return;
    }

    // Step 3: Build 3x3 inertia tensor
    let mut ixx = 0.0;
    let mut iyy = 0.0;
    let mut izz = 0.0;
    let mut ixy = 0.0;
    let mut ixz = 0.0;
    let mut iyz = 0.0;

    for (i, atom) in mol.atoms.iter().enumerate() {
        let w = weights[i];
        let x = atom.x;
        let y = atom.y;
        let z = atom.z;

        ixx += w * (y * y + z * z);
        iyy += w * (x * x + z * z);
        izz += w * (x * x + y * y);
        ixy -= w * x * y;
        ixz -= w * x * z;
        iyz -= w * y * z;
    }

    let inertia = Matrix3::new(
        ixx, ixy, ixz,
        ixy, iyy, iyz,
        ixz, iyz, izz,
    );

    // Step 4: Eigendecompose
    let eigen = SymmetricEigen::new(inertia);

    // Step 5: Sort eigenvectors by eigenvalue descending (largest moment -> X axis)
    let mut indices: Vec<usize> = vec![0, 1, 2];
    indices.sort_by(|&a, &b| {
        eigen.eigenvalues[b]
            .partial_cmp(&eigen.eigenvalues[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Step 6: Build rotation matrix from sorted eigenvectors (as columns)
    let mut rot = Matrix3::zeros();
    for (col, &idx) in indices.iter().enumerate() {
        let evec = eigen.eigenvectors.column(idx);
        rot[(0, col)] = evec[0];
        rot[(1, col)] = evec[1];
        rot[(2, col)] = evec[2];
    }

    // Step 7: Ensure right-handed system
    if rot.determinant() < 0.0 {
        rot[(0, 2)] = -rot[(0, 2)];
        rot[(1, 2)] = -rot[(1, 2)];
        rot[(2, 2)] = -rot[(2, 2)];
    }

    // Step 8: Apply rotation to all atom coordinates
    for atom in &mut mol.atoms {
        let v = Vector3::new(atom.x, atom.y, atom.z);
        let rotated = rot.transpose() * v;
        atom.x = rotated[0];
        atom.y = rotated[1];
        atom.z = rotated[2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::atom::Atom;

    /// After standard_orientation, the weighted center should be near the origin.
    #[test]
    fn test_weighted_center_at_origin() {
        let atoms = vec![
            Atom::new("O", 5.0, 3.0, 7.0),
            Atom::new("H", 5.0, 3.757, 6.413),
            Atom::new("H", 5.0, 2.243, 6.413),
        ];
        let mut mol = Molecule::from_atoms("water_shifted", atoms);

        standard_orientation(&mut mol);

        // Compute weighted center after orientation
        let mut total_w = 0.0;
        let mut wx = 0.0;
        let mut wy = 0.0;
        let mut wz = 0.0;
        for atom in &mol.atoms {
            let w = crate::chem::elements::lookup(&atom.symbol)
                .map(|e| e.atomic_number as f64)
                .unwrap_or(1.0);
            total_w += w;
            wx += w * atom.x;
            wy += w * atom.y;
            wz += w * atom.z;
        }
        wx /= total_w;
        wy /= total_w;
        wz /= total_w;

        assert!(wx.abs() < 1e-10, "weighted center x = {}", wx);
        assert!(wy.abs() < 1e-10, "weighted center y = {}", wy);
        assert!(wz.abs() < 1e-10, "weighted center z = {}", wz);
    }

    /// Interatomic distances should be preserved after standard_orientation.
    #[test]
    fn test_distances_preserved() {
        let atoms = vec![
            Atom::new("C", 1.0, 2.0, 3.0),
            Atom::new("O", 2.5, 1.0, 4.0),
            Atom::new("N", 0.5, 3.5, 2.0),
            Atom::new("H", 1.5, 2.5, 3.5),
        ];
        let mut mol = Molecule::from_atoms("test", atoms);

        // Compute distances before
        let dmat_before = mol.distance_matrix();

        standard_orientation(&mut mol);

        // Compute distances after
        let dmat_after = mol.distance_matrix();

        let n = mol.atoms.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let diff = (dmat_before[i][j] - dmat_after[i][j]).abs();
                assert!(
                    diff < 1e-8,
                    "distance [{},{}] changed: {} vs {}",
                    i,
                    j,
                    dmat_before[i][j],
                    dmat_after[i][j]
                );
            }
        }
    }

    /// A single atom should not crash and should end up at the origin.
    #[test]
    fn test_single_atom_no_crash() {
        let atoms = vec![Atom::new("Fe", 5.0, 10.0, -3.0)];
        let mut mol = Molecule::from_atoms("iron", atoms);

        standard_orientation(&mut mol);

        assert!(mol.atoms[0].x.abs() < 1e-10);
        assert!(mol.atoms[0].y.abs() < 1e-10);
        assert!(mol.atoms[0].z.abs() < 1e-10);
    }
}

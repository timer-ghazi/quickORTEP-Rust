//! Non-covalent interaction (NCI) detection — hydrogen bonds.
//!
//! Criteria (blueprint 4.3):
//! - H must be covalently bonded to a donor (N, O, F)
//! - Acceptor must be N, O, or F
//! - Distance(H...Acceptor) <= 2.5 A
//! - Angle(Donor-H-Acceptor) >= 160 degrees
//! - H and Acceptor must NOT already be covalently bonded

use super::atom::Atom;
use super::geometry;
use super::molecule::Molecule;

/// Donor/acceptor element symbols for hydrogen bonding.
const HB_ELEMENTS: &[&str] = &["N", "O", "F"];

/// Check if a symbol is a hydrogen-bond donor/acceptor element.
fn is_hb_element(symbol: &str) -> bool {
    HB_ELEMENTS.contains(&symbol)
}

/// Find the index of the covalent neighbor that is an HB donor for atom `h_idx`.
/// Returns the first N/O/F atom covalently bonded to H.
pub fn find_covalent_donor(mol: &Molecule, h_idx: usize) -> Option<usize> {
    let n = mol.atoms.len();
    if mol.bond_matrix.is_empty() {
        return None;
    }
    for j in 0..n {
        if j == h_idx {
            continue;
        }
        if mol.bond_matrix[h_idx][j] == 1.0 && is_hb_element(&mol.atoms[j].symbol) {
            return Some(j);
        }
    }
    None
}

/// Detect hydrogen bonds and mark them in `bond_matrix` with value 0.5.
///
/// Prerequisites: covalent bonds must already be detected (bond_matrix populated).
pub fn detect_hydrogen_bonds(mol: &mut Molecule) {
    let n = mol.atoms.len();
    if mol.bond_matrix.is_empty() || n == 0 {
        return;
    }

    // Collect H-bond pairs first, then apply (avoid borrow issues).
    let mut hbonds: Vec<(usize, usize)> = Vec::new();

    for h_idx in 0..n {
        if mol.atoms[h_idx].symbol != "H" {
            continue;
        }

        // Find covalent donor for this H
        let donor_idx = match find_covalent_donor(mol, h_idx) {
            Some(d) => d,
            None => continue,
        };

        for acc_idx in 0..n {
            if acc_idx == h_idx || acc_idx == donor_idx {
                continue;
            }

            // Acceptor must be N, O, or F
            if !is_hb_element(&mol.atoms[acc_idx].symbol) {
                continue;
            }

            // Must not be covalently bonded to H
            if mol.bond_matrix[h_idx][acc_idx] == 1.0 {
                continue;
            }

            // Distance check: H...Acceptor <= 2.5 A
            let dist = mol.atoms[h_idx].distance_to(&mol.atoms[acc_idx]);
            if dist > 2.5 {
                continue;
            }

            // Angle check: Donor-H-Acceptor >= 160 degrees
            // geometry::angle(a, b, c) returns the angle at vertex b
            let donor_atom = &mol.atoms[donor_idx];
            let h_atom = &mol.atoms[h_idx];
            let acc_atom = &mol.atoms[acc_idx];

            // Create temporary Atom objects for the angle function
            let a = Atom::new(&donor_atom.symbol, donor_atom.x, donor_atom.y, donor_atom.z);
            let b = Atom::new(&h_atom.symbol, h_atom.x, h_atom.y, h_atom.z);
            let c = Atom::new(&acc_atom.symbol, acc_atom.x, acc_atom.y, acc_atom.z);

            let ang = geometry::angle(&a, &b, &c);
            if ang >= 160.0 {
                hbonds.push((h_idx, acc_idx));
            }
        }
    }

    // Apply H-bonds to bond_matrix
    for (h, acc) in hbonds {
        mol.bond_matrix[h][acc] = 0.5;
        mol.bond_matrix[acc][h] = 0.5;
    }
}

/// Sigma-hole bond detection (halogen bonds + chalcogen bonds).
///
/// Blueprint 4.3 Priority 1:
/// - Halogen donors: Cl, Br, I (angle cutoff 120°)
/// - Chalcogen donors: S, Se, Te (angle cutoff 130°)
/// - Acceptors: N, O, F, S, Cl, Br, I
/// - Distance < 0.9 * (vdW_radius_i + vdW_radius_j)
/// - Not covalently bonded to each other
pub fn detect_sigma_hole_bonds(mol: &mut Molecule) {
    let n = mol.atoms.len();
    if mol.bond_matrix.is_empty() || n == 0 {
        return;
    }

    let halogen_donors = ["Cl", "Br", "I"];
    let chalcogen_donors = ["S", "Se", "Te"];
    let acceptors = ["N", "O", "F", "S", "Cl", "Br", "I"];

    let mut sigma_bonds: Vec<(usize, usize)> = Vec::new();

    for donor_idx in 0..n {
        let sym = mol.atoms[donor_idx].symbol.as_str();

        let (is_halogen, is_chalcogen) = (
            halogen_donors.contains(&sym),
            chalcogen_donors.contains(&sym),
        );

        if !is_halogen && !is_chalcogen {
            continue;
        }

        let angle_cutoff = if is_halogen { 120.0 } else { 130.0 };

        // Find the covalent neighbor of the donor (the atom it's bonded to)
        let cov_neighbor = (0..n).find(|&j| {
            j != donor_idx && mol.bond_matrix[donor_idx][j] >= 1.0
        });

        for acc_idx in 0..n {
            if acc_idx == donor_idx {
                continue;
            }

            // Acceptor check
            if !acceptors.contains(&mol.atoms[acc_idx].symbol.as_str()) {
                continue;
            }

            // Not covalently bonded
            if mol.bond_matrix[donor_idx][acc_idx] >= 1.0 {
                continue;
            }

            // Already has an NCI bond
            if mol.bond_matrix[donor_idx][acc_idx] > 0.0 {
                continue;
            }

            // Distance check: < 0.9 * (vdW_i + vdW_j)
            let vdw_donor = super::elements::lookup(&mol.atoms[donor_idx].symbol)
                .and_then(|e| e.vdw_radius)
                .unwrap_or(2.0);
            let vdw_acc = super::elements::lookup(&mol.atoms[acc_idx].symbol)
                .and_then(|e| e.vdw_radius)
                .unwrap_or(2.0);

            let dist = mol.atoms[donor_idx].distance_to(&mol.atoms[acc_idx]);
            if dist >= 0.9 * (vdw_donor + vdw_acc) {
                continue;
            }

            // Angle check: Neighbor-Donor-Acceptor >= angle_cutoff
            if let Some(neighbor) = cov_neighbor {
                let a = Atom::new(&mol.atoms[neighbor].symbol, mol.atoms[neighbor].x, mol.atoms[neighbor].y, mol.atoms[neighbor].z);
                let b = Atom::new(&mol.atoms[donor_idx].symbol, mol.atoms[donor_idx].x, mol.atoms[donor_idx].y, mol.atoms[donor_idx].z);
                let c = Atom::new(&mol.atoms[acc_idx].symbol, mol.atoms[acc_idx].x, mol.atoms[acc_idx].y, mol.atoms[acc_idx].z);
                let ang = geometry::angle(&a, &b, &c);
                if ang >= angle_cutoff {
                    sigma_bonds.push((donor_idx, acc_idx));
                }
            }
        }
    }

    for (d, a) in sigma_bonds {
        mol.bond_matrix[d][a] = 0.5;
        mol.bond_matrix[a][d] = 0.5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::bond_detection;

    /// Water dimer geometry with a hydrogen bond.
    /// Water 1: O at origin, two H atoms.
    /// Water 2: O placed along the H-bond axis so that H...O <= 2.5 A
    /// and Donor-H-Acceptor angle >= 160 degrees.
    #[test]
    fn test_water_dimer_hbond() {
        // Water 1: O-H bond ~ 0.96 A, angle ~104.5
        // Water 2: acceptor O placed so H...O ~ 1.8 A along the O-H direction
        let atoms = vec![
            // Water 1
            Atom::new("O", 0.0000, 0.0000, 0.0000),       // 0: donor O
            Atom::new("H", 0.0000, 0.0000, 0.9600),       // 1: H that forms H-bond
            Atom::new("H", 0.9266, 0.0000, -0.2400),      // 2: other H
            // Water 2
            Atom::new("O", 0.0000, 0.0000, 2.7600),       // 3: acceptor O (1.8 A from H at idx 1)
            Atom::new("H", 0.7572, 0.0000, 3.3465),       // 4
            Atom::new("H", -0.7572, 0.0000, 3.3465),      // 5
        ];
        let mut mol = Molecule::from_atoms("water_dimer", atoms);

        // First detect covalent bonds
        bond_detection::detect_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);

        // Verify covalent bonds exist for water 1
        assert_eq!(mol.bond_matrix[0][1], 1.0, "O-H covalent bond should exist");
        assert_eq!(mol.bond_matrix[0][2], 1.0, "O-H covalent bond should exist");

        // Now detect hydrogen bonds
        detect_hydrogen_bonds(&mut mol);

        // H at index 1 should have H-bond to O at index 3
        // Distance: 2.76 - 0.96 = 1.8 A (< 2.5)
        // Angle: O(0)-H(1)-O(3) should be 180 degrees (collinear)
        assert_eq!(mol.bond_matrix[1][3], 0.5, "H-bond should be marked as 0.5");
        assert_eq!(mol.bond_matrix[3][1], 0.5, "H-bond should be symmetric");
    }

    /// Two methane molecules should have no hydrogen bonds (C is not a donor).
    #[test]
    fn test_two_ch4_no_hbonds() {
        let atoms = vec![
            // CH4 #1
            Atom::new("C", 0.0000, 0.0000, 0.0000),
            Atom::new("H", 0.6276, 0.6276, 0.6276),
            Atom::new("H", 0.6276, -0.6276, -0.6276),
            Atom::new("H", -0.6276, 0.6276, -0.6276),
            Atom::new("H", -0.6276, -0.6276, 0.6276),
            // CH4 #2 nearby
            Atom::new("C", 3.0000, 0.0000, 0.0000),
            Atom::new("H", 3.6276, 0.6276, 0.6276),
            Atom::new("H", 3.6276, -0.6276, -0.6276),
            Atom::new("H", 2.3724, 0.6276, -0.6276),
            Atom::new("H", 2.3724, -0.6276, 0.6276),
        ];
        let mut mol = Molecule::from_atoms("two_ch4", atoms);
        bond_detection::detect_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
        detect_hydrogen_bonds(&mut mol);

        // No bond_matrix entry should be 0.5
        let hbond_count: usize = mol
            .bond_matrix
            .iter()
            .flat_map(|row| row.iter())
            .filter(|&&v| v == 0.5)
            .count();
        assert_eq!(hbond_count, 0, "CH4 molecules should have no hydrogen bonds");
    }

    /// Test the find_covalent_donor helper.
    #[test]
    fn test_find_covalent_donor() {
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 0.0),
            Atom::new("H", 0.0, 0.0, 0.96),
            Atom::new("H", 0.93, 0.0, -0.24),
        ];
        let mut mol = Molecule::from_atoms("water", atoms);
        bond_detection::detect_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);

        // H at index 1 should have O at index 0 as donor
        assert_eq!(find_covalent_donor(&mol, 1), Some(0));
        // H at index 2 should have O at index 0 as donor
        assert_eq!(find_covalent_donor(&mol, 2), Some(0));
        // O at index 0 has no N/O/F covalent neighbor that makes it a "donor H"
        // (O is not H, so this won't normally be called, but let's verify it returns None
        //  since O's neighbors are H, not N/O/F)
        assert_eq!(find_covalent_donor(&mol, 0), None);
    }
}

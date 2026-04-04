use super::elements;
use super::molecule::Molecule;

pub const DEFAULT_TOLERANCE: f64 = 0.3;

pub fn detect_bonds(molecule: &mut Molecule, tolerance: f64) {
    let n = molecule.atoms.len();
    molecule.bond_matrix = vec![vec![0.0; n]; n];

    for i in 0..n {
        let ri = elements::covalent_radius(&molecule.atoms[i].symbol, "cordero", "single")
            .unwrap_or(1.0);
        for j in (i + 1)..n {
            let rj = elements::covalent_radius(&molecule.atoms[j].symbol, "cordero", "single")
                .unwrap_or(1.0);
            let dist = molecule.atoms[i].distance_to(&molecule.atoms[j]);
            let threshold = ri + rj + tolerance;
            if dist <= threshold && dist > 0.01 {
                molecule.bond_matrix[i][j] = 1.0;
                molecule.bond_matrix[j][i] = 1.0;
            }
        }
    }
}

pub fn detect_fragments(molecule: &mut Molecule) {
    let n = molecule.atoms.len();
    let mut visited = vec![false; n];
    let mut fragment_id = 0;
    molecule.fragments.clear();

    for start in 0..n {
        if visited[start] {
            continue;
        }
        let mut stack = vec![start];
        let mut fragment = Vec::new();
        while let Some(atom) = stack.pop() {
            if visited[atom] {
                continue;
            }
            visited[atom] = true;
            fragment.push(atom);
            for (j, &is_visited) in visited.iter().enumerate().take(n) {
                if !is_visited && molecule.bond_matrix[atom][j] > 0.0 {
                    stack.push(j);
                }
            }
        }
        molecule.fragments.insert(fragment_id, fragment);
        fragment_id += 1;
    }
}

pub fn analyze_bonds(molecule: &mut Molecule, tolerance: f64) {
    detect_bonds(molecule, tolerance);
    detect_fragments(molecule);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::atom::Atom;

    fn water() -> Molecule {
        let atoms = vec![
            Atom::new("O", 0.0000, 0.0000, 0.1173),
            Atom::new("H", 0.0000, 0.7572, -0.4692),
            Atom::new("H", 0.0000, -0.7572, -0.4692),
        ];
        Molecule::from_atoms("water", atoms)
    }

    fn ethanol() -> Molecule {
        let atoms = vec![
            Atom::new("C", -0.7516, 0.0225, -0.0209),
            Atom::new("C", 0.7516, -0.0225, 0.0209),
            Atom::new("O", 1.1663, -0.0137, 1.3622),
            Atom::new("H", -1.1663, 0.0137, -1.0334),
            Atom::new("H", -1.1392, 0.9329, 0.4537),
            Atom::new("H", -1.1660, -0.8358, 0.5280),
            Atom::new("H", 1.1660, 0.8358, -0.5280),
            Atom::new("H", 1.1392, -0.9329, -0.4537),
            Atom::new("H", 0.8150, 0.8210, 1.7645),
        ];
        Molecule::from_atoms("ethanol", atoms)
    }

    fn two_waters() -> Molecule {
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 0.0),
            Atom::new("H", 0.0, 0.757, -0.587),
            Atom::new("H", 0.0, -0.757, -0.587),
            Atom::new("O", 5.0, 0.0, 0.0),
            Atom::new("H", 5.0, 0.757, -0.587),
            Atom::new("H", 5.0, -0.757, -0.587),
        ];
        Molecule::from_atoms("two_waters", atoms)
    }

    #[test]
    fn test_water_bonds() {
        let mut mol = water();
        detect_bonds(&mut mol, DEFAULT_TOLERANCE);
        let bond_count: usize = mol.bond_matrix.iter()
            .flat_map(|row| row.iter())
            .filter(|&&v| v > 0.0)
            .count();
        assert_eq!(bond_count, 4); // 2 bonds × 2 symmetric entries
        assert_eq!(mol.bond_matrix[0][1], 1.0);
        assert_eq!(mol.bond_matrix[0][2], 1.0);
        assert_eq!(mol.bond_matrix[1][2], 0.0);
    }

    #[test]
    fn test_ethanol_bonds() {
        let mut mol = ethanol();
        detect_bonds(&mut mol, DEFAULT_TOLERANCE);
        let mut bond_count = 0;
        for i in 0..mol.atoms.len() {
            for j in (i + 1)..mol.atoms.len() {
                if mol.bond_matrix[i][j] > 0.0 {
                    bond_count += 1;
                }
            }
        }
        assert_eq!(bond_count, 8);
        assert_eq!(mol.bond_matrix[0][1], 1.0); // C-C
        assert_eq!(mol.bond_matrix[1][2], 1.0); // C-O
    }

    #[test]
    fn test_no_self_bonds() {
        let mut mol = water();
        detect_bonds(&mut mol, DEFAULT_TOLERANCE);
        for i in 0..mol.atoms.len() {
            assert_eq!(mol.bond_matrix[i][i], 0.0);
        }
    }

    #[test]
    fn test_symmetric_matrix() {
        let mut mol = water();
        detect_bonds(&mut mol, DEFAULT_TOLERANCE);
        for i in 0..mol.atoms.len() {
            for j in 0..mol.atoms.len() {
                assert_eq!(mol.bond_matrix[i][j], mol.bond_matrix[j][i]);
            }
        }
    }

    #[test]
    fn test_water_single_fragment() {
        let mut mol = water();
        analyze_bonds(&mut mol, DEFAULT_TOLERANCE);
        assert_eq!(mol.fragments.len(), 1);
        assert_eq!(mol.fragments[&0].len(), 3);
    }

    #[test]
    fn test_two_fragments() {
        let mut mol = two_waters();
        analyze_bonds(&mut mol, DEFAULT_TOLERANCE);
        assert_eq!(mol.fragments.len(), 2);
        let mut sizes: Vec<usize> = mol.fragments.values().map(|v| v.len()).collect();
        sizes.sort();
        assert_eq!(sizes, vec![3, 3]);
    }

    #[test]
    fn test_no_bonds_far_apart() {
        let atoms = vec![
            Atom::new("H", 0.0, 0.0, 0.0),
            Atom::new("H", 100.0, 0.0, 0.0),
        ];
        let mut mol = Molecule::from_atoms("far", atoms);
        detect_bonds(&mut mol, DEFAULT_TOLERANCE);
        assert_eq!(mol.bond_matrix[0][1], 0.0);
    }

    #[test]
    fn test_tolerance_effect() {
        let atoms = vec![
            Atom::new("H", 0.0, 0.0, 0.0),
            Atom::new("H", 0.90, 0.0, 0.0),
        ];
        let mut mol = Molecule::from_atoms("test", atoms);
        detect_bonds(&mut mol, 0.0);
        assert_eq!(mol.bond_matrix[0][1], 0.0);
        detect_bonds(&mut mol, 0.3);
        assert_eq!(mol.bond_matrix[0][1], 1.0);
    }
}

use crate::chem::elements;
use crate::chem::molecule::Molecule;
use super::color::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BondKind {
    Covalent,
    Nci,
    Ts,
    Distance,
}

impl BondKind {
    pub fn next(self) -> Self {
        match self {
            BondKind::Covalent => BondKind::Nci,
            BondKind::Nci => BondKind::Ts,
            BondKind::Ts => BondKind::Distance,
            BondKind::Distance => BondKind::Covalent,
        }
    }

    /// Decode a `Molecule::bond_matrix` entry into a bond kind.
    ///
    /// The matrix codes are 1.0 covalent, 0.75 TS, 0.5 NCI and 0.25 distance
    /// (written by `ui::bond_edit` and `chem::nci`); a value is decoded to the
    /// nearest code. Zero or negative means "no bond".
    pub fn from_matrix_value(value: f64) -> Option<BondKind> {
        if value <= 0.0 {
            None
        } else if value >= 0.875 {
            Some(BondKind::Covalent)
        } else if value >= 0.625 {
            Some(BondKind::Ts)
        } else if value >= 0.375 {
            Some(BondKind::Nci)
        } else {
            Some(BondKind::Distance)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bond {
    pub atom1: usize,
    pub atom2: usize,
    pub kind: BondKind,
}

#[derive(Debug, Clone)]
pub struct OrtepAtom {
    pub symbol: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub index: usize,
    pub color: Color,
    pub covalent_radius: f64,
    pub selected: bool,
    pub visible: bool,
    /// Drawn faded towards the background (see `render::dim`).
    pub dimmed: bool,
}

#[derive(Debug, Clone)]
pub struct OrtepMolecule {
    pub atoms: Vec<OrtepAtom>,
    pub bonds: Vec<Bond>,
    pub vectors: Vec<(f64, f64, f64)>,
    pub vector_scale: f64,
}

impl OrtepMolecule {
    pub fn from_molecule(mol: &Molecule) -> Self {
        Self::from_molecule_filtered(mol, true)
    }

    pub fn from_molecule_filtered(mol: &Molecule, show_hydrogens: bool) -> Self {
        let atoms = mol.atoms.iter().enumerate().map(|(i, a)| {
            let color = elements::color_rgb(&a.symbol, "Rasmol")
                .map(Color::from_rgb)
                .unwrap_or(Color::GRAY);
            let covalent_radius = elements::covalent_radius(&a.symbol, "cordero", "single")
                .unwrap_or(1.0);
            let visible = show_hydrogens || a.symbol != "H";
            OrtepAtom {
                symbol: a.symbol.clone(),
                x: a.x, y: a.y, z: a.z,
                index: i + 1,
                color,
                covalent_radius,
                selected: false,
                visible,
                dimmed: false,
            }
        }).collect::<Vec<_>>();

        let mut bonds = Vec::new();
        let n = mol.atoms.len();
        for i in 0..n {
            for j in (i + 1)..n {
                if i < mol.bond_matrix.len() && j < mol.bond_matrix[i].len() {
                    if let Some(kind) = BondKind::from_matrix_value(mol.bond_matrix[i][j]) {
                        // Skip bonds where either atom is invisible
                        if !atoms[i].visible || !atoms[j].visible {
                            continue;
                        }
                        bonds.push(Bond { atom1: i, atom2: j, kind });
                    }
                }
            }
        }

        Self { atoms, bonds, vectors: Vec::new(), vector_scale: 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::atom::Atom;

    fn water_molecule() -> Molecule {
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 0.1173),
            Atom::new("H", 0.0, 0.7572, -0.4692),
            Atom::new("H", 0.0, -0.7572, -0.4692),
        ];
        Molecule::from_atoms("water", atoms)
    }

    #[test]
    fn test_from_molecule_atoms() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert_eq!(ortep.atoms.len(), 3);
        assert_eq!(ortep.atoms[0].symbol, "O");
        assert_eq!(ortep.atoms[0].index, 1);
    }

    #[test]
    fn test_atom_colors() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert_eq!(ortep.atoms[0].color, Color::new(240, 0, 0)); // O Rasmol
        assert_eq!(ortep.atoms[1].color, Color::WHITE); // H Rasmol
    }

    #[test]
    fn test_covalent_radii() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert!((ortep.atoms[0].covalent_radius - 0.66).abs() < 0.01);
        assert!((ortep.atoms[1].covalent_radius - 0.31).abs() < 0.01);
    }

    #[test]
    fn test_no_bonds_without_detection() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert!(ortep.bonds.is_empty());
    }

    #[test]
    fn test_bonds_from_matrix() {
        let mut mol = water_molecule();
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        mol.bond_matrix[0][2] = 1.0;
        mol.bond_matrix[2][0] = 1.0;
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert_eq!(ortep.bonds.len(), 2);
    }

    #[test]
    fn test_from_matrix_value_decodes_all_codes() {
        assert_eq!(BondKind::from_matrix_value(1.0), Some(BondKind::Covalent));
        assert_eq!(BondKind::from_matrix_value(0.75), Some(BondKind::Ts));
        assert_eq!(BondKind::from_matrix_value(0.5), Some(BondKind::Nci));
        assert_eq!(BondKind::from_matrix_value(0.25), Some(BondKind::Distance));
        assert_eq!(BondKind::from_matrix_value(0.0), None);
        assert_eq!(BondKind::from_matrix_value(-1.0), None);
    }

    #[test]
    fn test_bonds_from_matrix_keep_all_four_kinds() {
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("C", 1.5, 0.0, 0.0),
            Atom::new("C", 3.0, 0.0, 0.0),
            Atom::new("C", 4.5, 0.0, 0.0),
            Atom::new("C", 6.0, 0.0, 0.0),
        ];
        let mut mol = Molecule::from_atoms("chain", atoms);
        for (i, v) in [1.0, 0.75, 0.5, 0.25].iter().enumerate() {
            mol.bond_matrix[i][i + 1] = *v;
            mol.bond_matrix[i + 1][i] = *v;
        }
        let ortep = OrtepMolecule::from_molecule(&mol);
        let kinds: Vec<BondKind> = ortep.bonds.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![BondKind::Covalent, BondKind::Ts, BondKind::Nci, BondKind::Distance]
        );
    }

    #[test]
    fn test_bond_kind_cycle() {
        assert_eq!(BondKind::Covalent.next(), BondKind::Nci);
        assert_eq!(BondKind::Distance.next(), BondKind::Covalent);
    }

    #[test]
    fn test_all_atoms_visible_by_default() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert!(ortep.atoms.iter().all(|a| a.visible));
    }

    #[test]
    fn test_snapshot_hides_hydrogens() {
        let mut mol = water_molecule();
        crate::chem::bond_detection::analyze_bonds(&mut mol, 0.3);
        let ortep = OrtepMolecule::from_molecule_filtered(&mol, false);
        // O should be visible, both H should not
        assert!(ortep.atoms[0].visible);
        assert!(!ortep.atoms[1].visible);
        assert!(!ortep.atoms[2].visible);
    }

    #[test]
    fn test_snapshot_show_hydrogens() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule_filtered(&mol, true);
        assert!(ortep.atoms.iter().all(|a| a.visible));
    }

    #[test]
    fn test_hidden_atoms_preserve_indices() {
        let mol = water_molecule();
        let ortep = OrtepMolecule::from_molecule_filtered(&mol, false);
        // All 3 atoms still present, indices unchanged
        assert_eq!(ortep.atoms.len(), 3);
        assert_eq!(ortep.atoms[0].index, 1);
        assert_eq!(ortep.atoms[1].index, 2);
        assert_eq!(ortep.atoms[2].index, 3);
    }

    #[test]
    fn test_bonds_to_hidden_atoms_hidden() {
        let mut mol = water_molecule();
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        mol.bond_matrix[0][2] = 1.0;
        mol.bond_matrix[2][0] = 1.0;
        let ortep = OrtepMolecule::from_molecule_filtered(&mol, false);
        // Bonds to H atoms should be excluded
        assert_eq!(ortep.bonds.len(), 0);
    }
}

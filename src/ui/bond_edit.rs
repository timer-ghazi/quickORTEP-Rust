use crate::render::ortep::BondKind;

#[derive(Debug, Clone)]
pub enum BondEdit {
    Add { atom1: usize, atom2: usize, kind: BondKind },
    Remove { atom1: usize, atom2: usize },
    ChangeType { atom1: usize, atom2: usize, kind: BondKind },
}

#[derive(Debug, Clone, Default)]
pub struct BondEditTracker {
    pub edits: Vec<BondEdit>,
    pub propagate: bool,
}

impl BondEditTracker {
    pub fn new() -> Self { Self::default() }

    pub fn record(&mut self, edit: BondEdit) {
        let (a1, a2) = match &edit {
            BondEdit::Add { atom1, atom2, .. } => (*atom1, *atom2),
            BondEdit::Remove { atom1, atom2 } => (*atom1, *atom2),
            BondEdit::ChangeType { atom1, atom2, .. } => (*atom1, *atom2),
        };
        self.edits.retain(|e| {
            let (ea1, ea2) = match e {
                BondEdit::Add { atom1, atom2, .. } => (*atom1, *atom2),
                BondEdit::Remove { atom1, atom2 } => (*atom1, *atom2),
                BondEdit::ChangeType { atom1, atom2, .. } => (*atom1, *atom2),
            };
            !((ea1 == a1 && ea2 == a2) || (ea1 == a2 && ea2 == a1))
        });
        self.edits.push(edit);
    }

    pub fn clear(&mut self) { self.edits.clear(); }
    pub fn toggle_propagation(&mut self) { self.propagate = !self.propagate; }

    /// Replay all recorded edits onto a molecule's bond_matrix.
    /// Skips edits that reference out-of-range atom indices.
    pub fn apply_to_molecule(&self, mol: &mut crate::chem::molecule::Molecule) {
        let n = mol.atoms.len();
        for edit in &self.edits {
            match edit {
                BondEdit::Add { atom1, atom2, kind } => {
                    if *atom1 < n && *atom2 < n {
                        let val = bond_kind_to_matrix_value(*kind);
                        mol.bond_matrix[*atom1][*atom2] = val;
                        mol.bond_matrix[*atom2][*atom1] = val;
                    }
                }
                BondEdit::Remove { atom1, atom2 } => {
                    if *atom1 < n && *atom2 < n {
                        mol.bond_matrix[*atom1][*atom2] = 0.0;
                        mol.bond_matrix[*atom2][*atom1] = 0.0;
                    }
                }
                BondEdit::ChangeType { atom1, atom2, kind } => {
                    if *atom1 < n && *atom2 < n {
                        let val = bond_kind_to_matrix_value(*kind);
                        mol.bond_matrix[*atom1][*atom2] = val;
                        mol.bond_matrix[*atom2][*atom1] = val;
                    }
                }
            }
        }
    }
}

fn bond_kind_to_matrix_value(kind: BondKind) -> f64 {
    match kind {
        BondKind::Covalent => 1.0,
        BondKind::Nci => 0.5,
        BondKind::Ts => 0.75,
        BondKind::Distance => 0.25,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_and_clear() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 0, atom2: 1, kind: BondKind::Covalent });
        assert_eq!(t.edits.len(), 1);
        t.clear();
        assert!(t.edits.is_empty());
    }

    #[test]
    fn test_record_replaces_same_pair() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 0, atom2: 1, kind: BondKind::Covalent });
        t.record(BondEdit::ChangeType { atom1: 0, atom2: 1, kind: BondKind::Nci });
        assert_eq!(t.edits.len(), 1);
    }

    #[test]
    fn test_toggle_propagation() {
        let mut t = BondEditTracker::new();
        assert!(!t.propagate);
        t.toggle_propagation();
        assert!(t.propagate);
    }

    #[test]
    fn test_apply_add_bond() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 0, atom2: 1, kind: BondKind::Covalent });
        let atoms = vec![
            crate::chem::atom::Atom::new("O", 0.0, 0.0, 0.0),
            crate::chem::atom::Atom::new("H", 1.0, 0.0, 0.0),
        ];
        let mut mol = crate::chem::molecule::Molecule::from_atoms("test", atoms);
        t.apply_to_molecule(&mut mol);
        assert_eq!(mol.bond_matrix[0][1], 1.0);
        assert_eq!(mol.bond_matrix[1][0], 1.0);
    }

    #[test]
    fn test_apply_remove_bond() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Remove { atom1: 0, atom2: 1 });
        let atoms = vec![
            crate::chem::atom::Atom::new("O", 0.0, 0.0, 0.0),
            crate::chem::atom::Atom::new("H", 1.0, 0.0, 0.0),
        ];
        let mut mol = crate::chem::molecule::Molecule::from_atoms("test", atoms);
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        t.apply_to_molecule(&mut mol);
        assert_eq!(mol.bond_matrix[0][1], 0.0);
        assert_eq!(mol.bond_matrix[1][0], 0.0);
    }

    #[test]
    fn test_apply_change_type() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::ChangeType { atom1: 0, atom2: 1, kind: BondKind::Nci });
        let atoms = vec![
            crate::chem::atom::Atom::new("O", 0.0, 0.0, 0.0),
            crate::chem::atom::Atom::new("H", 1.0, 0.0, 0.0),
        ];
        let mut mol = crate::chem::molecule::Molecule::from_atoms("test", atoms);
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        t.apply_to_molecule(&mut mol);
        assert_eq!(mol.bond_matrix[0][1], 0.5);
        assert_eq!(mol.bond_matrix[1][0], 0.5);
    }

    #[test]
    fn test_bond_kind_matrix_value_round_trip() {
        for kind in [BondKind::Covalent, BondKind::Ts, BondKind::Nci, BondKind::Distance] {
            let value = bond_kind_to_matrix_value(kind);
            assert_eq!(BondKind::from_matrix_value(value), Some(kind), "kind {:?}", kind);
        }
    }

    #[test]
    fn test_bond_edits_round_trip_through_snapshot() {
        // Each kind written by an edit must come back as the same kind in the
        // OrtepMolecule that the renderer draws.
        for kind in [BondKind::Covalent, BondKind::Ts, BondKind::Nci, BondKind::Distance] {
            let atoms = vec![
                crate::chem::atom::Atom::new("C", 0.0, 0.0, 0.0),
                crate::chem::atom::Atom::new("C", 1.5, 0.0, 0.0),
            ];
            let mut mol = crate::chem::molecule::Molecule::from_atoms("test", atoms);
            let mut t = BondEditTracker::new();
            t.record(BondEdit::Add { atom1: 0, atom2: 1, kind });
            t.apply_to_molecule(&mut mol);
            let ortep = crate::render::ortep::OrtepMolecule::from_molecule(&mol);
            assert_eq!(ortep.bonds.len(), 1);
            assert_eq!(ortep.bonds[0].kind, kind);
        }
    }

    #[test]
    fn test_apply_skips_out_of_range() {
        let mut t = BondEditTracker::new();
        t.record(BondEdit::Add { atom1: 10, atom2: 20, kind: BondKind::Covalent });
        let atoms = vec![crate::chem::atom::Atom::new("H", 0.0, 0.0, 0.0)];
        let mut mol = crate::chem::molecule::Molecule::from_atoms("test", atoms);
        // Should not panic
        t.apply_to_molecule(&mut mol);
        assert_eq!(mol.bond_matrix.len(), 1);
    }
}

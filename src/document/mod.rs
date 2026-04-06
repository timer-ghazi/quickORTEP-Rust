use crate::chem::bond_detection;
use crate::chem::molecule::Molecule;
use crate::chem::nci;
use crate::chem::orientation;
use crate::chem::trajectory::Trajectory;
use crate::render::ortep::OrtepMolecule;
use crate::ui::bond_edit::BondEditTracker;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditScope {
    CurrentFrame,
    AllFrames,
}

pub struct Document {
    pub trajectory: Trajectory,
    pub current_frame: usize,
    pub molecule: Molecule,
    pub bond_edits: BondEditTracker,
    pub edit_scope: EditScope,
}

impl Document {
    pub fn new(mut trajectory: Trajectory, initial_frame: usize) -> Result<Self, String> {
        let frame_count = trajectory.frame_count();
        let frame = if frame_count > 0 {
            initial_frame.min(frame_count - 1)
        } else {
            0
        };
        let mut molecule = trajectory.get_frame_cloned(frame)?;
        Self::prepare_molecule(&mut molecule);
        Ok(Self {
            trajectory,
            current_frame: frame,
            molecule,
            bond_edits: BondEditTracker::new(),
            edit_scope: EditScope::CurrentFrame,
        })
    }

    fn prepare_molecule(mol: &mut Molecule) {
        bond_detection::analyze_bonds(mol, bond_detection::DEFAULT_TOLERANCE);
        nci::detect_hydrogen_bonds(mol);
        nci::detect_sigma_hole_bonds(mol);
    }

    pub fn go_to_frame(&mut self, index: usize) -> Result<(), String> {
        let max = self.trajectory.frame_count().saturating_sub(1);
        let clamped = index.min(max);
        if clamped == self.current_frame {
            return Ok(());
        }
        let mut mol = self.trajectory.get_frame_cloned(clamped)?;
        Self::prepare_molecule(&mut mol);
        self.bond_edits.apply_to_molecule(&mut mol);
        self.molecule = mol;
        self.current_frame = clamped;
        Ok(())
    }

    pub fn rebuild_current(&mut self) -> Result<(), String> {
        let mut mol = self.trajectory.get_frame_cloned(self.current_frame)?;
        Self::prepare_molecule(&mut mol);
        self.bond_edits.apply_to_molecule(&mut mol);
        self.molecule = mol;
        Ok(())
    }

    pub fn snapshot(&self, show_hydrogens: bool) -> OrtepMolecule {
        OrtepMolecule::from_molecule_filtered(&self.molecule, show_hydrogens)
    }

    pub fn apply_standard_orientation(&mut self, scope: EditScope) {
        match scope {
            EditScope::CurrentFrame => {
                orientation::standard_orientation(&mut self.molecule);
            }
            EditScope::AllFrames => {
                orientation::standard_orientation(&mut self.molecule);
                self.trajectory
                    .update_frame(self.current_frame, self.molecule.clone());
                for i in 0..self.trajectory.frame_count() {
                    if i == self.current_frame {
                        continue;
                    }
                    if let Ok(mut mol) = self.trajectory.get_frame_cloned(i) {
                        orientation::standard_orientation(&mut mol);
                        self.trajectory.update_frame(i, mol);
                    }
                }
            }
        }
    }

    pub fn frame_count(&self) -> usize {
        self.trajectory.frame_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers;
    use crate::render::ortep::BondKind;
    use crate::ui::bond_edit::BondEdit;

    fn load_test_doc(name: &str) -> Document {
        let path = format!("{}/test_data/{}", env!("CARGO_MANIFEST_DIR"), name);
        let result = parsers::load_file(&path).unwrap();
        let traj = Trajectory::new(result.raw_frames, result.metadata, &path);
        let frame_count = traj.frame_count();
        Document::new(traj, frame_count.saturating_sub(1)).unwrap()
    }

    #[test]
    fn test_new_document() {
        let doc = load_test_doc("water.xyz");
        assert_eq!(doc.current_frame, 0);
        assert_eq!(doc.molecule.atom_count(), 3);
        assert!(!doc.molecule.bond_matrix.is_empty());
        // Bond detection should have run
        assert!(doc.molecule.bond_matrix[0][1] > 0.0);
    }

    #[test]
    fn test_go_to_frame() {
        let mut doc = load_test_doc("trajectory.xyz");
        assert_eq!(doc.current_frame, 2); // last frame
        doc.go_to_frame(0).unwrap();
        assert_eq!(doc.current_frame, 0);
        assert_eq!(doc.molecule.atom_count(), 3);
    }

    #[test]
    fn test_go_to_frame_clamps() {
        let mut doc = load_test_doc("trajectory.xyz");
        doc.go_to_frame(999).unwrap();
        assert_eq!(doc.current_frame, 2); // clamped to last
    }

    #[test]
    fn test_go_to_frame_same_noop() {
        let mut doc = load_test_doc("trajectory.xyz");
        let frame = doc.current_frame;
        doc.go_to_frame(frame).unwrap();
        assert_eq!(doc.current_frame, frame);
    }

    #[test]
    fn test_bond_edits_persist_across_frames() {
        let mut doc = load_test_doc("trajectory.xyz");
        // Add a bond on frame 2
        doc.bond_edits.record(BondEdit::Add {
            atom1: 0,
            atom2: 2,
            kind: BondKind::Distance,
        });
        // Navigate away and back
        doc.go_to_frame(0).unwrap();
        doc.go_to_frame(2).unwrap();
        // Bond edit should have been reapplied
        assert!(doc.molecule.bond_matrix[0][2] > 0.0);
    }

    #[test]
    fn test_snapshot_produces_ortep() {
        let doc = load_test_doc("water.xyz");
        let snap = doc.snapshot(true);
        assert_eq!(snap.atoms.len(), 3);
        assert!(snap.atoms.iter().all(|a| a.visible));
    }

    #[test]
    fn test_snapshot_hides_hydrogens() {
        let doc = load_test_doc("water.xyz");
        let snap = doc.snapshot(false);
        assert_eq!(snap.atoms.len(), 3);
        assert!(snap.atoms[0].visible); // O
        assert!(!snap.atoms[1].visible); // H
        assert!(!snap.atoms[2].visible); // H
    }

    #[test]
    fn test_standard_orientation_current_frame() {
        let mut doc = load_test_doc("water.xyz");
        doc.apply_standard_orientation(EditScope::CurrentFrame);
        assert_eq!(doc.molecule.atom_count(), 3);
    }

    #[test]
    fn test_standard_orientation_all_frames() {
        let mut doc = load_test_doc("trajectory.xyz");
        doc.go_to_frame(0).unwrap();
        doc.apply_standard_orientation(EditScope::AllFrames);
        assert_eq!(doc.molecule.atom_count(), 3);
        let mol1 = doc.trajectory.get_frame_cloned(1).unwrap();
        assert_eq!(mol1.atom_count(), 3);
    }

    #[test]
    fn test_rebuild_current() {
        let mut doc = load_test_doc("water.xyz");
        doc.molecule.atoms[0].x = 999.0;
        doc.rebuild_current().unwrap();
        assert!((doc.molecule.atoms[0].x - 0.0).abs() < 1e-4);
    }
}

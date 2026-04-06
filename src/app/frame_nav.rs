use super::*;

impl AppState {
    pub(super) fn reload_file(&mut self) {
        let result = match crate::parsers::load_file(&self.file_path) {
            Ok(r) => r,
            Err(e) => {
                self.messages.error(&format!("Reload failed: {}", e));
                return;
            }
        };
        let mut trajectory = Trajectory::new(result.raw_frames, result.metadata, &self.file_path);
        let frame = self.current_frame.min(trajectory.frame_count().saturating_sub(1));
        if let Ok(mut mol) = trajectory.get_frame_cloned(frame) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
            self.trajectory = trajectory;
            self.current_frame = frame;
            self.messages.info(&format!("Reloaded ({} frames)", self.trajectory.frame_count()));
            self.needs_redraw = true;
        }
    }

    pub(super) fn go_to_frame(&mut self, index: usize) {
        let max = self.trajectory.frame_count().saturating_sub(1);
        let clamped = index.min(max);
        if clamped == self.current_frame {
            return;
        }
        if let Ok(mut mol) = self.trajectory.get_frame_cloned(clamped) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
            self.current_frame = clamped;
            self.needs_redraw = true;
        }
    }

    pub(super) fn rebuild_molecule(&mut self) {
        if let Ok(mut mol) = self.trajectory.get_frame_cloned(self.current_frame) {
            bond_detection::analyze_bonds(&mut mol, bond_detection::DEFAULT_TOLERANCE);
            nci::detect_hydrogen_bonds(&mut mol);
            nci::detect_sigma_hole_bonds(&mut mol);
            if !self.show_hydrogens {
                strip_hydrogens(&mut mol);
            }
            self.molecule = OrtepMolecule::from_molecule(&mol);
        }
    }
}

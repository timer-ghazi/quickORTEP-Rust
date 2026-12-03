use super::*;

impl AppState {
    pub(super) fn go_to_frame(&mut self, index: usize) {
        if let Err(e) = self.doc.go_to_frame(index) {
            self.messages.error(&format!("Frame error: {}", e));
            return;
        }
        self.refresh_snapshot();
        self.needs_redraw = true;
    }

    pub(super) fn reload_file(&mut self) {
        let result = match crate::parsers::load_file(&self.file_path) {
            Ok(r) => r,
            Err(e) => {
                self.messages.error(&format!("Reload failed: {}", e));
                return;
            }
        };
        let trajectory = crate::chem::trajectory::Trajectory::new(
            result.raw_frames, result.metadata, &self.file_path
        );
        let frame = self.doc.current_frame.min(trajectory.frame_count().saturating_sub(1));
        match crate::document::Document::new(trajectory, frame) {
            Ok(new_doc) => {
                // other atoms: the dimmed atom numbers no longer mean the same atoms
                if new_doc.molecule.atoms.len() != self.doc.molecule.atoms.len() && !self.dimmed_atoms.is_empty() {
                    self.dimmed_atoms.clear();
                    self.messages.info("Dimming off (the number of atoms changed)");
                }
                self.doc = new_doc;
                self.refresh_snapshot();
                self.messages.info(&format!("Reloaded ({} frames)", self.doc.frame_count()));
                self.needs_redraw = true;
            }
            Err(e) => {
                self.messages.error(&format!("Reload failed: {}", e));
            }
        }
    }
}

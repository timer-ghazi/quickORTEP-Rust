use super::*;

impl AppState {
    pub(super) fn enter_bond_manip(&mut self) {
        if self.manip.is_some() {
            // Already in mode — ignore re-entry
            return;
        }
        if self.selection.selected_bonds.len() != 1 {
            if self.selection.selected_bonds.is_empty() {
                self.messages.info("Select a bond first, then press E");
            } else {
                self.messages.info("Select exactly one bond for manipulation");
            }
            return;
        }
        let (a, b) = self.selection.selected_bonds[0];
        if crate::chem::cycle_detection::bond_is_in_cycle(&self.doc.molecule.bond_matrix, a, b) {
            self.messages.info("Ring bonds cannot be manipulated");
            return;
        }
        let frags = crate::chem::cycle_detection::split_fragments_across_bond(
            &self.doc.molecule.bond_matrix, a, b,
        );
        let (frag_a, frag_b) = match frags {
            Some(f) => f,
            None => {
                self.messages.info("Cannot split molecule across this bond");
                return;
            }
        };
        let mut state = BondManipState::new(
            (a, b),
            &self.doc.molecule.atoms,
            frag_a,
            frag_b,
            true,
            10.0,
        );
        // Compute initial plane info
        let positions: Vec<(f64, f64, f64)> = self.doc.molecule.atoms.iter()
            .map(|a| (a.x, a.y, a.z)).collect();
        state.update_plane_info(&positions, &self.doc.molecule.bond_matrix, false);
        self.manip = Some(state);
        self.messages.info("Bond manipulation mode -- drag atoms to edit geometry");
        self.needs_redraw = true;
    }

    pub(super) fn confirm_bond_manip(&mut self) {
        if let Some(ref manip) = self.manip {
            let (a, b) = manip.bond;
            let sym_a = format!("{}{}", self.atom_symbol(a), a + 1);
            let sym_b = format!("{}{}", self.atom_symbol(b), b + 1);

            // Original bond length from snapshot
            let orig_a = &manip.coord_snapshot[a];
            let orig_b = &manip.coord_snapshot[b];
            let orig_len = ((orig_b.0 - orig_a.0).powi(2)
                + (orig_b.1 - orig_a.1).powi(2)
                + (orig_b.2 - orig_a.2).powi(2))
            .sqrt();

            // Current bond length
            let cur_len = manip.bond_length;

            // Bond angle change (original vs current bond direction)
            let orig_dir = nalgebra::Vector3::new(
                orig_b.0 - orig_a.0,
                orig_b.1 - orig_a.1,
                orig_b.2 - orig_a.2,
            ).normalize();
            let dot = orig_dir.dot(&manip.bond_axis).clamp(-1.0, 1.0);
            let angle_change = dot.acos().to_degrees();

            // Build summary
            let mut parts = vec![format!("Applied: {}-{}", sym_a, sym_b)];

            let len_diff = (cur_len - orig_len).abs();
            if len_diff > 0.001 {
                parts.push(format!("length {:.3}->{:.3} A", orig_len, cur_len));
            }
            if angle_change > 0.1 {
                parts.push(format!("rotated {:.1} deg", angle_change));
            }

            // If nothing changed measurably, say so
            if parts.len() == 1 {
                parts.push("no changes".to_string());
            }

            self.messages.info(&parts.join(" | "));
        }
        self.manip = None;
        self.refresh_snapshot();
        self.needs_redraw = true;
    }

    pub(super) fn cancel_bond_manip(&mut self) {
        if let Some(ref manip) = self.manip {
            manip.restore_snapshot(&mut self.doc.molecule.atoms);
        }
        self.manip = None;
        self.refresh_snapshot();
        self.messages.info("Geometry changes reverted");
        self.needs_redraw = true;
    }
}

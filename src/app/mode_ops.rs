use super::*;

impl AppState {
    pub(super) fn stop_trajectory_animation(&mut self) {
        if self.animation.active && self.animation.kind == crate::animation::AnimationKind::Trajectory {
            self.animation.stop();
            if let Some(ref ctrl) = self.animation_control {
                ctrl.stop();
            }
        }
    }

    pub(super) fn reset_mode_animation_for_new_mode(&mut self) {
        if self.animation.active && self.animation.kind == AnimationKind::NormalMode {
            if let Some(ref eq_pos) = self.animation.equilibrium_positions {
                for (i, atom) in self.snapshot.atoms.iter_mut().enumerate() {
                    if let Some(&(x, y, z)) = eq_pos.get(i) {
                        atom.x = x;
                        atom.y = y;
                        atom.z = z;
                    }
                }
            }
            self.animation.equilibrium_positions = Some(
                self.snapshot.atoms.iter().map(|a| (a.x, a.y, a.z)).collect()
            );
            self.animation.phase = 0.0;
        }
    }

    pub(super) fn handle_select(&mut self, x: f64, y: f64, mode: selection::SelectMode) {
        let hit = selection::hit_test(x, y, &self.zobjects, 3.0);

        match hit {
            Some(result) => {
                self.selection.apply_hit(result.clone(), mode);
                match result {
                    HitResult::Atom(idx) => {
                        if idx < self.snapshot.atoms.len() {
                            let atom = &self.snapshot.atoms[idx];
                            self.messages.info(&format!(
                                "Selected {}{} ({:.3}, {:.3}, {:.3})",
                                atom.symbol, atom.index, atom.x, atom.y, atom.z,
                            ));
                        }
                    }
                    HitResult::Bond(a1, a2) => {
                        if a1 < self.snapshot.atoms.len() && a2 < self.snapshot.atoms.len() {
                            let sym1 = &self.snapshot.atoms[a1].symbol;
                            let idx1 = self.snapshot.atoms[a1].index;
                            let sym2 = &self.snapshot.atoms[a2].symbol;
                            let idx2 = self.snapshot.atoms[a2].index;
                            self.messages.info(&format!("Selected bond {}{}-{}{} (press e to manipulate)", sym1, idx1, sym2, idx2));
                        }
                    }
                }
                self.show_measurements();
            }
            None => {
                if mode == selection::SelectMode::Replace {
                    self.selection.clear();
                }
            }
        }
    }

    pub(super) fn show_measurements(&mut self) {
        let atoms = &self.selection.selected_atoms;
        let mol = &self.snapshot;

        match atoms.len() {
            2 => {
                if atoms[0] < mol.atoms.len() && atoms[1] < mol.atoms.len() {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let dist = geometry::distance(&aa, &ba);
                    self.messages.info(&format!(
                        "Distance {}{}-{}{}: {:.4} A",
                        a.symbol, a.index, b.symbol, b.index, dist,
                    ));
                }
            }
            3 => {
                if atoms.iter().all(|&i| i < mol.atoms.len()) {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let c = &mol.atoms[atoms[2]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let ca = crate::chem::atom::Atom::new(&c.symbol, c.x, c.y, c.z);
                    let ang = geometry::angle(&aa, &ba, &ca);
                    self.messages.info(&format!(
                        "Angle {}{}-{}{}-{}{}: {:.2} deg",
                        a.symbol, a.index, b.symbol, b.index, c.symbol, c.index, ang,
                    ));
                }
            }
            4 => {
                if atoms.iter().all(|&i| i < mol.atoms.len()) {
                    let a = &mol.atoms[atoms[0]];
                    let b = &mol.atoms[atoms[1]];
                    let c = &mol.atoms[atoms[2]];
                    let d = &mol.atoms[atoms[3]];
                    let aa = crate::chem::atom::Atom::new(&a.symbol, a.x, a.y, a.z);
                    let ba = crate::chem::atom::Atom::new(&b.symbol, b.x, b.y, b.z);
                    let ca = crate::chem::atom::Atom::new(&c.symbol, c.x, c.y, c.z);
                    let da = crate::chem::atom::Atom::new(&d.symbol, d.x, d.y, d.z);
                    let dihed = geometry::dihedral(&aa, &ba, &ca, &da);
                    self.messages.info(&format!(
                        "Dihedral {}{}-{}{}-{}{}-{}{}: {:.2} deg",
                        a.symbol, a.index, b.symbol, b.index,
                        c.symbol, c.index, d.symbol, d.index, dihed,
                    ));
                }
            }
            _ => {}
        }
    }

    /// Get the element symbol for an atom index, or "?" if out of range.
    pub(super) fn atom_symbol(&self, idx: usize) -> &str {
        self.snapshot
            .atoms
            .get(idx)
            .map(|a| a.symbol.as_str())
            .unwrap_or("?")
    }

    pub(super) fn find_freq_data_frame(&self) -> Option<&FrequencyData> {
        let freq_map = &self.doc.trajectory.metadata.freq_data;
        if freq_map.is_empty() {
            return None;
        }
        if let Some(fd) = freq_map.get(&self.doc.current_frame) {
            return Some(fd);
        }
        freq_map.values().next()
    }

    pub(super) fn update_vectors(&mut self) {
        if !self.mode_viewer.visible {
            self.snapshot.vectors.clear();
            self.snapshot.vector_scale = 1.0;
            return;
        }
        // Extract mode data while borrowing freq, then apply mutations after.
        let mode_info = self.find_freq_data_frame().and_then(|freq| {
            let idx = self.mode_viewer.current_mode;
            if idx < freq.modes.len() {
                let mode = &freq.modes[idx];
                let displacements = mode.displacements.clone();
                let imag = if mode.is_imaginary() { " (imaginary)" } else { "" };
                let msg = format!(
                    "Mode {}/{}: {:.1} cm-1{} | IR: {:.1} KM/mol",
                    idx + 1, freq.mode_count(), mode.frequency, imag, mode.ir_intensity,
                );
                Some((displacements, msg))
            } else {
                None
            }
        });
        if let Some((displacements, msg)) = mode_info {
            self.snapshot.vectors = displacements;
            self.snapshot.vector_scale = self.mode_viewer.scale;
            self.messages.info(&msg);
        } else if self.find_freq_data_frame().is_none() {
            self.messages.info("No frequency data available");
            self.mode_viewer.visible = false;
        }
    }

    pub fn handle_animation_tick(&mut self) {
        if !self.animation.active {
            return;
        }

        match self.animation.kind {
            AnimationKind::NormalMode => {
                let amplitude = self.animation.advance_phase();
                let mode_amp = self.config.animation_mode_amplitude;
                if let Some(ref eq_pos) = self.animation.equilibrium_positions {
                    let displacements = &self.snapshot.vectors;
                    let scale = self.snapshot.vector_scale;
                    for (i, atom) in self.snapshot.atoms.iter_mut().enumerate() {
                        if let (Some(&(ex, ey, ez)), Some(&(dx, dy, dz))) =
                            (eq_pos.get(i), displacements.get(i))
                        {
                            atom.x = ex + dx * scale * mode_amp * amplitude;
                            atom.y = ey + dy * scale * mode_amp * amplitude;
                            atom.z = ez + dz * scale * mode_amp * amplitude;
                        }
                    }
                }
                self.needs_redraw = true;
            }
            AnimationKind::Trajectory => {
                if self.animation.advance_trajectory_tick() {
                    let next = self.animation.next_trajectory_frame(
                        self.doc.current_frame,
                        self.doc.trajectory.frame_count(),
                    );
                    self.go_to_frame(next);
                }
            }
        }
    }
}

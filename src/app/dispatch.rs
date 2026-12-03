use super::*;

impl AppState {
    pub fn dispatch(&mut self, cmd: Command) {
        match cmd {
            Command::Rotate { axis, degrees } => {
                match axis {
                    Axis::X => self.view.rotate(degrees, 0.0, 0.0),
                    Axis::Y => self.view.rotate(0.0, degrees, 0.0),
                    Axis::Z => self.view.rotate(0.0, 0.0, degrees),
                }
                self.needs_redraw = true;
            }
            Command::Pan { dx, dy } => {
                self.view.pan(dx, dy);
                self.needs_redraw = true;
            }
            Command::Zoom { factor } => {
                self.view.zoom(factor);
                self.needs_redraw = true;
            }
            Command::FitToWindow => {
                fit_view(&self.snapshot, &mut self.view, self.config.window_width, self.config.window_height);
                self.needs_redraw = true;
            }
            Command::ResetView => {
                self.view.reset(self.config.window_width, self.config.window_height);
                fit_view(&self.snapshot, &mut self.view, self.config.window_width, self.config.window_height);
                self.needs_redraw = true;
            }
            Command::ToggleHydrogens => {
                self.show_hydrogens = !self.show_hydrogens;
                self.selection.clear();
                self.refresh_snapshot();
                let msg = if self.show_hydrogens { "Hydrogens shown" } else { "Hydrogens hidden" };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::ToggleLabels => {
                self.show_labels = !self.show_labels;
                self.needs_redraw = true;
            }
            Command::ToggleHelp => {
                self.show_help = !self.show_help;
                self.needs_redraw = true;
            }
            Command::Select { x, y, mode } => {
                self.handle_select(x, y, mode);
                self.needs_redraw = true;
            }
            Command::ClearSelection => {
                self.selection.clear();
                self.messages.info("Selection cleared");
                self.needs_redraw = true;
            }
            Command::NextFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(self.doc.current_frame.saturating_add(1));
            }
            Command::PrevFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(self.doc.current_frame.saturating_sub(1));
            }
            Command::FirstFrame => {
                self.stop_trajectory_animation();
                self.go_to_frame(0);
            }
            Command::LastFrame => {
                self.stop_trajectory_animation();
                let last = self.doc.trajectory.frame_count().saturating_sub(1);
                self.go_to_frame(last);
            }
            Command::GoToMinEnergy => {
                self.stop_trajectory_animation();
                if let Some(idx) = self.doc.trajectory.min_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::GoToMaxEnergy => {
                self.stop_trajectory_animation();
                if let Some(idx) = self.doc.trajectory.max_energy_frame() {
                    self.go_to_frame(idx);
                }
            }
            Command::ToggleFog => {
                self.fog.enabled = !self.fog.enabled;
                let msg = if self.fog.enabled {
                    format!("Fog on (density {:.1})", self.fog.density)
                } else {
                    "Fog off".to_string()
                };
                self.messages.info(&msg);
                self.needs_redraw = true;
            }
            Command::AdjustFogDensity { delta } => {
                self.fog.density = (self.fog.density + delta).clamp(0.1, 5.0);
                self.messages.info(&format!("Fog density: {:.1}", self.fog.density));
                self.needs_redraw = true;
            }
            Command::FocusSelection => {
                let keep = self.selected_atom_set();
                if !keep.is_empty() {
                    // a new selection moves the focus; it is used up, so z again undims
                    let n = self.snapshot.atoms.len();
                    self.dimmed_atoms = (0..n).filter(|i| !keep.contains(i)).collect();
                    self.selection.clear();
                    self.apply_dimming();
                    self.messages.info(&format!(
                        "Focus on the selection: {} atoms dimmed (z again: undim)",
                        self.dimmed_drawn_count()
                    ));
                } else if !self.dimmed_atoms.is_empty() {
                    self.dimmed_atoms.clear();
                    self.apply_dimming();
                    self.messages.info("Dimming off");
                } else {
                    self.messages.info("Select the atoms to keep bright (click, Shift+click), then press z");
                }
                self.needs_redraw = true;
            }
            Command::DimSelection => {
                let picked = self.selected_atom_set();
                if picked.is_empty() {
                    self.messages.info("Select the atoms to dim (click, Shift+click), then press Z");
                } else {
                    self.dimmed_atoms.extend(picked);
                    self.selection.clear();
                    self.apply_dimming();
                    self.messages.info(&format!("Dimmed: {} atoms (z: undim all)", self.dimmed_drawn_count()));
                }
                self.needs_redraw = true;
            }
            Command::Cycle3DEffects => {
                self.effects_3d = self.effects_3d.next();
                let msg = match self.effects_3d {
                    Effects3DMode::Off => "3D effects: Off",
                    Effects3DMode::Highlights => "3D effects: Highlights",
                    Effects3DMode::Shadows => "3D effects: Shadows",
                    Effects3DMode::Both => "3D effects: Both",
                };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::CycleTheme => {
                self.config.cycle_theme();
                self.messages.info("Theme changed");
                self.needs_redraw = true;
            }
            Command::CycleGraph => {
                if self.selection.selected_atoms.len() >= 4 {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::Dihedral;
                        let (a, b, c, d) = (
                            self.selection.selected_atoms[0],
                            self.selection.selected_atoms[1],
                            self.selection.selected_atoms[2],
                            self.selection.selected_atoms[3],
                        );
                        self.messages.info(&format!(
                            "Showing dihedral plot for {}{}-{}{}-{}{}-{}{}",
                            self.atom_symbol(a), a+1, self.atom_symbol(b), b+1,
                            self.atom_symbol(c), c+1, self.atom_symbol(d), d+1,
                        ));
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.selection.selected_atoms.len() >= 3 {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::Angle;
                        let (a, b, c) = (
                            self.selection.selected_atoms[0],
                            self.selection.selected_atoms[1],
                            self.selection.selected_atoms[2],
                        );
                        self.messages.info(&format!(
                            "Showing angle plot for {}{}-{}{}-{}{}",
                            self.atom_symbol(a), a+1, self.atom_symbol(b), b+1,
                            self.atom_symbol(c), c+1,
                        ));
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.bond_length_atoms().is_some() {
                    if self.graph.mode == GraphMode::Energy || self.graph.mode == GraphMode::Off {
                        self.graph.mode = GraphMode::BondLength;
                        if let Some((a1, a2)) = self.bond_length_atoms() {
                            self.messages.info(&format!(
                                "Showing bond length for {}{}-{}{}",
                                self.atom_symbol(a1), a1+1, self.atom_symbol(a2), a2+1,
                            ));
                        }
                    } else {
                        self.graph.mode = GraphMode::Energy;
                        self.messages.info("Showing energy plot");
                    }
                } else if self.graph.mode != GraphMode::Energy && self.graph.mode != GraphMode::Off {
                    self.graph.mode = GraphMode::Energy;
                    self.messages.info("Showing energy plot");
                } else {
                    self.messages.info("Select bonds to create angle/dihedral or single bond for length plot");
                }
                self.needs_redraw = true;
            }
            Command::ToggleGraphSize => {
                self.graph.display = match self.graph.display {
                    graph::GraphDisplayMode::Minimal => graph::GraphDisplayMode::Full,
                    graph::GraphDisplayMode::Full => graph::GraphDisplayMode::Minimal,
                };
                self.needs_redraw = true;
            }
            Command::ExportSvg => {
                self.export_svg();
            }
            Command::ExportXyz => {
                self.export_xyz();
            }
            Command::ExportGraphData => {
                self.export_graph_data();
            }
            Command::StandardOrientation => {
                self.doc.apply_standard_orientation(crate::document::EditScope::CurrentFrame);
                self.refresh_snapshot();
                fit_view(&self.snapshot, &mut self.view, self.config.window_width, self.config.window_height);
                self.messages.info("Standard orientation applied");
                self.needs_redraw = true;
            }
            Command::StandardOrientationAllFrames => {
                self.doc.apply_standard_orientation(crate::document::EditScope::AllFrames);
                self.refresh_snapshot();
                fit_view(&self.snapshot, &mut self.view, self.config.window_width, self.config.window_height);
                self.messages.info("Standard orientation (all frames) applied");
                self.needs_redraw = true;
            }
            Command::CycleBondType => {
                self.cycle_selected_bond_type();
            }
            Command::ToggleBond => {
                self.toggle_bond();
            }
            Command::ToggleBondPropagation => {
                self.doc.bond_edits.toggle_propagation();
                let msg = if self.doc.bond_edits.propagate { "Bond propagation: ON" } else { "Bond propagation: OFF" };
                self.messages.info(msg);
                self.needs_redraw = true;
            }
            Command::ClearBondEdits => {
                self.doc.bond_edits.clear();
                let _ = self.doc.rebuild_current();
                self.refresh_snapshot();
                self.messages.info("Bond edits cleared");
                self.needs_redraw = true;
            }
            Command::ToggleGrid => {
                self.show_grid = !self.show_grid;
                self.needs_redraw = true;
            }
            Command::ToggleAxes => {
                self.show_axes = !self.show_axes;
                self.needs_redraw = true;
            }
            Command::ReloadFile => {
                self.reload_file();
            }
            Command::ToggleVectors => {
                self.mode_viewer.visible = !self.mode_viewer.visible;
                self.update_vectors();
                self.needs_redraw = true;
            }
            Command::NextMode => {
                if let Some(freq) = self.find_freq_data_frame() {
                    if freq.mode_count() > 0 {
                        self.mode_viewer.current_mode = (self.mode_viewer.current_mode + 1) % freq.mode_count();
                        self.update_vectors();
                        self.needs_redraw = true;
                        self.reset_mode_animation_for_new_mode();
                    }
                }
            }
            Command::PrevMode => {
                if let Some(freq) = self.find_freq_data_frame() {
                    if freq.mode_count() > 0 {
                        self.mode_viewer.current_mode = if self.mode_viewer.current_mode == 0 {
                            freq.mode_count() - 1
                        } else {
                            self.mode_viewer.current_mode - 1
                        };
                        self.update_vectors();
                        self.needs_redraw = true;
                        self.reset_mode_animation_for_new_mode();
                    }
                }
            }
            Command::AdjustVectorScale { delta } => {
                self.mode_viewer.scale = (self.mode_viewer.scale + delta).clamp(0.2, 10.0);
                self.update_vectors();
                self.messages.info(&format!("Vector scale: {:.1}", self.mode_viewer.scale));
                self.needs_redraw = true;
            }
            Command::ToggleTrajectoryAnimation => {
                if self.animation.active && self.animation.kind == AnimationKind::Trajectory {
                    self.animation.stop();
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.stop();
                    }
                    self.messages.info("Trajectory animation stopped");
                } else {
                    if self.doc.trajectory.frame_count() <= 1 {
                        self.messages.info("Need multiple frames for animation");
                        return;
                    }
                    self.animation.stop();
                    self.animation.active = true;
                    self.animation.kind = AnimationKind::Trajectory;
                    self.animation.direction = crate::animation::PlayDirection::Forward;
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.start();
                    }
                    self.messages.info("Trajectory animation started (Space to stop)");
                }
                self.needs_redraw = true;
            }
            Command::ToggleModeAnimation => {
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
                    self.animation.stop();
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.stop();
                    }
                    self.messages.info("Mode animation stopped");
                } else {
                    if self.find_freq_data_frame().is_none() {
                        self.messages.info("No frequency data available");
                        return;
                    }
                    if !self.mode_viewer.visible {
                        self.mode_viewer.visible = true;
                        self.update_vectors();
                    }
                    self.animation.stop();
                    self.animation.equilibrium_positions = Some(
                        self.snapshot.atoms.iter().map(|a| (a.x, a.y, a.z)).collect()
                    );
                    self.animation.active = true;
                    self.animation.kind = AnimationKind::NormalMode;
                    if let Some(ref ctrl) = self.animation_control {
                        ctrl.start();
                    }
                    self.messages.info("Mode animation started (V to stop)");
                }
                self.needs_redraw = true;
            }
            Command::AnimationFaster => {
                self.animation.speed_up();
                self.messages.info(&format!("Animation speed: {:.1}x", self.animation.speed));
                self.needs_redraw = true;
            }
            Command::AnimationSlower => {
                self.animation.slow_down();
                self.messages.info(&format!("Animation speed: {:.1}x", self.animation.speed));
                self.needs_redraw = true;
            }
            Command::AnimationAmplitudeUp => {
                self.config.animation_mode_amplitude = (self.config.animation_mode_amplitude + 0.2).min(5.0);
                self.messages.info(&format!("Mode amplitude: {:.1}", self.config.animation_mode_amplitude));
                self.needs_redraw = true;
            }
            Command::AnimationAmplitudeDown => {
                self.config.animation_mode_amplitude = (self.config.animation_mode_amplitude - 0.2).max(0.1);
                self.messages.info(&format!("Mode amplitude: {:.1}", self.config.animation_mode_amplitude));
                self.needs_redraw = true;
            }
            Command::Quit | Command::Redraw => {}

            Command::EnterBondManip => { self.enter_bond_manip(); }
            Command::ExitBondManip => {} // unused — kept for enum completeness
            Command::CancelBondManip => { self.cancel_bond_manip(); }
            Command::ConfirmBondManip => { self.confirm_bond_manip(); }
            Command::DenyBondManip => { self.cancel_bond_manip(); }
        }
    }
}

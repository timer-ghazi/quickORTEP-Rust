use super::*;

impl AppState {
    /// The `s` export: the current frame and view in the print theme, with
    /// the dimmed atoms (at the configured strength), as an SVG document.
    pub fn export_svg_document(&self) -> String {
        let mut svg = SvgCanvas::new(self.config.window_width, self.config.window_height);
        let mut print_config = RenderConfig::print();
        print_config.dim_strength = self.config.dim_strength;

        svg.clear(print_config.background);

        let zobjects = molecule_renderer::render(&self.snapshot, &self.view, &print_config);

        molecule_renderer::draw_all(
            &zobjects, &mut svg, &print_config, self.view.scale,
            None,
            Effects3DMode::Off,
        );
        svg.to_svg_string()
    }

    pub(super) fn export_svg(&mut self) {
        let filename = format!("quickORTEP_export_frame_{:03}.svg", self.doc.current_frame + 1);

        match std::fs::write(&filename, self.export_svg_document()) {
            Ok(()) => self.messages.info(&format!("SVG exported: {}", filename)),
            Err(e) => self.messages.error(&format!("SVG export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    pub(super) fn export_xyz(&mut self) {
        let filename = format!("quickORTEP_frame_{:03}.xyz", self.doc.current_frame + 1);

        let mut content = String::new();
        let atoms = &self.snapshot.atoms;

        content.push_str(&format!("{}\n", atoms.len()));
        content.push_str(&format!("Exported from quickORTEP frame {}\n", self.doc.current_frame + 1));

        for atom in atoms {
            content.push_str(&format!(
                "{:2}  {:12.6}  {:12.6}  {:12.6}\n",
                atom.symbol, atom.x, atom.y, atom.z
            ));
        }

        match std::fs::write(&filename, &content) {
            Ok(()) => self.messages.info(&format!("XYZ exported: {}", filename)),
            Err(e) => self.messages.error(&format!("XYZ export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    pub(super) fn export_graph_data(&mut self) {
        let energies = self.doc.trajectory.energy_trajectory(
            crate::chem::trajectory::EnergyUnit::KcalPerMol,
        );
        if energies.iter().all(|e| e.is_none()) {
            self.messages.info("No graph data to export");
            return;
        }
        let filename = "quickORTEP_graph_data.txt";
        let mut content = String::new();
        content.push_str("# Frame  Energy(kcal/mol)\n");
        for (i, e) in energies.iter().enumerate() {
            if let Some(val) = e {
                content.push_str(&format!("{:6}  {:12.4}\n", i + 1, val));
            }
        }
        match std::fs::write(filename, &content) {
            Ok(()) => self.messages.info(&format!("Graph data exported: {}", filename)),
            Err(e) => self.messages.error(&format!("Export failed: {}", e)),
        }
        self.needs_redraw = true;
    }

    /// Build graph data for the current mode, falling back to energy if the
    /// active mode's selection requirements aren't met.
    /// Returns (data, title, x_axis_label, y_axis_label).
    pub(super) fn build_graph_data(&mut self) -> Option<(Vec<Option<f64>>, String, String, String)> {
        match self.graph.mode {
            GraphMode::Off => None,
            GraphMode::Energy => {
                let energies = self.doc.trajectory.energy_trajectory(
                    crate::chem::trajectory::EnergyUnit::KcalPerMol,
                );
                if energies.iter().any(|e| e.is_some()) {
                    Some((energies, "Energy".to_string(), "Frame".to_string(), "kcal/mol".to_string()))
                } else {
                    None
                }
            }
            GraphMode::BondLength => {
                if let Some((a1, a2)) = self.bond_length_atoms() {
                    let data = self.doc.trajectory.bond_length_trajectory(a1, a2);
                    let title = format!(
                        "{}{}-{}{}",
                        self.atom_symbol(a1), a1 + 1,
                        self.atom_symbol(a2), a2 + 1,
                    );
                    Some((data, title, "Frame".to_string(), "\u{00c5}".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
            GraphMode::Angle => {
                if self.selection.selected_atoms.len() >= 3 {
                    let (a, b, c) = (
                        self.selection.selected_atoms[0],
                        self.selection.selected_atoms[1],
                        self.selection.selected_atoms[2],
                    );
                    let data = self.doc.trajectory.angle_trajectory(a, b, c);
                    let title = format!(
                        "{}{}-{}{}-{}{}",
                        self.atom_symbol(a), a + 1,
                        self.atom_symbol(b), b + 1,
                        self.atom_symbol(c), c + 1,
                    );
                    Some((data, title, "Frame".to_string(), "deg".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
            GraphMode::Dihedral => {
                if self.selection.selected_atoms.len() >= 4 {
                    let (a, b, c, d) = (
                        self.selection.selected_atoms[0],
                        self.selection.selected_atoms[1],
                        self.selection.selected_atoms[2],
                        self.selection.selected_atoms[3],
                    );
                    let data = self.doc.trajectory.dihedral_trajectory(a, b, c, d);
                    let title = format!(
                        "{}{}-{}{}-{}{}-{}{}",
                        self.atom_symbol(a), a + 1,
                        self.atom_symbol(b), b + 1,
                        self.atom_symbol(c), c + 1,
                        self.atom_symbol(d), d + 1,
                    );
                    Some((data, title, "Frame".to_string(), "deg".to_string()))
                } else {
                    self.graph.mode = GraphMode::Energy;
                    self.build_graph_data()
                }
            }
        }
    }

    /// Get the two atom indices for bond length mode.
    pub(super) fn bond_length_atoms(&self) -> Option<(usize, usize)> {
        if self.selection.selected_atoms.len() == 2 {
            Some((self.selection.selected_atoms[0], self.selection.selected_atoms[1]))
        } else if self.selection.selected_bonds.len() == 1 {
            let (a1, a2) = self.selection.selected_bonds[0];
            Some((a1, a2))
        } else {
            None
        }
    }
}

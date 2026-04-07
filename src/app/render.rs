use super::*;

impl AppState {
    pub fn render(&mut self, canvas: &mut dyn Canvas) {
        canvas.clear(self.config.background);

        // Grid (behind everything)
        if self.show_grid {
            grid::draw_grid(canvas, &self.view, &self.config);
        }

        let mut zobjects = molecule_renderer::render(&self.snapshot, &self.view, &self.config);

        // Fragment dimming in bond manipulation mode (only during active gesture)
        if let Some(ref manip) = self.manip {
            if manip.gesture != bond_manip::GestureMode::None {
                let fixed_fragment = match manip.dragged_side {
                    bond_manip::Side::B => &manip.frag_a,
                    bond_manip::Side::A => &manip.frag_b,
                };
                for obj in &mut zobjects {
                    match obj {
                        ZObject::Atom { atom_index, color, border_color, .. } => {
                            if fixed_fragment.contains(atom_index) {
                                *color = color.dim(0.5);
                                *border_color = border_color.dim(0.5);
                            }
                        }
                        ZObject::Segment { bond_id, color, .. } => {
                            if fixed_fragment.contains(&bond_id.0) && fixed_fragment.contains(&bond_id.1) {
                                *color = color.dim(0.5);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        if self.show_labels {
            for obj in &mut zobjects {
                if let ZObject::Atom { atom_index, label, .. } = obj {
                    let atom = &self.snapshot.atoms[*atom_index];
                    *label = Some(format!("{}{}", atom.symbol, atom.index));
                }
            }
        }

        // Apply fog
        if self.fog.enabled {
            fog::apply_fog(&mut zobjects, self.config.background, self.fog.density);
        }

        molecule_renderer::draw_all(
            &zobjects, canvas, &self.config, self.view.scale,
            Some((&self.selection, self.config.selection_color)),
            self.effects_3d,
        );

        // Labels on top
        if self.show_labels {
            let zoom_ratio = self.view.scale / 100.0;
            let off_x = self.config.label_offset_x * zoom_ratio;
            let off_y = self.config.label_offset_y * zoom_ratio;
            let fs = self.config.label_font_size;
            let pad = self.config.label_padding;
            for obj in &zobjects {
                if let ZObject::Atom { cx, cy, label: Some(text), .. } = obj {
                    let (tw, th) = canvas.get_text_dimensions(text, fs);
                    let lx = cx + off_x;
                    let ly = cy + off_y;
                    canvas.draw_filled_rect(lx - pad, ly - th - pad, tw + 2.0 * pad, th + 2.0 * pad, self.config.label_bg_color);
                    canvas.draw_text(lx, ly, text, self.config.hud_color, fs);
                }
            }
        }

        // HUD — use manip HUD when in manipulation mode, normal HUD otherwise
        if let Some(ref manip) = self.manip {
            let snapshot = &self.snapshot;
            let atom_symbols = |idx: usize| -> String {
                if idx < snapshot.atoms.len() {
                    format!("{}{}", snapshot.atoms[idx].symbol, snapshot.atoms[idx].index)
                } else {
                    format!("?{}", idx + 1)
                }
            };
            bond_manip::draw_manip_hud(
                canvas,
                manip,
                &self.doc.molecule.atoms,
                &atom_symbols,
                self.messages.len(),
                self.config.hud_font_size,
                self.config.hud_line_spacing,
                self.config.hud_x,
            );
        } else {
            let relative_energy_kcal = {
                let energies = self.doc.trajectory.energy_trajectory(
                    crate::chem::trajectory::EnergyUnit::KcalPerMol,
                );
                energies.get(self.doc.current_frame).copied().flatten()
            };
            let hud_info = hud::HudInfo {
                frame: self.doc.current_frame,
                total_frames: self.doc.trajectory.frame_count(),
                atom_count: self.snapshot.atoms.len(),
                bond_count: self.snapshot.bonds.len(),
                scale: self.view.scale,
                energy: self.doc.trajectory.energy(self.doc.current_frame),
                relative_energy_kcal,
                show_hydrogens: self.show_hydrogens,
                show_axes: self.show_axes,
                show_grid: self.show_grid,
                effects_3d: self.effects_3d,
                fog: &self.fog,
                graph_mode: self.graph.mode,
                selection: &self.selection,
                mode_visible: self.mode_viewer.visible,
                mode_index: self.mode_viewer.current_mode,
                mode_scale: self.mode_viewer.scale,
                freq_data: self.find_freq_data_frame(),
                message_count: self.messages.len(),
                animation_active: self.animation.active,
                animation_kind: self.animation.kind,
                animation_speed: self.animation.speed,
                animation_direction: self.animation.direction,
            };
            hud::draw_hud(canvas, &hud_info, &self.config);
        }

        // Messages
        self.messages.draw(canvas, &self.config);

        // Bond manipulation plane overlay
        if let Some(ref manip) = self.manip {
            bond_manip::draw_manipulation_plane(canvas, manip, &self.doc.molecule.atoms, &self.view);
        }

        // Graph
        if self.doc.trajectory.frame_count() > 1 {
            let graph_data = self.build_graph_data();
            if let Some((data, title, x_label, y_label)) = graph_data {
                let viewer = graph::GraphViewer {
                    data: &data,
                    current_frame: self.doc.current_frame,
                    title: &title,
                    x_axis_label: &x_label,
                    y_axis_label: &y_label,
                    display: self.graph.display,
                };
                viewer.draw(canvas, &self.config);
            }
        }

        // Help overlay
        if self.show_help {
            draw_help(canvas);
        }

        canvas.flush();
        self.zobjects = zobjects;
    }
}

fn draw_help(canvas: &mut dyn Canvas) {
    let (_w, _h) = canvas.size();
    let c = Color::new(0, 255, 170); // SciFi green-cyan
    let x = 30.0;
    let mut y = 60.0;
    let lh = 16.0;

    // Semi-transparent background
    canvas.draw_filled_rect(0.0, 0.0, _w as f64, _h as f64, Color::new(8, 12, 20));

    let lines: &[(&str, Color)] = &[
        ("==================================== quickORTEP HELP ====================================", c),
        ("", c),
        ("NAVIGATION & VIEWING", c),
        ("  Rotation:          h/l => Y axis       j/k => X axis       u/o => Z axis", c),
        ("  Mouse Rotation:    Left drag => X/Y    Middle drag => Z", c),
        ("  Panning:           H/L => X axis       J/K => Y axis       Right drag => pan", c),
        ("  Zooming:           n/m => zoom in/out  Mouse wheel => zoom", c),
        ("  View Operations:   F => fit molecule   r => reset view     Shift+Dbl-Click => reset", c),
        ("", c),
        ("SELECTION & BOND EDITING", c),
        ("  Selection:         Left click => select      Shift+click => multi-select", c),
        ("  Bond Types:        b => cycle bond types     B => toggle bond on/off", c),
        ("  Bond Management:   P => toggle bond propagation across frames", c),
        ("                     c => clear all bond edits", c),
        ("  Visualization:     p => toggle energy/bond length plot", c),
        ("", c),
        ("BOND MANIPULATION", c),
        ("  Enter Mode:        e => enter bond manipulation mode (select a bond first)", c),
        ("  In Manip Mode:     Enter => apply changes     Esc => cancel and revert", c),
        ("                     ? => toggle this help", c),
        ("  Gestures:          L-drag bond => rotate manipulation plane", c),
        ("                     L-drag endpoint => rotate fragment (preserves bond length)", c),
        ("                     R-drag endpoint => stretch/compress bond", c),
        ("                     L-drag substituent => twist torsion around bond", c),
        ("", c),
        ("DISPLAY OPTIONS", c),
        ("  Atom Display:      d => toggle hydrogens     3 => toggle 3D effects", c),
        ("                     # => toggle atom labels", c),
        ("  References:        g => toggle grid          a => toggle axes", c),
        ("  Fog Effects:       f => toggle fog           ( / ) => adjust fog density", c),
        ("  Theme Cycling:     C => cycle themes (Sci-Fi/Light/Dark/Matrix/Print)", c),
        ("", c),
        ("TRAJECTORY & NORMAL MODES", c),
        ("  Frame Navigation:  [ / ] => prev/next frame  { / } => first/last frame", c),
        ("                     = / - => highest/lowest energy frame", c),
        ("  Orientation:       t => std. orientation     T => std. orient. all frames", c),
        ("  Normal Modes:      v => toggle vectors       , / . => prev/next mode", c),
        ("                     < / > => scale mode vectors", c),
        ("", c),
        ("ANIMATION", c),
        ("  Playback:          Space => play/pause trajectory    V => play/pause vibration", c),
        ("  Speed:             1 => slow down    2 => speed up", c),
        ("  Amplitude:         4 => decrease     5 => increase", c),
        ("", c),
        ("EXPORT & FILE", c),
        ("  Export:            s => export SVG           x => export XYZ", c),
        ("                     w => export graph data", c),
        ("  File Operations:   R => reload current file", c),
        ("", c),
        ("GENERAL", c),
        ("  Help & Exit:       ? => toggle this help     Esc => close help   q => quit", c),
        ("", c),
        ("=========================================================================================", c),
    ];

    for (text, color) in lines {
        canvas.draw_text(x, y, text, *color, 12.0);
        y += lh;
    }
}

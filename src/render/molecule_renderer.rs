use super::canvas::Canvas;
use super::config::RenderConfig;
use super::ortep::OrtepMolecule;
use super::projection::ViewState;
use super::zobjects::{z_sort, ZObject};
use nalgebra::Vector3;

pub fn render(
    molecule: &OrtepMolecule,
    view: &ViewState,
    config: &RenderConfig,
) -> Vec<ZObject> {
    let rot = view.rotation_matrix();
    let mut objects = Vec::new();

    for (i, atom) in molecule.atoms.iter().enumerate() {
        if !atom.visible { continue; }
        let p = rot * Vector3::new(atom.x, atom.y, atom.z);
        let screen_x = p.x * view.scale + view.offset_x;
        let screen_y = p.y * view.scale + view.offset_y;
        let z = p.z;

        let radius = (atom.covalent_radius * config.atom_scale * view.scale)
            .max(config.atom_min_radius_px);

        objects.push(ZObject::Atom {
            cx: screen_x,
            cy: screen_y,
            radius,
            z,
            color: atom.color,
            border_color: config.border_color,
            atom_index: i,
            covalent_radius_screen: atom.covalent_radius * view.scale,
            label: None,
        });
    }

    for bond in &molecule.bonds {
        let a1 = &molecule.atoms[bond.atom1];
        let a2 = &molecule.atoms[bond.atom2];

        let p1 = rot * Vector3::new(a1.x, a1.y, a1.z);
        let p2 = rot * Vector3::new(a2.x, a2.y, a2.z);

        let sx1 = p1.x * view.scale + view.offset_x;
        let sy1 = p1.y * view.scale + view.offset_y;
        let sx2 = p2.x * view.scale + view.offset_x;
        let sy2 = p2.y * view.scale + view.offset_y;

        let bond_color = match bond.kind {
            super::ortep::BondKind::Covalent => config.covalent_bond_color,
            super::ortep::BondKind::Nci => config.nci_bond_color,
            super::ortep::BondKind::Ts => config.ts_bond_color,
            super::ortep::BondKind::Distance => config.distance_bond_color,
        };

        let base_thickness = match bond.kind {
            super::ortep::BondKind::Covalent => config.covalent_thickness,
            super::ortep::BondKind::Nci => config.covalent_thickness * config.nci_thickness_ratio,
            super::ortep::BondKind::Ts => config.ts_thickness,
            super::ortep::BondKind::Distance => config.distance_thickness,
        };

        // Compute clip fractions in 3D world space so that the 2D projection
        // of the clip point falls naturally inside the atom circle for angled bonds,
        // producing the ORTEP "bonds enter atoms" visual via painter's algorithm.
        let dist_3d = (p2 - p1).norm();
        let r1_world = a1.covalent_radius * config.atom_scale;
        let r2_world = a2.covalent_radius * config.atom_scale;
        let clip_start = if dist_3d > 0.001 { (r1_world / dist_3d).min(0.49) } else { 0.0 };
        let clip_end = if dist_3d > 0.001 { (1.0 - r2_world / dist_3d).max(0.51) } else { 1.0 };

        // Scale taper by how perpendicular the bond is to the screen
        let dz_abs = (p2.z - p1.z).abs();
        let z_taper_scale = if dist_3d > 0.001 { (dz_abs / dist_3d).min(1.0) } else { 0.0 };

        let segments = super::bond_renderer::segment_bond(
            [sx1, sy1, p1.z],
            [sx2, sy2, p2.z],
            clip_start,
            clip_end,
            base_thickness * view.scale,
            match bond.kind {
                super::ortep::BondKind::Nci => config.nci_segment_length * view.scale,
                _ => config.segment_length * view.scale,
            },
            config.min_taper,
            config.taper_range,
            z_taper_scale,
            bond_color,
            (bond.atom1, bond.atom2),
            bond.kind == super::ortep::BondKind::Nci,
        );

        objects.extend(segments);
    }

    // Render displacement vectors as arrows
    if !molecule.vectors.is_empty() && molecule.vectors.len() == molecule.atoms.len() {
        let shaft_thickness = (config.vector_thickness * view.scale).max(1.0);
        let vector_color = super::color::Color::new(255, 50, 50);

        for (i, atom) in molecule.atoms.iter().enumerate() {
            if !atom.visible { continue; }
            if let Some(&(dx, dy, dz)) = molecule.vectors.get(i) {
                let magnitude = (dx * dx + dy * dy + dz * dz).sqrt();
                if magnitude < 0.001 { continue; }

                let scale = molecule.vector_scale;
                let start = rot * Vector3::new(atom.x, atom.y, atom.z);
                let end = rot * Vector3::new(
                    atom.x + dx * scale,
                    atom.y + dy * scale,
                    atom.z + dz * scale,
                );

                let sx1 = start.x * view.scale + view.offset_x;
                let sy1 = start.y * view.scale + view.offset_y;
                let sx2 = end.x * view.scale + view.offset_x;
                let sy2 = end.y * view.scale + view.offset_y;
                let z_mid = (start.z + end.z) / 2.0;

                objects.push(ZObject::Segment {
                    x1: sx1, y1: sy1, x2: sx2, y2: sy2,
                    z: z_mid, thickness: shaft_thickness,
                    color: vector_color, bond_id: (usize::MAX, usize::MAX),
                });

                // 3D perpendicular via cross product for correct arrowheads
                let dir_3d = end - start;
                let dir_len_3d = dir_3d.norm();
                if dir_len_3d > 1e-6 {
                    let d = dir_3d / dir_len_3d;
                    let perp_3d = if d.z.abs() < 0.9 {
                        let p = Vector3::new(d.y, -d.x, 0.0);
                        if p.norm() > 1e-6 { p.normalize() } else { Vector3::new(1.0, 0.0, 0.0) }
                    } else {
                        let p = Vector3::new(1.0, 0.0, if d.z.abs() > 1e-6 { -d.x / d.z } else { 0.0 });
                        if p.norm() > 1e-6 { p.normalize() } else { Vector3::new(0.0, 1.0, 0.0) }
                    };
                    // Arrowhead base in 3D (offset back along direction)
                    let base_3d = end - d * config.vector_arrowhead_length * molecule.vector_scale;
                    let half_w_3d = config.vector_arrowhead_length * config.vector_arrowhead_width_ratio * 0.5 * molecule.vector_scale;
                    let c1_3d = base_3d + perp_3d * half_w_3d;
                    let c2_3d = base_3d - perp_3d * half_w_3d;

                    let c1_s = (c1_3d.x * view.scale + view.offset_x, c1_3d.y * view.scale + view.offset_y);
                    let c2_s = (c2_3d.x * view.scale + view.offset_x, c2_3d.y * view.scale + view.offset_y);

                    objects.push(ZObject::ArrowHead {
                        points: [(sx2, sy2), c1_s, c2_s],
                        z: end.z, color: vector_color, filled: true,
                    });
                }
            }
        }
    }

    z_sort(&mut objects);
    objects
}

pub fn draw_all(
    objects: &[ZObject],
    canvas: &mut dyn Canvas,
    config: &RenderConfig,
    scale: f64,
    selection: Option<(&crate::ui::selection::SelectionState, super::color::Color)>,
    effects: super::effects::Effects3DMode,
) {
    for obj in objects {
        match obj {
            ZObject::Atom {
                cx, cy, radius, color, border_color, atom_index, ..
            } => {
                // Shadow (behind atom)
                if effects.has_shadows() {
                    super::effects::draw_shadow(canvas, *cx, *cy, *radius, config);
                }

                canvas.draw_filled_circle(*cx, *cy, *radius, *color);

                let border_px = (config.atom_border_thickness * scale).max(1.0);
                canvas.draw_circle_border(*cx, *cy, *radius, *border_color, border_px);

                let arc_thickness = (border_px * 0.8).max(1.0);
                let flatten = config.meridian_flatten;
                let r = *radius;

                canvas.draw_arc(*cx, *cy, r, r * flatten, 180.0, 360.0, arc_thickness, *border_color);
                canvas.draw_arc(*cx, *cy, r * flatten, r, 270.0, 450.0, arc_thickness, *border_color);

                // Highlight (on top of atom)
                if effects.has_highlights() {
                    super::effects::draw_highlight(canvas, *cx, *cy, *radius, *color, config);
                }

                // Selection overlay
                if let Some((sel, highlight)) = selection {
                    if sel.is_atom_selected(*atom_index) {
                        canvas.draw_circle_border(*cx, *cy, *radius + 3.0, highlight, 2.0);
                    }
                }
            }
            ZObject::Segment {
                x1, y1, x2, y2, thickness, color, bond_id, ..
            } => {
                canvas.draw_line(*x1, *y1, *x2, *y2, *thickness, *color);

                if let Some((sel, highlight)) = selection {
                    if sel.is_bond_selected(bond_id.0, bond_id.1) {
                        canvas.draw_line(*x1, *y1, *x2, *y2, 5.0, highlight);
                    }
                }
            }
            ZObject::ArrowHead {
                points, color, filled, ..
            } => {
                if *filled {
                    canvas.draw_filled_triangle(*points, *color);
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::atom::Atom;
    use crate::chem::molecule::Molecule;
    use crate::render::ortep::OrtepMolecule;

    fn water_ortep() -> OrtepMolecule {
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 0.1173),
            Atom::new("H", 0.0, 0.7572, -0.4692),
            Atom::new("H", 0.0, -0.7572, -0.4692),
        ];
        let mol = Molecule::from_atoms("water", atoms);
        OrtepMolecule::from_molecule(&mol)
    }

    #[test]
    fn test_render_produces_zobjects() {
        let ortep = water_ortep();
        let view = ViewState::new(700, 700);
        let config = RenderConfig::default();
        let objects = render(&ortep, &view, &config);
        assert_eq!(objects.len(), 3);
    }

    #[test]
    fn test_render_atom_positions() {
        let ortep = water_ortep();
        let view = ViewState::new(700, 700);
        let config = RenderConfig::default();
        let objects = render(&ortep, &view, &config);
        for obj in &objects {
            if let ZObject::Atom { cx, cy, .. } = obj {
                assert!(*cx > 0.0 && *cx < 700.0);
                assert!(*cy > 0.0 && *cy < 700.0);
            }
        }
    }

    #[test]
    fn test_render_sorted_by_z() {
        let ortep = water_ortep();
        let view = ViewState::new(700, 700);
        let config = RenderConfig::default();
        let objects = render(&ortep, &view, &config);
        for i in 1..objects.len() {
            assert!(objects[i - 1].z() <= objects[i].z());
        }
    }

    #[test]
    fn test_render_atom_radius() {
        let ortep = water_ortep();
        let view = ViewState::new(700, 700);
        let config = RenderConfig::default();
        let objects = render(&ortep, &view, &config);
        for obj in &objects {
            if let ZObject::Atom { radius, .. } = obj {
                assert!(*radius >= config.atom_min_radius_px);
            }
        }
    }

    #[test]
    fn test_render_with_bonds() {
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 0.0),
            Atom::new("H", 1.0, 0.0, 0.0),
        ];
        let mut mol = Molecule::from_atoms("test", atoms);
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        let ortep = OrtepMolecule::from_molecule(&mol);
        assert_eq!(ortep.bonds.len(), 1);

        let view = ViewState::new(700, 700);
        let config = RenderConfig::default();
        let objects = render(&ortep, &view, &config);
        let atom_count = objects.iter().filter(|o| matches!(o, ZObject::Atom { .. })).count();
        let seg_count = objects.iter().filter(|o| matches!(o, ZObject::Segment { .. })).count();
        assert_eq!(atom_count, 2);
        assert!(seg_count > 0);
    }
}

use super::canvas::Canvas;
use super::config::RenderConfig;
use super::ortep::OrtepMolecule;
use super::projection::ViewState;
use super::zobjects::{z_sort, ZObject};
use nalgebra::Vector3;

/// Shortest arrow that is drawn (Angstrom, after `vector_scale`).
pub const MIN_DRAWN_VECTOR: f64 = 0.001;

/// Is the displacement `d` drawn as an arrow at `vector_scale`? The test is
/// on the drawn length |d| x |scale|, so magnifying a small mode makes it visible.
pub fn vector_is_drawn(d: (f64, f64, f64), vector_scale: f64) -> bool {
    let (dx, dy, dz) = d;
    (dx * dx + dy * dy + dz * dz).sqrt() * vector_scale.abs() >= MIN_DRAWN_VECTOR
}

/// Drawing depth of a rotated point: larger = nearer the viewer.
///
/// The screen has x to the right and y downwards, so a right-handed picture
/// (the molecule, not its mirror image) needs the viewer to look along +z:
/// points with smaller rotated z are nearer. This is the Python original's
/// convention. Everything that orders, tapers or fogs by depth goes through
/// this one function.
pub fn nearness(rotated_z: f64) -> f64 {
    -rotated_z
}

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
        let z = nearness(p.z);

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
            [sx1, sy1, nearness(p1.z)],
            [sx2, sy2, nearness(p2.z)],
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
                if !vector_is_drawn((dx, dy, dz), molecule.vector_scale) { continue; }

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
                let z_mid = nearness((start.z + end.z) / 2.0);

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
                    // Arrowhead, as in the Python original (vectors.py): tip at
                    // the shaft end, pointing along the drawn shaft (start ->
                    // end; `d` already carries the sign of `vector_scale`).
                    // Its length is the configured length in Angstrom, not
                    // scaled with the vector; a vector shorter than that gets
                    // a head of half its length. Width = length x width ratio.
                    let head_len = if dir_len_3d < config.vector_arrowhead_length {
                        0.5 * dir_len_3d
                    } else {
                        config.vector_arrowhead_length
                    };
                    let base_3d = end - d * head_len;
                    let half_w_3d = head_len * config.vector_arrowhead_width_ratio * 0.5;
                    let c1_3d = base_3d + perp_3d * half_w_3d;
                    let c2_3d = base_3d - perp_3d * half_w_3d;

                    let c1_s = (c1_3d.x * view.scale + view.offset_x, c1_3d.y * view.scale + view.offset_y);
                    let c2_s = (c2_3d.x * view.scale + view.offset_x, c2_3d.y * view.scale + view.offset_y);

                    objects.push(ZObject::ArrowHead {
                        points: [(sx2, sy2), c1_s, c2_s],
                        z: nearness(end.z), color: vector_color, filled: true,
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
                    super::effects::draw_shadow(canvas, *cx, *cy, *radius, scale, config);
                }

                canvas.draw_filled_circle(*cx, *cy, *radius, *color);

                let border_px = (config.atom_border_thickness * scale).max(1.0);
                canvas.draw_circle_border(*cx, *cy, *radius, *border_color, border_px);

                let arc_thickness = (config.meridian_thickness * scale).max(1.0);
                let flatten = config.meridian_flatten;
                let r = *radius;
                // A meridian thicker than the outline would poke out past it
                // where the arc meets the rim; pull its long axis in so the
                // outer edges are flush.
                let r_long = (r - ((arc_thickness - border_px) / 2.0).max(0.0)).max(0.0);

                canvas.draw_arc(*cx, *cy, r_long, r * flatten, 180.0, 360.0, arc_thickness, *border_color);
                canvas.draw_arc(*cx, *cy, r * flatten, r_long, 270.0, 450.0, arc_thickness, *border_color);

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

/// Attach viewer-style atom labels ("C4": element symbol + 1-based index) to
/// the atom objects whose 0-based `atom_index` satisfies `include`.
pub fn label_atoms(objects: &mut [ZObject], molecule: &OrtepMolecule, include: impl Fn(usize) -> bool) {
    for obj in objects.iter_mut() {
        if let ZObject::Atom { atom_index, label, .. } = obj {
            if include(*atom_index) {
                let atom = &molecule.atoms[*atom_index];
                *label = Some(format!("{}{}", atom.symbol, atom.index));
            }
        }
    }
}

/// Draw the labels attached by `label_atoms`, on top of everything else.
/// The offset from the atom centre scales with zoom (`scale / 100`); the font
/// size does not.
pub fn draw_labels(objects: &[ZObject], canvas: &mut dyn Canvas, config: &RenderConfig, scale: f64) {
    let zoom_ratio = scale / 100.0;
    let off_x = config.label_offset_x * zoom_ratio;
    let off_y = config.label_offset_y * zoom_ratio;
    let fs = config.label_font_size;
    let pad = config.label_padding;
    for obj in objects {
        if let ZObject::Atom { cx, cy, label: Some(text), .. } = obj {
            let (tw, th) = canvas.get_text_dimensions(text, fs);
            let lx = cx + off_x;
            let ly = cy + off_y;
            canvas.draw_filled_rect(lx - pad, ly - th - pad, tw + 2.0 * pad, th + 2.0 * pad, config.label_bg_color);
            canvas.draw_text(lx, ly, text, config.hud_color, fs);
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

    type Point = (f64, f64);

    /// One atom at the origin with displacement `d` scaled by `scale`; returns
    /// (shaft start, shaft end, arrowhead points) in screen coordinates.
    fn arrow_geometry(d: (f64, f64, f64), scale: f64) -> (Point, Point, [Point; 3]) {
        let mol = Molecule::from_atoms("one", vec![Atom::new("C", 0.0, 0.0, 0.0)]);
        let mut ortep = OrtepMolecule::from_molecule(&mol);
        ortep.vectors = vec![d];
        ortep.vector_scale = scale;
        let objects = render(&ortep, &ViewState::new(700, 700), &RenderConfig::default());
        let (mut shaft, mut head) = (None, None);
        for o in &objects {
            match o {
                ZObject::Segment { x1, y1, x2, y2, .. } => shaft = Some(((*x1, *y1), (*x2, *y2))),
                ZObject::ArrowHead { points, .. } => head = Some(*points),
                _ => {}
            }
        }
        let (start, end) = shaft.expect("shaft");
        (start, end, head.expect("arrowhead"))
    }

    fn check_arrow(d: (f64, f64, f64), scale: f64, expected_head_px: f64) {
        let (start, end, head) = arrow_geometry(d, scale);
        // tip at the shaft end
        assert!((head[0].0 - end.0).abs() < 1e-9 && (head[0].1 - end.1).abs() < 1e-9);
        // base midpoint lies on the shaft, between start and end
        let base = ((head[1].0 + head[2].0) / 2.0, (head[1].1 + head[2].1) / 2.0);
        let shaft = (end.0 - start.0, end.1 - start.1);
        let len2 = shaft.0 * shaft.0 + shaft.1 * shaft.1;
        let t = ((base.0 - start.0) * shaft.0 + (base.1 - start.1) * shaft.1) / len2;
        let cross = (base.0 - start.0) * shaft.1 - (base.1 - start.1) * shaft.0;
        assert!((0.0..=1.0).contains(&t), "base parameter {} (scale {})", t, scale);
        assert!(cross.abs() < 1e-6 * len2, "base off the shaft line");
        // the head points along the shaft: the tip is beyond the base
        let head_len = ((end.0 - base.0).powi(2) + (end.1 - base.1).powi(2)).sqrt();
        assert!((head_len - expected_head_px).abs() < 1e-6, "head {} px, expected {}", head_len, expected_head_px);
    }

    #[test]
    fn test_arrowhead_points_along_the_shaft_for_positive_and_negative_scale() {
        let c = RenderConfig::default();
        let px = 100.0; // ViewState::new scale
        // the head is the configured length, whatever the vector scale
        check_arrow((1.0, 0.5, 0.0), 1.0, c.vector_arrowhead_length * px);
        check_arrow((1.0, 0.5, 0.0), 3.0, c.vector_arrowhead_length * px);
        check_arrow((1.0, 0.5, 0.0), -2.0, c.vector_arrowhead_length * px);
        let (start, end, _) = arrow_geometry((1.0, 0.0, 0.0), -2.0);
        assert!(end.0 < start.0, "negative scale reverses the shaft");
    }

    #[test]
    fn test_short_vector_gets_half_its_length_as_head() {
        // drawn vector 0.1 A, configured head 0.3 A: head = 0.05 A
        check_arrow((0.1, 0.0, 0.0), 1.0, 0.05 * 100.0);
        check_arrow((0.1, 0.0, 0.0), -1.0, 0.05 * 100.0);
        // drawn vector 0.2 A after scaling (0.1 x 2): head = 0.1 A
        check_arrow((0.1, 0.0, 0.0), 2.0, 0.1 * 100.0);
    }

    #[test]
    fn test_drawn_length_decides_whether_an_arrow_is_drawn() {
        assert!(!vector_is_drawn((0.0005, 0.0, 0.0), 1.0));
        assert!(vector_is_drawn((0.0005, 0.0, 0.0), 4.0));
        assert!(vector_is_drawn((0.0005, 0.0, 0.0), -4.0));
        assert!(!vector_is_drawn((0.01, 0.0, 0.0), 0.05));
        // a small displacement magnified by the scale is drawn
        let (start, end, _) = arrow_geometry((0.0005, 0.0, 0.0), 1000.0);
        assert!((end.0 - start.0 - 50.0).abs() < 1e-9);
    }

    #[test]
    fn test_arrowhead_width_follows_the_ratio() {
        let c = RenderConfig::default();
        let (_, _, head) = arrow_geometry((1.0, 0.0, 0.0), 2.0);
        let width = ((head[1].0 - head[2].0).powi(2) + (head[1].1 - head[2].1).powi(2)).sqrt();
        let expected = c.vector_arrowhead_length * c.vector_arrowhead_width_ratio * 100.0;
        assert!((width - expected).abs() < 1e-6, "width {} expected {}", width, expected);
    }

    #[test]
    fn test_smaller_z_is_drawn_on_top() {
        // Identity view, x right / y down: the viewer looks along +z, so the
        // atom at z = -1 is nearer and must come later in the draw list.
        let atoms = vec![
            Atom::new("O", 0.0, 0.0, 1.0),
            Atom::new("S", 0.0, 0.0, -1.0),
            Atom::new("C", 3.0, 0.0, 0.0),
        ];
        let ortep = OrtepMolecule::from_molecule(&Molecule::from_atoms("stack", atoms));
        let objects = render(&ortep, &ViewState::new(700, 700), &RenderConfig::default());
        let order: Vec<usize> = objects.iter().filter_map(|o| match o {
            ZObject::Atom { atom_index, .. } => Some(*atom_index),
            _ => None,
        }).collect();
        let pos = |i: usize| order.iter().position(|&k| k == i).unwrap();
        assert!(pos(1) > pos(0), "S (z = -1) must be drawn after O (z = +1): {:?}", order);
    }

    #[test]
    fn test_picture_is_right_handed() {
        // Screen axes e_x = right, e_y = down, e_near = towards the viewer.
        // For a right-handed picture e_x x e_y must point AWAY from the
        // viewer (y is down), i.e. file +z must be the far side.
        let atoms = vec![
            Atom::new("C", 0.0, 0.0, 0.0),
            Atom::new("F", 0.0, 0.0, 1.0),
        ];
        let ortep = OrtepMolecule::from_molecule(&Molecule::from_atoms("z", atoms));
        let objects = render(&ortep, &ViewState::new(700, 700), &RenderConfig::default());
        let near = |i: usize| objects.iter().find_map(|o| match o {
            ZObject::Atom { atom_index, z, .. } if *atom_index == i => Some(*z),
            _ => None,
        }).unwrap();
        assert!(near(1) < near(0), "the atom at file +z must be farther than the origin atom");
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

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
            dimmed: atom.dimmed,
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

        let dashed = bond.kind == super::ortep::BondKind::Nci;
        let (q1, q2) = ([sx1, sy1, nearness(p1.z)], [sx2, sy2, nearness(p2.z)]);
        let spans = super::bond_renderer::segment_spans(
            q1,
            q2,
            clip_start,
            clip_end,
            base_thickness * view.scale,
            if dashed { config.nci_segment_length * view.scale } else { config.segment_length * view.scale },
            config.min_taper,
            config.taper_range,
            z_taper_scale,
            dashed,
        );
        let id = (bond.atom1, bond.atom2);
        let (dim1, dim2) = (a1.dimmed, a2.dimmed);
        if dim1 == dim2 {
            for s in &spans {
                let mut segment = s.part(q1, q2, s.t0, s.t1, bond_color, id);
                segment.set_dimmed(dim1);
                objects.push(segment);
            }
        } else {
            // Dimming (see `render::dim`): the bond is cut as it is undimmed, and
            // each half follows its own atom. The colour changes half way between
            // the two atom spheres (the clamps above only keep a bond drawn).
            let split = if dist_3d > 0.001 {
                (0.5 + (r1_world - r2_world) / (2.0 * dist_3d)).clamp(clip_start, clip_end)
            } else {
                0.5
            };
            // Where the halves meet, the nearer half is drawn over the other (its
            // pieces go last; equal depths keep this order); in the screen
            // plane, the bright half.
            let p1_on_top = match super::zobjects::z_key(q1[2]).total_cmp(&super::zobjects::z_key(q2[2])) {
                std::cmp::Ordering::Greater => true,
                std::cmp::Ordering::Less => false,
                std::cmp::Ordering::Equal => !dim1,
            };
            let (mut under, mut over) = (Vec::new(), Vec::new());
            let mut put = |s: &super::bond_renderer::SegmentSpan, t0: f64, t1: f64, on_p1: bool| {
                let mut piece = s.part(q1, q2, t0, t1, bond_color, id);
                piece.set_dimmed(if on_p1 { dim1 } else { dim2 });
                if on_p1 == p1_on_top { over.push(piece) } else { under.push(piece) }
            };
            for s in &spans {
                if dashed {
                    // a dash follows the half its middle lies in; one centred on
                    // the middle stays bright
                    let mid = (s.t0 + s.t1) / 2.0;
                    let on_p1 = if (mid - split).abs() < 1e-9 { !dim1 } else { mid < split };
                    put(s, s.t0, s.t1, on_p1);
                } else {
                    // a segment across the middle is drawn as two pieces, with its
                    // own depth and width
                    if s.t0 < split {
                        put(s, s.t0, s.t1.min(split), true);
                    }
                    if s.t1 > split {
                        put(s, s.t0.max(split), s.t1, false);
                    }
                }
            }
            objects.extend(under);
            objects.extend(over);
        }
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
                    color: vector_color, bond_id: super::zobjects::ARROW_SHAFT,
                    dimmed: atom.dimmed,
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
                        dimmed: atom.dimmed,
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
        if obj.dimmed() {
            let mut faded = super::dim::Faded::new(&mut *canvas, config.background, config.dim_strength);
            draw_object(obj, &mut faded, config, scale, effects);
        } else {
            draw_object(obj, canvas, config, scale, effects);
        }

        // Selection overlay, never faded
        if let Some((sel, highlight)) = selection {
            match obj {
                ZObject::Atom { cx, cy, radius, atom_index, .. } => {
                    if sel.is_atom_selected(*atom_index) {
                        canvas.draw_circle_border(*cx, *cy, *radius + 3.0, highlight, 2.0);
                    }
                }
                ZObject::Segment { x1, y1, x2, y2, bond_id, .. } => {
                    if sel.is_bond_selected(bond_id.0, bond_id.1) {
                        canvas.draw_line(*x1, *y1, *x2, *y2, 5.0, highlight);
                    }
                }
                ZObject::ArrowHead { .. } => {}
            }
        }
    }
}

/// Paint one object (without its selection overlay).
fn draw_object(
    obj: &ZObject,
    canvas: &mut dyn Canvas,
    config: &RenderConfig,
    scale: f64,
    effects: super::effects::Effects3DMode,
) {
    match obj {
        ZObject::Atom {
            cx, cy, radius, color, border_color, ..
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
        }
        ZObject::Segment {
            x1, y1, x2, y2, thickness, color, ..
        } => {
            canvas.draw_line(*x1, *y1, *x2, *y2, *thickness, *color);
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
        if let ZObject::Atom { cx, cy, label: Some(text), dimmed, .. } = obj {
            let mut faded;
            let canvas: &mut dyn Canvas = if *dimmed {
                faded = super::dim::Faded::new(&mut *canvas, config.background, config.dim_strength);
                &mut faded
            } else {
                &mut *canvas
            };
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

    // ── dimming ──

    use crate::render::color::Color;
    use crate::render::effects::{highlight_color, Effects3DMode};
    use crate::render::svg::SvgCanvas;
    use crate::ui::selection::SelectionState;

    fn hex(c: Color) -> String {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    }

    /// Two atoms on the x axis, `d` Angstrom apart, bonded with `kind`
    /// (bond-matrix value); `dim` says which of them are dimmed.
    fn pair(a: &str, b: &str, d: f64, matrix_value: f64, dim: [bool; 2]) -> OrtepMolecule {
        let atoms = vec![Atom::new(a, 0.0, 0.0, 0.0), Atom::new(b, d, 0.0, 0.0)];
        let mut mol = Molecule::from_atoms("pair", atoms);
        mol.bond_matrix[0][1] = matrix_value;
        mol.bond_matrix[1][0] = matrix_value;
        let mut o = OrtepMolecule::from_molecule(&mol);
        assert_eq!(o.bonds.len(), 1);
        o.atoms[0].dimmed = dim[0];
        o.atoms[1].dimmed = dim[1];
        o
    }

    fn segments(objects: &[ZObject]) -> Vec<(f64, f64, bool)> {
        objects.iter().filter_map(|o| match o {
            ZObject::Segment { x1, x2, dimmed, .. } => Some((x1.min(*x2), x1.max(*x2), *dimmed)),
            _ => None,
        }).collect()
    }

    /// Screen x of the middle of the visible part of the bond of `pair`.
    fn visible_middle_x(o: &OrtepMolecule, d: f64, config: &RenderConfig) -> f64 {
        let clip_start = o.atoms[0].covalent_radius * config.atom_scale / d;
        let clip_end = 1.0 - o.atoms[1].covalent_radius * config.atom_scale / d;
        350.0 + 100.0 * d * (clip_start + clip_end) / 2.0
    }

    #[test]
    fn nothing_is_dimmed_unless_an_atom_is() {
        let objects = render(&pair("C", "C", 1.5, 1.0, [false, false]), &ViewState::new(700, 700), &RenderConfig::default());
        assert!(!objects.is_empty());
        assert!(objects.iter().all(|o| !o.dimmed()));
    }

    #[test]
    fn a_dimmed_atom_is_flagged_and_keeps_its_own_colour() {
        // the colour is faded when the atom is drawn, not in the object
        let objects = render(&pair("C", "O", 1.4, 1.0, [true, false]), &ViewState::new(700, 700), &RenderConfig::default());
        let atoms: Vec<(usize, bool, Color)> = objects.iter().filter_map(|o| match o {
            ZObject::Atom { atom_index, dimmed, color, .. } => Some((*atom_index, *dimmed, *color)),
            _ => None,
        }).collect();
        assert_eq!(atoms.len(), 2);
        for (i, dimmed, color) in atoms {
            assert_eq!(dimmed, i == 0, "atom {}", i);
            assert_eq!(color, if i == 0 { Color::new(200, 200, 200) } else { Color::new(240, 0, 0) });
        }
    }

    #[test]
    fn each_half_of_a_bond_follows_its_own_atom() {
        let config = RenderConfig::default();
        for dim in [[false, true], [true, false]] {
            let o = pair("C", "C", 1.5, 1.0, dim);
            let split = visible_middle_x(&o, 1.5, &config);
            let segs = segments(&render(&o, &ViewState::new(700, 700), &config));
            assert!(segs.iter().any(|s| s.2) && segs.iter().any(|s| !s.2), "both halves drawn: {:?}", segs);
            for (lo, hi, dimmed) in segs {
                // atom 0 is on the left
                let on_left = hi <= split + 1e-9;
                let on_right = lo >= split - 1e-9;
                assert!(on_left || on_right, "segment {}-{} crosses the middle {}", lo, hi, split);
                assert_eq!(dimmed, if on_left { dim[0] } else { dim[1] }, "segment {}-{}", lo, hi);
            }
        }
    }

    #[test]
    fn the_halves_meet_in_the_middle_of_the_visible_bond_not_between_the_centres() {
        // S is much bigger than H, so the visible middle is well right of the centres' midpoint
        let config = RenderConfig::default();
        let o = pair("S", "H", 1.34, 1.0, [false, true]);
        let split = visible_middle_x(&o, 1.34, &config);
        assert!(split - (350.0 + 67.0) > 10.0, "the test needs the two middles apart");
        let segs = segments(&render(&o, &ViewState::new(700, 700), &config));
        let first_dimmed = segs.iter().filter(|s| s.2).map(|s| s.0).fold(f64::INFINITY, f64::min);
        let last_bright = segs.iter().filter(|s| !s.2).map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
        assert!((first_dimmed - split).abs() < 1e-6, "dimmed half starts at {} not {}", first_dimmed, split);
        assert!((last_bright - split).abs() < 1e-6, "bright half ends at {} not {}", last_bright, split);
    }

    #[test]
    fn a_bond_between_two_dimmed_atoms_is_dimmed_whole_and_cut_as_usual() {
        let config = RenderConfig::default();
        let plain = segments(&render(&pair("C", "C", 1.5, 1.0, [false, false]), &ViewState::new(700, 700), &config));
        let dimmed = segments(&render(&pair("C", "C", 1.5, 1.0, [true, true]), &ViewState::new(700, 700), &config));
        assert_eq!(plain.len(), dimmed.len());
        for (p, d) in plain.iter().zip(&dimmed) {
            assert_eq!((p.0, p.1), (d.0, d.1));
            assert!(d.2);
        }
    }

    #[test]
    fn a_dashed_bond_keeps_its_dashes_and_each_dash_follows_its_middle() {
        // 0.5 = non-covalent contact (dashed); long enough for several dashes
        let config = RenderConfig::default();
        let mut plain = segments(&render(&pair("O", "H", 2.6, 0.5, [false, false]), &ViewState::new(700, 700), &config));
        let o = pair("O", "H", 2.6, 0.5, [false, true]);
        let split = visible_middle_x(&o, 2.6, &config);
        let mut half = segments(&render(&o, &ViewState::new(700, 700), &config));
        // compared by position: the drawing order puts one half on top
        plain.sort_by(|a, b| a.0.total_cmp(&b.0));
        half.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(plain.len() >= 3, "{:?}", plain);
        assert_eq!(plain.len(), half.len(), "the dash pattern is unchanged");
        for (p, h) in plain.iter().zip(&half) {
            assert_eq!((p.0, p.1), (h.0, h.1));
            assert_eq!(h.2, (h.0 + h.1) / 2.0 > split, "dash {}-{}", h.0, h.1);
        }
    }

    #[test]
    fn the_arrow_of_a_dimmed_atom_is_dimmed() {
        let mol = Molecule::from_atoms("one", vec![Atom::new("C", 0.0, 0.0, 0.0)]);
        let mut o = OrtepMolecule::from_molecule(&mol);
        o.vectors = vec![(1.0, 0.0, 0.0)];
        o.atoms[0].dimmed = true;
        let objects = render(&o, &ViewState::new(700, 700), &RenderConfig::default());
        assert_eq!(objects.len(), 3, "atom, shaft, head");
        assert!(objects.iter().all(|o| o.dimmed()));
    }

    fn drawn(objects: &[ZObject], config: &RenderConfig, effects: Effects3DMode, sel: Option<&SelectionState>) -> String {
        let mut svg = SvgCanvas::new(700, 700);
        draw_all(objects, &mut svg, config, 100.0, sel.map(|s| (s, config.selection_color)), effects);
        draw_labels(objects, &mut svg, config, 100.0);
        svg.to_svg_string()
    }

    fn print_half_dimmed() -> RenderConfig {
        let mut config = RenderConfig::print();
        config.dim_strength = 0.5;
        config
    }

    #[test]
    fn a_dimmed_atom_and_its_half_bond_are_drawn_faded_towards_the_background() {
        let config = print_half_dimmed();
        let objects = render(&pair("C", "C", 1.5, 1.0, [true, false]), &ViewState::new(700, 700), &config);
        let svg = drawn(&objects, &config, Effects3DMode::Off, None);
        // carbon (200,200,200) and black outline, bond and meridians, half way to white
        assert!(svg.contains("fill=\"#e3e3e3\"/>"), "faded fill\n{}", svg);
        assert!(svg.contains("fill=\"#c8c8c8\"/>"), "the other atom keeps its fill");
        let faded_strokes = svg.matches("stroke=\"#7f7f7f\"").count();
        let black_strokes = svg.matches("stroke=\"#000000\"").count();
        // outline + 2 meridians + half the bond, on each side
        assert!(faded_strokes >= 4 && black_strokes >= 4, "{} faded, {} black", faded_strokes, black_strokes);
    }

    #[test]
    fn the_selection_ring_of_a_dimmed_atom_is_not_faded() {
        let config = print_half_dimmed();
        let objects = render(&pair("C", "C", 1.5, 1.0, [true, true]), &ViewState::new(700, 700), &config);
        let mut sel = SelectionState::new();
        sel.selected_atoms.push(0);
        let svg = drawn(&objects, &config, Effects3DMode::Off, Some(&sel));
        let ring = format!("stroke=\"{}\" stroke-width=\"2.00\"", hex(config.selection_color));
        assert!(svg.contains(&ring), "{}", svg);
    }

    #[test]
    fn shadow_and_highlight_of_a_dimmed_atom_fade_with_it() {
        let config = print_half_dimmed();
        let mut o = pair("C", "C", 3.0, 1.0, [true, true]);
        o.bonds.clear();
        let objects = render(&o, &ViewState::new(700, 700), &config);
        let svg = drawn(&objects, &config, Effects3DMode::Both, None);
        let d = config.shadow_darkness;
        let shadow = Color::new(d, d, d);
        let highlight = highlight_color(Color::new(200, 200, 200));
        assert!(svg.contains(&format!("fill=\"{}\"", hex(shadow.lerp(Color::WHITE, 0.5)))), "faded shadow\n{}", svg);
        assert!(svg.contains(&format!("fill=\"{}\"", hex(highlight.lerp(Color::WHITE, 0.5)))), "faded highlight\n{}", svg);
        assert!(!svg.contains(&format!("fill=\"{}\"", hex(shadow))), "no full-strength shadow");
    }

    #[test]
    fn the_label_of_a_dimmed_atom_is_faded() {
        let config = print_half_dimmed();
        let o = pair("C", "C", 3.0, 1.0, [true, false]);
        let mut objects = render(&o, &ViewState::new(700, 700), &config);
        label_atoms(&mut objects, &o, |_| true);
        let svg = drawn(&objects, &config, Effects3DMode::Off, None);
        let text = |c: Color| format!("fill=\"{}\" font-family", hex(c));
        assert!(svg.contains(&text(config.hud_color.lerp(Color::WHITE, 0.5))), "faded text\n{}", svg);
        assert!(svg.contains(&text(config.hud_color)), "the other label keeps its colour");
        let label_box = |c: Color| format!("fill=\"{}\"/>", hex(c));
        assert!(svg.contains(&label_box(config.label_bg_color.lerp(Color::WHITE, 0.5))), "faded box");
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

    /// Two atoms `d` Angstrom apart on a line at 45 degrees to the screen
    /// (rising in x and z), bonded; `dim` as for `pair`.
    fn tilted_pair(a: &str, b: &str, d: f64, dim: [bool; 2]) -> OrtepMolecule {
        let h = d / 2f64.sqrt() / 2.0;
        let atoms = vec![Atom::new(a, -h, 0.0, -h), Atom::new(b, h, 0.0, h)];
        let mut mol = Molecule::from_atoms("tilted", atoms);
        mol.bond_matrix[0][1] = 1.0;
        mol.bond_matrix[1][0] = 1.0;
        let mut o = OrtepMolecule::from_molecule(&mol);
        assert_eq!(o.bonds.len(), 1);
        o.atoms[0].dimmed = dim[0];
        o.atoms[1].dimmed = dim[1];
        o
    }

    /// Bond segments in drawing order: (x1, y1, x2, y2, depth, thickness, dimmed).
    #[allow(clippy::type_complexity)]
    fn bond_lines(objects: &[ZObject]) -> Vec<(f64, f64, f64, f64, f64, f64, bool)> {
        objects.iter().filter_map(|o| match o {
            ZObject::Segment { x1, y1, x2, y2, z, thickness, dimmed, .. } => Some((*x1, *y1, *x2, *y2, *z, *thickness, *dimmed)),
            _ => None,
        }).collect()
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn a_half_dimmed_bond_keeps_the_segments_of_the_undimmed_bond() {
        // one segment per bond: cutting the halves separately would change the
        // widths and depths, and with them the fitted size and what is on top
        let config = RenderConfig { segment_length: 4.0, ..RenderConfig::default() };
        let view = ViewState::new(700, 700);
        let plain = bond_lines(&render(&tilted_pair("C", "C", 1.5, [false, false]), &view, &config));
        assert_eq!(plain.len(), 1);
        let (ax, ay, bx, by, z, thickness, _) = plain[0];
        for dim in [[true, false], [false, true]] {
            let pieces = bond_lines(&render(&tilted_pair("C", "C", 1.5, dim), &view, &config));
            assert_eq!(pieces.len(), 2, "{:?}: the segment is split in two", dim);
            for p in &pieces {
                assert_eq!((p.4, p.5), (z, thickness), "{:?}: depth and width of the undimmed segment", dim);
            }
            assert_ne!(pieces[0].6, pieces[1].6);
            // together the pieces cover the undimmed segment, meeting at one point
            let ends: Vec<(f64, f64)> = pieces.iter().flat_map(|p| [(p.0, p.1), (p.2, p.3)]).collect();
            assert!(ends.iter().any(|&e| close(e, (ax, ay))) && ends.iter().any(|&e| close(e, (bx, by))), "{:?}: {:?}", dim, pieces);
            let inner: Vec<(f64, f64)> = ends.into_iter().filter(|&e| !close(e, (ax, ay)) && !close(e, (bx, by))).collect();
            assert!(inner.len() == 2 && close(inner[0], inner[1]), "{:?}: {:?}", dim, pieces);
        }
    }

    #[test]
    fn next_to_a_big_atom_the_colour_changes_half_way_between_the_spheres() {
        // Cs covers more than 49 % of a 1.5 Angstrom bond, where the start of
        // the drawn bond is clamped; the colour change ignores the clamp
        let config = RenderConfig::default();
        let o = pair("Cs", "H", 1.5, 1.0, [false, true]);
        assert!(o.atoms[0].covalent_radius * config.atom_scale / 1.5 > 0.49, "the test needs the clamp");
        let split = visible_middle_x(&o, 1.5, &config);
        let segs = segments(&render(&o, &ViewState::new(700, 700), &config));
        let first_dimmed = segs.iter().filter(|s| s.2).map(|s| s.0).fold(f64::INFINITY, f64::min);
        let last_bright = segs.iter().filter(|s| !s.2).map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
        assert!((first_dimmed - split).abs() < 1e-6, "dimmed from {}, middle {}", first_dimmed, split);
        assert!((last_bright - split).abs() < 1e-6, "bright to {}, middle {}", last_bright, split);
    }

    #[test]
    fn a_dash_centred_on_the_middle_stays_bright_wherever_the_bond_is_drawn() {
        // equal atoms and an odd number of dashes: the centre dash is centred on
        // the middle; rounding (here: where the bond sits on the canvas) must not
        // decide which half it follows
        let atoms = vec![Atom::new("C", -0.75, 0.0, 0.0), Atom::new("C", 0.75, 0.0, 0.0)];
        let mut mol = Molecule::from_atoms("nci", atoms);
        mol.bond_matrix[0][1] = 0.5;
        mol.bond_matrix[1][0] = 0.5;
        let config = RenderConfig::default();
        for dim in [[true, false], [false, true]] {
            let mut o = OrtepMolecule::from_molecule(&mol);
            assert_eq!(o.bonds.len(), 1);
            o.atoms[0].dimmed = dim[0];
            o.atoms[1].dimmed = dim[1];
            for offset in 100..=600 {
                let mut view = ViewState::new(700, 700);
                view.scale = 97.13;
                view.offset_x = offset as f64;
                let segs = segments(&render(&o, &view, &config));
                let at = offset as f64;
                let centre = segs.iter().find(|s| s.0 < at && at < s.1).expect("a dash on the middle");
                assert!(!centre.2, "{:?}, offset {}: the centre dash is bright", dim, offset);
            }
        }
    }

    /// Of the bond pieces that reach screen x `at`, is the one drawn last dimmed?
    fn last_drawn_at(objects: &[ZObject], at: f64) -> bool {
        segments(objects).into_iter().rfind(|s| s.0 <= at + 1e-6 && s.1 >= at - 1e-6).expect("a piece reaches the point").2
    }

    #[test]
    fn where_the_halves_meet_in_the_screen_plane_the_bright_half_is_on_top() {
        let config = RenderConfig::default();
        for dim in [[true, false], [false, true]] {
            let o = pair("C", "C", 1.5, 1.0, dim);
            let split = visible_middle_x(&o, 1.5, &config);
            assert!(!last_drawn_at(&render(&o, &ViewState::new(700, 700), &config), split), "{:?}", dim);
        }
    }

    #[test]
    fn where_the_halves_meet_on_a_tilted_bond_the_nearer_half_is_on_top() {
        let config = RenderConfig::default();
        for dim in [[true, false], [false, true]] {
            let objects = render(&tilted_pair("C", "C", 1.5, dim), &ViewState::new(700, 700), &config);
            // the nearer atom is drawn later
            let near = objects.iter().rev().find_map(|o| match o {
                ZObject::Atom { atom_index, .. } => Some(*atom_index),
                _ => None,
            }).unwrap();
            // equal atoms: the colour changes at the projected centre, x = 350
            assert_eq!(last_drawn_at(&objects, 350.0), dim[near], "{:?}", dim);
        }
    }
}

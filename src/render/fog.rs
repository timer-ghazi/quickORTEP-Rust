use super::color::Color;
use super::zobjects::ZObject;

#[derive(Debug, Clone)]
pub struct FogState {
    pub enabled: bool,
    pub density: f64,
}

impl Default for FogState {
    fn default() -> Self {
        Self { enabled: false, density: 1.0 }
    }
}

/// Depth fog, as in the Python original (`ortep_renderer.py: draw_molecule`,
/// `zobjects.py: ZAtom.draw`):
///
/// * `n` runs from 0 at the object nearest the viewer (largest z) to 1 at the
///   farthest; the fogged fraction is `f = 1 - exp(-(density * n)^2)`, so the
///   nearest object keeps its colour and farther ones fade towards `fog_color`.
/// * Fills, bond segments and arrowheads get `colour + f * (fog - colour)`.
/// * An atom's outline (border and meridian arcs) is not fogged outright: it
///   becomes 70% of the fogged fill plus 30% of the theme's border colour,
///   for every atom while fog is on.
pub fn apply_fog(objects: &mut [ZObject], fog_color: Color, density: f64) {
    if objects.is_empty() { return; }

    let mut z_min = f64::INFINITY;
    let mut z_max = f64::NEG_INFINITY;
    for obj in objects.iter() {
        let z = obj.z();
        z_min = z_min.min(z);
        z_max = z_max.max(z);
    }

    let z_range = z_max - z_min;
    if z_range < 0.001 { return; }

    for obj in objects.iter_mut() {
        let distance = (z_max - obj.z()) / z_range;
        let fraction = 1.0 - (-(density * distance).powi(2)).exp();
        match obj {
            ZObject::Atom { color, border_color, .. } => {
                let fogged = color.lerp(fog_color, fraction);
                *color = fogged;
                *border_color = fogged.lerp(*border_color, FOG_BORDER_THEME_SHARE);
            }
            ZObject::Segment { color, .. } | ZObject::ArrowHead { color, .. } => {
                *color = color.lerp(fog_color, fraction);
            }
        }
    }
}

/// Share of the theme's border colour kept in a fogged atom's outline.
const FOG_BORDER_THEME_SHARE: f64 = 0.3;

#[cfg(test)]
mod tests {
    use super::*;

    fn make_atom(z: f64, color: Color) -> ZObject {
        ZObject::Atom {
            cx: 100.0, cy: 100.0, radius: 10.0, z,
            color, border_color: color,
            atom_index: 0, covalent_radius_screen: 10.0, label: None, dimmed: false,
        }
    }

    #[test]
    fn test_fog_nearest_retains_color() {
        let mut objects = vec![make_atom(-5.0, Color::RED), make_atom(5.0, Color::RED)];
        apply_fog(&mut objects, Color::BLACK, 2.0);
        assert!(objects[1].color().r > 200);
    }

    #[test]
    fn test_fog_farthest_fades() {
        let mut objects = vec![make_atom(-5.0, Color::RED), make_atom(5.0, Color::RED)];
        apply_fog(&mut objects, Color::BLACK, 2.0);
        assert!(objects[0].color().r < 50);
    }

    #[test]
    fn test_fog_no_objects() {
        let mut objects: Vec<ZObject> = Vec::new();
        apply_fog(&mut objects, Color::BLACK, 1.0);
    }

    #[test]
    fn test_fog_same_depth() {
        let mut objects = vec![make_atom(0.0, Color::RED), make_atom(0.0, Color::BLUE)];
        apply_fog(&mut objects, Color::BLACK, 1.0);
        assert_eq!(objects[0].color(), Color::RED);
        assert_eq!(objects[1].color(), Color::BLUE);
    }

    #[test]
    fn test_fog_density_zero() {
        let mut objects = vec![make_atom(-5.0, Color::RED), make_atom(5.0, Color::RED)];
        apply_fog(&mut objects, Color::BLACK, 0.0);
        // No density, no fog: fills are untouched at every depth.
        assert_eq!(objects[0].color(), Color::RED);
        assert_eq!(objects[1].color(), Color::RED);
    }

    #[test]
    fn test_fog_nearest_fill_is_exactly_unchanged() {
        let mut objects = vec![make_atom(-5.0, Color::RED), make_atom(5.0, Color::RED)];
        apply_fog(&mut objects, Color::WHITE, 1.0);
        assert_eq!(objects[1].color(), Color::RED);
    }

    #[test]
    fn test_fog_farthest_fraction_matches_python() {
        // density 1.0: the farthest object is 1 - exp(-1) = 63.2% fogged.
        let mut objects = vec![make_atom(-5.0, Color::BLACK), make_atom(5.0, Color::BLACK)];
        apply_fog(&mut objects, Color::WHITE, 1.0);
        let r = objects[0].color().r as f64;
        assert!((r - 255.0 * 0.632).abs() <= 1.5, "got {}", r);
    }

    #[test]
    fn test_fog_keeps_an_outline_distinct_from_the_fill() {
        // Outline = 70% fogged fill + 30% theme border, even on the nearest atom.
        let near = ZObject::Atom {
            cx: 0.0, cy: 0.0, radius: 10.0, z: 5.0,
            color: Color::new(200, 200, 200), border_color: Color::BLACK,
            atom_index: 0, covalent_radius_screen: 10.0, label: None, dimmed: false,
        };
        let far = ZObject::Atom {
            cx: 0.0, cy: 0.0, radius: 10.0, z: -5.0,
            color: Color::new(200, 200, 200), border_color: Color::BLACK,
            atom_index: 1, covalent_radius_screen: 10.0, label: None, dimmed: false,
        };
        let mut objects = vec![far, near];
        apply_fog(&mut objects, Color::WHITE, 1.0);
        for obj in &objects {
            if let ZObject::Atom { color, border_color, .. } = obj {
                assert!(border_color.r < color.r, "outline must stay darker than the fill");
            }
        }
        if let ZObject::Atom { border_color, .. } = &objects[1] {
            assert_eq!(border_color.r, 140); // 0.7 * 200 + 0.3 * 0
        }
    }
}

use super::color::Color;
use super::zobjects::ZObject;

#[derive(Debug, Clone)]
pub struct FogState {
    pub enabled: bool,
    pub density: f64,
}

impl Default for FogState {
    fn default() -> Self {
        Self { enabled: false, density: 1.5 }
    }
}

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
        let z = obj.z();
        let normalized_z = (z - z_min) / z_range;
        let factor = 1.0 - (-(density * normalized_z).powi(2)).exp();
        let original_color = obj.color();
        let fogged = fog_color.lerp(original_color, factor);
        obj.set_color(fogged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_atom(z: f64, color: Color) -> ZObject {
        ZObject::Atom {
            cx: 100.0, cy: 100.0, radius: 10.0, z,
            color, border_color: color,
            atom_index: 0, covalent_radius_screen: 10.0, label: None,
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
        assert_eq!(objects[0].color(), Color::BLACK);
        assert_eq!(objects[1].color(), Color::BLACK);
    }
}

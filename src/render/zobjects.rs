use super::color::Color;

#[derive(Debug, Clone)]
pub enum ZObject {
    Atom {
        cx: f64, cy: f64, radius: f64, z: f64,
        color: Color, border_color: Color,
        atom_index: usize, covalent_radius_screen: f64,
        label: Option<String>,
    },
    Segment {
        x1: f64, y1: f64, x2: f64, y2: f64, z: f64,
        thickness: f64, color: Color, bond_id: (usize, usize),
    },
    ArrowHead {
        points: [(f64, f64); 3], z: f64, color: Color, filled: bool,
    },
}

impl ZObject {
    pub fn z(&self) -> f64 {
        match self {
            ZObject::Atom { z, .. } => *z,
            ZObject::Segment { z, .. } => *z,
            ZObject::ArrowHead { z, .. } => *z,
        }
    }

    pub fn color(&self) -> Color {
        match self {
            ZObject::Atom { color, .. } => *color,
            ZObject::Segment { color, .. } => *color,
            ZObject::ArrowHead { color, .. } => *color,
        }
    }

    pub fn set_color(&mut self, new_color: Color) {
        match self {
            ZObject::Atom { color, border_color, .. } => {
                *color = new_color;
                *border_color = new_color;
            }
            ZObject::Segment { color, .. } => *color = new_color,
            ZObject::ArrowHead { color, .. } => *color = new_color,
        }
    }
}

pub fn z_sort(objects: &mut [ZObject]) {
    objects.sort_by(|a, b| a.z().partial_cmp(&b.z()).unwrap_or(std::cmp::Ordering::Equal));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_z_value() {
        let atom = ZObject::Atom {
            cx: 0.0, cy: 0.0, radius: 10.0, z: 5.0,
            color: Color::RED, border_color: Color::WHITE,
            atom_index: 0, covalent_radius_screen: 10.0, label: None,
        };
        assert_eq!(atom.z(), 5.0);
    }

    #[test]
    fn test_z_sort_farthest_first() {
        let mut objects = vec![
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: 5.0,
                color: Color::RED, border_color: Color::WHITE,
                atom_index: 0, covalent_radius_screen: 10.0, label: None,
            },
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: -3.0,
                color: Color::BLUE, border_color: Color::WHITE,
                atom_index: 1, covalent_radius_screen: 10.0, label: None,
            },
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: 1.0,
                color: Color::GREEN, border_color: Color::WHITE,
                atom_index: 2, covalent_radius_screen: 10.0, label: None,
            },
        ];
        z_sort(&mut objects);
        assert_eq!(objects[0].z(), -3.0);
        assert_eq!(objects[1].z(), 1.0);
        assert_eq!(objects[2].z(), 5.0);
    }
}

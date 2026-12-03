use super::color::Color;

#[derive(Debug, Clone)]
pub enum ZObject {
    Atom {
        cx: f64, cy: f64, radius: f64, z: f64,
        color: Color, border_color: Color,
        atom_index: usize, covalent_radius_screen: f64,
        label: Option<String>,
        /// Drawn faded towards the background (see `render::dim`).
        dimmed: bool,
    },
    Segment {
        x1: f64, y1: f64, x2: f64, y2: f64, z: f64,
        thickness: f64, color: Color, bond_id: (usize, usize),
        dimmed: bool,
    },
    ArrowHead {
        points: [(f64, f64); 3], z: f64, color: Color, filled: bool,
        dimmed: bool,
    },
}

/// `bond_id` of the shaft of a normal-mode arrow (it belongs to no bond).
pub const ARROW_SHAFT: (usize, usize) = (usize::MAX, usize::MAX);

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

    /// Is the object drawn faded towards the background?
    pub fn dimmed(&self) -> bool {
        match self {
            ZObject::Atom { dimmed, .. } | ZObject::Segment { dimmed, .. } | ZObject::ArrowHead { dimmed, .. } => *dimmed,
        }
    }

    pub fn set_dimmed(&mut self, value: bool) {
        match self {
            ZObject::Atom { dimmed, .. } | ZObject::Segment { dimmed, .. } | ZObject::ArrowHead { dimmed, .. } => *dimmed = value,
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

/// Depth resolution of the drawing order (Angstrom): depths closer than this
/// count as equal, so floating-point noise cannot change what is drawn on top.
pub const Z_QUANTUM: f64 = 1e-6;

/// Quantised depth: `z` rounded to `Z_QUANTUM`, with -0 folded into +0.
pub fn z_key(z: f64) -> f64 {
    (z / Z_QUANTUM).round() + 0.0
}

/// Draw order at equal quantised depth: bond segments, then atoms, then
/// arrowheads (a face-on planar molecule has all its depths equal).
fn kind_rank(obj: &ZObject) -> u8 {
    match obj {
        ZObject::Segment { .. } => 0,
        ZObject::Atom { .. } => 1,
        ZObject::ArrowHead { .. } => 2,
    }
}

/// Sort far-to-near (larger z drawn later). The order is total and does not
/// depend on noise below `Z_QUANTUM`: quantised depth first, then
/// segments < atoms < arrowheads; remaining ties keep their order (stable sort).
pub fn z_sort(objects: &mut [ZObject]) {
    objects.sort_by(|a, b| {
        z_key(a.z())
            .total_cmp(&z_key(b.z()))
            .then(kind_rank(a).cmp(&kind_rank(b)))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_z_value() {
        let atom = ZObject::Atom {
            cx: 0.0, cy: 0.0, radius: 10.0, z: 5.0,
            color: Color::RED, border_color: Color::WHITE,
            atom_index: 0, covalent_radius_screen: 10.0, label: None, dimmed: false,
        };
        assert_eq!(atom.z(), 5.0);
    }

    #[test]
    fn test_z_sort_farthest_first() {
        let mut objects = vec![
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: 5.0,
                color: Color::RED, border_color: Color::WHITE,
                atom_index: 0, covalent_radius_screen: 10.0, label: None, dimmed: false,
            },
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: -3.0,
                color: Color::BLUE, border_color: Color::WHITE,
                atom_index: 1, covalent_radius_screen: 10.0, label: None, dimmed: false,
            },
            ZObject::Atom {
                cx: 0.0, cy: 0.0, radius: 10.0, z: 1.0,
                color: Color::GREEN, border_color: Color::WHITE,
                atom_index: 2, covalent_radius_screen: 10.0, label: None, dimmed: false,
            },
        ];
        z_sort(&mut objects);
        assert_eq!(objects[0].z(), -3.0);
        assert_eq!(objects[1].z(), 1.0);
        assert_eq!(objects[2].z(), 5.0);
    }

    fn atom(z: f64, atom_index: usize) -> ZObject {
        ZObject::Atom {
            cx: 0.0, cy: 0.0, radius: 10.0, z,
            color: Color::RED, border_color: Color::WHITE,
            atom_index, covalent_radius_screen: 10.0, label: None, dimmed: false,
        }
    }

    fn segment(z: f64, id: usize) -> ZObject {
        ZObject::Segment {
            x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0, z,
            thickness: 1.0, color: Color::BLACK, bond_id: (id, id), dimmed: false,
        }
    }

    fn arrow(z: f64) -> ZObject {
        ZObject::ArrowHead { points: [(0.0, 0.0); 3], z, color: Color::RED, filled: true, dimmed: false }
    }

    fn tag(o: &ZObject) -> String {
        match o {
            ZObject::Atom { atom_index, .. } => format!("A{}", atom_index),
            ZObject::Segment { bond_id, .. } => format!("S{}", bond_id.0),
            ZObject::ArrowHead { .. } => "H".to_string(),
        }
    }

    #[test]
    fn test_z_sort_ignores_noise_and_orders_kinds_at_equal_depth() {
        // a face-on planar molecule: all depths zero up to 1e-16 noise
        let mut a = vec![atom(1e-16, 0), arrow(0.0), segment(-2e-16, 0), atom(-1e-16, 1), segment(3e-17, 1)];
        let mut b = vec![atom(-3e-16, 0), arrow(-0.0), segment(1e-16, 0), atom(2e-16, 1), segment(-0.0, 1)];
        z_sort(&mut a);
        z_sort(&mut b);
        let ta: Vec<String> = a.iter().map(tag).collect();
        let tb: Vec<String> = b.iter().map(tag).collect();
        assert_eq!(ta, vec!["S0", "S1", "A0", "A1", "H"]);
        assert_eq!(ta, tb);
    }

    #[test]
    fn test_z_sort_real_depth_differences_still_win() {
        let mut v = vec![arrow(-1.0), atom(2e-6, 0), segment(5e-6, 0)];
        z_sort(&mut v);
        let t: Vec<String> = v.iter().map(tag).collect();
        assert_eq!(t, vec!["H", "A0", "S0"]);
    }
}

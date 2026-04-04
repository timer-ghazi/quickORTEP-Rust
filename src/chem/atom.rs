/// A single atom with 3D coordinates.
#[derive(Debug, Clone)]
pub struct Atom {
    pub symbol: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub charge: f64,
}

impl Atom {
    /// Create a new atom with zero charge.
    pub fn new(symbol: &str, x: f64, y: f64, z: f64) -> Self {
        Self {
            symbol: symbol.to_string(),
            x,
            y,
            z,
            charge: 0.0,
        }
    }

    /// Create a new atom with a specified charge.
    pub fn with_charge(symbol: &str, x: f64, y: f64, z: f64, charge: f64) -> Self {
        Self {
            symbol: symbol.to_string(),
            x,
            y,
            z,
            charge,
        }
    }

    /// Return coordinates as a 3-element array.
    pub fn position(&self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// Euclidean distance to another atom.
    pub fn distance_to(&self, other: &Atom) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_atom() {
        let a = Atom::new("C", 1.0, 2.0, 3.0);
        assert_eq!(a.symbol, "C");
        assert_eq!(a.x, 1.0);
        assert_eq!(a.y, 2.0);
        assert_eq!(a.z, 3.0);
        assert_eq!(a.charge, 0.0);
    }

    #[test]
    fn test_atom_with_charge() {
        let a = Atom::with_charge("O", 0.0, 0.0, 0.0, -0.5);
        assert_eq!(a.charge, -0.5);
    }

    #[test]
    fn test_position() {
        let a = Atom::new("H", 1.0, 2.0, 3.0);
        assert_eq!(a.position(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_distance_to_same() {
        let a = Atom::new("H", 0.0, 0.0, 0.0);
        assert!((a.distance_to(&a) - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_distance_to_unit() {
        let a = Atom::new("H", 0.0, 0.0, 0.0);
        let b = Atom::new("H", 1.0, 0.0, 0.0);
        assert!((a.distance_to(&b) - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_distance_to_3d() {
        let a = Atom::new("C", 0.0, 0.0, 0.0);
        let b = Atom::new("O", 1.0, 1.0, 1.0);
        let expected = (3.0_f64).sqrt();
        assert!((a.distance_to(&b) - expected).abs() < 1e-10);
    }

    #[test]
    fn test_clone() {
        let a = Atom::new("N", 1.0, 2.0, 3.0);
        let b = a.clone();
        assert_eq!(a.symbol, b.symbol);
        assert_eq!(a.x, b.x);
    }
}

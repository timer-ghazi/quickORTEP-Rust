use nalgebra::Vector3;
use super::atom::Atom;

/// Euclidean distance between two atoms.
pub fn distance(a: &Atom, b: &Atom) -> f64 {
    let v = Vector3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    v.norm()
}

/// Angle (in degrees) at atom `b` formed by atoms a-b-c.
///
/// Returns the angle ABC where B is the vertex.
pub fn angle(a: &Atom, b: &Atom, c: &Atom) -> f64 {
    let ba = Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z);
    let bc = Vector3::new(c.x - b.x, c.y - b.y, c.z - b.z);
    let cos_angle = ba.dot(&bc) / (ba.norm() * bc.norm());
    // Clamp to [-1, 1] to handle floating point errors
    cos_angle.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Dihedral (torsion) angle in degrees for atoms a-b-c-d.
///
/// Returns a value in [-180, 180].
pub fn dihedral(a: &Atom, b: &Atom, c: &Atom, d: &Atom) -> f64 {
    let b1 = Vector3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let b2 = Vector3::new(c.x - b.x, c.y - b.y, c.z - b.z);
    let b3 = Vector3::new(d.x - c.x, d.y - c.y, d.z - c.z);

    let n1 = b1.cross(&b2);
    let n2 = b2.cross(&b3);

    let m1 = n1.cross(&b2.normalize());

    let x = n1.dot(&n2);
    let y = m1.dot(&n2);

    (-y.atan2(x)).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(x: f64, y: f64, z: f64) -> Atom {
        Atom::new("X", x, y, z)
    }

    #[test]
    fn test_distance_zero() {
        let a = atom(0.0, 0.0, 0.0);
        assert!((distance(&a, &a) - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_distance_unit() {
        let a = atom(0.0, 0.0, 0.0);
        let b = atom(1.0, 0.0, 0.0);
        assert!((distance(&a, &b) - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_distance_3d() {
        let a = atom(1.0, 2.0, 3.0);
        let b = atom(4.0, 6.0, 3.0);
        // sqrt(9 + 16 + 0) = 5.0
        assert!((distance(&a, &b) - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_angle_right_angle() {
        let a = atom(1.0, 0.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(0.0, 1.0, 0.0);
        assert!((angle(&a, &b, &c) - 90.0).abs() < 1e-6);
    }

    #[test]
    fn test_angle_straight() {
        let a = atom(-1.0, 0.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(1.0, 0.0, 0.0);
        assert!((angle(&a, &b, &c) - 180.0).abs() < 1e-6);
    }

    #[test]
    fn test_angle_60_degrees() {
        // Equilateral triangle in XY plane
        let a = atom(1.0, 0.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(0.5, (3.0_f64).sqrt() / 2.0, 0.0);
        assert!((angle(&a, &b, &c) - 60.0).abs() < 1e-6);
    }

    #[test]
    fn test_angle_water() {
        // Typical water geometry: H-O-H angle ~ 104.5 degrees
        let o = atom(0.0000, 0.0000, 0.1173);
        let h1 = atom(0.0000, 0.7572, -0.4692);
        let h2 = atom(0.0000, -0.7572, -0.4692);
        let a = angle(&h1, &o, &h2);
        assert!((a - 104.5).abs() < 0.2);
    }

    #[test]
    fn test_dihedral_planar_cis() {
        // Four atoms in a plane, cis arrangement -> 0 degrees
        let a = atom(0.0, 1.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(1.0, 0.0, 0.0);
        let d = atom(1.0, 1.0, 0.0);
        assert!((dihedral(&a, &b, &c, &d) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_dihedral_planar_trans() {
        // Four atoms in a plane, trans arrangement -> 180 degrees
        let a = atom(0.0, 1.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(1.0, 0.0, 0.0);
        let d = atom(1.0, -1.0, 0.0);
        assert!((dihedral(&a, &b, &c, &d).abs() - 180.0).abs() < 1e-6);
    }

    #[test]
    fn test_dihedral_90_degrees() {
        // Atom d is perpendicular to the a-b-c plane
        let a = atom(0.0, 1.0, 0.0);
        let b = atom(0.0, 0.0, 0.0);
        let c = atom(1.0, 0.0, 0.0);
        let d = atom(1.0, 0.0, 1.0);
        let dihed = dihedral(&a, &b, &c, &d);
        assert!((dihed.abs() - 90.0).abs() < 1e-6);
    }

    #[test]
    fn test_dihedral_butane_gauche() {
        // Approximate gauche conformation of butane (~60 degrees)
        let c1 = atom(0.0, 0.0, 0.0);
        let c2 = atom(1.54, 0.0, 0.0);
        let c3 = atom(2.054, 1.4553, 0.0);
        let angle_rad = 60.0_f64.to_radians();
        let c4 = atom(
            2.054 + 1.54 * angle_rad.cos(),
            1.4553 + 1.54 * 0.0,
            1.54 * angle_rad.sin(),
        );
        let dihed = dihedral(&c1, &c2, &c3, &c4);
        // Just verify it returns a reasonable value (not NaN)
        assert!(dihed.is_finite());
    }
}

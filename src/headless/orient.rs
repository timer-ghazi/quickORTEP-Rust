//! View matrices for headless rendering.
//!
//! A view matrix `M` maps file coordinates to the right-handed camera frame
//! (x right, y up, z towards the viewer): `camera = M * (r - centre)`. Rows of
//! `M` are the camera axes expressed in file coordinates. Every matrix built
//! here is a proper rotation (orthonormal, det +1): a rendered molecule is
//! never the mirror image of the file's molecule.

use nalgebra::{Matrix3, SymmetricEigen, Vector3};

use super::syntax::Axis;

pub type V3 = Vector3<f64>;

/// Map a vector of the right-handed camera frame (x right, y up, z towards
/// the viewer) to the input frame of the shared renderer
/// (`render::molecule_renderer::render`), which is right-handed too but turned
/// half a turn about x: screen-y points down and the viewer looks along +z
/// (smaller z is nearer, see `molecule_renderer::nearness`). The mapping is
/// therefore that half turn, `(x, -y, -z)`, a proper rotation; it is used for
/// positions and for displacement vectors alike. Together with a `ViewState`
/// whose rotation angles are all zero, the renderer then shows the camera
/// view. This is the only place where the two frames meet; the handedness
/// tests on drawn output guard it.
pub fn camera_to_renderer(v: V3) -> V3 {
    V3::new(v.x, -v.y, -v.z)
}

/// Unweighted mean of the points (origin for an empty slice).
pub fn centroid(points: &[V3]) -> V3 {
    if points.is_empty() {
        return V3::zeros();
    }
    points.iter().fold(V3::zeros(), |acc, p| acc + p) / points.len() as f64
}

/// Second-moment (scatter) matrix about the centroid.
fn scatter(points: &[V3]) -> Matrix3<f64> {
    let c = centroid(points);
    points.iter().fold(Matrix3::zeros(), |acc, p| {
        let d = p - c;
        acc + d * d.transpose()
    })
}

/// Eigenvectors of a symmetric matrix sorted by eigenvalue, largest first
/// (ties keep nalgebra's order, which is deterministic for a given input).
fn sorted_eigen(m: Matrix3<f64>) -> ([f64; 3], [V3; 3]) {
    let eig = SymmetricEigen::new(m);
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|&a, &b| {
        eig.eigenvalues[b]
            .partial_cmp(&eig.eigenvalues[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let vals = [eig.eigenvalues[idx[0]], eig.eigenvalues[idx[1]], eig.eigenvalues[idx[2]]];
    let vecs = [
        eig.eigenvectors.column(idx[0]).into_owned(),
        eig.eigenvectors.column(idx[1]).into_owned(),
        eig.eigenvectors.column(idx[2]).into_owned(),
    ];
    (vals, vecs)
}

/// Fix the sign of an axis deterministically: the skewness (sum of cubed
/// projections about the centroid) along it is made positive; if that is
/// negligible, the first point (in order) with a non-negligible projection is
/// put on the positive side.
fn fix_sign(axis: V3, points: &[V3]) -> V3 {
    let c = centroid(points);
    let proj: Vec<f64> = points.iter().map(|p| (p - c).dot(&axis)).collect();
    let spread = proj.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if spread < 1e-9 {
        return axis;
    }
    let skew: f64 = proj.iter().map(|v| v.powi(3)).sum();
    if skew.abs() > 1e-6 * spread.powi(3) * points.len() as f64 {
        return if skew > 0.0 { axis } else { -axis };
    }
    for v in &proj {
        if v.abs() > 1e-6 * spread {
            return if *v > 0.0 { axis } else { -axis };
        }
    }
    axis
}

fn from_rows(x: V3, y: V3, z: V3) -> Matrix3<f64> {
    Matrix3::from_rows(&[x.transpose(), y.transpose(), z.transpose()])
}

/// Any unit vector perpendicular to `v` (deterministic).
fn perpendicular(v: V3) -> V3 {
    let trial = if v.x.abs() < 0.9 { V3::x() } else { V3::y() };
    (trial - v * v.dot(&trial)).normalize()
}

/// `--view auto`: principal axes of `points` (the caller passes the heavy
/// atoms, or all atoms if fewer than 3 are heavy). Largest extent -> camera x
/// (horizontal), second -> camera y (vertical), smallest -> camera z
/// (towards the viewer). Signs are fixed by `fix_sign`; z = x × y.
pub fn auto_view(points: &[V3]) -> Matrix3<f64> {
    if points.len() < 2 {
        return Matrix3::identity();
    }
    let (vals, vecs) = sorted_eigen(scatter(points));
    if vals[0] < 1e-12 {
        return Matrix3::identity();
    }
    let x = fix_sign(vecs[0].normalize(), points);
    let y = if vals[1] > 1e-10 * vals[0] {
        let y0 = vecs[1] - x * x.dot(&vecs[1]);
        fix_sign(y0.normalize(), points)
    } else {
        // Linear arrangement: the second axis is arbitrary; pick a fixed one.
        perpendicular(x)
    };
    let z = x.cross(&y).normalize();
    let y = z.cross(&x);
    from_rows(x, y, z)
}

/// Atoms closer than this (Angstrom) count as being at the same position.
const COINCIDENT: f64 = 1e-6;

/// `--plane I,J,K[,...]` (0-based indices into `points`): the best plane
/// through the listed atoms becomes the screen plane, with `I -> J` pointing
/// right. The normal (camera z) is chosen so that K appears counter-clockwise
/// from `I -> J` as seen by the viewer.
pub fn plane_view(points: &[V3], atoms: &[usize]) -> Result<Matrix3<f64>, String> {
    if atoms.len() < 3 {
        return Err(format!("--plane needs at least 3 atoms, got {}", atoms.len()));
    }
    let sel: Vec<V3> = atoms.iter().map(|&k| points[k]).collect();
    for a in 0..sel.len() {
        for b in (a + 1)..sel.len() {
            if (sel[a] - sel[b]).norm() < COINCIDENT {
                return Err(format!(
                    "--plane: atoms {} and {} are at the same position, so they cannot define the plane or its direction",
                    atoms[a] + 1,
                    atoms[b] + 1
                ));
            }
        }
    }
    let (vals, vecs) = sorted_eigen(scatter(&sel));
    if vals[0] < 1e-12 || vals[1] < 1e-8 * vals[0] {
        return Err("--plane: the listed atoms are collinear; a plane needs 3 atoms not on one line".into());
    }
    let mut n = vecs[2].normalize();
    let (pi, pj, pk) = (sel[0], sel[1], sel[2]);
    let ij = pj - pi;
    let ik = pk - pi;
    let x = ij - n * n.dot(&ij);
    if x.norm() < 1e-6 * ij.norm().max(1e-12) {
        return Err("--plane: the first two atoms (I -> J) are on the plane normal; I -> J cannot point right".into());
    }
    let x = x.normalize();
    let side = n.dot(&ij.cross(&ik));
    if side.abs() <= 1e-6 * ij.norm() * ik.norm() {
        return Err(
            "--plane: the third atom K lies on the line I-J, so the side of the plane is undefined; list a third atom off that line"
                .into(),
        );
    }
    if side < 0.0 {
        n = -n;
    }
    let y = n.cross(&x);
    Ok(from_rows(x, y, n))
}

/// Rotation by `deg` degrees about a camera axis, counter-clockwise when
/// looking down the axis towards the origin (right-hand rule). Applied to
/// camera coordinates: `M' = R * M`.
pub fn axis_rotation(axis: Axis, deg: f64) -> Matrix3<f64> {
    let (s, c) = deg.to_radians().sin_cos();
    match axis {
        Axis::X => Matrix3::new(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c),
        Axis::Y => Matrix3::new(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c),
        Axis::Z => Matrix3::new(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0),
    }
}

/// Apply `--rotate` items in order after the base view.
pub fn apply_rotations(base: Matrix3<f64>, rotations: &[(Axis, f64)]) -> Matrix3<f64> {
    rotations
        .iter()
        .fold(base, |m, &(axis, deg)| axis_rotation(axis, deg) * m)
}

/// Accept `m` only if it is a proper rotation (orthonormal, det +1).
pub fn check_proper_rotation(m: &Matrix3<f64>) -> Result<(), String> {
    let err = (m.transpose() * m - Matrix3::identity()).abs().max();
    let det = m.determinant();
    if err > 1e-6 {
        return Err(format!(
            "--view-matrix is not orthonormal (|M^T M - I| = {:.2e}); give a rotation matrix, row-major, with at least 7 significant digits",
            err
        ));
    }
    if det < 0.0 {
        return Err(format!(
            "--view-matrix has det {:.6}: it is a reflection, which would draw the mirror image; give a proper rotation (det +1)",
            det
        ));
    }
    Ok(())
}

/// Kabsch superposition without reflection. Returns the rotation `R` with
/// `R * (mobile_i - centroid(mobile)) ≈ target_i - centroid(target)` in the
/// least-squares sense, det(R) = +1, and the RMSD after superposition.
pub fn kabsch(mobile: &[V3], target: &[V3]) -> (Matrix3<f64>, f64) {
    assert_eq!(mobile.len(), target.len());
    let cm = centroid(mobile);
    let ct = centroid(target);
    let h = mobile
        .iter()
        .zip(target)
        .fold(Matrix3::zeros(), |acc, (p, q)| acc + (p - cm) * (q - ct).transpose());
    let svd = h.svd(true, true);
    let (u, v_t) = match (svd.u, svd.v_t) {
        (Some(u), Some(v_t)) => (u, v_t),
        _ => return (Matrix3::identity(), rmsd(mobile, target, &Matrix3::identity())),
    };
    let v = v_t.transpose();
    let d = (v * u.transpose()).determinant().signum();
    let d = if d == 0.0 { 1.0 } else { d };
    let r = v * Matrix3::from_diagonal(&V3::new(1.0, 1.0, d)) * u.transpose();
    let e = rmsd(mobile, target, &r);
    (r, e)
}

fn rmsd(mobile: &[V3], target: &[V3], r: &Matrix3<f64>) -> f64 {
    if mobile.is_empty() {
        return 0.0;
    }
    let cm = centroid(mobile);
    let ct = centroid(target);
    let sum: f64 = mobile
        .iter()
        .zip(target)
        .map(|(p, q)| (r * (p - cm) - (q - ct)).norm_squared())
        .sum();
    (sum / mobile.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_proper(m: &Matrix3<f64>) {
        let err = (m.transpose() * m - Matrix3::identity()).abs().max();
        assert!(err < 1e-9, "not orthonormal: {}", err);
        assert!((m.determinant() - 1.0).abs() < 1e-9, "det = {}", m.determinant());
    }

    /// A zig-zag chain along a tilted direction in 3D.
    fn chain() -> Vec<V3> {
        let dir = V3::new(1.0, 2.0, -1.0).normalize();
        let side = perpendicular(dir);
        (0..8)
            .map(|k| dir * (1.25 * k as f64) + side * if k % 2 == 0 { 0.4 } else { -0.4 })
            .collect()
    }

    /// A planar hexagon-like ring in a tilted plane, with unequal radii.
    fn tilted_ring() -> (Vec<V3>, V3) {
        let n = V3::new(0.3, -0.5, 0.8).normalize();
        let a = perpendicular(n);
        let b = n.cross(&a);
        let pts = (0..6)
            .map(|k| {
                let t = k as f64 * std::f64::consts::PI / 3.0;
                a * (1.6 * t.cos()) + b * (1.2 * t.sin()) + V3::new(5.0, -2.0, 1.0)
            })
            .collect();
        (pts, n)
    }

    #[test]
    fn camera_to_renderer_is_a_half_turn_about_x() {
        assert_eq!(camera_to_renderer(V3::new(1.0, 2.0, 3.0)), V3::new(1.0, -2.0, -3.0));
        // a proper rotation: it preserves handedness
        let (x, y, z) = (
            camera_to_renderer(V3::x()),
            camera_to_renderer(V3::y()),
            camera_to_renderer(V3::z()),
        );
        assert!((x.cross(&y).dot(&z) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn auto_view_puts_chain_axis_horizontal() {
        let pts = chain();
        let m = auto_view(&pts);
        assert_proper(&m);
        let dir = V3::new(1.0, 2.0, -1.0).normalize();
        let cam = m * dir;
        assert!(cam.x.abs() > 0.99, "chain direction in camera frame: {:?}", cam);
    }

    #[test]
    fn auto_view_puts_plane_face_on() {
        let (pts, n) = tilted_ring();
        let m = auto_view(&pts);
        assert_proper(&m);
        let cam_n = m * n;
        assert!(cam_n.z.abs() > 0.999, "plane normal in camera frame: {:?}", cam_n);
        let c = centroid(&pts);
        for p in &pts {
            assert!((m * (p - c)).z.abs() < 1e-9);
        }
    }

    #[test]
    fn auto_view_signs_are_deterministic_under_translation_and_reordering() {
        // Skewed along both in-plane axes (odd count, growing spacing), so the
        // signs are fixed by the geometry, not by atom order. (For a
        // centrosymmetric arrangement the skewness vanishes and the sign falls
        // back to atom order; both choices then give the same picture up to
        // which atom is which.)
        let dir = V3::new(1.0, 2.0, -1.0).normalize();
        let side = perpendicular(dir);
        let pts: Vec<V3> = (0..7)
            .map(|k| {
                let t = k as f64;
                dir * (1.25 * t + 0.05 * t * t) + side * if k % 2 == 0 { 0.4 } else { -0.4 }
            })
            .collect();
        let shifted: Vec<V3> = pts.iter().map(|p| p + V3::new(3.0, -7.0, 2.0)).collect();
        let mut reordered = pts.clone();
        reordered.reverse();
        let m1 = auto_view(&pts);
        let m2 = auto_view(&shifted);
        let m3 = auto_view(&reordered);
        assert!((m1 - m2).abs().max() < 1e-9);
        assert!((m1 - m3).abs().max() < 1e-9);
    }

    #[test]
    fn auto_view_degenerate_inputs_are_proper() {
        assert_proper(&auto_view(&[]));
        assert_proper(&auto_view(&[V3::new(1.0, 2.0, 3.0)]));
        assert_proper(&auto_view(&[V3::zeros(), V3::new(0.0, 0.0, 1.5)]));
        let line: Vec<V3> = (0..4).map(|k| V3::new(k as f64, k as f64, 0.0)).collect();
        let m = auto_view(&line);
        assert_proper(&m);
        assert!((m * V3::new(1.0, 1.0, 0.0).normalize()).x.abs() > 0.999);
    }

    #[test]
    fn plane_view_orientation() {
        let (pts, n) = tilted_ring();
        let m = plane_view(&pts, &[0, 1, 2]).unwrap();
        assert_proper(&m);
        // plane in the screen
        assert!((m * n).z.abs() > 0.999);
        // I -> J points right
        let ij = m * (pts[1] - pts[0]);
        assert!(ij.x > 0.0 && ij.y.abs() < 1e-9, "{:?}", ij);
        // K is counter-clockwise from I -> J: above the I->J line
        let ik = m * (pts[2] - pts[0]);
        assert!(ik.y > 0.0, "{:?}", ik);
        // reversing the order flips the side we look from
        let m2 = plane_view(&pts, &[0, 2, 1]).unwrap();
        assert_proper(&m2);
        assert!((m2 * (pts[1] - pts[0])).y > 0.0);
    }

    #[test]
    fn plane_view_errors() {
        let line: Vec<V3> = (0..3).map(|k| V3::new(k as f64, 0.0, 0.0)).collect();
        assert!(plane_view(&line, &[0, 1, 2]).unwrap_err().contains("collinear"));
        let pts = vec![V3::zeros(), V3::x(), V3::new(2.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0)];
        assert!(plane_view(&pts, &[0, 1, 2, 3]).unwrap_err().contains("line I-J"));
        assert!(plane_view(&pts, &[0, 1]).is_err());
        // I and K at the same position (a fourth atom keeps the set non-collinear)
        let pts = vec![V3::zeros(), V3::x(), V3::zeros(), V3::y()];
        let e = plane_view(&pts, &[0, 1, 2, 3]).unwrap_err();
        assert!(e.contains("atoms 1 and 3 are at the same position"), "{}", e);
    }

    #[test]
    fn rotations_are_proper_and_counter_clockwise() {
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            assert_proper(&axis_rotation(axis, 37.0));
        }
        // +90 about z (towards the viewer) turns x into y: counter-clockwise on screen
        let v = axis_rotation(Axis::Z, 90.0) * V3::x();
        assert!((v - V3::y()).norm() < 1e-12);
        // +90 about x turns y into z
        let v = axis_rotation(Axis::X, 90.0) * V3::y();
        assert!((v - V3::z()).norm() < 1e-12);
        // +90 about y turns z into x
        let v = axis_rotation(Axis::Y, 90.0) * V3::z();
        assert!((v - V3::x()).norm() < 1e-12);
        let m = apply_rotations(auto_view(&chain()), &[(Axis::X, 30.0), (Axis::Y, -15.0)]);
        assert_proper(&m);
    }

    #[test]
    fn rotation_order_matters_and_is_left_to_right() {
        let base = Matrix3::identity();
        let m = apply_rotations(base, &[(Axis::X, 90.0), (Axis::Z, 90.0)]);
        let expected = axis_rotation(Axis::Z, 90.0) * axis_rotation(Axis::X, 90.0);
        assert!((m - expected).abs().max() < 1e-12);
    }

    #[test]
    fn check_proper_rotation_accepts_and_rejects() {
        assert!(check_proper_rotation(&Matrix3::identity()).is_ok());
        assert!(check_proper_rotation(&axis_rotation(Axis::Y, 12.0)).is_ok());
        let mirror = Matrix3::from_diagonal(&V3::new(1.0, 1.0, -1.0));
        assert!(check_proper_rotation(&mirror).unwrap_err().contains("reflection"));
        let scaled = Matrix3::identity() * 2.0;
        assert!(check_proper_rotation(&scaled).unwrap_err().contains("orthonormal"));
    }

    fn chiral() -> Vec<V3> {
        vec![
            V3::new(0.0, 0.0, 0.0),
            V3::new(1.1, 0.0, 0.0),
            V3::new(-0.4, 1.3, 0.0),
            V3::new(-0.3, -0.5, 1.6),
            V3::new(-0.2, -0.6, -0.9),
        ]
    }

    #[test]
    fn kabsch_recovers_a_rotation() {
        let p = chiral();
        let r_true = axis_rotation(Axis::X, 40.0) * axis_rotation(Axis::Z, -75.0);
        let q: Vec<V3> = p.iter().map(|v| r_true * v + V3::new(1.0, 2.0, 3.0)).collect();
        let (r, e) = kabsch(&p, &q);
        assert_proper(&r);
        assert!(e < 1e-9, "rmsd {}", e);
        assert!((r - r_true).abs().max() < 1e-9);
    }

    #[test]
    fn kabsch_never_reflects_onto_mirror_image() {
        let p = chiral();
        let mirror: Vec<V3> = p.iter().map(|v| V3::new(-v.x, v.y, v.z)).collect();
        let (r, e) = kabsch(&p, &mirror);
        assert_proper(&r);
        // a chiral molecule cannot be rotated onto its mirror image
        assert!(e > 0.1, "rmsd {}", e);
    }
}

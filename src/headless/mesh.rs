//! The wireframe of a point-cloud surface: which points are joined by a stick.
//!
//! * `sphere_sticks`: the points of one sphere. The convex hull of their
//!   directions from the sphere centre is the Delaunay triangulation on the
//!   sphere; its edges are the sticks, without those that are much longer than
//!   the sphere's median edge (they span the openings where the sphere is
//!   buried in its neighbours).
//! * `neighbour_sticks`: points with no sphere to go by, joined to their
//!   neighbours by distance (Gabriel graph with a cut-off).
//! * `fit_sphere`: centre of the sphere through a group of points.
//!
//! Everything here is deterministic: no hashing order, no random numbers.

use std::collections::HashMap;

use nalgebra::{Matrix4, Vector3, Vector4};

pub type V3 = Vector3<f64>;

/// Signed volume (times 6) of the tetrahedron a, b, c, d: positive when d is
/// on the side of the counter-clockwise normal of the triangle a, b, c.
fn volume(a: &V3, b: &V3, c: &V3, d: &V3) -> f64 {
    (b - a).cross(&(c - a)).dot(&(d - a))
}

/// Points count as lying in one plane when the largest tetrahedron found on
/// them is flatter than this fraction of their extent. It is far above the
/// joggle and the rounding of coordinates printed with 6 decimals, and far
/// below the curvature of the smallest patch of sphere points.
const FLAT: f64 = 1e-5;

/// Triangles of the convex hull of `points`, each counter-clockwise seen from
/// outside. `None` if there is no hull with volume: fewer than 4 points, all
/// points in one plane (see `FLAT`), or a numerical breakdown.
///
/// Incremental construction, quadratic in the number of points: meant for the
/// few hundred points of one sphere. Points in the interior of the hull get
/// no triangle. Degenerate input (four points in one plane, as in symmetric
/// grids) should be joggled by the caller.
pub fn convex_hull(points: &[V3]) -> Option<Vec<[usize; 3]>> {
    let n = points.len();
    if n < 4 {
        return None;
    }
    let extent = points.iter().fold(0.0f64, |m, p| m.max((p - points[0]).norm()));
    if !(extent.is_finite() && extent > 0.0) {
        return None;
    }
    // a first tetrahedron with volume
    let i0 = 0;
    let i1 = (0..n).max_by(|&a, &b| (points[a] - points[i0]).norm().total_cmp(&(points[b] - points[i0]).norm()))?;
    let axis = points[i1] - points[i0];
    let area = |k: usize| axis.cross(&(points[k] - points[i0])).norm();
    let i2 = (0..n).max_by(|&a, &b| area(a).total_cmp(&area(b)))?;
    if area(i2) <= FLAT * extent * extent {
        return None;
    }
    let vol = |k: usize| volume(&points[i0], &points[i1], &points[i2], &points[k]);
    let i3 = (0..n).max_by(|&a, &b| vol(a).abs().total_cmp(&vol(b).abs()))?;
    if vol(i3).abs() <= FLAT * extent * extent * extent {
        return None;
    }
    let first: [[usize; 3]; 4] = if vol(i3) > 0.0 {
        [[i0, i2, i1], [i0, i1, i3], [i1, i2, i3], [i2, i0, i3]]
    } else {
        [[i0, i1, i2], [i0, i3, i1], [i1, i3, i2], [i2, i3, i0]]
    };

    let mut faces: Vec<[usize; 3]> = Vec::with_capacity(4 * n);
    let mut alive: Vec<bool> = Vec::with_capacity(4 * n);
    // directed edge (a, b) -> the face that has it in its counter-clockwise order
    let mut edge_face: HashMap<(usize, usize), usize> = HashMap::with_capacity(6 * n);
    let add = |f: [usize; 3], faces: &mut Vec<[usize; 3]>, alive: &mut Vec<bool>, map: &mut HashMap<(usize, usize), usize>| {
        let id = faces.len();
        faces.push(f);
        alive.push(true);
        for k in 0..3 {
            map.insert((f[k], f[(k + 1) % 3]), id);
        }
    };
    for f in first {
        add(f, &mut faces, &mut alive, &mut edge_face);
    }

    let mut visible: Vec<usize> = Vec::new();
    let mut is_visible: Vec<bool> = Vec::new();
    for q in 0..n {
        if q == i0 || q == i1 || q == i2 || q == i3 {
            continue;
        }
        visible.clear();
        for (id, f) in faces.iter().enumerate() {
            if alive[id] && volume(&points[f[0]], &points[f[1]], &points[f[2]], &points[q]) > 0.0 {
                visible.push(id);
            }
        }
        if visible.is_empty() {
            continue;
        }
        is_visible.clear();
        is_visible.resize(faces.len(), false);
        for &id in &visible {
            is_visible[id] = true;
        }
        // the horizon: edges of visible faces whose other face is not visible
        let mut horizon: Vec<(usize, usize)> = Vec::new();
        for &id in &visible {
            let f = faces[id];
            for k in 0..3 {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                let twin = *edge_face.get(&(b, a))?;
                if !is_visible[twin] {
                    horizon.push((a, b));
                }
            }
        }
        // the horizon must be one closed loop: every vertex once as a start, once as an end
        let mut starts: HashMap<usize, usize> = HashMap::with_capacity(horizon.len());
        for &(a, _) in &horizon {
            *starts.entry(a).or_insert(0) += 1;
        }
        if horizon.len() < 3 || horizon.iter().any(|&(a, b)| starts.get(&a) != Some(&1) || starts.get(&b) != Some(&1)) {
            return None;
        }
        for &id in &visible {
            alive[id] = false;
            let f = faces[id];
            for k in 0..3 {
                edge_face.remove(&(f[k], f[(k + 1) % 3]));
            }
        }
        for (a, b) in horizon {
            add([a, b, q], &mut faces, &mut alive, &mut edge_face);
        }
    }
    Some(faces.into_iter().zip(alive).filter(|(_, a)| *a).map(|(f, _)| f).collect())
}

/// A fixed, tiny displacement for point `k` (each component within ±1): the
/// same for every run, different for every point.
fn joggle(k: usize) -> V3 {
    // SplitMix64 on the index: three numbers in [-1, 1)
    let mut state = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0xD1B5_4A32_D192_ED03);
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    V3::new(next(), next(), next())
}

/// Size of the joggle on the unit sphere: far above rounding error, far
/// below any spacing of surface points.
const JOGGLE: f64 = 1e-9;

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    Some(if n % 2 == 1 { values[n / 2] } else { 0.5 * (values[n / 2 - 1] + values[n / 2]) })
}

fn sorted_unique(mut sticks: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    for s in sticks.iter_mut() {
        if s.0 > s.1 {
            *s = (s.1, s.0);
        }
    }
    sticks.sort_unstable();
    sticks.dedup();
    sticks
}

/// Sticks between the points of one sphere about `centre` (pairs of indices
/// into `points`, smaller index first, sorted).
///
/// The convex hull of the unit vectors from the centre to the points is their
/// Delaunay triangulation on the sphere. A hull triangle whose plane does not
/// have the centre on its inner side closes a patch smaller than a hemisphere
/// from below and is left out. Of the edges of the remaining triangles, those
/// longer than `cutoff` times their median length are left out: they span the
/// openings of the sphere.
///
/// Falls back to `neighbour_sticks` when the directions have no hull with
/// volume (fewer than 4 points, or all in one plane).
pub fn sphere_sticks(points: &[V3], centre: &V3, cutoff: f64) -> Vec<(usize, usize)> {
    let radii: Vec<f64> = points.iter().map(|p| (p - centre).norm()).collect();
    if radii.iter().any(|r| !(r.is_finite() && *r > 1e-9)) {
        return neighbour_sticks(points, cutoff);
    }
    let units: Vec<V3> = points
        .iter()
        .zip(&radii)
        .enumerate()
        .map(|(k, (p, r))| ((p - centre) / *r + JOGGLE * joggle(k)).normalize())
        .collect();
    let Some(faces) = convex_hull(&units) else {
        return neighbour_sticks(points, cutoff);
    };
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(faces.len() * 3);
    for f in &faces {
        let normal = (units[f[1]] - units[f[0]]).cross(&(units[f[2]] - units[f[0]]));
        let len = normal.norm();
        // distance of the face's plane from the centre, along the outward normal:
        // positive when the centre is inside; a plane through the centre (within
        // `FLAT`, which is above the joggle) counts as not having it inside
        if len <= 0.0 || normal.dot(&units[f[0]]) / len <= FLAT {
            continue;
        }
        for k in 0..3 {
            edges.push((f[k], f[(k + 1) % 3]));
        }
    }
    let edges = sorted_unique(edges);
    // lengths in the points' own unit (Angstrom), on a sphere of the mean radius
    let radius = radii.iter().sum::<f64>() / radii.len() as f64;
    let length = |&(a, b): &(usize, usize)| (units[a] - units[b]).norm() * radius;
    let mut lengths: Vec<f64> = edges.iter().map(length).collect();
    let Some(med) = median(&mut lengths) else { return Vec::new() };
    let limit = cutoff * med;
    edges.into_iter().filter(|e| length(e) <= limit).collect()
}

/// In `neighbour_sticks`, the cut-off is counted from the median distance to
/// the nearest neighbour, which is shorter than a median stick by about this
/// factor; with it, `cutoff` means nearly the same in both constructions.
const NEAREST_TO_STICK: f64 = 1.25;

/// Sticks between neighbouring points by distance alone (pairs of indices,
/// smaller first, sorted): the Gabriel graph of the points (two points are
/// joined when no other point lies in or on the ball that has them as a diameter),
/// without the pairs farther apart than `cutoff` times 1.25 times the median
/// distance from a point to its nearest neighbour.
///
/// Quadratic in the number of points.
pub fn neighbour_sticks(points: &[V3], cutoff: f64) -> Vec<(usize, usize)> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let mut nearest = vec![f64::INFINITY; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let d = (points[i] - points[j]).norm_squared();
            if d < nearest[i] {
                nearest[i] = d;
            }
            if d < nearest[j] {
                nearest[j] = d;
            }
        }
    }
    let mut spacing: Vec<f64> = nearest.iter().map(|d| d.sqrt()).filter(|d| d.is_finite()).collect();
    let Some(med) = median(&mut spacing) else { return Vec::new() };
    let limit = cutoff * NEAREST_TO_STICK * med;
    let limit2 = limit * limit;
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        for j in (i + 1)..n {
            if (points[i] - points[j]).norm_squared() <= limit2 {
                near[i].push(j);
                near[j].push(i);
            }
        }
    }
    let mut sticks = Vec::new();
    for i in 0..n {
        for &j in near[i].iter().filter(|&&j| j > i) {
            let mid = 0.5 * (points[i] + points[j]);
            let r2 = 0.25 * (points[i] - points[j]).norm_squared();
            // a point in the ball on i-j is nearer to i than j is, so it is in near[i];
            // a point on the ball's surface counts as inside (no diagonals in a square grid)
            let empty = near[i].iter().all(|&k| k == j || (points[k] - mid).norm_squared() > r2 * (1.0 + 1e-9));
            if empty {
                sticks.push((i, j));
            }
        }
    }
    sorted_unique(sticks)
}

/// Centre and radius of the least-squares sphere through `points` (algebraic
/// fit). `None` for fewer than 4 points, or points that do not determine a
/// sphere (all in one plane).
pub fn fit_sphere(points: &[V3]) -> Option<(V3, f64)> {
    let n = points.len();
    if n < 4 {
        return None;
    }
    let mean = points.iter().fold(V3::zeros(), |acc, p| acc + p) / n as f64;
    let size = points.iter().fold(0.0f64, |m, p| m.max((p - mean).norm()));
    if !(size.is_finite() && size > 0.0) {
        return None;
    }
    // |p|^2 = 2 c.p + k, with k = r^2 - |c|^2, in coordinates about the mean scaled to size 1
    let mut ata = Matrix4::<f64>::zeros();
    let mut atb = Vector4::<f64>::zeros();
    for p in points {
        let q = (p - mean) / size;
        let row = Vector4::new(2.0 * q.x, 2.0 * q.y, 2.0 * q.z, 1.0);
        ata += row * row.transpose();
        atb += row * q.norm_squared();
    }
    // all points in one plane: the normal equations are singular
    let eig = nalgebra::SymmetricEigen::new(ata);
    let largest = eig.eigenvalues.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let smallest = eig.eigenvalues.iter().fold(f64::INFINITY, |m, v| m.min(v.abs()));
    if !(largest > 0.0 && smallest > 1e-10 * largest) {
        return None;
    }
    let x = ata.lu().solve(&atb)?;
    let c = V3::new(x[0], x[1], x[2]);
    let r2 = x[3] + c.norm_squared();
    if !(r2.is_finite() && r2 > 0.0) {
        return None;
    }
    Some((mean + c * size, r2.sqrt() * size))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` points spread evenly over the unit sphere (Fibonacci spiral).
    fn fibonacci_sphere(n: usize) -> Vec<V3> {
        let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
        (0..n)
            .map(|k| {
                let z = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
                let r = (1.0 - z * z).sqrt();
                let t = golden * k as f64;
                V3::new(r * t.cos(), r * t.sin(), z)
            })
            .collect()
    }

    fn check_closed_hull(points: &[V3], faces: &[[usize; 3]]) {
        let n = points.len();
        assert_eq!(faces.len(), 2 * n - 4, "Euler: F = 2V - 4");
        let mut directed = std::collections::HashSet::new();
        for f in faces {
            for k in 0..3 {
                assert!(directed.insert((f[k], f[(k + 1) % 3])), "a directed edge appears twice");
            }
        }
        assert_eq!(directed.len(), 6 * n - 12);
        for &(a, b) in &directed {
            assert!(directed.contains(&(b, a)), "edge {}-{} has no twin", a, b);
        }
        // every face is outward: all other points on its inner side
        for f in faces {
            for (k, p) in points.iter().enumerate() {
                if !f.contains(&k) {
                    assert!(volume(&points[f[0]], &points[f[1]], &points[f[2]], p) < 1e-12);
                }
            }
        }
    }

    #[test]
    fn hull_of_a_tetrahedron_and_of_a_sphere_of_points() {
        let tet = vec![V3::new(0.0, 0.0, 0.0), V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0)];
        check_closed_hull(&tet, &convex_hull(&tet).unwrap());
        for n in [12, 50, 200] {
            let pts = fibonacci_sphere(n);
            check_closed_hull(&pts, &convex_hull(&pts).unwrap());
        }
    }

    #[test]
    fn hull_leaves_out_interior_points_and_refuses_flat_input() {
        let mut pts = fibonacci_sphere(30);
        pts.push(V3::new(0.01, 0.02, -0.03));
        let faces = convex_hull(&pts).unwrap();
        assert!(faces.iter().all(|f| !f.contains(&30)));
        assert_eq!(faces.len(), 2 * 30 - 4);
        // flat, collinear, too few
        let flat: Vec<V3> = (0..10).map(|k| V3::new(k as f64, (k * k) as f64, 0.0)).collect();
        assert!(convex_hull(&flat).is_none());
        let line: Vec<V3> = (0..10).map(|k| V3::new(k as f64, 2.0 * k as f64, 0.5 * k as f64)).collect();
        assert!(convex_hull(&line).is_none());
        assert!(convex_hull(&flat[..3]).is_none());
        assert!(convex_hull(&[V3::zeros(); 5]).is_none());
    }

    #[test]
    fn joggle_is_fixed_and_bounded() {
        for k in [0usize, 1, 2, 1000, 123456] {
            let j = joggle(k);
            assert_eq!(j, joggle(k));
            assert!(j.iter().all(|v| (-1.0..1.0).contains(v)), "{:?}", j);
        }
        assert_ne!(joggle(0), joggle(1));
    }

    #[test]
    fn a_symmetric_grid_gets_a_full_triangulation() {
        // the corners of a cube plus the face centres pushed out to the sphere:
        // squares of four points in one plane everywhere
        let mut pts = Vec::new();
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    pts.push(V3::new(x, y, z).normalize() * 2.0 + V3::new(5.0, -3.0, 1.0));
                }
            }
        }
        for axis in 0..3 {
            for sign in [-1.0, 1.0] {
                let mut v = V3::zeros();
                v[axis] = sign * 2.0;
                pts.push(v + V3::new(5.0, -3.0, 1.0));
            }
        }
        let sticks = sphere_sticks(&pts, &V3::new(5.0, -3.0, 1.0), 10.0);
        // 14 points in convex position: 3 * 14 - 6 edges
        assert_eq!(sticks.len(), 36);
        // and the same sticks on every call
        assert_eq!(sticks, sphere_sticks(&pts, &V3::new(5.0, -3.0, 1.0), 10.0));
    }

    #[test]
    fn a_full_sphere_keeps_every_edge_and_an_opening_stays_open() {
        let centre = V3::new(1.0, 2.0, 3.0);
        let all: Vec<V3> = fibonacci_sphere(300).iter().map(|u| centre + 1.8 * u).collect();
        let full = sphere_sticks(&all, &centre, 3.0);
        assert_eq!(full.len(), 3 * 300 - 6);

        // remove a cap (the points buried in a neighbouring sphere)
        let open: Vec<V3> = all.iter().filter(|p| (*p - centre).z < 1.8 * 0.6).cloned().collect();
        let sticks = sphere_sticks(&open, &centre, 1.6);
        // the points are about 0.37 apart and the opening is 2.9 across: no stick spans it
        let longest = sticks.iter().map(|&(a, b)| (open[a] - open[b]).norm()).fold(0.0, f64::max);
        assert!(longest < 1.0, "longest stick {}", longest);
        // the mesh is still connected and every point has a stick
        let mut degree = vec![0; open.len()];
        for &(a, b) in &sticks {
            degree[a] += 1;
            degree[b] += 1;
        }
        assert!(degree.iter().all(|d| *d >= 2), "every point is joined to at least two neighbours");
        // without the cut-off the hull closes the opening with long edges
        let closed = sphere_sticks(&open, &centre, 100.0);
        assert!(closed.len() > sticks.len());
    }

    #[test]
    fn a_small_patch_has_no_edges_underneath() {
        // a cap of less than a hemisphere: the hull has faces below it, which are left out
        let centre = V3::zeros();
        let cap: Vec<V3> = fibonacci_sphere(400).into_iter().filter(|u| u.z > 0.8).collect();
        assert!(cap.len() > 20);
        let sticks = sphere_sticks(&cap, &centre, 100.0);
        let hull_edges = 3 * cap.len() - 6;
        assert!(sticks.len() < hull_edges, "{} sticks, {} hull edges", sticks.len(), hull_edges);
        // the patch is 1.2 across
        let longest = sticks.iter().map(|&(a, b)| (cap[a] - cap[b]).norm()).fold(0.0, f64::max);
        assert!(longest < 1.0, "longest stick {} would cross the patch", longest);
    }

    #[test]
    fn few_or_flat_points_fall_back_to_neighbours() {
        let centre = V3::zeros();
        assert!(sphere_sticks(&[], &centre, 1.6).is_empty());
        assert!(sphere_sticks(&[V3::x()], &centre, 1.6).is_empty());
        assert_eq!(sphere_sticks(&[V3::x(), V3::y()], &centre, 1.6), vec![(0, 1)]);
        // a ring of points on a small circle: all in one plane
        let ring: Vec<V3> = (0..12)
            .map(|k| {
                let t = k as f64 * std::f64::consts::TAU / 12.0;
                V3::new(0.6 * t.cos(), 0.6 * t.sin(), 0.8)
            })
            .collect();
        let sticks = sphere_sticks(&ring, &centre, 1.6);
        assert_eq!(sticks.len(), 12, "{:?}", sticks);
        // a point at the centre itself cannot be put on the sphere
        let with_centre = vec![V3::zeros(), V3::x(), V3::y(), V3::z(), -V3::x()];
        assert!(!sphere_sticks(&with_centre, &centre, 1.6).is_empty());
    }

    #[test]
    fn neighbour_sticks_join_a_grid_without_diagonals() {
        // 5 x 4 square grid, spacing 1: Gabriel graph = the grid lines
        let mut pts = Vec::new();
        for i in 0..5 {
            for j in 0..4 {
                pts.push(V3::new(i as f64, j as f64, 0.0));
            }
        }
        let sticks = neighbour_sticks(&pts, 1.6);
        assert_eq!(sticks.len(), 4 * 4 + 5 * 3);
        assert!(sticks.iter().all(|&(a, b)| ((pts[a] - pts[b]).norm() - 1.0).abs() < 1e-12));
        // two groups far apart are not joined
        let mut two = pts.clone();
        two.extend(pts.iter().map(|p| p + V3::new(0.0, 0.0, 10.0)));
        assert_eq!(neighbour_sticks(&two, 1.6).len(), 2 * sticks.len());
        assert!(neighbour_sticks(&pts[..1], 1.6).is_empty());
    }

    #[test]
    fn neighbour_sticks_on_a_sphere_resemble_the_hull_mesh() {
        let pts: Vec<V3> = fibonacci_sphere(300).iter().map(|u| 2.0 * u).collect();
        let hull = sphere_sticks(&pts, &V3::zeros(), 100.0);
        let near = neighbour_sticks(&pts, 1.6);
        // the Gabriel graph is part of the Delaunay triangulation
        assert!(near.iter().all(|s| hull.contains(s)));
        assert!(near.len() * 10 > hull.len() * 6, "{} of {}", near.len(), hull.len());
    }

    #[test]
    fn sphere_fit_recovers_centre_and_radius() {
        let centre = V3::new(-3.2, 0.7, 11.0);
        // a patch only (less than a hemisphere), as for a mostly buried sphere
        let pts: Vec<V3> = fibonacci_sphere(500).into_iter().filter(|u| u.x > 0.3).map(|u| centre + 2.05 * u).collect();
        let (c, r) = fit_sphere(&pts).unwrap();
        assert!((c - centre).norm() < 1e-9, "{:?}", c);
        assert!((r - 2.05).abs() < 1e-9);
        assert!(fit_sphere(&pts[..3]).is_none());
        let flat: Vec<V3> = (0..10).map(|k| V3::new(k as f64, (k * k) as f64, 0.0)).collect();
        assert!(fit_sphere(&flat).is_none());
        assert!(fit_sphere(&[V3::x(); 6]).is_none());
    }
}

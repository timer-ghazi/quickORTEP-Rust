use super::color::Color;
use super::zobjects::ZObject;

/// One segment of a bond, as `segment_bond` draws it: the part of the bond
/// from `t0` to `t1` (fractions of p1 -> p2, with the overlap at inner
/// joints), at depth `z`, `thickness` pixels wide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentSpan {
    pub t0: f64,
    pub t1: f64,
    pub z: f64,
    pub thickness: f64,
}

impl SegmentSpan {
    /// The drawn segment for the part of this span from `t0` to `t1`
    /// (fractions of p1 -> p2): any part has the span's depth and width.
    pub fn part(&self, p1: [f64; 3], p2: [f64; 3], t0: f64, t1: f64, color: Color, bond_id: (usize, usize)) -> ZObject {
        let dx = p2[0] - p1[0];
        let dy = p2[1] - p1[1];
        ZObject::Segment {
            x1: p1[0] + t0 * dx, y1: p1[1] + t0 * dy,
            x2: p1[0] + t1 * dx, y2: p1[1] + t1 * dy,
            z: self.z,
            thickness: self.thickness,
            color,
            bond_id,
            dimmed: false,
        }
    }
}

/// Generate bond segments for z-ordered rendering.
///
/// `p1`, `p2`: screen-space [x, y] + world-space z.
/// `clip_start`, `clip_end`: parametric clip fractions computed in 3D world space.
/// `z_taper_scale`: `abs(dz) / dist_3d` — scales taper amount by how much the bond
///   goes into the screen (0 = parallel to screen, 1 = perpendicular).
#[allow(clippy::too_many_arguments)]
pub fn segment_bond(
    p1: [f64; 3],
    p2: [f64; 3],
    clip_start: f64,
    clip_end: f64,
    base_thickness: f64,
    segment_length: f64,
    min_taper: f64,
    taper_range: f64,
    z_taper_scale: f64,
    color: Color,
    bond_id: (usize, usize),
    dashed: bool,
) -> Vec<ZObject> {
    segment_spans(p1, p2, clip_start, clip_end, base_thickness, segment_length, min_taper, taper_range, z_taper_scale, dashed)
        .iter()
        .map(|s| s.part(p1, p2, s.t0, s.t1, color, bond_id))
        .collect()
}

/// The segments `segment_bond` draws, before they become `ZObject`s (same
/// arguments, without colour and bond).
#[allow(clippy::too_many_arguments)]
pub fn segment_spans(
    p1: [f64; 3],
    p2: [f64; 3],
    clip_start: f64,
    clip_end: f64,
    base_thickness: f64,
    segment_length: f64,
    min_taper: f64,
    taper_range: f64,
    z_taper_scale: f64,
    dashed: bool,
) -> Vec<SegmentSpan> {
    let dx = p2[0] - p1[0];
    let dy = p2[1] - p1[1];
    let dz = p2[2] - p1[2];
    let total_len = (dx * dx + dy * dy).sqrt();

    if total_len < 1.0 {
        return Vec::new();
    }

    if clip_start >= clip_end {
        return Vec::new();
    }

    let visible_len = (clip_end - clip_start) * total_len;
    let num_segments = (visible_len / segment_length).ceil() as usize;
    if num_segments == 0 {
        return Vec::new();
    }

    let step = (clip_end - clip_start) / num_segments as f64;

    // Taper: scale by how perpendicular the bond is to the screen
    let applied_taper_range = taper_range * z_taper_scale;
    // Determine which end is closer to viewer (higher z = closer)
    let front_at_p1 = p1[2] > p2[2];

    let mut spans = Vec::with_capacity(num_segments);

    for i in 0..num_segments {
        if dashed && i % 2 == 1 {
            continue;
        }

        let t0 = clip_start + i as f64 * step;
        let t1 = clip_start + (i + 1) as f64 * step;

        // Extend each segment slightly past its endpoint to eliminate
        // gaps at joints caused by thickness changes from tapering.
        let overlap = step * 0.05;
        let t0_draw = if i > 0 { t0 - overlap } else { t0 };
        let t1_draw = if i < num_segments - 1 { t1 + overlap } else { t1 };

        let z0 = p1[2] + t0 * dz;
        let z1 = p1[2] + t1 * dz;

        let z_mid = (z0 + z1) / 2.0;

        let t_mid = (t0 + t1) / 2.0;
        let thickness = if applied_taper_range > 0.001 {
            // segment_pos: 0 at p1, 1 at p2
            let taper = if front_at_p1 {
                // p1 is closer: thick at p1 (t_mid~0), thin at p2 (t_mid~1)
                1.0 - applied_taper_range * t_mid
            } else {
                // p2 is closer: thick at p2 (t_mid~1), thin at p1 (t_mid~0)
                1.0 - applied_taper_range * (1.0 - t_mid)
            };
            base_thickness * taper.max(min_taper)
        } else {
            base_thickness
        };

        spans.push(SegmentSpan { t0: t0_draw, t1: t1_draw, z: z_mid, thickness: thickness.max(1.0) });
    }

    spans
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_bond_basic() {
        // clip_start=0.1, clip_end=0.9, z_taper_scale=0.0 (flat bond)
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            0.1, 0.9, 3.0, 20.0, 0.5, 0.5, 0.0,
            Color::WHITE, (0, 1), false,
        );
        assert_eq!(segments.len(), 4);
        for seg in &segments {
            if let ZObject::Segment { x1, x2, .. } = seg {
                assert!(*x1 >= 100.0);
                assert!(*x2 <= 200.0);
            }
        }
    }

    #[test]
    fn test_segment_bond_dashed() {
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            0.1, 0.9, 3.0, 20.0, 0.5, 0.5, 0.0,
            Color::WHITE, (0, 1), true,
        );
        assert_eq!(segments.len(), 2);
    }

    #[test]
    fn test_segment_bond_z_values() {
        let segments = segment_bond(
            [100.0, 100.0, -5.0], [200.0, 100.0, 5.0],
            0.1, 0.9, 3.0, 20.0, 0.5, 0.5, 1.0,
            Color::WHITE, (0, 1), false,
        );
        for seg in &segments {
            let z = seg.z();
            assert!(z >= -5.0 && z <= 5.0);
        }
    }

    #[test]
    fn test_segment_bond_hidden() {
        // clip_start >= clip_end means fully hidden
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [110.0, 100.0, 0.0],
            0.6, 0.4, 3.0, 20.0, 0.5, 0.5, 0.0,
            Color::WHITE, (0, 1), false,
        );
        assert!(segments.is_empty());
    }

    #[test]
    fn test_segment_bond_color() {
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            0.05, 0.95, 3.0, 30.0, 0.5, 0.5, 0.0,
            Color::RED, (0, 1), false,
        );
        for seg in &segments {
            if let ZObject::Segment { color, .. } = seg {
                assert_eq!(*color, Color::RED);
            }
        }
    }

    #[test]
    fn test_taper_with_z_depth() {
        // Bond going into the screen: p1 close (z=5), p2 far (z=-5)
        let segments = segment_bond(
            [100.0, 100.0, 5.0], [200.0, 100.0, -5.0],
            0.1, 0.9, 10.0, 20.0, 0.5, 0.5, 1.0,
            Color::WHITE, (0, 1), false,
        );
        assert!(!segments.is_empty());
        // First segment (near p1, close to viewer) should be thicker
        // Last segment (near p2, far from viewer) should be thinner
        let first = &segments[0];
        let last = &segments[segments.len() - 1];
        if let (ZObject::Segment { thickness: t1, .. }, ZObject::Segment { thickness: t2, .. }) = (first, last) {
            assert!(*t1 > *t2, "front segments should be thicker than back segments");
        }
    }

    #[test]
    fn test_no_taper_when_flat() {
        // Bond parallel to screen (z_taper_scale = 0)
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            0.1, 0.9, 10.0, 20.0, 0.5, 0.5, 0.0,
            Color::WHITE, (0, 1), false,
        );
        // All segments should have the same thickness (no taper)
        let thicknesses: Vec<f64> = segments.iter().filter_map(|s| {
            if let ZObject::Segment { thickness, .. } = s { Some(*thickness) } else { None }
        }).collect();
        let first = thicknesses[0];
        for t in &thicknesses {
            assert!((*t - first).abs() < 0.01, "flat bonds should have uniform thickness");
        }
    }
}

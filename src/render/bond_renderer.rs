use super::color::Color;
use super::zobjects::ZObject;

#[allow(clippy::too_many_arguments)]
pub fn segment_bond(
    p1: [f64; 3],
    p2: [f64; 3],
    r1: f64,
    r2: f64,
    base_thickness: f64,
    segment_length: f64,
    min_taper: f64,
    taper_range: f64,
    color: Color,
    bond_id: (usize, usize),
    dashed: bool,
) -> Vec<ZObject> {
    let dx = p2[0] - p1[0];
    let dy = p2[1] - p1[1];
    let dz = p2[2] - p1[2];
    let total_len = (dx * dx + dy * dy).sqrt();

    if total_len < 1.0 {
        return Vec::new();
    }

    let start_t = r1 / total_len;
    let end_t = 1.0 - r2 / total_len;

    if start_t >= end_t {
        return Vec::new();
    }

    let visible_len = (end_t - start_t) * total_len;
    let num_segments = (visible_len / segment_length).ceil() as usize;
    if num_segments == 0 {
        return Vec::new();
    }

    let step = (end_t - start_t) / num_segments as f64;
    let z_range = dz.abs();

    let mut segments = Vec::with_capacity(num_segments);

    for i in 0..num_segments {
        if dashed && i % 2 == 1 {
            continue;
        }

        let t0 = start_t + i as f64 * step;
        let t1 = start_t + (i + 1) as f64 * step;

        let x0 = p1[0] + t0 * dx;
        let y0 = p1[1] + t0 * dy;
        let z0 = p1[2] + t0 * dz;

        let x1 = p1[0] + t1 * dx;
        let y1 = p1[1] + t1 * dy;
        let z1 = p1[2] + t1 * dz;

        let z_mid = (z0 + z1) / 2.0;

        let thickness = if z_range > 0.01 {
            let t_mid = (t0 + t1) / 2.0;
            let taper = min_taper + taper_range * t_mid;
            base_thickness * taper.clamp(min_taper, min_taper + taper_range)
        } else {
            base_thickness
        };

        segments.push(ZObject::Segment {
            x1: x0, y1: y0, x2: x1, y2: y1,
            z: z_mid,
            thickness: thickness.max(1.0),
            color,
            bond_id,
        });
    }

    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_bond_basic() {
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            10.0, 10.0, 3.0, 20.0, 0.5, 0.5,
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
            10.0, 10.0, 3.0, 20.0, 0.5, 0.5,
            Color::WHITE, (0, 1), true,
        );
        assert_eq!(segments.len(), 2);
    }

    #[test]
    fn test_segment_bond_z_values() {
        let segments = segment_bond(
            [100.0, 100.0, -5.0], [200.0, 100.0, 5.0],
            10.0, 10.0, 3.0, 20.0, 0.5, 0.5,
            Color::WHITE, (0, 1), false,
        );
        for seg in &segments {
            let z = seg.z();
            assert!(z >= -5.0 && z <= 5.0);
        }
    }

    #[test]
    fn test_segment_bond_hidden() {
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [110.0, 100.0, 0.0],
            20.0, 20.0, 3.0, 20.0, 0.5, 0.5,
            Color::WHITE, (0, 1), false,
        );
        assert!(segments.is_empty());
    }

    #[test]
    fn test_segment_bond_color() {
        let segments = segment_bond(
            [100.0, 100.0, 0.0], [200.0, 100.0, 0.0],
            5.0, 5.0, 3.0, 30.0, 0.5, 0.5,
            Color::RED, (0, 1), false,
        );
        for seg in &segments {
            if let ZObject::Segment { color, .. } = seg {
                assert_eq!(*color, Color::RED);
            }
        }
    }
}

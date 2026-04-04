use nalgebra::{Matrix3, Vector3};

/// Current view parameters.
#[derive(Debug, Clone)]
pub struct ViewState {
    pub rx: f64,
    pub ry: f64,
    pub rz: f64,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl ViewState {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            rx: 0.0, ry: 0.0, rz: 0.0,
            scale: 100.0,
            offset_x: width as f64 / 2.0,
            offset_y: height as f64 / 2.0,
        }
    }

    pub fn rotate(&mut self, drx: f64, dry: f64, drz: f64) {
        self.rx += drx;
        self.ry += dry;
        self.rz += drz;
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.offset_x += dx;
        self.offset_y += dy;
    }

    pub fn zoom(&mut self, factor: f64) {
        self.scale *= factor;
    }

    pub fn reset(&mut self, width: u32, height: u32) {
        self.rx = 0.0;
        self.ry = 0.0;
        self.rz = 0.0;
        self.scale = 100.0;
        self.offset_x = width as f64 / 2.0;
        self.offset_y = height as f64 / 2.0;
    }

    /// Build the 3x3 rotation matrix: R = Rz * Ry * Rx
    pub fn rotation_matrix(&self) -> Matrix3<f64> {
        let (sx, cx) = self.rx.to_radians().sin_cos();
        let (sy, cy) = self.ry.to_radians().sin_cos();
        let (sz, cz) = self.rz.to_radians().sin_cos();

        let rx = Matrix3::new(
            1.0, 0.0, 0.0,
            0.0, cx, -sx,
            0.0, sx, cx,
        );
        let ry = Matrix3::new(
            cy, 0.0, sy,
            0.0, 1.0, 0.0,
            -sy, 0.0, cy,
        );
        let rz = Matrix3::new(
            cz, -sz, 0.0,
            sz, cz, 0.0,
            0.0, 0.0, 1.0,
        );

        rz * ry * rx
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectedPoint {
    pub screen_x: f64,
    pub screen_y: f64,
    pub z: f64,
}

pub fn project_point(x: f64, y: f64, z: f64, view: &ViewState) -> ProjectedPoint {
    let rot = view.rotation_matrix();
    let p = rot * Vector3::new(x, y, z);
    ProjectedPoint {
        screen_x: p.x * view.scale + view.offset_x,
        screen_y: p.y * view.scale + view.offset_y,
        z: p.z,
    }
}

pub fn project_points(coords: &[(f64, f64, f64)], view: &ViewState) -> Vec<ProjectedPoint> {
    let rot = view.rotation_matrix();
    coords.iter().map(|&(x, y, z)| {
        let p = rot * Vector3::new(x, y, z);
        ProjectedPoint {
            screen_x: p.x * view.scale + view.offset_x,
            screen_y: p.y * view.scale + view.offset_y,
            z: p.z,
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewstate_default() {
        let v = ViewState::new(700, 700);
        assert_eq!(v.scale, 100.0);
        assert_eq!(v.offset_x, 350.0);
        assert_eq!(v.offset_y, 350.0);
        assert_eq!(v.rx, 0.0);
    }

    #[test]
    fn test_rotate() {
        let mut v = ViewState::new(700, 700);
        v.rotate(10.0, 20.0, 30.0);
        assert_eq!(v.rx, 10.0);
        assert_eq!(v.ry, 20.0);
        assert_eq!(v.rz, 30.0);
    }

    #[test]
    fn test_pan() {
        let mut v = ViewState::new(700, 700);
        v.pan(10.0, -5.0);
        assert_eq!(v.offset_x, 360.0);
        assert_eq!(v.offset_y, 345.0);
    }

    #[test]
    fn test_zoom() {
        let mut v = ViewState::new(700, 700);
        v.zoom(2.0);
        assert_eq!(v.scale, 200.0);
    }

    #[test]
    fn test_reset() {
        let mut v = ViewState::new(700, 700);
        v.rotate(45.0, 90.0, 0.0);
        v.zoom(3.0);
        v.pan(100.0, 200.0);
        v.reset(700, 700);
        assert_eq!(v.rx, 0.0);
        assert_eq!(v.scale, 100.0);
        assert_eq!(v.offset_x, 350.0);
    }

    #[test]
    fn test_identity_rotation() {
        let v = ViewState::new(700, 700);
        let rot = v.rotation_matrix();
        assert!((rot[(0, 0)] - 1.0).abs() < 1e-10);
        assert!((rot[(1, 1)] - 1.0).abs() < 1e-10);
        assert!((rot[(2, 2)] - 1.0).abs() < 1e-10);
        assert!(rot[(0, 1)].abs() < 1e-10);
    }

    #[test]
    fn test_project_origin_no_rotation() {
        let v = ViewState::new(700, 700);
        let p = project_point(0.0, 0.0, 0.0, &v);
        assert!((p.screen_x - 350.0).abs() < 1e-6);
        assert!((p.screen_y - 350.0).abs() < 1e-6);
        assert!(p.z.abs() < 1e-6);
    }

    #[test]
    fn test_project_unit_x() {
        let v = ViewState::new(700, 700);
        let p = project_point(1.0, 0.0, 0.0, &v);
        assert!((p.screen_x - 450.0).abs() < 1e-6);
        assert!((p.screen_y - 350.0).abs() < 1e-6);
    }

    #[test]
    fn test_project_with_zoom() {
        let mut v = ViewState::new(700, 700);
        v.scale = 200.0;
        let p = project_point(1.0, 0.0, 0.0, &v);
        assert!((p.screen_x - 550.0).abs() < 1e-6);
    }

    #[test]
    fn test_project_preserves_z() {
        let v = ViewState::new(700, 700);
        let p = project_point(0.0, 0.0, 5.0, &v);
        assert!((p.z - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_project_90_degree_rotation_y() {
        let mut v = ViewState::new(700, 700);
        v.ry = 90.0;
        let p = project_point(1.0, 0.0, 0.0, &v);
        assert!((p.screen_x - 350.0).abs() < 1e-6);
        assert!((p.z - (-1.0)).abs() < 1e-6);
    }

    #[test]
    fn test_project_points_batch() {
        let v = ViewState::new(700, 700);
        let coords = vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)];
        let projected = project_points(&coords, &v);
        assert_eq!(projected.len(), 3);
        assert!((projected[0].screen_x - 350.0).abs() < 1e-6);
        assert!((projected[1].screen_x - 450.0).abs() < 1e-6);
        assert!((projected[2].screen_y - 450.0).abs() < 1e-6);
    }
}

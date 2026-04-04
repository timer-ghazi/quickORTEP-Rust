use super::color::Color;

#[derive(Debug, Clone)]
pub struct RenderConfig {
    pub atom_scale: f64,
    pub atom_border_thickness: f64,
    pub atom_min_radius_px: f64,
    pub meridian_flatten: f64,
    pub covalent_thickness: f64,
    pub segment_length: f64,
    pub nci_thickness_ratio: f64,
    pub ts_thickness: f64,
    pub distance_thickness: f64,
    pub min_taper: f64,
    pub taper_range: f64,
    pub background: Color,
    pub border_color: Color,
    pub covalent_bond_color: Color,
    pub nci_bond_color: Color,
    pub ts_bond_color: Color,
    pub distance_bond_color: Color,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            atom_scale: 0.4,
            atom_border_thickness: 0.02,
            atom_min_radius_px: 2.0,
            meridian_flatten: 0.4,
            covalent_thickness: 0.18,
            segment_length: 0.22,
            nci_thickness_ratio: 0.4,
            ts_thickness: 0.12,
            distance_thickness: 0.05,
            min_taper: 0.5,
            taper_range: 0.5,
            background: Color::new(10, 15, 30),
            border_color: Color::new(0, 200, 200),
            covalent_bond_color: Color::new(0, 200, 200),
            nci_bond_color: Color::new(100, 100, 150),
            ts_bond_color: Color::new(200, 200, 0),
            distance_bond_color: Color::new(100, 100, 100),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let c = RenderConfig::default();
        assert_eq!(c.atom_scale, 0.4);
        assert_eq!(c.covalent_thickness, 0.18);
        assert_eq!(c.background, Color::new(10, 15, 30));
    }
}

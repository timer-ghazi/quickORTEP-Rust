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
    pub hud_color: Color,
    pub selection_color: Color,
    pub graph_axis_color: Color,
    pub graph_data_color: Color,
    pub graph_indicator_color: Color,
}

impl RenderConfig {
    pub fn scifi() -> Self {
        Self {
            atom_scale: 0.4, atom_border_thickness: 0.02, atom_min_radius_px: 2.0,
            meridian_flatten: 0.4, covalent_thickness: 0.18, segment_length: 0.22,
            nci_thickness_ratio: 0.4, ts_thickness: 0.12, distance_thickness: 0.05,
            min_taper: 0.5, taper_range: 0.5,
            background: Color::new(10, 15, 30),
            border_color: Color::new(0, 200, 200),
            covalent_bond_color: Color::new(0, 200, 200),
            nci_bond_color: Color::new(100, 100, 150),
            ts_bond_color: Color::new(200, 200, 0),
            distance_bond_color: Color::new(100, 100, 100),
            hud_color: Color::new(0, 200, 200),
            selection_color: Color::new(255, 200, 0),
            graph_axis_color: Color::new(0, 200, 200),
            graph_data_color: Color::new(0, 255, 100),
            graph_indicator_color: Color::new(255, 200, 0),
        }
    }

    pub fn light() -> Self {
        Self {
            background: Color::WHITE, border_color: Color::BLACK,
            covalent_bond_color: Color::new(60, 60, 60),
            nci_bond_color: Color::new(150, 150, 200),
            ts_bond_color: Color::new(180, 120, 0),
            distance_bond_color: Color::new(150, 150, 150),
            hud_color: Color::new(40, 40, 40),
            selection_color: Color::new(255, 100, 0),
            graph_axis_color: Color::new(40, 40, 40),
            graph_data_color: Color::new(0, 100, 200),
            graph_indicator_color: Color::new(255, 0, 0),
            ..Self::scifi()
        }
    }

    pub fn dark() -> Self {
        Self {
            background: Color::BLACK,
            border_color: Color::new(180, 180, 180),
            covalent_bond_color: Color::new(180, 180, 180),
            nci_bond_color: Color::new(100, 100, 150),
            ts_bond_color: Color::new(200, 200, 0),
            distance_bond_color: Color::new(100, 100, 100),
            hud_color: Color::new(180, 180, 180),
            selection_color: Color::new(255, 200, 0),
            graph_axis_color: Color::new(150, 150, 150),
            graph_data_color: Color::new(100, 255, 100),
            graph_indicator_color: Color::new(255, 200, 0),
            ..Self::scifi()
        }
    }

    pub fn print() -> Self {
        Self {
            background: Color::WHITE, border_color: Color::BLACK,
            covalent_bond_color: Color::BLACK,
            nci_bond_color: Color::new(100, 100, 100),
            ts_bond_color: Color::new(150, 100, 0),
            distance_bond_color: Color::new(180, 180, 180),
            hud_color: Color::BLACK,
            selection_color: Color::new(255, 0, 0),
            graph_axis_color: Color::BLACK,
            graph_data_color: Color::BLACK,
            graph_indicator_color: Color::RED,
            ..Self::scifi()
        }
    }

    pub fn cycle_theme(&mut self) {
        let next = if self.background == Color::new(10, 15, 30) {
            Self::light()
        } else if self.background == Color::WHITE && self.covalent_bond_color == Color::new(60, 60, 60) {
            Self::dark()
        } else if self.background == Color::BLACK {
            Self::print()
        } else {
            Self::scifi()
        };
        self.background = next.background;
        self.border_color = next.border_color;
        self.covalent_bond_color = next.covalent_bond_color;
        self.nci_bond_color = next.nci_bond_color;
        self.ts_bond_color = next.ts_bond_color;
        self.distance_bond_color = next.distance_bond_color;
        self.hud_color = next.hud_color;
        self.selection_color = next.selection_color;
        self.graph_axis_color = next.graph_axis_color;
        self.graph_data_color = next.graph_data_color;
        self.graph_indicator_color = next.graph_indicator_color;
    }
}

impl Default for RenderConfig {
    fn default() -> Self { Self::scifi() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_is_scifi() {
        let c = RenderConfig::default();
        assert_eq!(c.background, Color::new(10, 15, 30));
        assert_eq!(c.atom_scale, 0.4);
    }

    #[test]
    fn test_light_theme() {
        let c = RenderConfig::light();
        assert_eq!(c.background, Color::WHITE);
        assert_eq!(c.atom_scale, 0.4);
    }

    #[test]
    fn test_dark_theme() {
        let c = RenderConfig::dark();
        assert_eq!(c.background, Color::BLACK);
    }

    #[test]
    fn test_print_theme() {
        let c = RenderConfig::print();
        assert_eq!(c.background, Color::WHITE);
        assert_eq!(c.border_color, Color::BLACK);
    }

    #[test]
    fn test_cycle_themes() {
        let mut c = RenderConfig::default();
        assert_eq!(c.background, Color::new(10, 15, 30));
        c.cycle_theme();
        assert_eq!(c.background, Color::WHITE); // light
        c.cycle_theme();
        assert_eq!(c.background, Color::BLACK); // dark
        c.cycle_theme(); // print
        c.cycle_theme(); // back to scifi
        assert_eq!(c.background, Color::new(10, 15, 30));
    }
}

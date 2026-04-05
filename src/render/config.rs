use super::color::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeName {
    SciFi,
    Light,
    Dark,
    Matrix,
    Print,
}

#[derive(Debug, Clone)]
pub struct RenderConfig {
    pub theme_name: ThemeName,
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
    pub message_color: Color,
    pub selection_color: Color,
    pub graph_axis_color: Color,
    pub graph_data_color: Color,
    pub graph_indicator_color: Color,
    pub grid_major_color: Color,
    pub grid_minor_color: Color,
}

impl RenderConfig {
    pub fn scifi() -> Self {
        Self {
            theme_name: ThemeName::SciFi,
            atom_scale: 0.4, atom_border_thickness: 0.02, atom_min_radius_px: 2.0,
            meridian_flatten: 0.4, covalent_thickness: 0.18, segment_length: 0.22,
            nci_thickness_ratio: 0.4, ts_thickness: 0.12, distance_thickness: 0.05,
            min_taper: 0.5, taper_range: 0.5,
            // From original config.py SCIFI_THEME
            background: Color::new(8, 12, 20),
            border_color: Color::new(0, 221, 170),
            covalent_bond_color: Color::new(54, 177, 163),
            nci_bond_color: Color::new(0, 179, 136),
            ts_bond_color: Color::new(68, 221, 170),
            distance_bond_color: Color::new(100, 255, 200),
            hud_color: Color::new(0, 255, 170),
            message_color: Color::new(68, 221, 204),
            selection_color: Color::new(51, 153, 255),
            graph_axis_color: Color::new(0, 179, 136),
            graph_data_color: Color::new(0, 255, 170),
            graph_indicator_color: Color::new(119, 255, 221),
            grid_major_color: Color::new(6, 24, 31),
            grid_minor_color: Color::new(5, 16, 21),
        }
    }

    pub fn light() -> Self {
        Self {
            theme_name: ThemeName::Light,
            background: Color::WHITE, border_color: Color::BLACK,
            covalent_bond_color: Color::BLACK,
            nci_bond_color: Color::new(128, 128, 128),
            ts_bond_color: Color::new(128, 128, 148),
            distance_bond_color: Color::new(128, 128, 128),
            hud_color: Color::BLACK,
            message_color: Color::BLACK,
            selection_color: Color::new(255, 0, 0),
            graph_axis_color: Color::BLACK,
            graph_data_color: Color::new(255, 0, 0),
            graph_indicator_color: Color::new(0, 0, 255),
            grid_major_color: Color::new(200, 200, 200),
            grid_minor_color: Color::new(220, 220, 220),
            ..Self::scifi()
        }
    }

    pub fn dark() -> Self {
        Self {
            theme_name: ThemeName::Dark,
            background: Color::BLACK,
            border_color: Color::new(220, 220, 220),
            covalent_bond_color: Color::new(220, 220, 220),
            nci_bond_color: Color::new(180, 180, 180),
            ts_bond_color: Color::new(170, 170, 200),
            distance_bond_color: Color::new(180, 180, 180),
            hud_color: Color::new(220, 220, 220),
            message_color: Color::new(220, 220, 220),
            selection_color: Color::new(255, 80, 80),
            graph_axis_color: Color::new(180, 180, 180),
            graph_data_color: Color::new(255, 100, 100),
            graph_indicator_color: Color::new(100, 100, 255),
            grid_major_color: Color::new(10, 61, 77),
            grid_minor_color: Color::new(15, 71, 87),
            ..Self::scifi()
        }
    }

    pub fn matrix() -> Self {
        Self {
            theme_name: ThemeName::Matrix,
            background: Color::BLACK,
            border_color: Color::new(0, 200, 0),
            covalent_bond_color: Color::new(0, 200, 0),
            nci_bond_color: Color::new(0, 150, 0),
            ts_bond_color: Color::new(20, 200, 100),
            distance_bond_color: Color::new(100, 255, 100),
            hud_color: Color::new(0, 255, 0),
            message_color: Color::new(0, 255, 0),
            selection_color: Color::new(0, 255, 160),
            graph_axis_color: Color::new(0, 200, 0),
            graph_data_color: Color::new(0, 255, 120),
            graph_indicator_color: Color::new(180, 255, 180),
            grid_major_color: Color::new(0, 30, 0),
            grid_minor_color: Color::new(0, 20, 0),
            ..Self::scifi()
        }
    }

    pub fn print() -> Self {
        Self {
            theme_name: ThemeName::Print,
            background: Color::WHITE, border_color: Color::BLACK,
            covalent_bond_color: Color::BLACK,
            nci_bond_color: Color::new(100, 100, 100),
            ts_bond_color: Color::new(80, 80, 120),
            distance_bond_color: Color::new(100, 100, 100),
            hud_color: Color::BLACK,
            message_color: Color::BLACK,
            selection_color: Color::new(200, 0, 0),
            graph_axis_color: Color::BLACK,
            graph_data_color: Color::new(200, 0, 0),
            graph_indicator_color: Color::new(0, 0, 200),
            grid_major_color: Color::new(220, 220, 220),
            grid_minor_color: Color::new(235, 235, 235),
            ..Self::scifi()
        }
    }

    /// Cycle: SciFi → Light → Dark → Matrix → Print → SciFi
    pub fn cycle_theme(&mut self) {
        let next = match self.theme_name {
            ThemeName::SciFi => Self::light(),
            ThemeName::Light => Self::dark(),
            ThemeName::Dark => Self::matrix(),
            ThemeName::Matrix => Self::print(),
            ThemeName::Print => Self::scifi(),
        };
        self.theme_name = next.theme_name;
        self.background = next.background;
        self.border_color = next.border_color;
        self.covalent_bond_color = next.covalent_bond_color;
        self.nci_bond_color = next.nci_bond_color;
        self.ts_bond_color = next.ts_bond_color;
        self.distance_bond_color = next.distance_bond_color;
        self.hud_color = next.hud_color;
        self.message_color = next.message_color;
        self.selection_color = next.selection_color;
        self.graph_axis_color = next.graph_axis_color;
        self.graph_data_color = next.graph_data_color;
        self.graph_indicator_color = next.graph_indicator_color;
        self.grid_major_color = next.grid_major_color;
        self.grid_minor_color = next.grid_minor_color;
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
        assert_eq!(c.background, Color::new(8, 12, 20));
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
        assert_eq!(c.background, Color::new(8, 12, 20)); // scifi
        c.cycle_theme();
        assert_eq!(c.background, Color::WHITE); // light
        c.cycle_theme();
        assert_eq!(c.background, Color::BLACK); // dark
        c.cycle_theme();
        assert_eq!(c.background, Color::BLACK); // matrix (also black, different hud)
        assert_eq!(c.hud_color, Color::new(0, 255, 0)); // matrix green
        c.cycle_theme();
        assert_eq!(c.background, Color::WHITE); // print
        c.cycle_theme();
        assert_eq!(c.background, Color::new(8, 12, 20)); // back to scifi
    }
}

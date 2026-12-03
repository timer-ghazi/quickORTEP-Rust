use super::color::Color;
use super::surface::SurfaceStyle;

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
    // Theme identity
    pub theme_name: ThemeName,

    // Atom rendering
    pub atom_scale: f64,
    pub atom_border_thickness: f64,
    pub atom_min_radius_px: f64,
    pub meridian_flatten: f64,
    /// Thickness of the meridian arcs in Angstrom (0.03 in the Python original:
    /// heavier than the 0.02 outline).
    pub meridian_thickness: f64,

    // Bond rendering
    pub covalent_thickness: f64,
    pub segment_length: f64,
    pub nci_segment_length: f64,
    pub nci_thickness_ratio: f64,
    pub ts_thickness: f64,
    pub distance_thickness: f64,
    pub min_taper: f64,
    pub taper_range: f64,

    // Theme colors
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

    // Window
    pub window_width: u32,
    pub window_height: u32,

    // Interaction
    pub rotation_increment_deg: f64,
    pub pan_increment: f64,
    pub key_zoom_factor: f64,
    pub mouse_zoom_factor: f64,
    pub mouse_rotation_sensitivity: f64,

    // HUD
    pub hud_font_size: f64,
    pub hud_line_spacing: f64,
    pub hud_x: f64,
    pub hud_y_offset: f64,

    // Messages
    pub messages_font_size: f64,
    pub messages_max: usize,
    pub messages_line_spacing: f64,
    pub messages_y_offset: f64,

    // Graph — thumbnail (minimal) dimensions
    pub graph_thumb_width: f64,
    pub graph_thumb_height: f64,
    pub graph_thumb_margin: f64,
    // Graph — full dimensions
    pub graph_full_width: f64,
    pub graph_full_height: f64,

    // Grid
    pub grid_major_spacing: f64,
    pub grid_minor_divisions: u32,
    pub grid_major_thickness: f64,
    pub grid_minor_thickness: f64,

    // Axes
    pub axes_length: f64,
    pub axes_x_color: Color,
    pub axes_y_color: Color,
    pub axes_z_color: Color,
    pub axes_thickness_multiplier: f64,

    // Fog
    pub fog_density: f64,
    pub fog_adjustment_step: f64,

    // Dimming
    /// How far a dimmed atom (with its half of each bond, its arrow and its
    /// label) is blended towards the background: 0 = not at all, 1 = all the
    /// way. See `render::dim`.
    pub dim_strength: f64,

    // Shadow
    pub shadow_offset_x: f64,
    pub shadow_offset_y: f64,
    pub shadow_radius_factor: f64,
    pub shadow_darkness: u8,

    // Highlight
    pub highlight_size_ratio: f64,
    pub highlight_offset_ratio: f64,
    pub highlight_brightness_factor: f64,

    // Vectors
    pub vector_thickness: f64,
    pub vector_arrowhead_length: f64,
    pub vector_arrowhead_width_ratio: f64,

    // Labels
    pub label_font_size: f64,
    pub label_padding: f64,
    pub label_bg_color: Color,
    pub label_offset_x: f64,
    pub label_offset_y: f64,

    // Animation
    pub animation_tick_rate: u32,
    pub animation_default_speed: f64,
    pub animation_mode_amplitude: f64,

    // Surface point clouds (headless `--surface`); the colours follow the theme
    pub surface: SurfaceStyle,
}

/// Label box on white-background themes (their label text is black).
const LIGHT_LABEL_BG: Color = Color::new(240, 240, 240);

impl RenderConfig {
    pub fn scifi() -> Self {
        Self {
            theme_name: ThemeName::SciFi,
            atom_scale: 0.4, atom_border_thickness: 0.02, atom_min_radius_px: 2.0,
            meridian_flatten: 0.4, meridian_thickness: 0.03,
            covalent_thickness: 0.18, segment_length: 0.22,
            nci_segment_length: 0.20,
            nci_thickness_ratio: 0.4, ts_thickness: 0.12, distance_thickness: 0.05,
            min_taper: 0.5, taper_range: 0.5,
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
            window_width: 700, window_height: 700,
            rotation_increment_deg: 5.0, pan_increment: 10.0,
            key_zoom_factor: 1.05, mouse_zoom_factor: 1.1,
            mouse_rotation_sensitivity: 0.5,
            hud_font_size: 14.0, hud_line_spacing: 15.0,
            hud_x: 10.0, hud_y_offset: 75.0,
            messages_font_size: 12.0, messages_max: 3,
            messages_line_spacing: 15.0, messages_y_offset: 15.0,
            graph_thumb_width: 150.0, graph_thumb_height: 80.0, graph_thumb_margin: 20.0,
            graph_full_width: 500.0, graph_full_height: 300.0,
            grid_major_spacing: 1.0, grid_minor_divisions: 2,
            grid_major_thickness: 2.0, grid_minor_thickness: 1.0,
            axes_length: 2.0,
            axes_x_color: Color::RED, axes_y_color: Color::GREEN, axes_z_color: Color::BLUE,
            axes_thickness_multiplier: 1.2,
            fog_density: 1.0, fog_adjustment_step: 0.1,
            dim_strength: super::dim::DEFAULT_STRENGTH,
            shadow_offset_x: 2.0, shadow_offset_y: 3.0,
            shadow_radius_factor: 1.1, shadow_darkness: 40,
            highlight_size_ratio: 0.3, highlight_offset_ratio: 0.4,
            highlight_brightness_factor: 1.5,
            vector_thickness: 0.05, vector_arrowhead_length: 0.3,
            vector_arrowhead_width_ratio: 0.6,
            label_font_size: 12.0, label_padding: 2.0,
            label_bg_color: Color::new(30, 30, 30),
            label_offset_x: -8.0,
            label_offset_y: -8.0,
            animation_tick_rate: 30,
            animation_default_speed: 1.0,
            animation_mode_amplitude: 0.5,
            surface: SurfaceStyle::dark(),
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
            label_bg_color: LIGHT_LABEL_BG,
            surface: SurfaceStyle::light(),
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
            label_bg_color: LIGHT_LABEL_BG,
            surface: SurfaceStyle::light(),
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
        self.label_bg_color = next.label_bg_color;
        self.surface.set_theme_colors(&next.surface);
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

    #[test]
    fn test_default_window_size() {
        let c = RenderConfig::default();
        assert_eq!(c.window_width, 700);
        assert_eq!(c.window_height, 700);
    }

    #[test]
    fn test_default_interaction() {
        let c = RenderConfig::default();
        assert_eq!(c.rotation_increment_deg, 5.0);
        assert_eq!(c.pan_increment, 10.0);
        assert_eq!(c.key_zoom_factor, 1.05);
        assert_eq!(c.mouse_zoom_factor, 1.1);
        assert_eq!(c.mouse_rotation_sensitivity, 0.5);
    }

    #[test]
    fn test_default_hud() {
        let c = RenderConfig::default();
        assert_eq!(c.hud_font_size, 14.0);
        assert_eq!(c.hud_line_spacing, 15.0);
        assert_eq!(c.hud_x, 10.0);
    }

    #[test]
    fn test_default_messages() {
        let c = RenderConfig::default();
        assert_eq!(c.messages_font_size, 12.0);
        assert_eq!(c.messages_max, 3);
    }

    #[test]
    fn test_default_graph() {
        let c = RenderConfig::default();
        assert_eq!(c.graph_thumb_width, 150.0);
        assert_eq!(c.graph_thumb_height, 80.0);
        assert_eq!(c.graph_thumb_margin, 20.0);
        assert_eq!(c.graph_full_width, 500.0);
        assert_eq!(c.graph_full_height, 300.0);
    }

    #[test]
    fn test_default_grid() {
        let c = RenderConfig::default();
        assert_eq!(c.grid_major_spacing, 1.0);
        assert_eq!(c.grid_minor_divisions, 2);
        assert_eq!(c.grid_major_thickness, 2.0);
        assert_eq!(c.grid_minor_thickness, 1.0);
    }

    #[test]
    fn test_default_axes() {
        let c = RenderConfig::default();
        assert_eq!(c.axes_length, 2.0);
        assert_eq!(c.axes_x_color, Color::RED);
        assert_eq!(c.axes_y_color, Color::GREEN);
        assert_eq!(c.axes_z_color, Color::BLUE);
        assert_eq!(c.axes_thickness_multiplier, 1.2);
    }

    #[test]
    fn test_default_fog() {
        let c = RenderConfig::default();
        assert_eq!(c.fog_density, 1.0);
        assert_eq!(c.fog_adjustment_step, 0.1);
    }

    #[test]
    fn test_default_shadow() {
        let c = RenderConfig::default();
        assert_eq!(c.shadow_offset_x, 2.0);
        assert_eq!(c.shadow_offset_y, 3.0);
        assert_eq!(c.shadow_radius_factor, 1.1);
        assert_eq!(c.shadow_darkness, 40);
    }

    #[test]
    fn test_default_highlight() {
        let c = RenderConfig::default();
        assert_eq!(c.highlight_size_ratio, 0.3);
        assert_eq!(c.highlight_offset_ratio, 0.4);
        assert_eq!(c.highlight_brightness_factor, 1.5);
    }

    #[test]
    fn test_default_vectors() {
        let c = RenderConfig::default();
        assert_eq!(c.vector_thickness, 0.05);
        assert_eq!(c.vector_arrowhead_length, 0.3);
        assert_eq!(c.vector_arrowhead_width_ratio, 0.6);
    }

    #[test]
    fn test_label_text_is_readable_on_its_box_in_every_theme() {
        for c in [RenderConfig::scifi(), RenderConfig::light(), RenderConfig::dark(),
                  RenderConfig::matrix(), RenderConfig::print()] {
            let contrast = (c.hud_color.luminance() - c.label_bg_color.luminance()).abs();
            assert!(contrast > 100.0, "{:?}: label text and box too close", c.theme_name);
        }
    }

    #[test]
    fn test_surface_colours_follow_the_theme_and_stay_off_the_bonds() {
        for c in [RenderConfig::scifi(), RenderConfig::light(), RenderConfig::dark(),
                  RenderConfig::matrix(), RenderConfig::print()] {
            let expected = if c.background.luminance() < 128.0 { SurfaceStyle::dark() } else { SurfaceStyle::light() };
            assert_eq!(c.surface, expected, "{:?}", c.theme_name);
            let s = &c.surface;
            for colour in [s.wire_color, s.neutral_color, s.positive_color, s.negative_color, s.mark_color] {
                assert_ne!(colour, c.covalent_bond_color, "{:?}", c.theme_name);
                assert_ne!(colour, c.background, "{:?}", c.theme_name);
            }
            // the wire is seen against the background
            assert!((s.wire_color.luminance() - c.background.luminance()).abs() > 60.0, "{:?}", c.theme_name);
        }
        // cycling themes takes the colours along and keeps the sizes
        let mut c = RenderConfig::scifi();
        c.surface.wire_width = 0.5;
        c.cycle_theme();
        assert_eq!(c.surface.wire_color, SurfaceStyle::light().wire_color);
        assert_eq!(c.surface.wire_width, 0.5);
    }

    #[test]
    fn test_default_labels() {
        let c = RenderConfig::default();
        assert_eq!(c.label_font_size, 12.0);
        assert_eq!(c.label_padding, 2.0);
    }
}

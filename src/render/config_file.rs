use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::color::Color;
use super::config::RenderConfig;

// ── TOML deserialization structs (all fields Optional) ──

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ConfigFile {
    pub theme: Option<ThemeConfig>,
    pub atoms: Option<AtomsConfig>,
    pub bonds: Option<BondsConfig>,
    pub vectors: Option<VectorsConfig>,
    pub axes: Option<AxesConfig>,
    pub grid: Option<GridConfig>,
    pub fog: Option<FogConfig>,
    pub dim: Option<DimConfig>,
    pub interaction: Option<InteractionConfig>,
    pub hud: Option<HudConfig>,
    pub messages: Option<MessagesConfig>,
    pub graph: Option<GraphConfig>,
    pub window: Option<WindowConfig>,
    pub animation: Option<AnimationConfig>,
    pub surface: Option<SurfaceConfig>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ThemeConfig {
    pub base: Option<String>,
    pub background: Option<[u8; 3]>,
    pub border_color: Option<[u8; 3]>,
    pub covalent_bond_color: Option<[u8; 3]>,
    pub nci_bond_color: Option<[u8; 3]>,
    pub ts_bond_color: Option<[u8; 3]>,
    pub distance_bond_color: Option<[u8; 3]>,
    pub hud_color: Option<[u8; 3]>,
    pub message_color: Option<[u8; 3]>,
    pub selection_color: Option<[u8; 3]>,
    pub graph_axis_color: Option<[u8; 3]>,
    pub graph_data_color: Option<[u8; 3]>,
    pub graph_indicator_color: Option<[u8; 3]>,
    pub grid_major_color: Option<[u8; 3]>,
    pub grid_minor_color: Option<[u8; 3]>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AtomsConfig {
    pub scale: Option<f64>,
    pub border_thickness: Option<f64>,
    pub min_radius_px: Option<f64>,
    pub meridian_flatten: Option<f64>,
    pub meridian_thickness: Option<f64>,
    pub color_palette: Option<String>,
    pub shadow: Option<ShadowConfig>,
    pub highlight: Option<HighlightConfig>,
    pub labels: Option<LabelsConfig>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ShadowConfig {
    pub offset_x: Option<f64>,
    pub offset_y: Option<f64>,
    pub radius_factor: Option<f64>,
    pub darkness: Option<u8>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct HighlightConfig {
    pub size_ratio: Option<f64>,
    pub offset_ratio: Option<f64>,
    pub brightness_factor: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct LabelsConfig {
    pub font_size: Option<f64>,
    pub padding: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct BondsConfig {
    pub covalent: Option<CovalentBondConfig>,
    pub nci: Option<NciBondConfig>,
    pub ts: Option<TsBondConfig>,
    pub distance: Option<DistanceBondConfig>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CovalentBondConfig {
    pub thickness: Option<f64>,
    pub segment_length: Option<f64>,
    pub min_taper: Option<f64>,
    pub taper_range: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NciBondConfig {
    pub thickness_ratio: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TsBondConfig {
    pub thickness: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DistanceBondConfig {
    pub thickness: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct VectorsConfig {
    pub thickness: Option<f64>,
    pub segment_length: Option<f64>,
    pub arrowhead_length: Option<f64>,
    pub arrowhead_width_ratio: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AxesConfig {
    pub length: Option<f64>,
    pub x_color: Option<[u8; 3]>,
    pub y_color: Option<[u8; 3]>,
    pub z_color: Option<[u8; 3]>,
    pub thickness_multiplier: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct GridConfig {
    pub major_spacing: Option<f64>,
    pub minor_divisions: Option<u32>,
    pub major_thickness: Option<f64>,
    pub minor_thickness: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FogConfig {
    pub density: Option<f64>,
    pub adjustment_step: Option<f64>,
}

/// `[dim]`: dimmed atoms (see `render::dim`).
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DimConfig {
    /// 0 (not dimmed) to 1 (the background colour).
    pub strength: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct InteractionConfig {
    pub rotation_increment_deg: Option<f64>,
    pub pan_increment: Option<f64>,
    pub key_zoom_factor: Option<f64>,
    pub mouse_zoom_factor: Option<f64>,
    pub mouse_rotation_sensitivity: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct HudConfig {
    pub font_size: Option<f64>,
    pub line_spacing: Option<f64>,
    pub x: Option<f64>,
    pub y_offset: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct MessagesConfig {
    pub font_size: Option<f64>,
    pub max_messages: Option<usize>,
    pub line_spacing: Option<f64>,
    pub y_offset: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct GraphConfig {
    pub thumbnail_width: Option<f64>,
    pub thumbnail_height: Option<f64>,
    pub thumbnail_margin: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct WindowConfig {
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AnimationConfig {
    pub tick_rate: Option<u32>,
    pub default_speed: Option<f64>,
    pub mode_amplitude: Option<f64>,
}

/// `[surface]`: how a point-cloud surface (headless `--surface`) is drawn.
/// The keys are those of `render::surface::SurfaceStyle`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct SurfaceConfig {
    pub wire_color: Option<[u8; 3]>,
    pub neutral_color: Option<[u8; 3]>,
    pub positive_color: Option<[u8; 3]>,
    pub negative_color: Option<[u8; 3]>,
    pub mark_color: Option<[u8; 3]>,
    pub wire_width: Option<f64>,
    pub wire_min_width_px: Option<f64>,
    pub wire_opacity: Option<f64>,
    pub dot_radius: Option<f64>,
    pub dot_min_radius_px: Option<f64>,
    pub dot_max_radius: Option<f64>,
    pub dot_opacity: Option<f64>,
    pub dot_rim_width: Option<f64>,
    pub back_opacity: Option<f64>,
    pub fade_floor: Option<f64>,
    pub neutral_below: Option<f64>,
    pub mark_width: Option<f64>,
    pub mark_gap: Option<f64>,
    pub wire_cutoff: Option<f64>,
    pub zoom_limit: Option<f64>,
}

impl SurfaceConfig {
    /// The colours that are set, by key.
    pub fn colors(&self) -> [(&'static str, Option<[u8; 3]>); 5] {
        [
            ("wire_color", self.wire_color),
            ("neutral_color", self.neutral_color),
            ("positive_color", self.positive_color),
            ("negative_color", self.negative_color),
            ("mark_color", self.mark_color),
        ]
    }

    /// The numbers that are set, by key.
    pub fn numbers(&self) -> [(&'static str, Option<f64>); 15] {
        [
            ("wire_width", self.wire_width),
            ("wire_min_width_px", self.wire_min_width_px),
            ("wire_opacity", self.wire_opacity),
            ("dot_radius", self.dot_radius),
            ("dot_min_radius_px", self.dot_min_radius_px),
            ("dot_max_radius", self.dot_max_radius),
            ("dot_opacity", self.dot_opacity),
            ("dot_rim_width", self.dot_rim_width),
            ("back_opacity", self.back_opacity),
            ("fade_floor", self.fade_floor),
            ("neutral_below", self.neutral_below),
            ("mark_width", self.mark_width),
            ("mark_gap", self.mark_gap),
            ("wire_cutoff", self.wire_cutoff),
            ("zoom_limit", self.zoom_limit),
        ]
    }

    /// Forget the colours (they then stay the theme's).
    pub fn clear_colors(&mut self) {
        self.wire_color = None;
        self.neutral_color = None;
        self.positive_color = None;
        self.negative_color = None;
        self.mark_color = None;
    }
}

// ── Config source tracking ──

pub enum ConfigSource {
    WorkingDir(PathBuf),
    HomeConfig(PathBuf),
    BinaryDir(PathBuf),
    Defaults,
}

impl fmt::Display for ConfigSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigSource::WorkingDir(p) => write!(f, "Config: loaded {}", p.display()),
            ConfigSource::HomeConfig(p) => write!(f, "Config: loaded {}", p.display()),
            ConfigSource::BinaryDir(p) => write!(f, "Config: loaded {}", p.display()),
            ConfigSource::Defaults => write!(
                f,
                "Config: using defaults (copy quickortep.toml to working directory to customize)"
            ),
        }
    }
}

// ── Loading ──

pub fn load() -> (ConfigFile, ConfigSource) {
    let (cf, source, warnings) = load_with_warnings();
    for w in warnings {
        eprintln!("Warning: {}", w);
    }
    (cf, source)
}

/// The viewer's config search (`load`), returning the warnings about files
/// that were found but skipped (unreadable or unparsable) instead of printing them.
pub fn load_with_warnings() -> (ConfigFile, ConfigSource, Vec<String>) {
    let mut warnings = Vec::new();

    // 1. Check CWD
    let cwd_path = Path::new("quickortep.toml");
    if cwd_path.exists() {
        if let Some(result) = try_load(cwd_path, &mut warnings) {
            return (result, ConfigSource::WorkingDir(cwd_path.to_path_buf()), warnings);
        }
    }

    // 2. Check ~/.config/quickortep/config.toml
    if let Some(home) = home_dir() {
        let home_path = home.join(".config").join("quickortep").join("config.toml");
        if home_path.exists() {
            if let Some(result) = try_load(&home_path, &mut warnings) {
                return (result, ConfigSource::HomeConfig(home_path), warnings);
            }
        }
    }

    // 3. Check next to binary
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let bin_path = exe_dir.join("quickortep.toml");
            if bin_path.exists() {
                if let Some(result) = try_load(&bin_path, &mut warnings) {
                    return (result, ConfigSource::BinaryDir(bin_path), warnings);
                }
            }
        }
    }

    (ConfigFile::default(), ConfigSource::Defaults, warnings)
}

fn try_load(path: &Path, warnings: &mut Vec<String>) -> Option<ConfigFile> {
    match std::fs::read_to_string(path) {
        Ok(contents) => match toml::from_str(&contents) {
            Ok(cf) => Some(cf),
            Err(e) => {
                warnings.push(format!("failed to parse {}: {}", path.display(), e));
                None
            }
        },
        Err(e) => {
            warnings.push(format!("failed to read {}: {}", path.display(), e));
            None
        }
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

// ── Resolution: overlay ConfigFile onto base RenderConfig ──

/// True if `name` is a theme that `[theme] base` accepts.
pub fn is_known_theme(name: &str) -> bool {
    matches!(name, "scifi" | "light" | "dark" | "matrix" | "print")
}

fn base_theme(name: &str) -> RenderConfig {
    match name {
        "scifi" => RenderConfig::scifi(),
        "light" => RenderConfig::light(),
        "dark" => RenderConfig::dark(),
        "matrix" => RenderConfig::matrix(),
        "print" => RenderConfig::print(),
        _ => {
            eprintln!("Warning: unknown theme '{}', falling back to scifi", name);
            RenderConfig::scifi()
        }
    }
}

pub fn resolve(cf: &ConfigFile) -> RenderConfig {
    // Start from base theme
    let base_name = cf
        .theme
        .as_ref()
        .and_then(|t| t.base.as_deref())
        .unwrap_or("scifi");
    let mut rc = base_theme(base_name);

    // Overlay theme colors
    if let Some(t) = &cf.theme {
        macro_rules! overlay_color {
            ($field:ident) => {
                if let Some(c) = t.$field {
                    rc.$field = Color::from_rgb(c);
                }
            };
        }
        overlay_color!(background);
        overlay_color!(border_color);
        overlay_color!(covalent_bond_color);
        overlay_color!(nci_bond_color);
        overlay_color!(ts_bond_color);
        overlay_color!(distance_bond_color);
        overlay_color!(hud_color);
        overlay_color!(message_color);
        overlay_color!(selection_color);
        overlay_color!(graph_axis_color);
        overlay_color!(graph_data_color);
        overlay_color!(graph_indicator_color);
        overlay_color!(grid_major_color);
        overlay_color!(grid_minor_color);
    }

    // Overlay atom params
    if let Some(a) = &cf.atoms {
        if let Some(v) = a.scale { rc.atom_scale = v; }
        if let Some(v) = a.border_thickness { rc.atom_border_thickness = v; }
        if let Some(v) = a.min_radius_px { rc.atom_min_radius_px = v; }
        if let Some(v) = a.meridian_flatten { rc.meridian_flatten = v; }
        if let Some(v) = a.meridian_thickness { rc.meridian_thickness = v; }

        if let Some(s) = &a.shadow {
            if let Some(v) = s.offset_x { rc.shadow_offset_x = v; }
            if let Some(v) = s.offset_y { rc.shadow_offset_y = v; }
            if let Some(v) = s.radius_factor { rc.shadow_radius_factor = v; }
            if let Some(v) = s.darkness { rc.shadow_darkness = v; }
        }
        if let Some(h) = &a.highlight {
            if let Some(v) = h.size_ratio { rc.highlight_size_ratio = v; }
            if let Some(v) = h.offset_ratio { rc.highlight_offset_ratio = v; }
            if let Some(v) = h.brightness_factor { rc.highlight_brightness_factor = v; }
        }
        if let Some(l) = &a.labels {
            if let Some(v) = l.font_size { rc.label_font_size = v; }
            if let Some(v) = l.padding { rc.label_padding = v; }
        }
    }

    // Overlay bond params
    if let Some(b) = &cf.bonds {
        if let Some(c) = &b.covalent {
            if let Some(v) = c.thickness { rc.covalent_thickness = v; }
            if let Some(v) = c.segment_length { rc.segment_length = v; }
            if let Some(v) = c.min_taper { rc.min_taper = v; }
            if let Some(v) = c.taper_range { rc.taper_range = v; }
        }
        if let Some(n) = &b.nci {
            if let Some(v) = n.thickness_ratio { rc.nci_thickness_ratio = v; }
        }
        if let Some(t) = &b.ts {
            if let Some(v) = t.thickness { rc.ts_thickness = v; }
        }
        if let Some(d) = &b.distance {
            if let Some(v) = d.thickness { rc.distance_thickness = v; }
        }
    }

    // Overlay vector params
    if let Some(v) = &cf.vectors {
        if let Some(val) = v.thickness { rc.vector_thickness = val; }
        // `segment_length` under [vectors] is accepted but not applied: vector
        // shafts are single segments, and it must not overwrite the covalent
        // bonds' segment length.
        if let Some(val) = v.arrowhead_length { rc.vector_arrowhead_length = val; }
        if let Some(val) = v.arrowhead_width_ratio { rc.vector_arrowhead_width_ratio = val; }
    }

    // Overlay axes params
    if let Some(a) = &cf.axes {
        if let Some(v) = a.length { rc.axes_length = v; }
        if let Some(c) = a.x_color { rc.axes_x_color = Color::from_rgb(c); }
        if let Some(c) = a.y_color { rc.axes_y_color = Color::from_rgb(c); }
        if let Some(c) = a.z_color { rc.axes_z_color = Color::from_rgb(c); }
        if let Some(v) = a.thickness_multiplier { rc.axes_thickness_multiplier = v; }
    }

    // Overlay grid params
    if let Some(g) = &cf.grid {
        if let Some(v) = g.major_spacing { rc.grid_major_spacing = v; }
        if let Some(v) = g.minor_divisions { rc.grid_minor_divisions = v; }
        if let Some(v) = g.major_thickness { rc.grid_major_thickness = v; }
        if let Some(v) = g.minor_thickness { rc.grid_minor_thickness = v; }
    }

    // Overlay fog params
    if let Some(f) = &cf.fog {
        if let Some(v) = f.density { rc.fog_density = v; }
        if let Some(v) = f.adjustment_step { rc.fog_adjustment_step = v; }
    }

    // Overlay dimming params
    if let Some(d) = &cf.dim {
        if let Some(v) = d.strength {
            // headless runs stop at such a value (headless::config); the viewer goes on
            if v.is_finite() && (0.0..=1.0).contains(&v) {
                rc.dim_strength = v;
            } else {
                eprintln!("Warning: [dim] strength = {} must be from 0 to 1; using {}", v, rc.dim_strength);
            }
        }
    }

    // Overlay interaction params
    if let Some(i) = &cf.interaction {
        if let Some(v) = i.rotation_increment_deg { rc.rotation_increment_deg = v; }
        if let Some(v) = i.pan_increment { rc.pan_increment = v; }
        if let Some(v) = i.key_zoom_factor { rc.key_zoom_factor = v; }
        if let Some(v) = i.mouse_zoom_factor { rc.mouse_zoom_factor = v; }
        if let Some(v) = i.mouse_rotation_sensitivity { rc.mouse_rotation_sensitivity = v; }
    }

    // Overlay HUD params
    if let Some(h) = &cf.hud {
        if let Some(v) = h.font_size { rc.hud_font_size = v; }
        if let Some(v) = h.line_spacing { rc.hud_line_spacing = v; }
        if let Some(v) = h.x { rc.hud_x = v; }
        if let Some(v) = h.y_offset { rc.hud_y_offset = v; }
    }

    // Overlay messages params
    if let Some(m) = &cf.messages {
        if let Some(v) = m.font_size { rc.messages_font_size = v; }
        if let Some(v) = m.max_messages { rc.messages_max = v; }
        if let Some(v) = m.line_spacing { rc.messages_line_spacing = v; }
        if let Some(v) = m.y_offset { rc.messages_y_offset = v; }
    }

    // Overlay graph params
    if let Some(g) = &cf.graph {
        if let Some(v) = g.thumbnail_width { rc.graph_thumb_width = v; }
        if let Some(v) = g.thumbnail_height { rc.graph_thumb_height = v; }
        if let Some(v) = g.thumbnail_margin { rc.graph_thumb_margin = v; }
    }

    // Overlay window params
    if let Some(w) = &cf.window {
        if let Some(v) = w.width { rc.window_width = v; }
        if let Some(v) = w.height { rc.window_height = v; }
    }

    // Overlay animation params
    if let Some(ref anim) = cf.animation {
        if let Some(v) = anim.tick_rate { rc.animation_tick_rate = v; }
        if let Some(v) = anim.default_speed { rc.animation_default_speed = v; }
        if let Some(v) = anim.mode_amplitude { rc.animation_mode_amplitude = v; }
    }

    // Overlay surface params. A number outside its range is left at its
    // default here (the viewer does not draw surfaces); the headless mode
    // reports it as an error before it gets this far.
    if let Some(s) = &cf.surface {
        for (key, color) in s.colors() {
            if let Some(c) = color {
                rc.surface.set_color(key, Color::from_rgb(c));
            }
        }
        for (key, number) in s.numbers() {
            if let Some(v) = number {
                let _ = rc.surface.set_number(key, v);
            }
        }
    }

    rc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::color::Color;
    use crate::render::config::ThemeName;

    #[test]
    fn a_dim_strength_outside_0_to_1_is_not_used() {
        for text in ["nan", "inf", "1.5", "-0.1"] {
            let cf: ConfigFile = toml::from_str(&format!("[dim]\nstrength = {}\n", text)).unwrap();
            assert_eq!(resolve(&cf).dim_strength, crate::render::dim::DEFAULT_STRENGTH, "{}", text);
        }
        let cf: ConfigFile = toml::from_str("[dim]\nstrength = 0.3\n").unwrap();
        assert_eq!(resolve(&cf).dim_strength, 0.3);
    }

    #[test]
    fn test_empty_config_resolves_to_scifi_defaults() {
        let cf = ConfigFile::default();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::SciFi);
        assert_eq!(rc.background, Color::new(8, 12, 20));
        assert_eq!(rc.window_width, 700);
    }

    #[test]
    fn test_base_theme_selection() {
        let toml_str = r#"
            [theme]
            base = "dark"
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::Dark);
        assert_eq!(rc.background, Color::BLACK);
    }

    #[test]
    fn test_theme_color_override() {
        let toml_str = r#"
            [theme]
            base = "dark"
            background = [20, 20, 40]
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::Dark);
        assert_eq!(rc.background, Color::new(20, 20, 40));
        assert_eq!(rc.hud_color, Color::new(220, 220, 220));
    }

    #[test]
    fn test_no_base_defaults_to_scifi() {
        let toml_str = r#"
            [theme]
            background = [30, 0, 30]
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::SciFi);
        assert_eq!(rc.background, Color::new(30, 0, 30));
    }

    #[test]
    fn test_rendering_param_override() {
        let toml_str = r#"
            [atoms]
            scale = 0.6

            [bonds.covalent]
            thickness = 0.25
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.atom_scale, 0.6);
        assert_eq!(rc.covalent_thickness, 0.25);
        assert_eq!(rc.atom_border_thickness, 0.02);
    }

    #[test]
    fn test_window_size_override() {
        let toml_str = r#"
            [window]
            width = 1024
            height = 768
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.window_width, 1024);
        assert_eq!(rc.window_height, 768);
    }

    #[test]
    fn test_interaction_override() {
        let toml_str = r#"
            [interaction]
            rotation_increment_deg = 10.0
            mouse_zoom_factor = 1.2
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.rotation_increment_deg, 10.0);
        assert_eq!(rc.mouse_zoom_factor, 1.2);
        assert_eq!(rc.pan_increment, 10.0);
    }

    #[test]
    fn test_unknown_keys_ignored() {
        let toml_str = r#"
            [theme]
            base = "light"
            future_field = "ignored"
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::Light);
    }

    #[test]
    fn test_invalid_base_theme_falls_back_to_scifi() {
        let toml_str = r#"
            [theme]
            base = "nonexistent"
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.theme_name, ThemeName::SciFi);
    }

    #[test]
    fn test_axes_color_override() {
        let toml_str = r#"
            [axes]
            x_color = [255, 128, 0]
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.axes_x_color, Color::new(255, 128, 0));
        assert_eq!(rc.axes_y_color, Color::GREEN);
    }

    #[test]
    fn test_shadow_override() {
        let toml_str = r#"
            [atoms.shadow]
            offset_x = 5.0
            darkness = 80
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.shadow_offset_x, 5.0);
        assert_eq!(rc.shadow_darkness, 80);
        assert_eq!(rc.shadow_offset_y, 3.0);
    }

    #[test]
    fn test_full_config_roundtrip() {
        let toml_str = r#"
            [theme]
            base = "matrix"
            background = [10, 10, 10]

            [atoms]
            scale = 0.5
            border_thickness = 0.03

            [atoms.shadow]
            offset_x = 4.0

            [atoms.highlight]
            size_ratio = 0.4

            [atoms.labels]
            font_size = 14.0

            [bonds.covalent]
            thickness = 0.2
            min_taper = 0.6

            [bonds.nci]
            thickness_ratio = 0.5

            [bonds.ts]
            thickness = 0.15

            [bonds.distance]
            thickness = 0.08

            [vectors]
            thickness = 0.06
            arrowhead_length = 0.4

            [axes]
            length = 3.0

            [grid]
            major_spacing = 2.0

            [fog]
            density = 2.0

            [interaction]
            rotation_increment_deg = 10.0

            [hud]
            font_size = 16.0

            [messages]
            max_messages = 5

            [graph]
            thumbnail_width = 250.0

            [window]
            width = 800
            height = 600
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);

        assert_eq!(rc.theme_name, ThemeName::Matrix);
        assert_eq!(rc.background, Color::new(10, 10, 10));
        assert_eq!(rc.atom_scale, 0.5);
        assert_eq!(rc.atom_border_thickness, 0.03);
        assert_eq!(rc.shadow_offset_x, 4.0);
        assert_eq!(rc.highlight_size_ratio, 0.4);
        assert_eq!(rc.label_font_size, 14.0);
        assert_eq!(rc.covalent_thickness, 0.2);
        assert_eq!(rc.min_taper, 0.6);
        assert_eq!(rc.nci_thickness_ratio, 0.5);
        assert_eq!(rc.ts_thickness, 0.15);
        assert_eq!(rc.distance_thickness, 0.08);
        assert_eq!(rc.vector_thickness, 0.06);
        assert_eq!(rc.vector_arrowhead_length, 0.4);
        assert_eq!(rc.axes_length, 3.0);
        assert_eq!(rc.grid_major_spacing, 2.0);
        assert_eq!(rc.fog_density, 2.0);
        assert_eq!(rc.rotation_increment_deg, 10.0);
        assert_eq!(rc.hud_font_size, 16.0);
        assert_eq!(rc.messages_max, 5);
        assert_eq!(rc.graph_thumb_width, 250.0);
        assert_eq!(rc.window_width, 800);
        assert_eq!(rc.window_height, 600);
    }

    #[test]
    fn test_surface_override() {
        let toml_str = r#"
            [surface]
            wire_color = [10, 20, 30]
            wire_width = 0.05
            back_opacity = 0.5
            wire_cutoff = 2.0
            dot_opacity = 7.0
        "#;
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        assert_eq!(rc.surface.wire_color, Color::new(10, 20, 30));
        assert_eq!(rc.surface.wire_width, 0.05);
        assert_eq!(rc.surface.back_opacity, 0.5);
        assert_eq!(rc.surface.wire_cutoff, 2.0);
        // untouched keys keep the theme's values; an impossible value is not applied
        let scifi = RenderConfig::scifi();
        assert_eq!(rc.surface.positive_color, scifi.surface.positive_color);
        assert_eq!(rc.surface.dot_opacity, scifi.surface.dot_opacity);
        // the key lists of the config table and of the style are the same
        let s = SurfaceConfig::default();
        let numbers: Vec<&str> = s.numbers().iter().map(|(k, _)| *k).collect();
        let colors: Vec<&str> = s.colors().iter().map(|(k, _)| *k).collect();
        assert_eq!(numbers, crate::render::surface::SurfaceStyle::NUMBER_KEYS);
        assert_eq!(colors, crate::render::surface::SurfaceStyle::COLOR_KEYS);
    }

    #[test]
    fn test_config_source_display() {
        let src = ConfigSource::Defaults;
        assert_eq!(
            format!("{}", src),
            "Config: using defaults (copy quickortep.toml to working directory to customize)"
        );
    }

    #[test]
    fn test_shipped_config_parses() {
        let toml_str = include_str!("../../quickortep.toml");
        let cf: ConfigFile = toml::from_str(toml_str).unwrap();
        let rc = resolve(&cf);
        // Should resolve to scifi defaults since all values are commented out
        assert_eq!(rc.theme_name, ThemeName::SciFi);
        assert_eq!(rc.background, Color::new(8, 12, 20));
    }
}

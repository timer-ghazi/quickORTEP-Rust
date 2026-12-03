//! Configuration for headless rendering: the viewer's config file search (or
//! an explicit file), checks of the numbers that rendering depends on, and
//! the theme rule (named theme colours, or the file's `[theme]` table).

use std::path::Path;

use crate::render::config::RenderConfig;
use crate::render::config_file::{self, ConfigFile, ConfigSource, ThemeConfig};

use super::error::HeadlessError;
use super::{ConfigChoice, ThemeChoice};

/// Smallest accepted `[bonds.covalent] segment_length` (Angstrom): bonds are
/// drawn as segments of this length, so a tiny value means millions of them.
pub const MIN_SEGMENT_LENGTH: f64 = 0.01;

/// A loaded configuration: the file contents, what the summary reports
/// (`defaults` or the absolute path), and warnings for the summary.
pub struct LoadedConfig {
    pub file: ConfigFile,
    pub report: String,
    pub warnings: Vec<String>,
    /// The file that was read, if any.
    pub path: Option<std::path::PathBuf>,
}

fn shown(p: &Path) -> String {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string()
}

/// Load the configuration as the request says and check its numbers.
pub fn load(choice: &ConfigChoice) -> Result<LoadedConfig, HeadlessError> {
    let loaded = match choice {
        ConfigChoice::Disabled => {
            LoadedConfig { file: ConfigFile::default(), report: "defaults".into(), warnings: vec![], path: None }
        }
        ConfigChoice::File(p) => {
            let text = std::fs::read_to_string(p)
                .map_err(|e| HeadlessError::failure(format!("--config {}: cannot read: {}", p.display(), e)))?;
            let file: ConfigFile = toml::from_str(&text)
                .map_err(|e| HeadlessError::failure(format!("--config {}: cannot parse: {}", p.display(), e)))?;
            LoadedConfig { file, report: shown(p), warnings: vec![], path: Some(p.clone()) }
        }
        ConfigChoice::Search => {
            let (file, source, skipped) = config_file::load_with_warnings();
            let (report, path) = match &source {
                ConfigSource::Defaults => ("defaults".to_string(), None),
                ConfigSource::WorkingDir(p) | ConfigSource::HomeConfig(p) | ConfigSource::BinaryDir(p) => {
                    (shown(p), Some(p.clone()))
                }
            };
            let warnings = skipped.into_iter().map(|w| format!("config file skipped: {}", w)).collect();
            LoadedConfig { file, report, warnings, path }
        }
    };
    check_numbers(&loaded.file).map_err(|e| HeadlessError::failure(format!("config {}: {}", loaded.report, e)))?;
    Ok(loaded)
}

/// Every number in the file must be finite, and the covalent segment length
/// at least `MIN_SEGMENT_LENGTH`; the error names the TOML key.
pub fn check_numbers(cf: &ConfigFile) -> Result<(), String> {
    let mut values: Vec<(&str, &str, Option<f64>)> = Vec::new();
    macro_rules! add {
        ($table:expr, $section:expr, [$($field:ident),*]) => {
            if let Some(t) = &$table {
                $( values.push(($section, stringify!($field), t.$field)); )*
            }
        };
    }
    if let Some(a) = &cf.atoms {
        values.push(("atoms", "scale", a.scale));
        values.push(("atoms", "border_thickness", a.border_thickness));
        values.push(("atoms", "min_radius_px", a.min_radius_px));
        values.push(("atoms", "meridian_flatten", a.meridian_flatten));
        values.push(("atoms", "meridian_thickness", a.meridian_thickness));
        add!(a.shadow, "atoms.shadow", [offset_x, offset_y, radius_factor]);
        add!(a.highlight, "atoms.highlight", [size_ratio, offset_ratio, brightness_factor]);
        add!(a.labels, "atoms.labels", [font_size, padding]);
    }
    if let Some(b) = &cf.bonds {
        add!(b.covalent, "bonds.covalent", [thickness, segment_length, min_taper, taper_range]);
        add!(b.nci, "bonds.nci", [thickness_ratio]);
        add!(b.ts, "bonds.ts", [thickness]);
        add!(b.distance, "bonds.distance", [thickness]);
    }
    add!(cf.vectors, "vectors", [thickness, segment_length, arrowhead_length, arrowhead_width_ratio]);
    add!(cf.axes, "axes", [length, thickness_multiplier]);
    add!(cf.grid, "grid", [major_spacing, major_thickness, minor_thickness]);
    add!(cf.fog, "fog", [density, adjustment_step]);
    add!(cf.dim, "dim", [strength]);
    add!(
        cf.interaction,
        "interaction",
        [rotation_increment_deg, pan_increment, key_zoom_factor, mouse_zoom_factor, mouse_rotation_sensitivity]
    );
    add!(cf.hud, "hud", [font_size, line_spacing, x, y_offset]);
    add!(cf.messages, "messages", [font_size, line_spacing, y_offset]);
    add!(cf.graph, "graph", [thumbnail_width, thumbnail_height, thumbnail_margin]);
    add!(cf.animation, "animation", [default_speed, mode_amplitude]);

    // [surface]: every number has a range (opacities 0 to 1, lengths not negative, ...)
    if let Some(surface) = &cf.surface {
        for (key, value) in surface.numbers() {
            if let Some(v) = value {
                crate::render::surface::check_number(key, v).map_err(|e| format!("[surface] {}", e))?;
            }
        }
    }

    for (section, key, value) in values {
        let Some(v) = value else { continue };
        if !v.is_finite() {
            return Err(format!("[{}] {} = {} must be a finite number", section, key, v));
        }
        if (section, key) == ("dim", "strength") && !(0.0..=1.0).contains(&v) {
            return Err(format!("[dim] strength = {} must be from 0 to 1 (0 = not dimmed, 1 = the background colour)", v));
        }
        if (section, key) == ("bonds.covalent", "segment_length") && v < MIN_SEGMENT_LENGTH {
            return Err(format!(
                "[bonds.covalent] segment_length = {} must be at least {} (Angstrom)",
                v, MIN_SEGMENT_LENGTH
            ));
        }
    }
    Ok(())
}

/// Geometry and sizes always come from the config file; its colours (the
/// `[theme]` table and the colours of `[surface]`) only with `--theme
/// config`, otherwise the named built-in theme's colours.
/// An unknown `[theme] base` (with `--theme config`) falls back to scifi
/// with a warning, as in the viewer.
pub fn render_config(mut cf: ConfigFile, theme: ThemeChoice, warnings: &mut Vec<String>) -> RenderConfig {
    if theme != ThemeChoice::Config {
        cf.theme = Some(ThemeConfig { base: Some(theme.name().to_string()), ..Default::default() });
        if let Some(surface) = cf.surface.as_mut() {
            surface.clear_colors();
        }
    } else if let Some(t) = cf.theme.as_mut() {
        if let Some(base) = t.base.as_ref().filter(|b| !config_file::is_known_theme(b)) {
            warnings.push(format!(
                "config [theme] base = '{}' is not a theme (known: scifi, light, dark, matrix, print); using scifi",
                base
            ));
            t.base = Some("scifi".into());
        }
    }
    config_file::resolve(&cf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> ConfigFile {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn finite_numbers_pass() {
        assert!(check_numbers(&parse("[bonds.covalent]\nsegment_length = 0.3\n[fog]\ndensity = 2.0")).is_ok());
        assert!(check_numbers(&ConfigFile::default()).is_ok());
    }

    #[test]
    fn bad_segment_length_names_the_key() {
        for v in ["0.0", "-1.0", "0.001", "nan", "inf"] {
            let e = check_numbers(&parse(&format!("[bonds.covalent]\nsegment_length = {}", v))).unwrap_err();
            assert!(e.contains("[bonds.covalent] segment_length"), "{}", e);
        }
    }

    #[test]
    fn non_finite_numbers_name_the_key() {
        let e = check_numbers(&parse("[atoms.shadow]\noffset_x = nan")).unwrap_err();
        assert!(e.contains("[atoms.shadow] offset_x") && e.contains("finite"), "{}", e);
        let e = check_numbers(&parse("[fog]\ndensity = -inf")).unwrap_err();
        assert!(e.contains("[fog] density"), "{}", e);
    }

    #[test]
    fn surface_numbers_are_range_checked_and_name_the_key() {
        assert!(check_numbers(&parse("[surface]\nwire_opacity = 0.4\ndot_max_radius = 0.3\nzoom_limit = 80")).is_ok());
        let e = check_numbers(&parse("[surface]\nwire_opacity = 1.5")).unwrap_err();
        assert!(e.contains("[surface] wire_opacity") && e.contains("0 to 1"), "{}", e);
        let e = check_numbers(&parse("[surface]\ndot_radius = -0.1")).unwrap_err();
        assert!(e.contains("[surface] dot_radius"), "{}", e);
        let e = check_numbers(&parse("[surface]\nwire_cutoff = nan")).unwrap_err();
        assert!(e.contains("[surface] wire_cutoff"), "{}", e);
        assert!(check_numbers(&parse("[surface]\nzoom_limit = 0")).is_err());
    }

    #[test]
    fn surface_colours_of_the_config_need_theme_config() {
        let text = "[surface]\nwire_color = [1, 2, 3]\nwire_width = 0.05";
        let mut w = Vec::new();
        // a named theme: its own colours, the file's sizes
        let rc = render_config(parse(text), ThemeChoice::Print, &mut w);
        assert_eq!(rc.surface.wire_color, RenderConfig::print().surface.wire_color);
        assert_eq!(rc.surface.wire_width, 0.05);
        // --theme config: the file's colours too
        let rc = render_config(parse(text), ThemeChoice::Config, &mut w);
        assert_eq!(rc.surface.wire_color, crate::render::color::Color::new(1, 2, 3));
        assert_eq!(rc.surface.wire_width, 0.05);
        assert!(w.is_empty());
    }

    #[test]
    fn unknown_theme_base_warns_and_uses_scifi() {
        let mut w = Vec::new();
        let rc = render_config(parse("[theme]\nbase = \"neon\""), ThemeChoice::Config, &mut w);
        assert_eq!(rc.background, RenderConfig::scifi().background);
        assert!(w[0].contains("'neon'"), "{:?}", w);
        let mut w = Vec::new();
        render_config(parse("[theme]\nbase = \"neon\""), ThemeChoice::Print, &mut w);
        assert!(w.is_empty(), "named themes ignore the [theme] table");
    }
}

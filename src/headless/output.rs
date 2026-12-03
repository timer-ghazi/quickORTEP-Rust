//! Output side of the headless mode: JSON documents (serde structs, so the
//! key order is fixed and matches docs/headless-render.md), PNG rasterisation
//! of the SVG string with resvg, and file writing.

use std::sync::{Arc, OnceLock};

use resvg::tiny_skia;
use resvg::usvg;
use serde::Serialize;

use super::error::HeadlessError;

/// Round to `digits` decimals; also turns -0.0 into 0.0.
pub fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    let r = (v * f).round() / f;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// Matrix as nested rows, normalising -0.0 (full precision otherwise, so the
/// reported matrix reproduces the view exactly with `--view-matrix`).
pub fn matrix_rows(m: &nalgebra::Matrix3<f64>) -> [[f64; 3]; 3] {
    let z = |v: f64| if v == 0.0 { 0.0 } else { v };
    [
        [z(m[(0, 0)]), z(m[(0, 1)]), z(m[(0, 2)])],
        [z(m[(1, 0)]), z(m[(1, 1)]), z(m[(1, 2)])],
        [z(m[(2, 0)]), z(m[(2, 1)]), z(m[(2, 2)])],
    ]
}

// ── summary (stdout of `render`) ──

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Summary {
    pub quickortep: String,
    pub theme: String,
    pub config: String,
    pub scale_px_per_angstrom: f64,
    /// Only with `--surface-value`: the |value| drawn as the largest dot, the
    /// same for every surface of the call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_value_scale: Option<f64>,
    pub renders: Vec<RenderEntry>,
    pub warnings: Vec<String>,
}

/// The surface of one render (`--surface`), in the summary.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SurfaceEntry {
    /// The points file, as given.
    pub file: String,
    /// Points in the file, and how many of them are drawn (`--surface-side`).
    pub points: usize,
    pub points_drawn: usize,
    /// Sticks of the wireframe, and how many of them are drawn.
    pub sticks: usize,
    pub sticks_drawn: usize,
    /// How the sticks were found: `hull`, `distance` or `off`.
    pub mesh: String,
    /// The column that groups the points into spheres, and the number of groups.
    pub group_column: Option<String>,
    pub groups: usize,
    pub value_column: Option<String>,
    /// Smallest and largest value in the file.
    pub value_range: Option<[f64; 2]>,
    pub fade_column: Option<String>,
    /// Numbers of the marked points.
    pub marked: Vec<u64>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct BondCounts {
    pub covalent: usize,
    pub ts: usize,
    pub nci: usize,
    pub distance: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OutputEntry {
    pub path: String,
    pub format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixels: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RenderEntry {
    pub input: String,
    pub frame: usize,
    pub frame_count: usize,
    pub energy_hartree: Option<f64>,
    pub atoms: usize,
    pub atoms_drawn: usize,
    /// Only when the call uses `--dim` or `--focus`: drawn atoms that are dimmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atoms_dimmed: Option<usize>,
    pub bonds: BondCounts,
    pub canvas: [u32; 2],
    pub outputs: Vec<OutputEntry>,
    pub meta: Option<String>,
    pub view_matrix: [[f64; 3]; 3],
    pub aligned_to: Option<usize>,
    pub align_rmsd_angstrom: Option<f64>,
    /// Only for an input with a surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceEntry>,
}

// ── layout JSON (`--meta`) ──

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Meta {
    pub input: String,
    pub frame: usize,
    pub canvas: [u32; 2],
    pub scale_px_per_angstrom: f64,
    pub view_matrix: [[f64; 3]; 3],
    pub atoms: Vec<MetaAtom>,
    pub bonds: Vec<MetaBond>,
    /// Only for an input with a surface: its drawn points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<Vec<MetaSurfacePoint>>,
}

/// A drawn point of a surface, in the layout JSON.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MetaSurfacePoint {
    /// Point number: the file's `point` column, or the 1-based row.
    pub point: u64,
    /// The point's group as written in the file (a number where it is one); null without groups.
    pub group: serde_json::Value,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub depth: f64,
    /// The value shown by the dot; null without `--surface-value`.
    pub value: Option<f64>,
    /// `front` (outward normal towards the viewer) or `back`.
    pub side: String,
}

impl Meta {
    /// Every number in the layout is finite (a guard: nothing non-finite is
    /// ever written where the contract documents a number).
    pub fn is_finite(&self) -> bool {
        let f = |v: f64| v.is_finite();
        f(self.scale_px_per_angstrom)
            && self.view_matrix.iter().flatten().all(|&v| f(v))
            && self.atoms.iter().all(|a| {
                f(a.x) && f(a.y) && f(a.r) && f(a.depth)
                    && a.label_dir.iter().all(|&v| f(v))
                    && a.vector_tip.flatten().is_none_or(|t| t.iter().all(|&v| f(v)))
            })
            && self.bonds.iter().all(|b| {
                [b.length_angstrom, b.x1, b.y1, b.x2, b.y2, b.mid[0], b.mid[1]].iter().all(|&v| f(v))
            })
            && self.surface.iter().flatten().all(|p| {
                f(p.x) && f(p.y) && f(p.r) && f(p.depth) && p.value.is_none_or(f)
            })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MetaAtom {
    pub index: usize,
    pub element: String,
    pub drawn: bool,
    /// Only when the call uses `--dim` or `--focus`: drawn, and drawn dimmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimmed: Option<bool>,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub depth: f64,
    /// Unit vector (SVG coordinates, y down) towards the atom's free side.
    pub label_dir: [f64; 2],
    /// Only with `--mode`: pixel position of the arrow tip, null without a drawn arrow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector_tip: Option<Option<[f64; 2]>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MetaBond {
    pub atoms: [usize; 2],
    pub kind: String,
    pub length_angstrom: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub mid: [f64; 2],
}

// ── `info` ──

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Info {
    pub input: String,
    pub format: String,
    pub frame_count: usize,
    pub energies: InfoEnergies,
    pub frequencies: InfoFrequencies,
    pub frame: usize,
    pub energy_hartree: Option<f64>,
    pub atoms: Vec<InfoAtom>,
    pub bonds: Vec<InfoBond>,
    /// `None` (null) for a single-frame file, or when it cannot be computed.
    pub bond_changes: Option<Vec<BondChange>>,
    pub warnings: Vec<String>,
}

/// An atom pair whose covalent bond (the viewer's detection) is present in
/// some but not all of the first, selected and last frames.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BondChange {
    pub atoms: [usize; 2],
    pub first: BondState,
    pub selected: BondState,
    pub last: BondState,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BondState {
    pub frame: usize,
    pub length_angstrom: f64,
    pub bonded: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InfoEnergies {
    pub available: bool,
    pub min_frame: Option<usize>,
    pub max_frame: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InfoFrequencies {
    pub available: bool,
    pub frame: Option<usize>,
    pub modes: usize,
    pub imaginary: Vec<InfoImaginary>,
    pub lowest: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InfoImaginary {
    pub mode: usize,
    pub wavenumber: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InfoAtom {
    pub index: usize,
    pub element: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InfoBond {
    pub atoms: [usize; 2],
    pub kind: String,
    pub length_angstrom: f64,
}

/// Pretty-printed JSON in the layout of docs/headless-render.md: objects one
/// key per line, arrays of plain values on one line (`"canvas": [612, 418]`),
/// other arrays one element per line. Key order is the struct field order.
pub fn to_json<T: Serialize>(value: &T) -> String {
    let v = serde_json::to_value(value).expect("serialisable");
    let mut s = String::new();
    write_json(&v, 0, &mut s);
    s.push('\n');
    s
}

fn is_plain(v: &serde_json::Value) -> bool {
    !matches!(v, serde_json::Value::Array(_) | serde_json::Value::Object(_))
}

fn write_json(v: &serde_json::Value, indent: usize, out: &mut String) {
    use serde_json::Value;
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) if items.iter().all(is_plain) => {
            out.push('[');
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                out.push_str(&item.to_string());
            }
            out.push(']');
        }
        Value::Array(items) => {
            out.push_str("[\n");
            for (k, item) in items.iter().enumerate() {
                out.push_str(&pad(indent + 1));
                write_json(item, indent + 1, out);
                out.push_str(if k + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(indent));
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            out.push_str("{\n");
            for (k, (key, item)) in map.iter().enumerate() {
                out.push_str(&pad(indent + 1));
                out.push_str(&Value::String(key.clone()).to_string());
                out.push_str(": ");
                write_json(item, indent + 1, out);
                out.push_str(if k + 1 < map.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(indent));
            out.push('}');
        }
        plain => out.push_str(&plain.to_string()),
    }
}

/// Monospace families tried, in order, for the `monospace` generic family
/// used by the SVG labels.
const MONOSPACE_CANDIDATES: &[&str] = &[
    "Menlo",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Courier New",
    "Consolas",
    "Courier",
];

/// System fonts, loaded once and only when an SVG contains text.
fn font_database() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        let has = |name: &str| db.faces().any(|f| f.families.iter().any(|(n, _)| n == name));
        let chosen = MONOSPACE_CANDIDATES.iter().find(|c| has(c)).map(|c| c.to_string()).or_else(|| {
            db.faces()
                .find(|f| f.monospaced)
                .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
        });
        if let Some(name) = chosen {
            db.set_monospace_family(name);
        }
        Arc::new(db)
    })
    .clone()
}

/// Largest PNG accepted (pixels).
pub const MAX_PNG_PIXELS: u64 = 400_000_000;

/// Rasterise an SVG string to PNG bytes at `scale` pixels per SVG unit.
/// With a `background`, the whole pixmap is filled with it first, so a
/// fractional scale leaves no partly transparent edge pixels.
pub fn rasterize_png(
    svg: &str,
    width_px: u32,
    height_px: u32,
    scale: f64,
    background: Option<crate::render::color::Color>,
) -> Result<Vec<u8>, HeadlessError> {
    if width_px == 0 || height_px == 0 || (width_px as u64) * (height_px as u64) > MAX_PNG_PIXELS {
        return Err(HeadlessError::usage(format!(
            "PNG of {}x{} pixels is not possible (at most {} pixels); lower --png-scale or --png-width",
            width_px, height_px, MAX_PNG_PIXELS
        )));
    }
    let mut opt = usvg::Options::default();
    if svg.contains("<text") {
        opt.fontdb = font_database();
    }
    let tree = usvg::Tree::from_str(svg, &opt)
        .map_err(|e| HeadlessError::failure(format!("internal error: generated SVG does not parse: {}", e)))?;
    let mut pixmap = tiny_skia::Pixmap::new(width_px, height_px)
        .ok_or_else(|| HeadlessError::failure(format!("cannot allocate a {}x{} image", width_px, height_px)))?;
    if let Some(bg) = background {
        pixmap.fill(tiny_skia::Color::from_rgba8(bg.r, bg.g, bg.b, 255));
    }
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale as f32, scale as f32), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| HeadlessError::failure(format!("PNG encoding failed: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_normalises_negative_zero() {
        assert_eq!(round(-0.0001, 2).to_string(), "0");
        assert_eq!(round(1.23456, 2), 1.23);
    }

    #[test]
    fn summary_key_order_matches_doc() {
        let s = Summary {
            quickortep: "0.2.0".into(),
            theme: "print".into(),
            config: "defaults".into(),
            scale_px_per_angstrom: 61.2,
            surface_value_scale: None,
            renders: vec![],
            warnings: vec![],
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("surface"), "no surface keys without a surface: {}", json);
        let keys = ["quickortep", "theme", "config", "scale_px_per_angstrom", "renders", "warnings"];
        let pos: Vec<usize> = keys.iter().map(|k| json.find(&format!("\"{}\"", k)).unwrap()).collect();
        assert!(pos.windows(2).all(|w| w[0] < w[1]), "{}", json);
    }

    #[test]
    fn to_json_layout_and_round_trip() {
        let e = OutputEntry { path: "a.png".into(), format: "png".into(), pixels: Some([10, 20]) };
        let s = to_json(&vec![e.clone()]);
        assert_eq!(
            s,
            "[\n  {\n    \"path\": \"a.png\",\n    \"format\": \"png\",\n    \"pixels\": [10, 20]\n  }\n]\n"
        );
        let back: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(back, serde_json::to_value(vec![e]).unwrap());
    }

    #[test]
    fn png_signature_and_size() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"5\" viewBox=\"0 0 10 5\"><rect width=\"10\" height=\"5\" fill=\"#ff0000\"/></svg>";
        let png = rasterize_png(svg, 20, 10, 2.0, None).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        assert_eq!((w, h), (20, 10));
    }
}

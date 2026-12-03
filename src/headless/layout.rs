//! Drawing and layout: one routine draws a scene on any `Canvas` (the SVG
//! canvas for output, a measuring canvas for layout), so the bounding box is
//! that of what is actually drawn: atoms, borders, bonds, arrows, shadows,
//! selection rings, labels, and the sticks and dots of a surface.

use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::config::RenderConfig;
use crate::render::effects::Effects3DMode;
use crate::render::fog;
use crate::render::molecule_renderer;
use crate::render::ortep::OrtepMolecule;
use crate::render::projection::ViewState;
use crate::render::surface::{self, SurfaceCloud};
use crate::render::svg::SvgCanvas;
use crate::render::zobjects::ZObject;
use crate::ui::selection::SelectionState;

/// A structure ready to draw: coordinates are already in the renderer's
/// input frame (see `orient::camera_to_renderer`).
pub struct Scene {
    pub molecule: OrtepMolecule,
    /// Per atom (0-based): draw its label.
    pub labels: Vec<bool>,
    pub selection: SelectionState,
    /// A point-cloud surface drawn with the molecule (`--surface`), in the
    /// same frame as the molecule's coordinates.
    pub surface: Option<SurfaceCloud>,
}

/// Style switches that are not part of `RenderConfig`.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// Fog density, or `None` for no fog.
    pub fog: Option<f64>,
    pub effects: Effects3DMode,
}

/// The renderer's view for headless output: no rotation (the camera
/// rotation is already applied to the coordinates), scale in px/Angstrom and
/// the pixel offset of the camera origin.
pub fn view_state(scale: f64, offset_x: f64, offset_y: f64) -> ViewState {
    let mut v = ViewState::new(0, 0);
    v.rx = 0.0;
    v.ry = 0.0;
    v.rz = 0.0;
    v.scale = scale;
    v.offset_x = offset_x;
    v.offset_y = offset_y;
    v
}

/// Size of a canvas that has one; the measuring canvas is unbounded.
fn bounded_size(canvas: &dyn Canvas) -> Option<(f64, f64)> {
    let (w, h) = canvas.size();
    (w != u32::MAX && h != u32::MAX).then_some((w as f64, h as f64))
}

/// Draw a scene exactly as the viewer draws a frame: render to z-sorted
/// objects, attach labels, apply fog, `draw_all` with selection and 3D
/// effects, then labels on top. Returns the drawn objects.
///
/// A surface is drawn in the same far-to-near pass: its sticks and dots are
/// merged into the molecule's depth order (`surface::draw_merged`), and the
/// molecule itself still goes through `draw_all`, so it looks exactly as it
/// does without the surface. Fog and 3D effects act on the molecule only.
pub fn draw_scene(
    scene: &Scene,
    view: &ViewState,
    config: &RenderConfig,
    style: &Style,
    canvas: &mut dyn Canvas,
) -> Vec<ZObject> {
    let mut objects = molecule_renderer::render(&scene.molecule, view, config);
    molecule_renderer::label_atoms(&mut objects, &scene.molecule, |i| {
        scene.labels.get(i).copied().unwrap_or(false)
    });
    if let Some(density) = style.fog {
        fog::apply_fog(&mut objects, config.background, density);
    }
    let selection = Some((&scene.selection, config.selection_color));
    match &scene.surface {
        None => molecule_renderer::draw_all(&objects, canvas, config, view.scale, selection, style.effects),
        Some(cloud) => {
            let elements = surface::elements(cloud, view, &config.surface, config.background);
            let clip = bounded_size(canvas);
            surface::draw_merged(&objects, &elements, canvas, clip, |run, canvas| {
                molecule_renderer::draw_all(run, canvas, config, view.scale, selection, style.effects)
            });
        }
    }
    molecule_renderer::draw_labels(&objects, canvas, config, view.scale);
    objects
}

/// Axis-aligned box in pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BBox {
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }
    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }
}

/// A `Canvas` that draws nothing and records the extent of every primitive
/// (stroke widths and round caps included). Text is measured with the SVG
/// canvas's own metrics so that labels are sized as in the SVG.
pub struct BBoxCanvas {
    bbox: Option<BBox>,
    text_metrics: SvgCanvas,
}

impl Default for BBoxCanvas {
    fn default() -> Self {
        Self::new()
    }
}

impl BBoxCanvas {
    pub fn new() -> Self {
        Self { bbox: None, text_metrics: SvgCanvas::new(1, 1) }
    }

    pub fn bbox(&self) -> Option<BBox> {
        self.bbox
    }

    fn include(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let b = self.bbox.get_or_insert(BBox { min_x, min_y, max_x, max_y });
        b.min_x = b.min_x.min(min_x);
        b.min_y = b.min_y.min(min_y);
        b.max_x = b.max_x.max(max_x);
        b.max_y = b.max_y.max(max_y);
    }

    fn include_point(&mut self, x: f64, y: f64, grow: f64) {
        self.include(x - grow, y - grow, x + grow, y + grow);
    }
}

impl Canvas for BBoxCanvas {
    fn draw_filled_circle(&mut self, cx: f64, cy: f64, radius: f64, _color: Color) {
        self.include_point(cx, cy, radius);
    }
    fn draw_circle_border(&mut self, cx: f64, cy: f64, radius: f64, _color: Color, thickness: f64) {
        self.include_point(cx, cy, radius + thickness / 2.0);
    }
    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, _color: Color) {
        self.include_point(x1, y1, thickness / 2.0);
        self.include_point(x2, y2, thickness / 2.0);
    }
    fn draw_dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, thickness: f64, color: Color, _on: f64, _off: f64) {
        self.draw_line(x1, y1, x2, y2, thickness, color);
    }
    fn draw_arc(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, _a0: f64, _a1: f64, thickness: f64, _color: Color) {
        let g = thickness / 2.0;
        self.include(cx - rx - g, cy - ry - g, cx + rx + g, cy + ry + g);
    }
    fn draw_filled_triangle(&mut self, points: [(f64, f64); 3], _color: Color) {
        for (x, y) in points {
            self.include_point(x, y, 0.0);
        }
    }
    fn draw_text(&mut self, x: f64, y: f64, text: &str, _color: Color, font_size: f64) {
        // Baseline at y, measured as the SVG canvas measures text. Labels
        // (element symbols and digits) have no descenders, and the label box
        // drawn behind the text already extends `padding` below the baseline,
        // so the measured extent is exactly the drawn label box.
        let (w, h) = self.get_text_dimensions(text, font_size);
        self.include(x, y - h, x + w, y);
    }
    fn draw_filled_rect(&mut self, x: f64, y: f64, width: f64, height: f64, _color: Color) {
        self.include(x, y, x + width, y + height);
    }
    fn get_text_dimensions(&self, text: &str, font_size: f64) -> (f64, f64) {
        self.text_metrics.get_text_dimensions(text, font_size)
    }
    fn clear(&mut self, _color: Color) {}
    fn flush(&mut self) {}
    fn size(&self) -> (u32, u32) {
        (u32::MAX, u32::MAX)
    }
}

/// Extent of the drawn scene at `scale`, with the camera origin at pixel (0, 0).
pub fn measure(scene: &Scene, config: &RenderConfig, style: &Style, scale: f64) -> BBox {
    let mut canvas = BBoxCanvas::new();
    draw_scene(scene, &view_state(scale, 0.0, 0.0), config, style, &mut canvas);
    canvas.bbox().unwrap_or(BBox { min_x: 0.0, min_y: 0.0, max_x: 0.0, max_y: 0.0 })
}

/// Round a positive scale down to 4 significant digits, so that the reported
/// value is exactly the value used (and `--scale` with it reproduces a figure).
pub fn round_scale_down(s: f64) -> f64 {
    if s <= 0.0 || !s.is_finite() {
        return s;
    }
    let digits = 3 - s.log10().floor() as i32;
    let f = 10f64.powi(digits);
    let r = (s * f).floor() / f;
    // guard against representation error pushing the value up
    if r > s { r - 1.0 / f } else { r }
}

/// Smallest scale tried by the fit (px/Angstrom).
pub const MIN_SCALE: f64 = 1e-3;
/// Largest scale (px/Angstrom), fitted or given with `--scale`.
pub const MAX_SCALE: f64 = 10_000.0;

/// Largest scale (px/Angstrom), up to `MAX_SCALE`, at which every scene's
/// drawing plus `pad` on each side fits in `w` x `h`. The drawn extent never
/// shrinks as the scale grows, so bisection finds it. The result is rounded
/// down by `round_scale_down`, and every scale returned has itself been
/// checked to fit. `Err(k)`: scene `k` does not fit even at `MIN_SCALE`.
pub fn fit_scale(
    scenes: &[&Scene],
    config: &RenderConfig,
    style: &Style,
    w: f64,
    h: f64,
    pad: f64,
) -> Result<f64, usize> {
    let fits = |s: f64| -> Result<(), usize> {
        for (k, scene) in scenes.iter().enumerate() {
            let b = measure(scene, config, style, s);
            if b.width() + 2.0 * pad > w || b.height() + 2.0 * pad > h {
                return Err(k);
            }
        }
        Ok(())
    };
    fits(MIN_SCALE)?;
    if fits(MAX_SCALE).is_ok() {
        return Ok(MAX_SCALE);
    }
    // invariant: `lo` fits, `hi` does not
    let mut lo = MIN_SCALE;
    let mut hi = MAX_SCALE;
    let mut probe = 100.0f64.min(MAX_SCALE);
    while probe < hi {
        if fits(probe).is_ok() {
            lo = probe;
            probe *= 2.0;
        } else {
            hi = probe;
        }
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if fits(mid).is_ok() {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-7 * hi {
            break;
        }
    }
    let rounded = round_scale_down(lo);
    Ok(if rounded > 0.0 && fits(rounded).is_ok() { rounded } else { lo })
}

/// Canvas size and camera-origin offset for one figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub width: u32,
    pub height: u32,
    pub offset_x: f64,
    pub offset_y: f64,
}

/// Tight canvas: the content plus at least `pad` on every side, rounded up to
/// whole pixels, with the content centred so the padding is even.
pub fn place_tight(b: &BBox, pad: f64) -> Placement {
    let width = (b.width() + 2.0 * pad).ceil().max(1.0) as u32;
    let height = (b.height() + 2.0 * pad).ceil().max(1.0) as u32;
    place_centred(b, width, height)
}

/// Fixed canvas with the content's bounding box centred.
pub fn place_centred(b: &BBox, width: u32, height: u32) -> Placement {
    Placement {
        width,
        height,
        offset_x: width as f64 / 2.0 - (b.min_x + b.max_x) / 2.0,
        offset_y: height as f64 / 2.0 - (b.min_y + b.max_y) / 2.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_scale_down_keeps_four_digits_and_never_rounds_up() {
        assert_eq!(round_scale_down(61.23789), 61.23);
        assert_eq!(round_scale_down(123.456), 123.4);
        assert_eq!(round_scale_down(5.43219), 5.432);
        assert_eq!(round_scale_down(0.0123456), 0.01234);
        for s in [1.0, 61.2, 99.99, 1000.0, 7.0001] {
            assert!(round_scale_down(s) <= s);
        }
    }

    #[test]
    fn bbox_canvas_includes_strokes() {
        let mut c = BBoxCanvas::new();
        c.draw_circle_border(10.0, 10.0, 5.0, Color::BLACK, 2.0);
        c.draw_line(0.0, 30.0, 40.0, 30.0, 4.0, Color::BLACK);
        let b = c.bbox().unwrap();
        assert_eq!(b, BBox { min_x: -2.0, min_y: 4.0, max_x: 42.0, max_y: 32.0 });
    }

    #[test]
    fn label_measures_as_its_drawn_box() {
        // what draw_labels draws: a box from baseline - size - pad to baseline + pad, then the text
        let (fs, pad, x, y) = (36.0, 2.0, 10.0, 100.0);
        let mut c = BBoxCanvas::new();
        let (tw, th) = c.get_text_dimensions("C12", fs);
        c.draw_filled_rect(x - pad, y - th - pad, tw + 2.0 * pad, th + 2.0 * pad, Color::WHITE);
        c.draw_text(x, y, "C12", Color::BLACK, fs);
        assert_eq!(c.bbox().unwrap(), BBox { min_x: x - pad, min_y: y - th - pad, max_x: x + tw + pad, max_y: y + pad });
    }

    #[test]
    fn tight_placement_has_even_padding() {
        let b = BBox { min_x: -10.3, min_y: 5.0, max_x: 20.0, max_y: 15.5 };
        let p = place_tight(&b, 16.0);
        assert_eq!(p.width, 63); // 30.3 + 32 = 62.3 -> 63
        assert_eq!(p.height, 43); // 10.5 + 32 = 42.5 -> 43
        let left = b.min_x + p.offset_x;
        let right = p.width as f64 - (b.max_x + p.offset_x);
        let top = b.min_y + p.offset_y;
        let bottom = p.height as f64 - (b.max_y + p.offset_y);
        assert!((left - right).abs() < 1e-9 && left >= 16.0);
        assert!((top - bottom).abs() < 1e-9 && top >= 16.0);
    }
}

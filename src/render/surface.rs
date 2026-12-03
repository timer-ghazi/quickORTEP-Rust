//! A surface given as a cloud of points (for instance the solvation cavity of
//! a PCM calculation), drawn over the molecule: thin sticks between
//! neighbouring points and a dot on every point. The area and the colour of a
//! dot can show a per-point value (for instance the polarization charge).
//!
//! The elements take part in the depth ordering of the molecule
//! (`draw_merged`), so the near side of the cage is drawn over the atoms and
//! the far side behind them. They are translucent (`Canvas::draw_*_alpha`), so
//! the molecule inside stays readable.
//!
//! Coordinates are in the renderer's input frame, like the atoms of an
//! `OrtepMolecule`, and are projected the same way (`project`).

use nalgebra::Vector3;

use super::canvas::Canvas;
use super::color::Color;
use super::molecule_renderer::nearness;
use super::projection::ViewState;
use super::zobjects::{z_key, ZObject};

/// Which side of the surface is drawn. A point is on the near side when the
/// viewer sees it from outside (`SurfaceCloud::classify_sides`); for a cloud
/// without spheres, when its outward normal points towards the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceSide {
    Front,
    Back,
    #[default]
    Both,
}

/// How a surface is drawn. Lengths are in Angstrom: they scale with the
/// picture, up to the scale `zoom_limit`; in a detail drawn at a larger scale
/// the sticks and dots keep the pixel sizes they have at that limit, like
/// markers, so that points lying close together can be told apart. `*_px`
/// values are lower limits in pixels, opacities run from 0 to 1. The colours
/// belong to the theme; everything else is the same in every theme.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceStyle {
    /// Sticks between neighbouring points.
    pub wire_color: Color,
    /// Dots without a value, or with |value| below `neutral_below`.
    pub neutral_color: Color,
    /// Dots with a positive value.
    pub positive_color: Color,
    /// Dots with a negative value.
    pub negative_color: Color,
    /// Ring around a marked point.
    pub mark_color: Color,

    pub wire_width: f64,
    pub wire_min_width_px: f64,
    pub wire_opacity: f64,
    /// Radius of a dot without a value; with a value, the smallest radius.
    pub dot_radius: f64,
    pub dot_min_radius_px: f64,
    /// Radius of the dot whose |value| equals the value scale.
    pub dot_max_radius: f64,
    pub dot_opacity: f64,
    /// Width of the rim, in the background colour, around a dot that shows a
    /// value above the threshold: overlapping dots stay distinct (0: no rim).
    pub dot_rim_width: f64,
    /// Opacity factor of the far side (sticks and dots).
    pub back_opacity: f64,
    /// Opacity factor of a point whose fade value is 0 (1 leaves it full).
    pub fade_floor: f64,
    /// Fraction of the value scale below which a dot has the neutral colour.
    pub neutral_below: f64,
    pub mark_width: f64,
    /// Gap between a dot and its mark ring.
    pub mark_gap: f64,
    /// A stick is drawn only if it is at most this many times as long as the
    /// median stick of its sphere (keeps the openings of the surface open).
    pub wire_cutoff: f64,
    /// Scale (px per Angstrom) above which the sticks, dots and rings stop
    /// growing with the picture.
    pub zoom_limit: f64,
}

impl SurfaceStyle {
    /// Colours for a dark background (scifi, dark, matrix).
    pub fn dark() -> Self {
        Self {
            wire_color: Color::new(126, 146, 190),
            neutral_color: Color::new(176, 190, 222),
            positive_color: Color::new(255, 64, 208),
            negative_color: Color::new(140, 255, 48),
            mark_color: Color::new(255, 255, 255),
            wire_width: 0.014,
            wire_min_width_px: 0.5,
            wire_opacity: 0.55,
            dot_radius: 0.028,
            dot_min_radius_px: 0.9,
            dot_max_radius: 0.20,
            dot_opacity: 0.92,
            dot_rim_width: 0.012,
            back_opacity: 0.35,
            fade_floor: 0.18,
            neutral_below: 0.02,
            mark_width: 0.03,
            mark_gap: 0.07,
            wire_cutoff: 1.6,
            zoom_limit: 50.0,
        }
    }

    /// Colours for a white page (print, light).
    pub fn light() -> Self {
        Self {
            wire_color: Color::new(92, 108, 150),
            neutral_color: Color::new(70, 84, 122),
            positive_color: Color::new(214, 0, 150),
            negative_color: Color::new(0, 150, 60),
            mark_color: Color::new(0, 130, 230),
            ..Self::dark()
        }
    }

    /// Take the theme colours of `other`, keep the sizes and opacities.
    pub fn set_theme_colors(&mut self, other: &SurfaceStyle) {
        self.wire_color = other.wire_color;
        self.neutral_color = other.neutral_color;
        self.positive_color = other.positive_color;
        self.negative_color = other.negative_color;
        self.mark_color = other.mark_color;
    }

    /// Keys of the colours, as in the `[surface]` table of the config file.
    pub const COLOR_KEYS: [&'static str; 5] =
        ["wire_color", "neutral_color", "positive_color", "negative_color", "mark_color"];

    /// Keys of the numbers, as in the `[surface]` table of the config file.
    pub const NUMBER_KEYS: [&'static str; 15] = [
        "wire_width",
        "wire_min_width_px",
        "wire_opacity",
        "dot_radius",
        "dot_min_radius_px",
        "dot_max_radius",
        "dot_opacity",
        "dot_rim_width",
        "back_opacity",
        "fade_floor",
        "neutral_below",
        "mark_width",
        "mark_gap",
        "wire_cutoff",
        "zoom_limit",
    ];

    fn color_mut(&mut self, key: &str) -> Option<&mut Color> {
        Some(match key {
            "wire_color" => &mut self.wire_color,
            "neutral_color" => &mut self.neutral_color,
            "positive_color" => &mut self.positive_color,
            "negative_color" => &mut self.negative_color,
            "mark_color" => &mut self.mark_color,
            _ => return None,
        })
    }

    fn number_mut(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "wire_width" => &mut self.wire_width,
            "wire_min_width_px" => &mut self.wire_min_width_px,
            "wire_opacity" => &mut self.wire_opacity,
            "dot_radius" => &mut self.dot_radius,
            "dot_min_radius_px" => &mut self.dot_min_radius_px,
            "dot_max_radius" => &mut self.dot_max_radius,
            "dot_opacity" => &mut self.dot_opacity,
            "dot_rim_width" => &mut self.dot_rim_width,
            "back_opacity" => &mut self.back_opacity,
            "fade_floor" => &mut self.fade_floor,
            "neutral_below" => &mut self.neutral_below,
            "mark_width" => &mut self.mark_width,
            "mark_gap" => &mut self.mark_gap,
            "wire_cutoff" => &mut self.wire_cutoff,
            "zoom_limit" => &mut self.zoom_limit,
            _ => return None,
        })
    }

    /// Set a colour by its key; `false` if the key is not a colour.
    pub fn set_color(&mut self, key: &str, color: Color) -> bool {
        match self.color_mut(key) {
            Some(c) => {
                *c = color;
                true
            }
            None => false,
        }
    }

    /// The scale that sets the pixel sizes of the surface's sticks and dots
    /// in a picture drawn at `scale` px per Angstrom.
    pub fn size_scale(&self, scale: f64) -> f64 {
        scale.min(self.zoom_limit)
    }

    /// Set a number by its key, checking its range; `Ok(false)` if the key is
    /// not a number of the style.
    pub fn set_number(&mut self, key: &str, value: f64) -> Result<bool, String> {
        check_number(key, value)?;
        match self.number_mut(key) {
            Some(n) => {
                *n = value;
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

/// Largest length of the style (Angstrom or pixels): a guard against absurd sizes.
pub const MAX_STYLE_LENGTH: f64 = 100.0;
/// Largest `zoom_limit` (the largest scale of a picture): in effect no limit.
pub const MAX_ZOOM_LIMIT: f64 = 10_000.0;

/// Range check of a number of the style; the message names the key.
pub fn check_number(key: &str, v: f64) -> Result<(), String> {
    let fraction = matches!(key, "wire_opacity" | "dot_opacity" | "back_opacity" | "fade_floor" | "neutral_below");
    if fraction {
        if !(v.is_finite() && (0.0..=1.0).contains(&v)) {
            return Err(format!("{} = {} must be a number from 0 to 1", key, v));
        }
    } else if key == "wire_cutoff" {
        if !(v.is_finite() && (1.0..=MAX_STYLE_LENGTH).contains(&v)) {
            return Err(format!("{} = {} must be a number from 1 to {}", key, v, MAX_STYLE_LENGTH));
        }
    } else if key == "zoom_limit" {
        if !(v.is_finite() && v > 0.0 && v <= MAX_ZOOM_LIMIT) {
            return Err(format!("{} = {} must be a number > 0 and at most {} (px per Angstrom)", key, v, MAX_ZOOM_LIMIT));
        }
    } else if !(v.is_finite() && (0.0..=MAX_STYLE_LENGTH).contains(&v)) {
        return Err(format!("{} = {} must be a number from 0 to {}", key, v, MAX_STYLE_LENGTH));
    }
    Ok(())
}

/// One point of a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfacePoint {
    pub position: Vector3<f64>,
    /// Outward unit normal. It decides near side or far side where `front`
    /// is `None`; a zero vector counts as the near side.
    pub normal: Vector3<f64>,
    /// On the near side? Set by `SurfaceCloud::classify_sides`; `None`: by
    /// the normal, when the cloud is drawn.
    pub front: Option<bool>,
    /// The value shown by the dot's area and colour.
    pub value: Option<f64>,
    /// 0 (faintest) to 1 (full).
    pub fade: f64,
    /// Draw a ring around the dot.
    pub marked: bool,
}

/// A surface ready to draw, in the renderer's input frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceCloud {
    pub points: Vec<SurfacePoint>,
    /// Pairs of point indices joined by a stick.
    pub sticks: Vec<(usize, usize)>,
    /// |value| shown by the largest dot (`dot_max_radius`); `None`: the
    /// dots show no value.
    pub value_scale: Option<f64>,
    pub side: SurfaceSide,
    /// Centre and radius of the spheres the points lie on, where known: what
    /// the surface encloses, for telling its near side from its far side.
    pub spheres: Vec<(Vector3<f64>, f64)>,
}

/// A point is on the far side when the straight line from it to the viewer
/// runs through the inside of a sphere of the surface for more than this
/// length (Angstrom). The margin keeps points in a crevice, at the limb of a
/// sphere or just inside a neighbouring sphere on the near side.
pub const HIDDEN_BEYOND: f64 = 0.3;

impl SurfaceCloud {
    /// Decide for every point whether the viewer sees it from outside (near
    /// side) or through the surface (far side), for the rotation of `view`:
    /// a point is on the far side when its line of sight runs through the
    /// inside of a sphere for more than `HIDDEN_BEYOND`. So the back of a
    /// sphere is the far side, and so is the front of a sphere that stands
    /// behind another one. Without spheres nothing is set, and the normals
    /// decide when the cloud is drawn.
    ///
    /// Work: points times spheres, once per cloud and view.
    pub fn classify_sides(&mut self, view: &ViewState) {
        if self.spheres.is_empty() {
            return;
        }
        let rot = view.rotation_matrix();
        let spheres: Vec<(Vector3<f64>, f64)> = self.spheres.iter().map(|(c, r)| (rot * c, *r)).collect();
        for p in self.points.iter_mut() {
            let q = rot * p.position;
            // the viewer is towards smaller z (`nearness`); t = q.z - z runs along the line of sight
            let hidden = spheres.iter().any(|(c, radius)| {
                let d2 = (c.x - q.x).powi(2) + (c.y - q.y).powi(2);
                if d2 >= radius * radius {
                    return false;
                }
                let half = (radius * radius - d2).sqrt();
                let enter = q.z - c.z - half;
                let leave = q.z - c.z + half;
                leave - enter.max(0.0) > HIDDEN_BEYOND
            });
            p.front = Some(!hidden);
        }
    }
}

/// A point of the surface as it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DotGeometry {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    /// Larger = nearer the viewer (as `ZObject::z`).
    pub depth: f64,
    /// On the near side (outward normal towards the viewer).
    pub front: bool,
    /// False when `SurfaceSide` leaves this point out.
    pub drawn: bool,
    pub color: Color,
    pub opacity: f64,
    /// The dot shows a value above the neutral threshold (it gets a rim).
    pub significant: bool,
}

fn side_allows(side: SurfaceSide, front: bool) -> bool {
    match side {
        SurfaceSide::Both => true,
        SurfaceSide::Front => front,
        SurfaceSide::Back => !front,
    }
}

fn fade_factor(style: &SurfaceStyle, fade: f64) -> f64 {
    let f = if fade.is_finite() { fade.clamp(0.0, 1.0) } else { 1.0 };
    style.fade_floor + (1.0 - style.fade_floor) * f
}

/// Radius (Angstrom, before the pixel minimum) of the dot of `value` on the
/// scale `value_scale`: the area is proportional to |value|, and the dot is
/// never smaller than `dot_radius` nor larger than `dot_max_radius` (or
/// `dot_radius`, if that is the larger one).
pub fn dot_radius(style: &SurfaceStyle, value: Option<f64>, value_scale: Option<f64>) -> f64 {
    match (value, value_scale) {
        (Some(v), Some(scale)) if scale > 0.0 && v.is_finite() => {
            let fraction = (v.abs() / scale).min(1.0);
            (style.dot_max_radius * fraction.sqrt()).max(style.dot_radius)
        }
        _ => style.dot_radius,
    }
}

/// Does the dot of `value` show its sign: |value| at or above the neutral
/// threshold of the scale, and not zero?
pub fn is_significant(style: &SurfaceStyle, value: Option<f64>, value_scale: Option<f64>) -> bool {
    matches!((value, value_scale), (Some(v), Some(scale))
        if v.is_finite() && scale > 0.0 && v != 0.0 && v.abs() >= style.neutral_below * scale)
}

/// Colour of the dot of `value`: by sign, neutral below the threshold.
pub fn dot_color(style: &SurfaceStyle, value: Option<f64>, value_scale: Option<f64>) -> Color {
    match value {
        Some(v) if is_significant(style, value, value_scale) => {
            if v > 0.0 {
                style.positive_color
            } else {
                style.negative_color
            }
        }
        _ => style.neutral_color,
    }
}

/// Screen position, depth and facing of a point, projected as the renderer
/// projects an atom: `(x, y, depth, facing)`, facing > 0 towards the viewer.
fn project(p: &SurfacePoint, rot: &nalgebra::Matrix3<f64>, view: &ViewState) -> (f64, f64, f64, f64) {
    let r = rot * p.position;
    let n = rot * p.normal;
    (r.x * view.scale + view.offset_x, r.y * view.scale + view.offset_y, nearness(r.z), nearness(n.z))
}

/// Every point of the cloud as it is drawn (also those left out by the side
/// filter, with `drawn == false`), in the order of the cloud.
pub fn dot_geometry(cloud: &SurfaceCloud, view: &ViewState, style: &SurfaceStyle) -> Vec<DotGeometry> {
    let rot = view.rotation_matrix();
    let size = style.size_scale(view.scale);
    cloud
        .points
        .iter()
        .map(|p| {
            let (x, y, depth, facing) = project(p, &rot, view);
            let front = p.front.unwrap_or(facing >= 0.0);
            let radius = (dot_radius(style, p.value, cloud.value_scale) * size).max(style.dot_min_radius_px);
            let side = if front { 1.0 } else { style.back_opacity };
            DotGeometry {
                x,
                y,
                radius,
                depth,
                front,
                drawn: side_allows(cloud.side, front),
                color: dot_color(style, p.value, cloud.value_scale),
                opacity: style.dot_opacity * side * fade_factor(style, p.fade),
                significant: is_significant(style, p.value, cloud.value_scale),
            }
        })
        .collect()
}

/// One drawn element of a surface.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceElement {
    Stick { x1: f64, y1: f64, x2: f64, y2: f64, z: f64, width: f64, color: Color, opacity: f64 },
    /// `rim`: width and colour of the rim on the dot's edge.
    Dot { cx: f64, cy: f64, radius: f64, z: f64, color: Color, opacity: f64, rim: Option<(f64, Color)>, point: usize },
    Ring { cx: f64, cy: f64, radius: f64, z: f64, width: f64, color: Color, point: usize },
}

impl SurfaceElement {
    pub fn z(&self) -> f64 {
        match self {
            SurfaceElement::Stick { z, .. } | SurfaceElement::Dot { z, .. } | SurfaceElement::Ring { z, .. } => *z,
        }
    }

    /// Draw order at equal depth: sticks, then dots, then rings.
    fn rank(&self) -> u8 {
        match self {
            SurfaceElement::Stick { .. } => 0,
            SurfaceElement::Dot { .. } => 1,
            SurfaceElement::Ring { .. } => 2,
        }
    }

    /// Bounding box `(min_x, min_y, max_x, max_y)` in pixels.
    fn extent(&self) -> (f64, f64, f64, f64) {
        match self {
            SurfaceElement::Stick { x1, y1, x2, y2, width, .. } => {
                let g = width / 2.0;
                (x1.min(*x2) - g, y1.min(*y2) - g, x1.max(*x2) + g, y1.max(*y2) + g)
            }
            SurfaceElement::Dot { cx, cy, radius, rim, .. } => {
                let g = radius + rim.map_or(0.0, |(w, _)| w / 2.0);
                (cx - g, cy - g, cx + g, cy + g)
            }
            SurfaceElement::Ring { cx, cy, radius, width, .. } => {
                let g = radius + width / 2.0;
                (cx - g, cy - g, cx + g, cy + g)
            }
        }
    }

    pub fn draw(&self, canvas: &mut dyn Canvas) {
        match self {
            SurfaceElement::Stick { x1, y1, x2, y2, width, color, opacity, .. } => {
                canvas.draw_line_alpha(*x1, *y1, *x2, *y2, *width, *color, *opacity)
            }
            SurfaceElement::Dot { cx, cy, radius, color, opacity, rim, .. } => {
                canvas.draw_filled_circle_alpha(*cx, *cy, *radius, *color, *opacity);
                if let Some((width, rim_color)) = rim {
                    canvas.draw_circle_border_alpha(*cx, *cy, *radius, *rim_color, *width, *opacity);
                }
            }
            SurfaceElement::Ring { cx, cy, radius, width, color, .. } => {
                canvas.draw_circle_border_alpha(*cx, *cy, *radius, *color, *width, 1.0)
            }
        }
    }
}

/// The drawn elements of a surface, sorted far to near (as `z_sort` sorts
/// the molecule's objects); at equal depth sticks come first, then dots,
/// then mark rings.
///
/// A stick lies at the mean depth of its two points; it is on the near side
/// when both of its points are, and it is as faint as the fainter of its two
/// points. A dot that shows a value above the neutral threshold gets a rim in
/// the `background` colour.
pub fn elements(cloud: &SurfaceCloud, view: &ViewState, style: &SurfaceStyle, background: Color) -> Vec<SurfaceElement> {
    let dots = dot_geometry(cloud, view, style);
    let mut out = Vec::with_capacity(cloud.sticks.len() + cloud.points.len());

    let size = style.size_scale(view.scale);
    let width = (style.wire_width * size).max(style.wire_min_width_px);
    for &(i, j) in &cloud.sticks {
        let (Some(a), Some(b)) = (dots.get(i), dots.get(j)) else { continue };
        let front = a.front && b.front;
        if !side_allows(cloud.side, front) {
            continue;
        }
        let side = if front { 1.0 } else { style.back_opacity };
        let fade = fade_factor(style, cloud.points[i].fade.min(cloud.points[j].fade));
        out.push(SurfaceElement::Stick {
            x1: a.x,
            y1: a.y,
            x2: b.x,
            y2: b.y,
            z: (a.depth + b.depth) / 2.0,
            width,
            color: style.wire_color,
            opacity: style.wire_opacity * side * fade,
        });
    }
    for (k, d) in dots.iter().enumerate() {
        if !d.drawn {
            continue;
        }
        let rim_width = style.dot_rim_width * size;
        out.push(SurfaceElement::Dot {
            cx: d.x,
            cy: d.y,
            radius: d.radius,
            z: d.depth,
            color: d.color,
            opacity: d.opacity,
            rim: (d.significant && rim_width > 0.0).then_some((rim_width, background)),
            point: k,
        });
        if cloud.points[k].marked {
            let w = (style.mark_width * size).max(1.0);
            out.push(SurfaceElement::Ring {
                cx: d.x,
                cy: d.y,
                radius: d.radius + style.mark_gap * size + w / 2.0,
                z: d.depth,
                width: w,
                color: style.mark_color,
                point: k,
            });
        }
    }
    out.sort_by(|a, b| z_key(a.z()).total_cmp(&z_key(b.z())).then(a.rank().cmp(&b.rank())));
    out
}

/// Number of sticks and dots among `elements`.
pub fn count(elements: &[SurfaceElement]) -> (usize, usize) {
    let sticks = elements.iter().filter(|e| matches!(e, SurfaceElement::Stick { .. })).count();
    let dots = elements.iter().filter(|e| matches!(e, SurfaceElement::Dot { .. })).count();
    (sticks, dots)
}

/// Draw the molecule's z-sorted `objects` and the surface's sorted
/// `elements` in one far-to-near pass. The molecule is drawn by
/// `draw_objects`, which gets consecutive runs of `objects` (pass a closure
/// around `molecule_renderer::draw_all`), so it looks exactly as it does
/// without a surface. At equal depth the molecule's objects come first.
///
/// With `clip = Some((width, height))`, surface elements that lie entirely
/// outside that canvas are not drawn (a zoomed detail then carries only what
/// it shows).
pub fn draw_merged(
    objects: &[ZObject],
    elements: &[SurfaceElement],
    canvas: &mut dyn Canvas,
    clip: Option<(f64, f64)>,
    mut draw_objects: impl FnMut(&[ZObject], &mut dyn Canvas),
) {
    let mut start = 0;
    let mut next = 0;
    for e in elements {
        let key = z_key(e.z());
        while next < objects.len() && z_key(objects[next].z()) <= key {
            next += 1;
        }
        if next > start {
            draw_objects(&objects[start..next], canvas);
            start = next;
        }
        let visible = clip.is_none_or(|(w, h)| {
            let (min_x, min_y, max_x, max_y) = e.extent();
            max_x >= 0.0 && max_y >= 0.0 && min_x <= w && min_y <= h
        });
        if visible {
            e.draw(canvas);
        }
    }
    if start < objects.len() {
        draw_objects(&objects[start..], canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::svg::SvgCanvas;

    fn point(x: f64, y: f64, z: f64, normal_z: f64, value: Option<f64>) -> SurfacePoint {
        SurfacePoint {
            position: Vector3::new(x, y, z),
            normal: Vector3::new(0.0, 0.0, normal_z),
            front: None,
            value,
            fade: 1.0,
            marked: false,
        }
    }

    fn view() -> ViewState {
        let mut v = ViewState::new(0, 0);
        v.scale = 100.0;
        v.offset_x = 50.0;
        v.offset_y = 50.0;
        v
    }

    /// The dark style without the zoom limit: sizes follow the scale of `view()`.
    fn style() -> SurfaceStyle {
        SurfaceStyle { zoom_limit: MAX_ZOOM_LIMIT, ..SurfaceStyle::dark() }
    }

    #[test]
    fn sizes_stop_growing_at_the_zoom_limit() {
        let cloud = SurfaceCloud {
            points: vec![point(0.0, 0.0, 0.0, -1.0, Some(1.0)), point(1.0, 0.0, 0.0, -1.0, Some(0.0))],
            sticks: vec![(0, 1)],
            value_scale: Some(1.0),
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let s = SurfaceStyle::dark();
        assert_eq!(s.size_scale(20.0), 20.0);
        assert_eq!(s.size_scale(400.0), s.zoom_limit);
        let radii = |scale: f64| {
            let mut v = view();
            v.scale = scale;
            let d = dot_geometry(&cloud, &v, &s);
            let width = elements(&cloud, &v, &s, Color::BLACK)
                .iter()
                .find_map(|e| match e {
                    SurfaceElement::Stick { width, .. } => Some(*width),
                    _ => None,
                })
                .unwrap();
            (d[0].radius, d[1].radius, width, d[1].x - d[0].x)
        };
        let (big, small, wire, apart) = radii(s.zoom_limit / 2.0);
        assert!((big - s.dot_max_radius * s.zoom_limit / 2.0).abs() < 1e-9);
        assert!((apart - s.zoom_limit / 2.0).abs() < 1e-9);
        // at the limit and at eight times the limit: the same dots and sticks, eight times as far apart
        let at_limit = radii(s.zoom_limit);
        let zoomed = radii(8.0 * s.zoom_limit);
        assert_eq!((at_limit.0, at_limit.1, at_limit.2), (zoomed.0, zoomed.1, zoomed.2));
        assert!((zoomed.3 - 8.0 * at_limit.3).abs() < 1e-9);
        assert!(at_limit.0 > big && at_limit.1 >= small && at_limit.2 >= wire);
    }

    #[test]
    fn dot_area_is_proportional_to_the_value() {
        let s = style();
        let full = dot_radius(&s, Some(0.2), Some(0.2));
        assert!(s.dot_max_radius > 4.0 * s.dot_radius, "the test needs a quarter-value dot above the smallest size");
        assert_eq!(full, s.dot_max_radius);
        let quarter = dot_radius(&s, Some(-0.05), Some(0.2));
        assert!((quarter - 0.5 * full).abs() < 1e-12, "a quarter of the value is half the radius");
        // never smaller than the plain dot, never larger than the largest
        assert_eq!(dot_radius(&s, Some(1e-9), Some(0.2)), s.dot_radius);
        assert_eq!(dot_radius(&s, Some(5.0), Some(0.2)), s.dot_max_radius);
        assert_eq!(dot_radius(&s, None, Some(0.2)), s.dot_radius);
        assert_eq!(dot_radius(&s, Some(0.1), None), s.dot_radius);
        assert_eq!(dot_radius(&s, Some(0.0), Some(0.0)), s.dot_radius);
    }

    #[test]
    fn dot_colour_follows_the_sign_above_the_threshold() {
        let s = style();
        assert_eq!(dot_color(&s, Some(0.1), Some(0.2)), s.positive_color);
        assert_eq!(dot_color(&s, Some(-0.1), Some(0.2)), s.negative_color);
        // threshold: 2 % of the scale
        assert_eq!(dot_color(&s, Some(0.0039), Some(0.2)), s.neutral_color);
        assert_eq!(dot_color(&s, Some(-0.0041), Some(0.2)), s.negative_color);
        assert_eq!(dot_color(&s, None, Some(0.2)), s.neutral_color);
        assert_eq!(dot_color(&s, Some(0.0), Some(0.0)), s.neutral_color);
        let mut no_threshold = s.clone();
        no_threshold.neutral_below = 0.0;
        assert_eq!(dot_color(&no_threshold, Some(1e-12), Some(0.2)), s.positive_color);
        assert_eq!(dot_color(&no_threshold, Some(0.0), Some(0.2)), s.neutral_color);
    }

    #[test]
    fn theme_colours_differ_and_are_told_apart() {
        for s in [SurfaceStyle::dark(), SurfaceStyle::light()] {
            let colours = [s.wire_color, s.neutral_color, s.positive_color, s.negative_color, s.mark_color];
            for (a, ca) in colours.iter().enumerate() {
                for cb in colours.iter().skip(a + 1) {
                    assert_ne!(ca, cb);
                }
            }
            let d = |a: Color, b: Color| {
                (a.r as i32 - b.r as i32).abs() + (a.g as i32 - b.g as i32).abs() + (a.b as i32 - b.b as i32).abs()
            };
            assert!(d(s.positive_color, s.negative_color) > 200);
        }
    }

    #[test]
    fn projection_matches_the_renderer_and_sides_follow_the_normal() {
        // renderer frame: smaller z is nearer; a normal with negative z faces the viewer
        let cloud = SurfaceCloud {
            points: vec![point(1.0, 0.5, -2.0, -1.0, None), point(-1.0, 0.0, 2.0, 1.0, None)],
            sticks: vec![],
            value_scale: None,
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let s = style();
        let d = dot_geometry(&cloud, &view(), &s);
        assert_eq!((d[0].x, d[0].y, d[0].depth), (150.0, 100.0, 2.0));
        assert!(d[0].front && !d[1].front);
        assert!((d[0].opacity - s.dot_opacity).abs() < 1e-12);
        assert!((d[1].opacity - s.dot_opacity * s.back_opacity).abs() < 1e-12);
        assert!((d[0].radius - s.dot_radius * 100.0).abs() < 1e-12);
        // a dot on the far side that shows a value is dimmed like any other
        let mut valued = cloud.clone();
        valued.value_scale = Some(1.0);
        valued.points[1].value = Some(-0.5);
        let d = dot_geometry(&valued, &view(), &s);
        assert!(!d[1].front && d[1].significant);
        assert!((d[1].opacity - s.dot_opacity * s.back_opacity).abs() < 1e-12);
        // a side set by classify_sides overrides the normal
        valued.points[1].front = Some(true);
        assert!(dot_geometry(&valued, &view(), &s)[1].front);

        let front_only = SurfaceCloud { side: SurfaceSide::Front, ..cloud.clone() };
        let d = dot_geometry(&front_only, &view(), &s);
        assert!(d[0].drawn && !d[1].drawn);
        assert_eq!(count(&elements(&front_only, &view(), &s, Color::BLACK)), (0, 1));
        let back_only = SurfaceCloud { side: SurfaceSide::Back, ..cloud };
        assert_eq!(count(&elements(&back_only, &view(), &s, Color::BLACK)), (0, 1));
    }

    #[test]
    fn elements_are_sorted_far_to_near_with_sticks_under_dots() {
        let mut marked = point(0.0, 0.0, -1.0, -1.0, Some(1.0));
        marked.marked = true;
        let cloud = SurfaceCloud {
            points: vec![marked, point(1.0, 0.0, -1.0, -1.0, Some(-0.5)), point(0.0, 1.0, 3.0, 1.0, Some(0.0))],
            sticks: vec![(0, 1), (1, 2)],
            value_scale: Some(1.0),
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let s = style();
        let e = elements(&cloud, &view(), &s, Color::BLACK);
        let tags: Vec<String> = e
            .iter()
            .map(|x| match x {
                SurfaceElement::Stick { .. } => "S".to_string(),
                SurfaceElement::Dot { point, .. } => format!("D{}", point),
                SurfaceElement::Ring { point, .. } => format!("R{}", point),
            })
            .collect();
        // far dot (depth -3), the stick to it (depth -1), then at depth 1: stick, dots, ring
        assert_eq!(tags, ["D2", "S", "S", "D0", "D1", "R0"]);
        // the stick between the two near points is on the near side; the one to the far point is not
        match (&e[1], &e[2]) {
            (SurfaceElement::Stick { opacity: far, .. }, SurfaceElement::Stick { opacity: near, .. }) => {
                assert!((near - s.wire_opacity).abs() < 1e-12);
                assert!((far - s.wire_opacity * s.back_opacity).abs() < 1e-12);
            }
            _ => panic!("{:?}", tags),
        }
        // the ring surrounds its dot
        if let (SurfaceElement::Dot { radius, .. }, SurfaceElement::Ring { radius: ring, width, .. }) = (&e[3], &e[5]) {
            assert!(ring - width / 2.0 > *radius);
        } else {
            panic!("{:?}", tags);
        }
        // dots that show a value have a rim in the background colour; a zero value has none
        let rims: Vec<bool> = e
            .iter()
            .filter_map(|x| match x {
                SurfaceElement::Dot { rim, .. } => Some(*rim == Some((s.dot_rim_width * 100.0, Color::BLACK))),
                _ => None,
            })
            .collect();
        assert_eq!(rims, [false, true, true]);
    }

    #[test]
    fn fade_makes_points_and_their_sticks_fainter() {
        let mut faint = point(1.0, 0.0, -1.0, -1.0, None);
        faint.fade = 0.0;
        let cloud = SurfaceCloud {
            points: vec![point(0.0, 0.0, -1.0, -1.0, None), faint],
            sticks: vec![(0, 1)],
            value_scale: None,
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let s = style();
        let d = dot_geometry(&cloud, &view(), &s);
        assert!((d[1].opacity - s.dot_opacity * s.fade_floor).abs() < 1e-12);
        assert!((d[0].opacity - s.dot_opacity).abs() < 1e-12);
        let e = elements(&cloud, &view(), &s, Color::BLACK);
        match &e[0] {
            SurfaceElement::Stick { opacity, .. } => assert!((opacity - s.wire_opacity * s.fade_floor).abs() < 1e-12),
            other => panic!("{:?}", other),
        }
    }

    #[test]
    fn sides_by_line_of_sight_through_the_spheres() {
        // two spheres of radius 1 on the line of sight: A near (z = -3), B behind it (z = 0);
        // a third, C, beside them (x = 5)
        let on = |cx: f64, cz: f64, dx: f64, dz: f64| point(cx + dx, 0.0, cz + dz, dz, None);
        let s2 = 0.5f64.sqrt();
        let mut cloud = SurfaceCloud {
            points: vec![
                on(0.0, -3.0, 0.0, -1.0), // 0: front of A
                on(0.0, -3.0, 0.0, 1.0),  // 1: back of A
                on(0.0, 0.0, 0.0, -1.0),  // 2: front of B, behind A
                on(0.0, 0.0, 0.0, 1.0),   // 3: back of B
                on(5.0, 0.0, 0.0, -1.0),  // 4: front of C
                on(5.0, 0.0, 1.0, 0.0),   // 5: limb of C
                on(5.0, 0.0, s2, s2),     // 6: back of C, 45 degrees past the limb
                on(5.0, 0.0, 0.999, 0.04), // 7: just past the limb of C
            ],
            sticks: vec![(4, 5), (5, 6)],
            value_scale: None,
            side: SurfaceSide::Both,
            spheres: vec![
                (Vector3::new(0.0, 0.0, -3.0), 1.0),
                (Vector3::new(0.0, 0.0, 0.0), 1.0),
                (Vector3::new(5.0, 0.0, 0.0), 1.0),
            ],
        };
        cloud.classify_sides(&view());
        let front: Vec<bool> = cloud.points.iter().map(|p| p.front.unwrap()).collect();
        assert_eq!(front, [true, false, false, false, true, true, false, true]);
        // by the normals alone, the front of B would count as the near side
        assert!(cloud.points[2].normal.z < 0.0);

        // the classification follows the view: turned half a turn about y, near and far swap
        let mut turned = view();
        turned.ry = 180.0;
        cloud.classify_sides(&turned);
        let front: Vec<bool> = cloud.points.iter().map(|p| p.front.unwrap()).collect();
        assert_eq!(front[..5], [false, false, false, true, false]);

        // sticks: near only when both ends are
        cloud.classify_sides(&view());
        let st = style();
        let e = elements(&cloud, &view(), &st, Color::BLACK);
        let opacities: Vec<f64> = e
            .iter()
            .filter_map(|x| match x {
                SurfaceElement::Stick { opacity, .. } => Some(*opacity),
                _ => None,
            })
            .collect();
        // far to near: the stick 5-6 (one end on the far side), then 4-5
        assert!((opacities[0] - st.wire_opacity * st.back_opacity).abs() < 1e-12);
        assert!((opacities[1] - st.wire_opacity).abs() < 1e-12);

        // without spheres nothing is set
        let mut bare = SurfaceCloud { spheres: vec![], ..cloud.clone() };
        for p in bare.points.iter_mut() {
            p.front = None;
        }
        bare.classify_sides(&view());
        assert!(bare.points.iter().all(|p| p.front.is_none()));
    }

    fn atom(z: f64, index: usize) -> ZObject {
        ZObject::Atom {
            cx: 50.0,
            cy: 50.0,
            radius: 10.0,
            z,
            color: Color::RED,
            border_color: Color::WHITE,
            atom_index: index,
            covalent_radius_screen: 10.0,
            label: None,
            dimmed: false,
        }
    }

    #[test]
    fn merged_drawing_interleaves_by_depth_and_keeps_the_molecule_s_runs() {
        let cloud = SurfaceCloud {
            // depths 3, 0 and -3 (nearness = -z)
            points: vec![point(0.0, 0.0, -3.0, -1.0, None), point(0.0, 0.0, 0.0, 0.0, None), point(0.0, 0.0, 3.0, 1.0, None)],
            sticks: vec![],
            value_scale: None,
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let e = elements(&cloud, &view(), &style(), Color::BLACK);
        let objects = vec![atom(-5.0, 0), atom(0.0, 1), atom(1.0, 2), atom(5.0, 3)];
        let mut canvas = SvgCanvas::new(100, 100);
        let mut runs: Vec<Vec<usize>> = Vec::new();
        draw_merged(&objects, &e, &mut canvas, None, |slice, c| {
            runs.push(
                slice
                    .iter()
                    .map(|o| match o {
                        ZObject::Atom { atom_index, .. } => *atom_index,
                        _ => unreachable!(),
                    })
                    .collect(),
            );
            for o in slice {
                if let ZObject::Atom { cx, cy, radius, color, .. } = o {
                    c.draw_filled_circle(*cx, *cy, *radius, *color);
                }
            }
        });
        // atom 0 (far), dot at -3, atom 1 (same depth as the middle dot: molecule first), dot, atom 2, dot at 3, atom 3
        assert_eq!(runs, vec![vec![0], vec![1], vec![2], vec![3]]);
        let svg = canvas.to_svg_string();
        let kinds: Vec<&str> = svg
            .lines()
            .filter(|l| l.starts_with("<circle"))
            .map(|l| if l.contains("fill=\"#ff0000\"") { "atom" } else { "dot" })
            .collect();
        assert_eq!(kinds, ["atom", "dot", "atom", "dot", "atom", "dot", "atom"]);
    }

    #[test]
    fn merged_drawing_without_elements_draws_the_molecule_in_one_run() {
        let objects = vec![atom(-1.0, 0), atom(1.0, 1)];
        let mut canvas = SvgCanvas::new(100, 100);
        let mut calls = 0;
        draw_merged(&objects, &[], &mut canvas, None, |slice, _| {
            calls += 1;
            assert_eq!(slice.len(), 2);
        });
        assert_eq!(calls, 1);
    }

    #[test]
    fn clipping_leaves_out_elements_outside_the_canvas() {
        let cloud = SurfaceCloud {
            points: vec![point(0.0, 0.0, 0.0, -1.0, None), point(30.0, 0.0, 0.0, -1.0, None)],
            sticks: vec![],
            value_scale: None,
            side: SurfaceSide::Both,
            spheres: vec![],
        };
        let e = elements(&cloud, &view(), &style(), Color::BLACK);
        let mut canvas = SvgCanvas::new(100, 100);
        draw_merged(&[], &e, &mut canvas, Some((100.0, 100.0)), |_, _| {});
        assert_eq!(canvas.to_svg_string().matches("<circle").count(), 1);
        let mut canvas = SvgCanvas::new(100, 100);
        draw_merged(&[], &e, &mut canvas, None, |_, _| {});
        assert_eq!(canvas.to_svg_string().matches("<circle").count(), 2);
    }

    #[test]
    fn style_numbers_are_range_checked() {
        let mut s = SurfaceStyle::dark();
        assert_eq!(s.set_number("wire_opacity", 0.3), Ok(true));
        assert_eq!(s.wire_opacity, 0.3);
        assert!(s.set_number("wire_opacity", 1.5).unwrap_err().contains("0 to 1"));
        assert!(s.set_number("dot_radius", -0.1).unwrap_err().contains("dot_radius"));
        assert!(s.set_number("wire_cutoff", 0.5).unwrap_err().contains("from 1"));
        assert!(s.set_number("dot_max_radius", f64::NAN).is_err());
        assert_eq!(s.set_number("no_such_key", 1.0), Ok(false));
        assert!(s.set_color("mark_color", Color::RED));
        assert_eq!(s.mark_color, Color::RED);
        assert!(!s.set_color("wire_width", Color::RED));
        // every listed key exists
        for k in SurfaceStyle::NUMBER_KEYS {
            assert_eq!(s.clone().set_number(k, 1.0), Ok(true), "{}", k);
        }
        for k in SurfaceStyle::COLOR_KEYS {
            assert!(s.clone().set_color(k, Color::BLACK), "{}", k);
        }
    }
}

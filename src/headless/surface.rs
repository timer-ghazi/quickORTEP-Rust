//! `--surface`: a surface given as a cloud of points (for instance the cavity
//! of a PCM calculation), read from a table of points, meshed into a wireframe
//! (`headless::mesh`) and handed to the shared drawing code
//! (`render::surface`).
//!
//! The points are in the coordinate frame of the structure file. They stay in
//! that frame here; `Surface::cloud` applies the view of the structure, with
//! the same matrix and the same origin as its atoms.

use std::collections::HashMap;

use nalgebra::Matrix3;

use crate::render::surface::{SurfaceCloud, SurfacePoint, SurfaceSide, SurfaceStyle};

use super::error::HeadlessError;
use super::mesh;
use super::orient::{self, V3};
use super::syntax::{parse_color, PointList, SurfaceFileSpec};

/// Everything `--surface...` asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceOptions {
    /// `--surface FILE[@N]`
    pub files: Vec<SurfaceFileSpec>,
    /// `--surface-group COLUMN`; `None`: `atom`, else `sphere`, else no groups.
    /// The word `none` asks for no groups.
    pub group: Option<String>,
    /// `--surface-wire on|off`
    pub wire: bool,
    /// `--surface-value COLUMN`
    pub value: Option<String>,
    /// `--surface-value-max V`
    pub value_max: Option<f64>,
    /// `--surface-fade COLUMN`
    pub fade: Option<String>,
    /// `--surface-mark LIST[@N]`
    pub marks: Vec<PointList>,
    /// `--surface-side front|back|both`
    pub side: SurfaceSide,
    /// `--surface-style KEY=VALUE`, in the order given.
    pub style: Vec<(String, String)>,
}

impl Default for SurfaceOptions {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            group: None,
            wire: true,
            value: None,
            value_max: None,
            fade: None,
            marks: Vec::new(),
            side: SurfaceSide::Both,
            style: Vec::new(),
        }
    }
}

impl SurfaceOptions {
    /// The surface file of the input at 1-based `position`: the one given
    /// with `@position`, else the one given for every input.
    pub fn file_for(&self, position: usize) -> Option<&SurfaceFileSpec> {
        self.files
            .iter()
            .find(|f| f.inputs.as_ref().is_some_and(|l| l.contains(&position)))
            .or_else(|| self.files.iter().find(|f| f.inputs.is_none()))
    }

    /// Checks that need no file: input positions in range, one file per
    /// input, no surface option without a surface.
    pub fn validate(&self, n_inputs: usize) -> Result<(), HeadlessError> {
        let plural = if n_inputs == 1 { "" } else { "s" };
        if self.files.is_empty() {
            let stray = [
                (self.group.is_some(), "--surface-group"),
                (!self.wire, "--surface-wire"),
                (self.value.is_some(), "--surface-value"),
                (self.value_max.is_some(), "--surface-value-max"),
                (self.fade.is_some(), "--surface-fade"),
                (!self.marks.is_empty(), "--surface-mark"),
                (self.side != SurfaceSide::Both, "--surface-side"),
                (!self.style.is_empty(), "--surface-style"),
            ];
            if let Some((_, flag)) = stray.iter().find(|(given, _)| *given) {
                return Err(HeadlessError::usage(format!(
                    "{} needs a surface: add --surface FILE (a table of points with columns x y z)",
                    flag
                )));
            }
            return Ok(());
        }
        for f in &self.files {
            if let Some(bad) = f.inputs.iter().flatten().find(|&&k| k > n_inputs) {
                return Err(HeadlessError::usage(format!(
                    "--surface {}@{}: input {} out of range ({} input{} given: 1-{})",
                    f.path, bad, bad, n_inputs, plural, n_inputs
                )));
            }
        }
        if self.files.iter().filter(|f| f.inputs.is_none()).count() > 1 {
            return Err(HeadlessError::usage(
                "--surface is given twice without @N: one surface per input; use FILE@N to give input N its own points file",
            ));
        }
        for k in 1..=n_inputs {
            let own: Vec<&str> = self
                .files
                .iter()
                .filter(|f| f.inputs.as_ref().is_some_and(|l| l.contains(&k)))
                .map(|f| f.path.as_str())
                .collect();
            if own.len() > 1 {
                return Err(HeadlessError::usage(format!(
                    "input {} is given two surfaces ('{}' and '{}'): one surface per input",
                    k, own[0], own[1]
                )));
            }
        }
        for m in &self.marks {
            if let Some(bad) = m.inputs.iter().flatten().find(|&&k| k > n_inputs) {
                return Err(HeadlessError::usage(format!(
                    "--surface-mark ...@{}: input {} out of range ({} input{} given: 1-{})",
                    bad, bad, n_inputs, plural, n_inputs
                )));
            }
        }
        if let Some(v) = self.value_max {
            if !(v.is_finite() && v > 0.0) {
                return Err(HeadlessError::usage(format!("--surface-value-max {}: must be a number > 0", v)));
            }
            if self.value.is_none() {
                return Err(HeadlessError::usage(
                    "--surface-value-max needs --surface-value COLUMN (the column the dots show)",
                ));
            }
        }
        Ok(())
    }
}

/// Apply `--surface-style KEY=VALUE` items to a style. The keys are those of
/// the `[surface]` table of the config file; an unknown key or a value out
/// of range is a usage error that lists what is accepted.
pub fn apply_style(style: &mut SurfaceStyle, items: &[(String, String)]) -> Result<(), HeadlessError> {
    for (key, value) in items {
        if SurfaceStyle::COLOR_KEYS.contains(&key.as_str()) {
            let c = parse_color(value).map_err(|e| HeadlessError::usage(format!("--surface-style {}: {}", key, e)))?;
            style.set_color(key, c);
        } else if SurfaceStyle::NUMBER_KEYS.contains(&key.as_str()) {
            let v: f64 = value.parse().map_err(|_| {
                HeadlessError::usage(format!("--surface-style {}={}: the value is not a number", key, value))
            })?;
            style
                .set_number(key, v)
                .map_err(|e| HeadlessError::usage(format!("--surface-style {}", e)))?;
        } else {
            return Err(HeadlessError::usage(format!(
                "--surface-style: unknown key '{}' (colours: {}; numbers: {})",
                key,
                SurfaceStyle::COLOR_KEYS.join(", "),
                SurfaceStyle::NUMBER_KEYS.join(", ")
            )));
        }
    }
    Ok(())
}

/// A table of points: a header line with column names, then one row per point.
#[derive(Debug, Clone, PartialEq)]
pub struct PointsTable {
    pub columns: Vec<String>,
    rows: Vec<Vec<String>>,
    /// 1-based line number in the file of every row.
    lines: Vec<usize>,
}

fn split_fields(line: &str, tabs: bool, commas: bool) -> Vec<String> {
    if tabs {
        line.split('\t').map(|f| f.trim().to_string()).collect()
    } else if commas {
        line.split(',').map(|f| f.trim().to_string()).collect()
    } else {
        line.split_whitespace().map(str::to_string).collect()
    }
}

impl PointsTable {
    /// Parse the text of a points file. Fields are separated by tabs if the
    /// header has a tab, else by commas if it has one, else by blanks. Empty
    /// lines and lines starting with `#` are skipped, except that a `#` line
    /// directly before the first row is the header when that row holds only
    /// numbers (`# x y z`).
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut header: Option<(String, usize)> = None;
        let mut last_comment: Option<String> = None;
        let mut data: Vec<(usize, &str)> = Vec::new();
        for (k, raw) in text.lines().enumerate() {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            if let Some(comment) = line.trim_start().strip_prefix('#') {
                if header.is_none() {
                    last_comment = Some(comment.to_string());
                }
                continue;
            }
            if header.is_none() {
                let numeric = line
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|t| !t.is_empty())
                    .all(|t| t.parse::<f64>().is_ok());
                match (&last_comment, numeric) {
                    (Some(c), true) => {
                        header = Some((c.clone(), k + 1));
                        data.push((k + 1, line));
                    }
                    _ => header = Some((line.to_string(), k + 1)),
                }
                continue;
            }
            data.push((k + 1, line));
        }
        let Some((header, header_line)) = header else {
            return Err("the file is empty: expected a header line with column names (x y z ...) and one row per point".into());
        };
        let tabs = header.contains('\t');
        let commas = !tabs && header.contains(',');
        let columns = split_fields(&header, tabs, commas);
        if columns.iter().any(|c| c.is_empty()) {
            return Err(format!("line {}: the header has an empty column name", header_line));
        }
        if columns.iter().all(|c| c.parse::<f64>().is_ok()) {
            return Err(format!(
                "line {}: the first line holds only numbers; expected a header line with column names (x y z ...)",
                header_line
            ));
        }
        let mut rows = Vec::with_capacity(data.len());
        let mut lines = Vec::with_capacity(data.len());
        for (line_number, line) in data {
            let fields = split_fields(line, tabs, commas);
            if fields.len() != columns.len() {
                return Err(format!(
                    "line {}: {} fields, but the header has {} columns",
                    line_number,
                    fields.len(),
                    columns.len()
                ));
            }
            rows.push(fields);
            lines.push(line_number);
        }
        Ok(Self { columns, rows, lines })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Index of the column called `name`: an exact match first, then one that
    /// differs only in case.
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c == name)
            .or_else(|| self.columns.iter().position(|c| c.eq_ignore_ascii_case(name)))
    }

    /// The fields of a column, as text.
    pub fn text(&self, col: usize) -> impl Iterator<Item = &str> {
        self.rows.iter().map(move |r| r[col].as_str())
    }

    /// A column as finite numbers.
    pub fn numbers(&self, col: usize) -> Result<Vec<f64>, String> {
        self.rows
            .iter()
            .zip(&self.lines)
            .map(|(r, line)| {
                r[col].parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| {
                    format!("line {}: '{}' in column '{}' is not a number", line, r[col], self.columns[col])
                })
            })
            .collect()
    }

    /// 1-based line number of row `k`.
    pub fn line(&self, k: usize) -> usize {
        self.lines[k]
    }
}

/// How the sticks of a surface were found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshKind {
    /// Convex hull of each sphere's points (Delaunay triangulation on the sphere).
    Hull,
    /// Neighbours by distance (Gabriel graph).
    Distance,
    /// `--surface-wire off`.
    Off,
}

impl MeshKind {
    pub fn name(self) -> &'static str {
        match self {
            MeshKind::Hull => "hull",
            MeshKind::Distance => "distance",
            MeshKind::Off => "off",
        }
    }
}

/// A surface read from a file and meshed, in the frame of its structure file.
#[derive(Debug, Clone)]
pub struct Surface {
    /// Path as given.
    pub path: String,
    pub positions: Vec<V3>,
    /// Outward unit normals: away from the centre of the point's sphere, or,
    /// where there is none, away from the centroid of all points.
    pub normals: Vec<V3>,
    /// Point numbers: the file's `point` column, or 1-based row numbers.
    pub ids: Vec<u64>,
    /// Group of every point, as written in the file; `None` without a group column.
    pub groups: Option<Vec<String>>,
    pub group_column: Option<String>,
    pub group_count: usize,
    pub values: Option<Vec<f64>>,
    pub value_column: Option<String>,
    /// Fade values, clamped to 0..1.
    pub fades: Option<Vec<f64>>,
    pub fade_column: Option<String>,
    pub marked: Vec<bool>,
    pub sticks: Vec<(usize, usize)>,
    pub mesh: MeshKind,
    /// Centre and radius (the mean distance of its points) of every group
    /// that has a centre: its atom, or the fitted centre.
    pub spheres: Vec<(V3, f64)>,
}

/// The largest spread of the distances of a sphere's points from its atom,
/// relative to their mean, above which the points file is suspected to be in
/// another frame than the structure.
const SPHERE_SPREAD_WARNING: f64 = 0.02;

fn columns_hint(table: &PointsTable) -> String {
    format!("columns in the file: {}", table.columns.join(", "))
}

impl Surface {
    /// Read and mesh the surface of one input.
    ///
    /// `atoms` are the positions of the structure's atoms (file frame),
    /// `input` its name for messages, `position` its 1-based position.
    pub fn load(
        path: &str,
        position: usize,
        input: &str,
        atoms: &[V3],
        opts: &SurfaceOptions,
        wire_cutoff: f64,
        warnings: &mut Vec<String>,
    ) -> Result<Surface, HeadlessError> {
        let p = std::path::Path::new(path);
        if !p.exists() {
            return Err(HeadlessError::failure(format!("--surface: cannot read '{}': no such file", path)));
        }
        if p.is_dir() {
            return Err(HeadlessError::failure(format!("--surface: cannot read '{}': it is a directory", path)));
        }
        let text = std::fs::read_to_string(p)
            .map_err(|e| HeadlessError::failure(format!("--surface: cannot read '{}': {}", path, e)))?;
        let table = PointsTable::parse(&text)
            .map_err(|e| HeadlessError::failure(format!("--surface {}: {}", path, e)))?;
        Self::from_table(&table, path, position, input, atoms, opts, wire_cutoff, warnings)
    }

    /// Build the surface from a parsed table (see `load`).
    #[allow(clippy::too_many_arguments)]
    pub fn from_table(
        table: &PointsTable,
        path: &str,
        position: usize,
        input: &str,
        atoms: &[V3],
        opts: &SurfaceOptions,
        wire_cutoff: f64,
        warnings: &mut Vec<String>,
    ) -> Result<Surface, HeadlessError> {
        let failure = |e: String| HeadlessError::failure(format!("--surface {}: {}", path, e));
        let n = table.len();
        if n == 0 {
            return Err(failure("the file has a header but no points".into()));
        }

        // ── coordinates ──
        let mut xyz = Vec::with_capacity(3);
        for name in ["x", "y", "z"] {
            let col = table.column(name).ok_or_else(|| {
                HeadlessError::usage(format!(
                    "--surface {}: no column '{}' (the points need columns x, y and z, in Angstrom; {})",
                    path,
                    name,
                    columns_hint(table)
                ))
            })?;
            xyz.push(table.numbers(col).map_err(failure)?);
        }
        let positions: Vec<V3> = (0..n).map(|k| V3::new(xyz[0][k], xyz[1][k], xyz[2][k])).collect();

        // ── point numbers ──
        let ids: Vec<u64> = match table.column("point") {
            Some(col) => table
                .text(col)
                .enumerate()
                .map(|(k, t)| {
                    t.parse::<u64>().map_err(|_| {
                        failure(format!(
                            "line {}: '{}' in column '{}' is not a point number (a whole number)",
                            table.line(k),
                            t,
                            table.columns[col]
                        ))
                    })
                })
                .collect::<Result<_, _>>()?,
            None => (1..=n as u64).collect(),
        };

        // ── a named column, or a usage error that lists the columns ──
        let named = |flag: &str, name: &str| -> Result<usize, HeadlessError> {
            table.column(name).ok_or_else(|| {
                HeadlessError::usage(format!("{} {}: '{}' has no such column ({})", flag, name, path, columns_hint(table)))
            })
        };

        // ── values and fade ──
        let (values, value_column) = match &opts.value {
            Some(name) => {
                let col = named("--surface-value", name)?;
                (Some(table.numbers(col).map_err(failure)?), Some(table.columns[col].clone()))
            }
            None => (None, None),
        };
        let (fades, fade_column) = match &opts.fade {
            Some(name) => {
                let col = named("--surface-fade", name)?;
                let raw = table.numbers(col).map_err(failure)?;
                let outside = raw.iter().filter(|v| !(-1e-9..=1.0 + 1e-9).contains(*v)).count();
                if outside > 0 {
                    warnings.push(format!(
                        "--surface-fade {}: {} of {} values in '{}' are outside 0 to 1 and are taken as 0 or 1",
                        table.columns[col], outside, n, path
                    ));
                }
                (Some(raw.iter().map(|v| v.clamp(0.0, 1.0)).collect()), Some(table.columns[col].clone()))
            }
            None => (None, None),
        };

        // ── groups (spheres) ──
        let group_col = match opts.group.as_deref() {
            Some(name) if name.eq_ignore_ascii_case("none") && table.column(name).is_none() => None,
            Some(name) => Some(named("--surface-group", name)?),
            None => table.column("atom").or_else(|| table.column("sphere")),
        };
        let groups: Option<Vec<String>> = group_col.map(|col| table.text(col).map(str::to_string).collect());
        let group_column = group_col.map(|col| table.columns[col].clone());
        let by_atom = group_column.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("atom"));

        // members of every group, groups in the order of their first point
        let mut members: Vec<(String, Vec<usize>)> = Vec::new();
        if let Some(g) = &groups {
            let mut index: HashMap<&str, usize> = HashMap::new();
            for (k, name) in g.iter().enumerate() {
                let slot = *index.entry(name.as_str()).or_insert_with(|| {
                    members.push((name.clone(), Vec::new()));
                    members.len() - 1
                });
                members[slot].1.push(k);
            }
        }

        let cloud_centre = orient::centroid(&positions);
        let away_from = |centre: &V3, p: &V3| {
            let d = p - centre;
            let len = d.norm();
            if len > 1e-9 {
                d / len
            } else {
                V3::zeros()
            }
        };
        let mut normals: Vec<V3> = positions.iter().map(|p| away_from(&cloud_centre, p)).collect();
        let mut sticks: Vec<(usize, usize)> = Vec::new();
        let mut mesh = if opts.wire { MeshKind::Distance } else { MeshKind::Off };
        let mut worst_spread: Option<(f64, String, f64, f64)> = None;
        let mut spheres: Vec<(V3, f64)> = Vec::new();

        if groups.is_some() {
            let mut any_hull = false;
            for (name, idx) in &members {
                let pts: Vec<V3> = idx.iter().map(|&k| positions[k]).collect();
                let centre: Option<V3> = if by_atom {
                    let atom = name.parse::<usize>().ok().filter(|a| (1..=atoms.len()).contains(a)).ok_or_else(|| {
                        HeadlessError::usage(format!(
                            "--surface {}: line {}: '{}' in column '{}' is not an atom of input {} ('{}' has {} atoms: 1-{}); \
                             use --surface-group COLUMN if the column does not hold atom numbers",
                            path,
                            table.line(idx[0]),
                            name,
                            group_column.as_deref().unwrap_or("atom"),
                            position,
                            input,
                            atoms.len(),
                            atoms.len()
                        ))
                    })?;
                    let c = atoms[atom - 1];
                    let radii: Vec<f64> = pts.iter().map(|p| (p - c).norm()).collect();
                    let (lo, hi) = radii.iter().fold((f64::INFINITY, 0.0f64), |(lo, hi), r| (lo.min(*r), hi.max(*r)));
                    let mean = radii.iter().sum::<f64>() / radii.len() as f64;
                    let spread = if mean > 0.0 { (hi - lo) / mean } else { f64::INFINITY };
                    if spread > SPHERE_SPREAD_WARNING && worst_spread.as_ref().is_none_or(|w| spread > w.0) {
                        worst_spread = Some((spread, name.clone(), lo, hi));
                    }
                    Some(c)
                } else {
                    mesh::fit_sphere(&pts).map(|(c, _)| c)
                };
                if let Some(c) = &centre {
                    for (&k, p) in idx.iter().zip(&pts) {
                        normals[k] = away_from(c, p);
                    }
                    let radius = pts.iter().map(|p| (p - c).norm()).sum::<f64>() / pts.len() as f64;
                    spheres.push((*c, radius));
                }
                if opts.wire {
                    let local = match &centre {
                        Some(c) => {
                            any_hull = true;
                            mesh::sphere_sticks(&pts, c, wire_cutoff)
                        }
                        None => mesh::neighbour_sticks(&pts, wire_cutoff),
                    };
                    sticks.extend(local.into_iter().map(|(a, b)| (idx[a], idx[b])));
                }
            }
            if opts.wire && any_hull {
                mesh = MeshKind::Hull;
            }
        } else if opts.wire {
            sticks = mesh::neighbour_sticks(&positions, wire_cutoff);
        }
        for s in sticks.iter_mut() {
            if s.0 > s.1 {
                *s = (s.1, s.0);
            }
        }
        sticks.sort_unstable();
        sticks.dedup();

        if let Some((_, atom, lo, hi)) = worst_spread {
            warnings.push(format!(
                "--surface {}: the points of atom {} are not on a sphere about it (they are {:.3} to {:.3} Angstrom from it); \
                 is the points file in the coordinate frame of input {} ('{}')?",
                path, atom, lo, hi, position, input
            ));
        }

        // ── marks ──
        let mut marked = vec![false; n];
        for list in opts.marks.iter().filter(|m| m.applies_to(position)) {
            for &(a, b) in &list.ranges {
                let mut found = false;
                for (k, id) in ids.iter().enumerate() {
                    if (a..=b).contains(id) {
                        marked[k] = true;
                        found = true;
                    }
                }
                if !found {
                    let (lo, hi) = (ids.iter().min().copied().unwrap_or(0), ids.iter().max().copied().unwrap_or(0));
                    let what = if a == b { format!("point {}", a) } else { format!("points {}-{}", a, b) };
                    return Err(HeadlessError::usage(format!(
                        "--surface-mark: {} not found in '{}' (input {}; its points are numbered {} to {}{})",
                        what,
                        path,
                        position,
                        lo,
                        hi,
                        if table.column("point").is_some() { ", from the column 'point'" } else { ", by row" }
                    )));
                }
            }
        }

        Ok(Surface {
            path: path.to_string(),
            positions,
            normals,
            ids,
            group_count: if groups.is_some() { members.len() } else { 0 },
            groups,
            group_column,
            values,
            value_column,
            fades,
            fade_column,
            marked,
            sticks,
            mesh,
            spheres,
        })
    }

    /// Largest |value| of the surface, if it has values.
    pub fn largest_value(&self) -> Option<f64> {
        self.values.as_ref().map(|v| v.iter().fold(0.0f64, |m, x| m.max(x.abs())))
    }

    /// Smallest and largest value.
    pub fn value_range(&self) -> Option<[f64; 2]> {
        self.values.as_ref().map(|v| {
            let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
            [lo, hi]
        })
    }

    /// The surface in the renderer's input frame, seen through the view `m`
    /// of its structure: `camera = m * (r - centre)`, exactly as the atoms
    /// (`centre` is the centroid of the structure's atoms), then
    /// `orient::camera_to_renderer`. Normals are rotated the same way, and
    /// the sphere centres go with the points. The near and far side of the
    /// surface are then decided for this view (`SurfaceCloud::classify_sides`).
    pub fn cloud(&self, m: &Matrix3<f64>, centre: &V3, value_scale: Option<f64>, side: SurfaceSide) -> SurfaceCloud {
        let place = |p: &V3| orient::camera_to_renderer(m * (p - centre));
        let points = (0..self.positions.len())
            .map(|k| SurfacePoint {
                position: place(&self.positions[k]),
                normal: orient::camera_to_renderer(m * self.normals[k]),
                front: None,
                value: self.values.as_ref().map(|v| v[k]),
                fade: self.fades.as_ref().map_or(1.0, |f| f[k]),
                marked: self.marked[k],
            })
            .collect();
        let mut cloud = SurfaceCloud {
            points,
            sticks: self.sticks.clone(),
            value_scale: if self.values.is_some() { value_scale } else { None },
            side,
            spheres: self.spheres.iter().map(|(c, r)| (place(c), *r)).collect(),
        };
        // the headless view has no rotation of its own: the camera rotation is in the coordinates
        cloud.classify_sides(&super::layout::view_state(1.0, 0.0, 0.0));
        cloud
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "point\tsphere\tatom\tx\ty\tz\tq\tswitch\n\
                         7\t1\t1\t1.0\t0.0\t0.0\t0.5\t1.0\n\
                         8\t1\t1\t0.0\t1.0\t0.0\t-0.25\t0.5\n\
                         9\t1\t1\t0.0\t0.0\t1.0\t0.0\t0.0\n\
                         10\t1\t1\t-1.0\t0.0\t0.0\t0.1\t1.0\n\
                         11\t1\t1\t0.0\t-1.0\t0.0\t0.1\t1.0\n";

    fn opts() -> SurfaceOptions {
        SurfaceOptions { files: vec![SurfaceFileSpec { path: "p.tsv".into(), inputs: None }], ..Default::default() }
    }

    fn build(text: &str, o: &SurfaceOptions, atoms: &[V3]) -> Result<(Surface, Vec<String>), HeadlessError> {
        let table = PointsTable::parse(text).map_err(HeadlessError::failure)?;
        let mut w = Vec::new();
        Surface::from_table(&table, "p.tsv", 1, "mol.xyz", atoms, o, 1.6, &mut w).map(|s| (s, w))
    }

    #[test]
    fn table_separators_comments_and_header_forms() {
        let t = PointsTable::parse(TABLE).unwrap();
        assert_eq!(t.columns, ["point", "sphere", "atom", "x", "y", "z", "q", "switch"]);
        assert_eq!(t.len(), 5);
        assert_eq!(t.numbers(t.column("q").unwrap()).unwrap(), [0.5, -0.25, 0.0, 0.1, 0.1]);
        assert_eq!(t.column("X"), Some(3), "case-insensitive when there is no exact match");
        assert_eq!(t.line(0), 2);

        let blanks = PointsTable::parse("\n# made by hand\n  x   y  z  w\n\n 1 2 3 4\r\n# note\n5 6 7 8\n").unwrap();
        assert_eq!(blanks.columns, ["x", "y", "z", "w"]);
        assert_eq!(blanks.numbers(3).unwrap(), [4.0, 8.0]);
        assert_eq!(blanks.line(1), 7);

        let hashed = PointsTable::parse("# x y z\n1 2 3\n4 5 6\n").unwrap();
        assert_eq!(hashed.columns, ["x", "y", "z"]);
        assert_eq!(hashed.len(), 2);

        let csv = PointsTable::parse("x, y, z\n1,2,3\n").unwrap();
        assert_eq!(csv.columns, ["x", "y", "z"]);
        assert_eq!(csv.numbers(2).unwrap(), [3.0]);

        // an empty tab field keeps its place
        let gaps = PointsTable::parse("x\ty\tz\tnote\n1\t2\t3\t\n").unwrap();
        assert_eq!(gaps.text(3).collect::<Vec<_>>(), [""]);
    }

    #[test]
    fn table_errors_name_the_line() {
        assert!(PointsTable::parse("").unwrap_err().contains("empty"));
        assert!(PointsTable::parse("# only a comment\n").unwrap_err().contains("empty"));
        assert!(PointsTable::parse("1 2 3\n4 5 6\n").unwrap_err().contains("only numbers"));
        let e = PointsTable::parse("x y z\n1 2 3\n4 5\n").unwrap_err();
        assert!(e.contains("line 3") && e.contains("2 fields") && e.contains("3 columns"), "{}", e);
        let t = PointsTable::parse("x y z\n1 2 3\n4 oops 6\n").unwrap();
        let e = t.numbers(1).unwrap_err();
        assert!(e.contains("line 3") && e.contains("'oops'") && e.contains("'y'"), "{}", e);
        let t = PointsTable::parse("x y z\n1 nan 3\n").unwrap();
        assert!(t.numbers(1).is_err(), "non-finite numbers are refused");
    }

    #[test]
    fn surface_from_a_table_with_atoms_as_sphere_centres() {
        let atoms = [V3::zeros()];
        let mut o = opts();
        o.value = Some("q".into());
        o.fade = Some("switch".into());
        o.marks = vec!["8,10-11".parse().unwrap()];
        let (s, w) = build(TABLE, &o, &atoms).unwrap();
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(s.ids, [7, 8, 9, 10, 11]);
        assert_eq!(s.group_column.as_deref(), Some("atom"));
        assert_eq!(s.group_count, 1);
        assert_eq!(s.mesh, MeshKind::Hull);
        // normals point away from the atom
        assert_eq!(s.normals[0], V3::x());
        assert_eq!(s.normals[3], -V3::x());
        assert_eq!(s.largest_value(), Some(0.5));
        assert_eq!(s.value_range(), Some([-0.25, 0.5]));
        assert_eq!(s.fades.as_deref(), Some(&[1.0, 0.5, 0.0, 1.0, 1.0][..]));
        assert_eq!(s.marked, [false, true, false, true, true]);
        // five points of an octahedron: the four in the plane around the fifth
        assert!(s.sticks.contains(&(0, 2)) && s.sticks.contains(&(1, 2)));
        assert!(!s.sticks.contains(&(0, 3)), "opposite points are not joined");
    }

    #[test]
    fn group_column_rules() {
        let atoms = [V3::zeros()];
        // default: atom; explicit: sphere (fitted centre); none: by distance
        let (s, _) = build(TABLE, &opts(), &atoms).unwrap();
        assert_eq!(s.group_column.as_deref(), Some("atom"));
        let mut o = opts();
        o.group = Some("sphere".into());
        let (s, _) = build(TABLE, &o, &atoms).unwrap();
        assert_eq!(s.group_column.as_deref(), Some("sphere"));
        assert!((s.normals[0] - V3::x()).norm() < 1e-9, "the fitted centre is the origin");
        o.group = Some("none".into());
        let (s, _) = build(TABLE, &o, &atoms).unwrap();
        assert_eq!((s.group_column.as_deref(), s.group_count, s.mesh), (None, 0, MeshKind::Distance));
        assert!(s.groups.is_none());
        // without atom: sphere; without both: no groups
        let no_atom = TABLE.replace("\tatom\t", "\tatm\t");
        let (s, _) = build(&no_atom, &opts(), &atoms).unwrap();
        assert_eq!(s.group_column.as_deref(), Some("sphere"));
        let bare = "x y z\n1 0 0\n0 1 0\n0 0 1\n";
        let (s, _) = build(bare, &opts(), &atoms).unwrap();
        assert_eq!(s.group_column, None);
        assert_eq!(s.ids, [1, 2, 3], "row numbers without a point column");
        // wire off
        o = opts();
        o.wire = false;
        let (s, _) = build(TABLE, &o, &atoms).unwrap();
        assert!(s.sticks.is_empty());
        assert_eq!(s.mesh, MeshKind::Off);
    }

    #[test]
    fn errors_and_warnings_of_a_surface() {
        let atoms = [V3::zeros()];
        let usage = |r: Result<(Surface, Vec<String>), HeadlessError>| match r {
            Err(HeadlessError::Usage(m)) => m,
            other => panic!("expected a usage error, got {:?}", other.map(|x| x.1)),
        };
        // no z column
        let m = usage(build("x y w\n1 2 3\n", &opts(), &atoms));
        assert!(m.contains("no column 'z'") && m.contains("x, y, w"), "{}", m);
        // unknown value / fade / group column
        let mut o = opts();
        o.value = Some("charge".into());
        let m = usage(build(TABLE, &o, &atoms));
        assert!(m.contains("--surface-value charge") && m.contains("switch"), "{}", m);
        o = opts();
        o.fade = Some("w".into());
        assert!(usage(build(TABLE, &o, &atoms)).contains("--surface-fade w"));
        o = opts();
        o.group = Some("ball".into());
        assert!(usage(build(TABLE, &o, &atoms)).contains("--surface-group ball"));
        // an atom number that the structure does not have
        let m = usage(build(&TABLE.replace("11\t1\t1\t", "11\t1\t4\t"), &opts(), &atoms));
        assert!(m.contains("'4'") && m.contains("1 atoms") && m.contains("--surface-group"), "{}", m);
        // a mark that is not a point
        o = opts();
        o.marks = vec!["3".parse().unwrap()];
        let m = usage(build(TABLE, &o, &atoms));
        assert!(m.contains("point 3 not found") && m.contains("7 to 11"), "{}", m);
        // a mark for another input is ignored
        o.marks = vec!["3@2".parse().unwrap()];
        assert!(build(TABLE, &o, &atoms).is_ok());
        // no points; a bad number
        assert!(matches!(build("x y z\n", &opts(), &atoms), Err(HeadlessError::Failure(_))));
        assert!(matches!(build("x y z\n1 2 q\n", &opts(), &atoms), Err(HeadlessError::Failure(_))));

        // points that are not on a sphere about their atom: a warning about the frame
        let (_, w) = build(TABLE, &opts(), &[V3::new(0.4, 0.0, 0.0)]).unwrap();
        assert!(w.len() == 1 && w[0].contains("not on a sphere") && w[0].contains("frame"), "{:?}", w);
        // fade values outside 0..1 are clamped, with a warning
        o = opts();
        o.fade = Some("q".into());
        let (s, w) = build(TABLE, &o, &atoms).unwrap();
        assert_eq!(s.fades.as_deref(), Some(&[0.5, 0.0, 0.0, 0.1, 0.1][..]));
        assert!(w[0].contains("1 of 5"), "{:?}", w);
    }

    #[test]
    fn options_are_checked_against_the_inputs() {
        let file = |path: &str, inputs: Option<Vec<usize>>| SurfaceFileSpec { path: path.into(), inputs };
        let usage = |o: &SurfaceOptions, n: usize| o.validate(n).unwrap_err().message().to_string();
        assert!(SurfaceOptions::default().validate(1).is_ok());
        // an option without a surface
        let o = SurfaceOptions { value: Some("q".into()), ..Default::default() };
        assert!(usage(&o, 1).contains("--surface-value needs a surface"));
        let o = SurfaceOptions { wire: false, ..Default::default() };
        assert!(usage(&o, 1).contains("--surface-wire needs a surface"));
        // input out of range; two files for one input
        let o = SurfaceOptions { files: vec![file("a", Some(vec![3]))], ..Default::default() };
        assert!(usage(&o, 2).contains("input 3 out of range"));
        let o = SurfaceOptions { files: vec![file("a", Some(vec![1])), file("b", Some(vec![1, 2]))], ..Default::default() };
        assert!(usage(&o, 2).contains("two surfaces"));
        let o = SurfaceOptions { files: vec![file("a", None), file("b", None)], ..Default::default() };
        assert!(usage(&o, 2).contains("twice"));
        // a file for one input and a general one: the specific one wins
        let o = SurfaceOptions { files: vec![file("all", None), file("two", Some(vec![2]))], ..Default::default() };
        assert!(o.validate(2).is_ok());
        assert_eq!(o.file_for(1).unwrap().path, "all");
        assert_eq!(o.file_for(2).unwrap().path, "two");
        let o = SurfaceOptions { files: vec![file("two", Some(vec![2]))], ..Default::default() };
        assert!(o.file_for(1).is_none());
        // value-max
        let o = SurfaceOptions { files: vec![file("a", None)], value_max: Some(0.1), ..Default::default() };
        assert!(usage(&o, 1).contains("needs --surface-value"));
        let o = SurfaceOptions { files: vec![file("a", None)], value: Some("q".into()), value_max: Some(0.0), ..Default::default() };
        assert!(usage(&o, 1).contains("> 0"));
    }

    #[test]
    fn style_items_are_applied_and_checked() {
        let mut s = SurfaceStyle::dark();
        let items = |v: &[(&str, &str)]| v.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect::<Vec<_>>();
        apply_style(&mut s, &items(&[("wire_opacity", "0.25"), ("positive_color", "#102030"), ("mark_color", "1/2/3")])).unwrap();
        assert_eq!(s.wire_opacity, 0.25);
        assert_eq!(s.positive_color, crate::render::color::Color::new(16, 32, 48));
        assert_eq!(s.mark_color, crate::render::color::Color::new(1, 2, 3));
        let e = apply_style(&mut s, &items(&[("wire_colour", "#102030")])).unwrap_err();
        assert!(matches!(e, HeadlessError::Usage(_)) && e.message().contains("unknown key 'wire_colour'"), "{}", e);
        assert!(e.message().contains("wire_color") && e.message().contains("back_opacity"));
        assert!(apply_style(&mut s, &items(&[("dot_opacity", "2")])).unwrap_err().message().contains("0 to 1"));
        assert!(apply_style(&mut s, &items(&[("dot_opacity", "x")])).unwrap_err().message().contains("not a number"));
        assert!(apply_style(&mut s, &items(&[("wire_color", "blue")])).unwrap_err().message().contains("#rrggbb"));
    }

    #[test]
    fn the_cloud_follows_the_view_of_the_atoms() {
        let atoms = [V3::new(0.5, 0.0, 0.0), V3::new(-0.5, 0.0, 0.0)];
        let mut o = opts();
        o.group = Some("none".into());
        o.value = Some("q".into());
        let (s, _) = build(TABLE, &o, &atoms).unwrap();
        // a quarter turn about z, and an origin that is not the origin of the file
        let m = orient::axis_rotation(super::super::syntax::Axis::Z, 90.0);
        let centre = V3::new(1.0, 1.0, 1.0);
        let cloud = s.cloud(&m, &centre, Some(2.0), SurfaceSide::Front);
        for (k, p) in s.positions.iter().enumerate() {
            let expected = orient::camera_to_renderer(m * (p - centre));
            assert!((cloud.points[k].position - expected).norm() < 1e-12);
        }
        assert_eq!(cloud.value_scale, Some(2.0));
        assert_eq!(cloud.side, SurfaceSide::Front);
        assert_eq!(cloud.points[1].value, Some(-0.25));
        assert_eq!(cloud.sticks, s.sticks);
        // without values the cloud has no scale
        let (plain, _) = build(TABLE, &opts(), &[V3::zeros()]).unwrap();
        assert_eq!(plain.cloud(&m, &centre, Some(2.0), SurfaceSide::Both).value_scale, None);
    }
}

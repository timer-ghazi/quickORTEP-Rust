//! Parsers for the small argument syntaxes of `quickortep render` / `info`:
//! frame specs (`12`, `first`, `last`, `min`, `max`), `file@SPEC` inputs,
//! atom lists (`1,4-7,12`), bonds (`I-J[:KIND]`), rotations (`x:30,y:-15`),
//! sizes (`WxH`), view matrices, output path templates (`{n}`, `{name}`,
//! `{frame}`), and the surface options (`FILE[@N]`, point lists, `KEY=VALUE`
//! style items, colours).
//!
//! Every parser returns `Err(String)` with a message that says what was
//! wrong and what would be accepted. All atom and frame numbers are 1-based.

use std::path::Path;

/// Which frame of an input to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameSpec {
    /// 1-based frame number.
    Number(usize),
    First,
    Last,
    /// Lowest-energy frame.
    Min,
    /// Highest-energy frame.
    Max,
}

impl std::str::FromStr for FrameSpec {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        parse_frame_spec(s)
    }
}

pub fn parse_frame_spec(s: &str) -> Result<FrameSpec, String> {
    let t = s.trim();
    match t.to_ascii_lowercase().as_str() {
        "first" => return Ok(FrameSpec::First),
        "last" => return Ok(FrameSpec::Last),
        "min" => return Ok(FrameSpec::Min),
        "max" => return Ok(FrameSpec::Max),
        _ => {}
    }
    match t.parse::<usize>() {
        Ok(0) => Err("frame numbers are 1-based; got 0 (use 1 or first for the first frame)".into()),
        Ok(n) => Ok(FrameSpec::Number(n)),
        Err(_) => Err(format!(
            "invalid frame '{}': expected a 1-based frame number or first, last, min, max",
            s
        )),
    }
}

/// An input argument: a path with an optional `@SPEC` frame suffix.
#[derive(Debug, Clone, PartialEq)]
pub struct InputSpec {
    pub path: String,
    pub frame: Option<FrameSpec>,
}

/// Split `file@SPEC` at the last `@`. If the whole argument is an existing
/// file it is the path. Otherwise a suffix that parses as a frame spec is
/// the frame; a suffix that does not is an error if the part before `@` is
/// an existing file (`irc.xyz@0`), and part of the path otherwise.
pub fn split_input(arg: &str) -> Result<InputSpec, String> {
    let whole = InputSpec { path: arg.to_string(), frame: None };
    let Some(pos) = arg.rfind('@') else { return Ok(whole) };
    let (path, spec) = (&arg[..pos], &arg[pos + 1..]);
    if path.is_empty() || Path::new(arg).exists() {
        return Ok(whole);
    }
    match parse_frame_spec(spec) {
        Ok(frame) => Ok(InputSpec { path: path.to_string(), frame: Some(frame) }),
        Err(e) if Path::new(path).is_file() => Err(format!("'{}': {}", arg, e)),
        Err(_) => Ok(whole),
    }
}

/// `@N[,M...]` after a file or a list: 1-based input positions.
fn parse_input_positions(s: &str) -> Result<Vec<usize>, String> {
    if s.trim().is_empty() {
        return Err("nothing after @ (expected @N or @N,M,... with 1-based input positions)".into());
    }
    let mut out = Vec::new();
    for tok in s.split(',') {
        match tok.trim().parse::<usize>() {
            Ok(0) => return Err("input positions after @ are 1-based; got 0".into()),
            Ok(n) => {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
            Err(_) => {
                return Err(format!(
                    "'{}' after @ is not an input position (expected @N or @N,M,... with 1-based input positions)",
                    tok.trim()
                ))
            }
        }
    }
    Ok(out)
}

/// A `--surface FILE[@N]` argument: a points file for input N (`@1,3` for
/// several), or for every input without `@`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceFileSpec {
    pub path: String,
    /// 1-based positions of the inputs it belongs to; `None`: every input.
    pub inputs: Option<Vec<usize>>,
}

impl SurfaceFileSpec {
    pub fn applies_to(&self, position: usize) -> bool {
        self.inputs.as_ref().is_none_or(|l| l.contains(&position))
    }
}

/// Split `FILE@N` at the last `@`, by the rule of `split_input`: an argument
/// that names an existing file as a whole is the path; otherwise a suffix
/// that is a list of input positions is taken off; a suffix that is not is
/// an error if the part before `@` is an existing file, and part of the path
/// otherwise.
pub fn split_surface(arg: &str) -> Result<SurfaceFileSpec, String> {
    let whole = SurfaceFileSpec { path: arg.to_string(), inputs: None };
    if arg.trim().is_empty() {
        return Err("empty surface file name".into());
    }
    let Some(pos) = arg.rfind('@') else { return Ok(whole) };
    let (path, suffix) = (&arg[..pos], &arg[pos + 1..]);
    if path.is_empty() || Path::new(arg).exists() {
        return Ok(whole);
    }
    match parse_input_positions(suffix) {
        Ok(inputs) => Ok(SurfaceFileSpec { path: path.to_string(), inputs: Some(inputs) }),
        Err(e) if Path::new(path).is_file() => Err(format!("'{}': {}", arg, e)),
        Err(_) => Ok(whole),
    }
}

const POINT_LIST_HINT: &str =
    "expected comma-separated point numbers and ranges, optionally @N for input N, e.g. 509,1380 or 12-15@2";

/// A `--surface-mark LIST[@N]` argument: point numbers (the file's `point`
/// column, or 1-based rows) and ranges, for input N or for every input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointList {
    /// Inclusive ranges; a single number is a range of one.
    pub ranges: Vec<(u64, u64)>,
    /// 1-based positions of the inputs it applies to; `None`: every input.
    pub inputs: Option<Vec<usize>>,
}

impl PointList {
    pub fn applies_to(&self, position: usize) -> bool {
        self.inputs.as_ref().is_none_or(|l| l.contains(&position))
    }
}

impl std::str::FromStr for PointList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (body, inputs) = match s.rsplit_once('@') {
            Some((b, n)) => (b, Some(parse_input_positions(n).map_err(|e| format!("'{}': {}", s, e))?)),
            None => (s, None),
        };
        if body.trim().is_empty() {
            return Err(format!("empty point list: {}", POINT_LIST_HINT));
        }
        let number = |tok: &str| -> Result<u64, String> {
            tok.trim()
                .parse::<u64>()
                .map_err(|_| format!("'{}' is not a point number ({})", tok.trim(), POINT_LIST_HINT))
        };
        let mut ranges = Vec::new();
        for tok in body.split(',') {
            let tok = tok.trim();
            if tok.is_empty() {
                return Err(format!("empty item in point list '{}': {}", s, POINT_LIST_HINT));
            }
            let (a, b) = match tok.split_once('-') {
                Some((a, b)) => (number(a)?, number(b)?),
                None => {
                    let n = number(tok)?;
                    (n, n)
                }
            };
            if a > b {
                return Err(format!("range {}-{} is reversed; write {}-{}", a, b, b, a));
            }
            ranges.push((a, b));
        }
        Ok(PointList { ranges, inputs })
    }
}

/// A `--surface-style KEY=VALUE[,KEY=VALUE...]` argument, unchecked: the keys
/// and values are interpreted by `headless::surface::apply_style`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleItems(pub Vec<(String, String)>);

impl std::str::FromStr for StyleItems {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        const HINT: &str = "expected KEY=VALUE items separated by commas, e.g. wire_opacity=0.4,positive_color=#ff40d0";
        if s.trim().is_empty() {
            return Err(format!("empty style: {}", HINT));
        }
        let mut out = Vec::new();
        for tok in s.split(',') {
            let (k, v) = tok.split_once('=').ok_or_else(|| format!("'{}' is not KEY=VALUE ({})", tok.trim(), HINT))?;
            let (k, v) = (k.trim(), v.trim());
            if k.is_empty() || v.is_empty() {
                return Err(format!("'{}' is not KEY=VALUE ({})", tok.trim(), HINT));
            }
            // dashes are accepted for the underscores of the config keys
            out.push((k.replace('-', "_").to_ascii_lowercase(), v.to_string()));
        }
        Ok(StyleItems(out))
    }
}

/// A colour on the command line: `#rrggbb`, `rrggbb`, or `R/G/B` (0-255).
pub fn parse_color(s: &str) -> Result<crate::render::color::Color, String> {
    use crate::render::color::Color;
    let t = s.trim();
    let err = || format!("'{}' is not a colour (expected #rrggbb or R/G/B with 0-255, e.g. #ff40d0 or 255/64/208)", s);
    if t.contains('/') {
        let parts: Vec<&str> = t.split('/').collect();
        if parts.len() != 3 {
            return Err(err());
        }
        let mut rgb = [0u8; 3];
        for (k, part) in parts.iter().enumerate() {
            rgb[k] = part.trim().parse::<u8>().map_err(|_| err())?;
        }
        return Ok(Color::from_rgb(rgb));
    }
    let hex = t.strip_prefix('#').unwrap_or(t);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(err());
    }
    Color::from_hex(hex).ok_or_else(err)
}

const ATOM_LIST_HINT: &str = "expected comma-separated 1-based atom numbers and ranges, e.g. 1,4-7,12";

/// A list of 1-based atom numbers and ranges, kept as ranges: a range such as
/// `1-100000000` costs nothing until it has been checked against the number
/// of atoms of an input (`max`), and only then is it expanded (`atoms`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtomList {
    ranges: Vec<(usize, usize)>,
}

impl AtomList {
    /// A list of single atoms (1-based).
    pub fn from_atoms(atoms: &[usize]) -> Self {
        Self { ranges: atoms.iter().map(|&a| (a, a)).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// Largest atom number in the list.
    pub fn max(&self) -> Option<usize> {
        self.ranges.iter().map(|&(_, b)| b).max()
    }

    pub fn min(&self) -> Option<usize> {
        self.ranges.iter().map(|&(a, _)| a).min()
    }

    /// Append another list (repeated flags).
    pub fn extend(&mut self, other: &AtomList) {
        self.ranges.extend_from_slice(&other.ranges);
    }

    /// The atoms (1-based) in the order given, duplicates removed, ignoring
    /// numbers above `n_atoms`. Check `max()` against the input first.
    pub fn atoms(&self, n_atoms: usize) -> Vec<usize> {
        let mut seen = vec![false; n_atoms + 1];
        let mut out = Vec::new();
        for &(a, b) in &self.ranges {
            let hi = b.min(n_atoms);
            for (k, was_seen) in seen.iter_mut().enumerate().take(hi + 1).skip(a) {
                if !*was_seen {
                    *was_seen = true;
                    out.push(k);
                }
            }
        }
        out
    }
}

impl std::str::FromStr for AtomList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        parse_atom_list(s)
    }
}

/// A `--dim` / `--focus` argument, `LIST[@N]`: 1-based atom numbers and
/// ranges, for input N (`@1,3`: inputs 1 and 3) or, without `@`, for every input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAtomList {
    pub atoms: AtomList,
    /// 1-based positions of the inputs it applies to; `None`: every input.
    pub inputs: Option<Vec<usize>>,
    /// The argument as given, for messages.
    pub text: String,
}

impl InputAtomList {
    pub fn applies_to(&self, position: usize) -> bool {
        self.inputs.as_ref().is_none_or(|l| l.contains(&position))
    }
}

impl std::str::FromStr for InputAtomList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (body, inputs) = match s.rsplit_once('@') {
            Some((b, n)) => (b, Some(parse_input_positions(n).map_err(|e| format!("'{}': {}", s, e))?)),
            None => (s, None),
        };
        Ok(InputAtomList { atoms: parse_atom_list(body)?, inputs, text: s.trim().to_string() })
    }
}

fn parse_atom_number(tok: &str) -> Result<usize, String> {
    match tok.trim().parse::<usize>() {
        Ok(0) => Err("atom numbers are 1-based; got 0".into()),
        Ok(n) => Ok(n),
        Err(_) => Err(format!("'{}' is not an atom number ({})", tok.trim(), ATOM_LIST_HINT)),
    }
}

pub fn parse_atom_list(s: &str) -> Result<AtomList, String> {
    if s.trim().is_empty() {
        return Err(format!("empty atom list: {}", ATOM_LIST_HINT));
    }
    let mut ranges = Vec::new();
    for tok in s.split(',') {
        let tok = tok.trim();
        if tok.is_empty() {
            return Err(format!("empty item in atom list '{}': {}", s, ATOM_LIST_HINT));
        }
        let (a, b) = match tok.split_once('-') {
            Some((a, b)) => (parse_atom_number(a)?, parse_atom_number(b)?),
            None => {
                let n = parse_atom_number(tok)?;
                (n, n)
            }
        };
        if a > b {
            return Err(format!("range {}-{} is reversed; write {}-{}", a, b, b, a));
        }
        ranges.push((a, b));
    }
    Ok(AtomList { ranges })
}

/// `--plane I,J,K[,...]`: at least 3 different atoms, order significant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneAtoms(pub Vec<usize>);

impl std::str::FromStr for PlaneAtoms {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let mut atoms: Vec<usize> = Vec::new();
        for tok in s.split(',') {
            let a = match tok.trim().parse::<usize>() {
                Ok(0) => return Err("atom numbers are 1-based; got 0".into()),
                Ok(a) => a,
                Err(_) => {
                    return Err(format!(
                        "'{}' is not an atom number (expected I,J,K[,...], e.g. 3,7,9)",
                        tok.trim()
                    ))
                }
            };
            if atoms.contains(&a) {
                return Err(format!("atom {} is listed twice (expected I,J,K[,...] of different atoms)", a));
            }
            atoms.push(a);
        }
        if atoms.len() < 3 {
            return Err(format!(
                "a plane needs at least 3 atoms (I,J,K[,...], e.g. 3,7,9), got {}",
                atoms.len()
            ));
        }
        Ok(PlaneAtoms(atoms))
    }
}

/// Bond kind requested with `--bond I-J:KIND`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BondKindSpec {
    Covalent,
    Ts,
    Nci,
    Distance,
    /// Remove the bond.
    None,
}

/// One `I-J[:KIND][@N[,N...]]` item (1-based atoms and input positions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BondSpec {
    pub i: usize,
    pub j: usize,
    pub kind: BondKindSpec,
    /// 1-based positions of the inputs it applies to; `None`: every input.
    pub inputs: Option<Vec<usize>>,
}

impl BondSpec {
    /// Does this edit apply to the input at 1-based `position`?
    pub fn applies_to(&self, position: usize) -> bool {
        self.inputs.as_ref().is_none_or(|l| l.contains(&position))
    }
}

/// A comma-separated `--bond` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BondList(pub Vec<BondSpec>);

impl std::str::FromStr for BondList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        parse_bond_list(s).map(BondList)
    }
}

const BOND_HINT: &str = "expected I-J[:KIND][@N] with 1-based atoms, e.g. 3-7:ts or 3-7:ts@2; KIND = covalent, ts, nci, distance, none; @N limits it to input N (@1,3 for several)";

fn parse_pair(tok: &str, hint: &str) -> Result<(usize, usize), String> {
    let (a, b) = tok
        .split_once('-')
        .ok_or_else(|| format!("'{}' is not an atom pair ({})", tok, hint))?;
    let num = |x: &str| -> Result<usize, String> {
        match x.trim().parse::<usize>() {
            Ok(0) => Err(format!("'{}': atom numbers are 1-based; got 0", tok)),
            Ok(n) => Ok(n),
            Err(_) => Err(format!("'{}' is not an atom pair ({})", tok, hint)),
        }
    };
    let (i, j) = (num(a)?, num(b)?);
    if i == j {
        return Err(format!("'{}': a bond needs two different atoms", tok));
    }
    Ok((i, j))
}

fn parse_input_position(tok: &str, item: &str) -> Result<usize, String> {
    match tok.trim().parse::<usize>() {
        Ok(0) => Err(format!("'{}': input positions after @ are 1-based; got 0", item)),
        Ok(n) => Ok(n),
        Err(_) => Err(format!(
            "'{}': '{}' after @ is not an input position (expected @N or @N,M,... with 1-based input positions)",
            item,
            tok.trim()
        )),
    }
}

/// Parse a `--bond` value: comma-separated `I-J[:KIND][@N]` items. In a comma
/// list, a bare number right after an item with `@` adds an input position to
/// that item (`1-4:ts@1,3` applies to inputs 1 and 3); a bond always has a `-`.
pub fn parse_bond_list(s: &str) -> Result<Vec<BondSpec>, String> {
    if s.trim().is_empty() {
        return Err(format!("empty bond list: {}", BOND_HINT));
    }
    let mut out: Vec<BondSpec> = Vec::new();
    for tok in s.split(',') {
        let tok = tok.trim();
        if !tok.contains('-') {
            if let Some(last) = out.last_mut().filter(|b| b.inputs.is_some()) {
                let n = parse_input_position(tok, tok)?;
                last.inputs.as_mut().unwrap().push(n);
                continue;
            }
        }
        let (body, inputs) = match tok.split_once('@') {
            Some((b, n)) => (b, Some(vec![parse_input_position(n, tok)?])),
            None => (tok, None),
        };
        let (pair, kind) = match body.split_once(':') {
            Some((p, k)) => (p, Some(k)),
            None => (body, None),
        };
        let (i, j) = parse_pair(pair.trim(), BOND_HINT)?;
        let kind = match kind.map(|k| k.trim().to_ascii_lowercase()) {
            None => BondKindSpec::Covalent,
            Some(k) => match k.as_str() {
                "covalent" => BondKindSpec::Covalent,
                "ts" => BondKindSpec::Ts,
                "nci" => BondKindSpec::Nci,
                "distance" => BondKindSpec::Distance,
                "none" => BondKindSpec::None,
                other => {
                    return Err(format!(
                        "'{}': unknown bond kind '{}' (accepted: covalent, ts, nci, distance, none)",
                        tok, other
                    ))
                }
            },
        };
        out.push(BondSpec { i, j, kind, inputs });
    }
    Ok(out)
}

/// A comma-separated list of `I-J` atom pairs (`--select-bonds`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairList(pub Vec<(usize, usize)>);

impl std::str::FromStr for PairList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        const HINT: &str = "expected comma-separated I-J pairs of 1-based atoms, e.g. 1-2,5-9";
        if s.trim().is_empty() {
            return Err(format!("empty bond list: {}", HINT));
        }
        s.split(',').map(|t| parse_pair(t.trim(), HINT)).collect::<Result<Vec<_>, _>>().map(PairList)
    }
}

/// A screen axis (camera frame: x right, y up, z towards the viewer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A comma-separated `--rotate` value: `x:30,y:-15`.
#[derive(Debug, Clone, PartialEq)]
pub struct RotationList(pub Vec<(Axis, f64)>);

impl std::str::FromStr for RotationList {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        parse_rotations(s).map(RotationList)
    }
}

pub fn parse_rotations(s: &str) -> Result<Vec<(Axis, f64)>, String> {
    const HINT: &str = "expected AXIS:DEGREES items such as x:30,y:-15 (AXIS = x, y or z)";
    if s.trim().is_empty() {
        return Err(format!("empty rotation: {}", HINT));
    }
    let mut out = Vec::new();
    for tok in s.split(',') {
        let tok = tok.trim();
        let (axis, deg) = tok
            .split_once(':')
            .ok_or_else(|| format!("'{}' is not a rotation ({})", tok, HINT))?;
        let axis = match axis.trim().to_ascii_lowercase().as_str() {
            "x" => Axis::X,
            "y" => Axis::Y,
            "z" => Axis::Z,
            other => return Err(format!("'{}': unknown axis '{}' ({})", tok, other, HINT)),
        };
        let deg: f64 = deg
            .trim()
            .parse()
            .ok()
            .filter(|d: &f64| d.is_finite())
            .ok_or_else(|| format!("'{}': angle is not a number of degrees ({})", tok, HINT))?;
        out.push((axis, deg));
    }
    Ok(out)
}

/// A canvas size `WxH` in SVG user units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dims {
    pub w: u32,
    pub h: u32,
}

impl std::str::FromStr for Dims {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        parse_dims(s)
    }
}

/// Smallest and largest side of a `--fit` / `--size` canvas (px).
pub const MIN_CANVAS_SIDE: u32 = 16;
pub const MAX_CANVAS_SIDE: u32 = 20_000;

pub fn parse_dims(s: &str) -> Result<Dims, String> {
    let hint = "expected WIDTHxHEIGHT in pixels, e.g. 800x600";
    let (w, h) = s
        .trim()
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("invalid size '{}': {}", s, hint))?;
    let side = |v: &str| -> Result<u32, String> {
        match v.trim().parse::<u32>() {
            Ok(n) if (MIN_CANVAS_SIDE..=MAX_CANVAS_SIDE).contains(&n) => Ok(n),
            Ok(_) => Err(format!(
                "invalid size '{}': each side must be {} to {} pixels",
                s, MIN_CANVAS_SIDE, MAX_CANVAS_SIDE
            )),
            Err(_) => Err(format!("invalid size '{}': {}", s, hint)),
        }
    };
    Ok(Dims { w: side(w)?, h: side(h)? })
}

/// Nine numbers, row-major (`camera = M * (r - centre)`). Whether it is a
/// proper rotation is checked by `orient::check_proper_rotation`.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewMatrix(pub [f64; 9]);

impl std::str::FromStr for ViewMatrix {
    type Err = String;
    /// Nine numbers separated by commas, whitespace and/or brackets, so both
    /// `1,0,0,0,1,0,0,0,1` and the summary's `[[1.0, 0.0, 0.0], [...], [...]]`
    /// are accepted.
    fn from_str(s: &str) -> Result<Self, String> {
        let vals: Vec<&str> = s
            .split(|c: char| c == ',' || c == '[' || c == ']' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect();
        if vals.len() != 9 {
            return Err(format!(
                "expected 9 numbers (a row-major 3x3 rotation, separated by commas, spaces or brackets; the summary's view_matrix can be pasted as is, quoted), got {}",
                vals.len()
            ));
        }
        let mut m = [0.0; 9];
        for (k, v) in vals.iter().enumerate() {
            m[k] = v
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("element {} ('{}') is not a number", k + 1, v))?;
        }
        Ok(ViewMatrix(m))
    }
}

/// `--labels` value: all drawn atoms, or a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelSel {
    All,
    List(AtomList),
}

impl std::str::FromStr for LabelSel {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        if s.trim().eq_ignore_ascii_case("all") {
            Ok(LabelSel::All)
        } else {
            parse_atom_list(s)
                .map(LabelSel::List)
                .map_err(|e| format!("{} (or 'all')", e))
        }
    }
}

/// Output format, from the file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Svg,
    Png,
}

impl OutputFormat {
    pub fn name(self) -> &'static str {
        match self {
            OutputFormat::Svg => "svg",
            OutputFormat::Png => "png",
        }
    }
}

pub fn output_format(path: &str) -> Result<OutputFormat, String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("svg") => Ok(OutputFormat::Svg),
        Some("png") => Ok(OutputFormat::Png),
        _ => Err(format!(
            "-o {}: cannot tell the format from the extension (use .svg or .png)",
            path
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    N,
    Name,
    Frame,
}

/// An output path with optional `{n}`, `{name}`, `{frame}` placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputTemplate {
    raw: String,
    parts: Vec<Part>,
}

impl OutputTemplate {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut rest = raw;
        let mut text = String::new();
        while let Some(open) = rest.find(['{', '}']) {
            text.push_str(&rest[..open]);
            if rest[open..].starts_with('}') {
                return Err(format!(
                    "'{}': unmatched '}}' (placeholders are {{n}}, {{name}}, {{frame}})",
                    raw
                ));
            }
            let close = rest[open..].find('}').ok_or_else(|| {
                format!("'{}': unmatched '{{' (placeholders are {{n}}, {{name}}, {{frame}})", raw)
            })? + open;
            let part = match &rest[open + 1..close] {
                "n" => Part::N,
                "name" => Part::Name,
                "frame" => Part::Frame,
                other => {
                    return Err(format!(
                        "'{}': unknown placeholder {{{}}} (available: {{n}}, {{name}}, {{frame}})",
                        raw, other
                    ))
                }
            };
            if !text.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut text)));
            }
            parts.push(part);
            rest = &rest[close + 1..];
        }
        text.push_str(rest);
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        if raw.trim().is_empty() {
            return Err("empty output path".into());
        }
        Ok(Self { raw: raw.to_string(), parts })
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Expand with the 1-based input position `n`, the input file stem and
    /// the 1-based frame number.
    pub fn expand(&self, n: usize, name: &str, frame: usize) -> String {
        let mut s = String::new();
        for p in &self.parts {
            match p {
                Part::Text(t) => s.push_str(t),
                Part::N => s.push_str(&n.to_string()),
                Part::Name => s.push_str(name),
                Part::Frame => s.push_str(&frame.to_string()),
            }
        }
        s
    }
}

impl std::str::FromStr for OutputTemplate {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        OutputTemplate::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_spec_keywords_and_numbers() {
        assert_eq!(parse_frame_spec("first"), Ok(FrameSpec::First));
        assert_eq!(parse_frame_spec("LAST"), Ok(FrameSpec::Last));
        assert_eq!(parse_frame_spec("min"), Ok(FrameSpec::Min));
        assert_eq!(parse_frame_spec("max"), Ok(FrameSpec::Max));
        assert_eq!(parse_frame_spec("12"), Ok(FrameSpec::Number(12)));
    }

    #[test]
    fn frame_spec_errors() {
        let e = parse_frame_spec("0").unwrap_err();
        assert!(e.contains("1-based"), "{}", e);
        let e = parse_frame_spec("middle").unwrap_err();
        assert!(e.contains("first, last, min, max"), "{}", e);
        assert!(parse_frame_spec("-1").is_err());
        assert!(parse_frame_spec("").is_err());
    }

    #[test]
    fn split_input_with_and_without_spec() {
        assert_eq!(
            split_input("irc.xyz@max"),
            Ok(InputSpec { path: "irc.xyz".into(), frame: Some(FrameSpec::Max) })
        );
        assert_eq!(
            split_input("irc.xyz@12"),
            Ok(InputSpec { path: "irc.xyz".into(), frame: Some(FrameSpec::Number(12)) })
        );
        assert_eq!(split_input("irc.xyz"), Ok(InputSpec { path: "irc.xyz".into(), frame: None }));
        // '@' not followed by a frame spec: part of the file name
        assert_eq!(split_input("a@b.xyz"), Ok(InputSpec { path: "a@b.xyz".into(), frame: None }));
        // last '@' wins
        assert_eq!(
            split_input("dir@x/irc.xyz@first"),
            Ok(InputSpec { path: "dir@x/irc.xyz".into(), frame: Some(FrameSpec::First) })
        );
    }

    #[test]
    fn split_input_bad_spec_on_existing_file() {
        let file = format!("{}/test_data/water.xyz", env!("CARGO_MANIFEST_DIR"));
        let e = split_input(&format!("{}@0", file)).unwrap_err();
        assert!(e.contains("1-based"), "{}", e);
        let e = split_input(&format!("{}@middle", file)).unwrap_err();
        assert!(e.contains("first, last, min, max"), "{}", e);
    }

    #[test]
    fn surface_file_with_and_without_inputs() {
        assert_eq!(split_surface("points.tsv"), Ok(SurfaceFileSpec { path: "points.tsv".into(), inputs: None }));
        assert_eq!(
            split_surface("run/points.tsv@2"),
            Ok(SurfaceFileSpec { path: "run/points.tsv".into(), inputs: Some(vec![2]) })
        );
        assert_eq!(split_surface("p.tsv@1,3").unwrap().inputs, Some(vec![1, 3]));
        let s = split_surface("p.tsv@1,3").unwrap();
        assert!(s.applies_to(3) && !s.applies_to(2));
        assert!(split_surface("p.tsv").unwrap().applies_to(7));
        // '@' not followed by input positions: part of the file name
        assert_eq!(split_surface("a@b.tsv").unwrap().path, "a@b.tsv");
        assert!(split_surface("").is_err());
        // a bad suffix on a file that exists is an error
        let file = format!("{}/test_data/water.xyz", env!("CARGO_MANIFEST_DIR"));
        assert!(split_surface(&format!("{}@0", file)).unwrap_err().contains("1-based"));
        assert!(split_surface(&format!("{}@x", file)).unwrap_err().contains("not an input position"));
    }

    #[test]
    fn point_lists() {
        let l: PointList = "509,1380,469".parse().unwrap();
        assert_eq!(l, PointList { ranges: vec![(509, 509), (1380, 1380), (469, 469)], inputs: None });
        let l: PointList = "12-15, 20@2".parse().unwrap();
        assert_eq!(l, PointList { ranges: vec![(12, 15), (20, 20)], inputs: Some(vec![2]) });
        assert!(l.applies_to(2) && !l.applies_to(1));
        assert_eq!("7@1,2".parse::<PointList>().unwrap().inputs, Some(vec![1, 2]));
        assert!("".parse::<PointList>().unwrap_err().contains("empty point list"));
        assert!("5-2".parse::<PointList>().unwrap_err().contains("write 2-5"));
        assert!("a".parse::<PointList>().unwrap_err().contains("not a point number"));
        assert!("1,,2".parse::<PointList>().unwrap_err().contains("empty item"));
        assert!("3@0".parse::<PointList>().unwrap_err().contains("1-based"));
        assert!("3@".parse::<PointList>().unwrap_err().contains("nothing after @"));
    }

    #[test]
    fn style_items_and_colours() {
        let s: StyleItems = "wire_opacity=0.4, positive-color=#FF40D0".parse().unwrap();
        assert_eq!(
            s.0,
            vec![("wire_opacity".to_string(), "0.4".to_string()), ("positive_color".to_string(), "#FF40D0".to_string())]
        );
        assert!("wire_opacity".parse::<StyleItems>().unwrap_err().contains("KEY=VALUE"));
        assert!("=3".parse::<StyleItems>().is_err());
        assert!("".parse::<StyleItems>().is_err());
        use crate::render::color::Color;
        assert_eq!(parse_color("#ff40d0"), Ok(Color::new(255, 64, 208)));
        assert_eq!(parse_color("FF40D0"), Ok(Color::new(255, 64, 208)));
        assert_eq!(parse_color("255/64/208"), Ok(Color::new(255, 64, 208)));
        for bad in ["red", "#ff40d", "#gg0000", "256/0/0", "1/2", "1/2/3/4", "+f40d00"] {
            assert!(parse_color(bad).unwrap_err().contains("#rrggbb"), "{}", bad);
        }
    }

    #[test]
    fn atom_list_numbers_and_ranges() {
        let atoms = |s: &str| parse_atom_list(s).map(|l| l.atoms(100));
        assert_eq!(atoms("1,4-7,12"), Ok(vec![1, 4, 5, 6, 7, 12]));
        assert_eq!(atoms(" 3 , 1 "), Ok(vec![3, 1]));
        assert_eq!(atoms("2-2"), Ok(vec![2]));
        // duplicates removed, order of first appearance kept
        assert_eq!(atoms("3,1-4"), Ok(vec![3, 1, 2, 4]));
        assert_eq!(parse_atom_list("3,1-4").unwrap().max(), Some(4));
    }

    #[test]
    fn atom_list_errors() {
        assert!(parse_atom_list("").unwrap_err().contains("e.g. 1,4-7,12"));
        assert!(parse_atom_list("0").unwrap_err().contains("1-based"));
        assert!(parse_atom_list("7-4").unwrap_err().contains("write 4-7"));
        assert!(parse_atom_list("1,,2").unwrap_err().contains("empty item"));
        assert!(parse_atom_list("C4").unwrap_err().contains("not an atom number"));
        assert!(parse_atom_list("1-").is_err());
    }

    #[test]
    fn huge_ranges_are_not_expanded_by_parsing() {
        let l = parse_atom_list("1-100000000,5,2-3000000000").unwrap();
        assert_eq!(l.max(), Some(3_000_000_000));
        // expansion is bounded by the number of atoms
        assert_eq!(l.atoms(3), vec![1, 2, 3]);
    }

    #[test]
    fn plane_atoms() {
        assert_eq!("3,7,9".parse::<PlaneAtoms>(), Ok(PlaneAtoms(vec![3, 7, 9])));
        assert_eq!("9,3,7,1".parse::<PlaneAtoms>(), Ok(PlaneAtoms(vec![9, 3, 7, 1])));
        assert!("3,7".parse::<PlaneAtoms>().unwrap_err().contains("at least 3"));
        assert!("3,7,3".parse::<PlaneAtoms>().unwrap_err().contains("listed twice"));
        assert!("3,x,9".parse::<PlaneAtoms>().unwrap_err().contains("I,J,K"));
        assert!("0,1,2".parse::<PlaneAtoms>().unwrap_err().contains("1-based"));
    }

    #[test]
    fn bond_list_kinds() {
        assert_eq!(
            parse_bond_list("3-7:ts,1-2,4-5:none,6-8:NCI,9-10:distance,1-3:covalent"),
            Ok(vec![
                BondSpec { i: 3, j: 7, kind: BondKindSpec::Ts, inputs: None },
                BondSpec { i: 1, j: 2, kind: BondKindSpec::Covalent, inputs: None },
                BondSpec { i: 4, j: 5, kind: BondKindSpec::None, inputs: None },
                BondSpec { i: 6, j: 8, kind: BondKindSpec::Nci, inputs: None },
                BondSpec { i: 9, j: 10, kind: BondKindSpec::Distance, inputs: None },
                BondSpec { i: 1, j: 3, kind: BondKindSpec::Covalent, inputs: None },
            ])
        );
    }

    #[test]
    fn bond_list_per_input() {
        let b = parse_bond_list("1-4:ts@2,3-17:ts@2").unwrap();
        assert_eq!(b[0], BondSpec { i: 1, j: 4, kind: BondKindSpec::Ts, inputs: Some(vec![2]) });
        assert_eq!(b[1], BondSpec { i: 3, j: 17, kind: BondKindSpec::Ts, inputs: Some(vec![2]) });
        // default kind with @
        let b = parse_bond_list("1-4@3").unwrap();
        assert_eq!(b, vec![BondSpec { i: 1, j: 4, kind: BondKindSpec::Covalent, inputs: Some(vec![3]) }]);
        // several inputs, then an item for every input
        let b = parse_bond_list("1-4:ts@1,3,5-6:nci").unwrap();
        assert_eq!(b[0].inputs, Some(vec![1, 3]));
        assert_eq!(b[1], BondSpec { i: 5, j: 6, kind: BondKindSpec::Nci, inputs: None });
        assert!(b[0].applies_to(3) && !b[0].applies_to(2) && b[1].applies_to(2));
    }

    #[test]
    fn bond_list_per_input_errors() {
        assert!(parse_bond_list("1-4:ts@0").unwrap_err().contains("1-based"));
        assert!(parse_bond_list("1-4:ts@x").unwrap_err().contains("not an input position"));
        assert!(parse_bond_list("1-4:ts@").unwrap_err().contains("not an input position"));
        // a bare number without a preceding @ item is not a bond
        assert!(parse_bond_list("1-4:ts,3").unwrap_err().contains("not an atom pair"));
    }

    #[test]
    fn bond_list_errors() {
        let e = parse_bond_list("3-7:double").unwrap_err();
        assert!(e.contains("unknown bond kind 'double'") && e.contains("covalent, ts, nci, distance, none"), "{}", e);
        assert!(parse_bond_list("3").unwrap_err().contains("not an atom pair"));
        assert!(parse_bond_list("3-3").unwrap_err().contains("two different atoms"));
        assert!(parse_bond_list("0-3").unwrap_err().contains("1-based"));
        assert!(parse_bond_list("a-b").is_err());
        assert!(parse_bond_list("").is_err());
    }

    #[test]
    fn pair_list() {
        assert_eq!("1-2, 5-9".parse::<PairList>(), Ok(PairList(vec![(1, 2), (5, 9)])));
        assert!("1-2:ts".parse::<PairList>().is_err());
        assert!("4".parse::<PairList>().is_err());
    }

    #[test]
    fn rotations() {
        assert_eq!(
            parse_rotations("x:30,y:-15, Z:90.5"),
            Ok(vec![(Axis::X, 30.0), (Axis::Y, -15.0), (Axis::Z, 90.5)])
        );
        assert!(parse_rotations("w:30").unwrap_err().contains("unknown axis"));
        assert!(parse_rotations("x30").unwrap_err().contains("not a rotation"));
        assert!(parse_rotations("x:abc").unwrap_err().contains("not a number"));
        assert!(parse_rotations("x:inf").is_err());
        assert!(parse_rotations("").is_err());
    }

    #[test]
    fn dims() {
        assert_eq!(parse_dims("800x600"), Ok(Dims { w: 800, h: 600 }));
        assert_eq!(parse_dims("64X32"), Ok(Dims { w: 64, h: 32 }));
        assert_eq!(parse_dims("16x20000"), Ok(Dims { w: 16, h: 20000 }));
        assert!(parse_dims("800").unwrap_err().contains("WIDTHxHEIGHT"));
        assert!(parse_dims("0x100").unwrap_err().contains("16 to 20000"));
        assert!(parse_dims("15x100").unwrap_err().contains("16 to 20000"));
        assert!(parse_dims("100x20001").unwrap_err().contains("16 to 20000"));
        assert!(parse_dims("10x-1").is_err());
        assert!(parse_dims("axb").is_err());
    }

    #[test]
    fn view_matrix() {
        let m: ViewMatrix = "1,0,0,0,1,0,0,0,1".parse().unwrap();
        assert_eq!(m.0, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert!("1,0,0".parse::<ViewMatrix>().unwrap_err().contains("expected 9"));
        // the summary's JSON form, pasted as is
        let json = "[\n  [0.5, -0.25, 0.0],\n  [1e-3, 1.0, -0.0],\n  [0.0, 0.0, 1.0]\n]";
        assert_eq!(json.parse::<ViewMatrix>().unwrap().0, [0.5, -0.25, 0.0, 1e-3, 1.0, -0.0, 0.0, 0.0, 1.0]);
        assert_eq!("1 0 0  0 1 0  0 0 1".parse::<ViewMatrix>().unwrap().0[4], 1.0);
        assert!("[[1,0,0],[0,1,0]]".parse::<ViewMatrix>().unwrap_err().contains("got 6"));
        assert!("1,0,0,0,1,0,0,0,x".parse::<ViewMatrix>().unwrap_err().contains("element 9"));
    }

    #[test]
    fn labels() {
        assert_eq!("all".parse::<LabelSel>(), Ok(LabelSel::All));
        match "1-3".parse::<LabelSel>() {
            Ok(LabelSel::List(l)) => assert_eq!(l.atoms(10), vec![1, 2, 3]),
            other => panic!("{:?}", other),
        }
        assert!("foo".parse::<LabelSel>().unwrap_err().contains("or 'all'"));
    }

    #[test]
    fn output_formats() {
        assert_eq!(output_format("a/b.svg"), Ok(OutputFormat::Svg));
        assert_eq!(output_format("B.PNG"), Ok(OutputFormat::Png));
        assert!(output_format("fig.pdf").unwrap_err().contains(".svg or .png"));
        assert!(output_format("fig").is_err());
    }

    #[test]
    fn output_template_expand() {
        let t = OutputTemplate::parse("out/{name}_{n}_f{frame}.svg").unwrap();
        assert_eq!(t.expand(2, "irc", 85), "out/irc_2_f85.svg");
        let t = OutputTemplate::parse("fig.png").unwrap();
        assert_eq!(t.expand(1, "x", 1), "fig.png");
        let t = OutputTemplate::parse("f{frame}.svg").unwrap();
        assert_eq!(t.expand(3, "x", 187), "f187.svg");
    }

    #[test]
    fn output_template_errors() {
        assert!(OutputTemplate::parse("a{m}.svg").unwrap_err().contains("unknown placeholder {m}"));
        assert!(OutputTemplate::parse("a{n.svg").unwrap_err().contains("unmatched '{'"));
        assert!(OutputTemplate::parse("a}n.svg").unwrap_err().contains("unmatched '}'"));
        assert!(OutputTemplate::parse("").is_err());
    }
}

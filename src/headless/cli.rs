//! Command-line front end of the headless mode (clap). `main.rs` sends the
//! arguments here when the first one is `render`, `info`, `--help`, `-h`,
//! `--version` or `-V`; everything else opens the interactive viewer.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::render::effects::Effects3DMode;
use crate::render::surface::{SurfaceSide, SurfaceStyle};

use super::scene::{DrawOptions, Hydrogens};
use super::surface::SurfaceOptions;
use super::syntax::{
    split_input, split_surface, AtomList, BondList, Dims, FrameSpec, InputAtomList, LabelSel, OutputTemplate, PairList,
    PlaneAtoms, PointList, RotationList, StyleItems, ViewMatrix,
};
use super::{CanvasMode, ConfigChoice, HeadlessError, PngSize, RenderRequest, ThemeChoice, ViewSpec};

/// The full contract, compiled into the binary (`quickortep docs`).
pub const CONTRACT: &str = include_str!("../../docs/headless-render.md");

/// First arguments that select the headless CLI instead of the viewer.
pub fn is_headless_command(first: &str) -> bool {
    matches!(first, "render" | "info" | "docs" | "--help" | "-h" | "--version" | "-V")
}

const TOP_EXAMPLES: &str = "\
EXAMPLES:
  quickortep ts.log                                  # interactive viewer (X11)
  quickortep info ts.log                             # atoms, bonds, frames, energies, modes as JSON
  quickortep render ts.log -o ts.svg -o ts.png       # figure of the last frame
  quickortep render irc.xyz@first irc.xyz@max irc.xyz@last -o 'irc_{\x1b[0mn}.png'
  quickortep render freq.log --mode 1 -o mode1.svg   # normal mode 1 as arrows
  quickortep docs                                    # the full contract (Markdown)

Run 'quickortep render --help' for all rendering options.
Full contract (conventions, JSON shapes, exit codes): run 'quickortep docs'";

const RENDER_EXAMPLES: &str = "\
EXAMPLES:
  # SVG and PNG of the last frame: print theme, auto view, fitted in 800x800
  quickortep render ts.log -o ts.svg -o ts.png

  # three IRC points at one common scale, superposed on the TS (input 2); the TS bonds
  # are drawn as ts in input 2 only; files out/irc_1_f1.png ...
  quickortep render irc.xyz@first irc.xyz@max irc.xyz@last --ref 2 --bond 3-7:ts@2,7-12:ts@2 \
      -o 'out/irc_{\x1b[0mn}_f{frame}.png'

  # a forming bond drawn as TS, C-H hydrogens hidden, plane of atoms 3,7,9 in the screen
  quickortep render ts.xyz --bond 3-7:ts --hydrogens polar --plane 3,7,9 -o ts.svg

  # imaginary mode as arrows; sci-fi colours with fog and 3D effects; transparent PNG
  quickortep render freq.log --mode 1 --theme scifi --fog --effects both --transparent -o mode1.png

  # look up atom numbers first; check a view with labels; write pixel geometry for annotation
  quickortep info ts.xyz
  quickortep render ts.xyz --labels -o check.png
  quickortep render ts.xyz --meta ts.json -o ts.svg

  # reproduce a figure exactly: take view_matrix and scale_px_per_angstrom from a summary
  quickortep render b.xyz --view-matrix 1,0,0,0,0,-1,0,1,0 --no-align --scale 61.2 -o b.svg
  quickortep render b.xyz --view-matrix '[[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]' --no-align --scale 61.2 -o b.svg

  # a PCM cavity as a wireframe of its surface points, dots sized and coloured by the charge
  # column, faint where the switching function is small; two structures on one charge scale
  quickortep render a.xyz b.xyz --surface a_points.tsv@1 --surface b_points.tsv@2 \
      --surface-value q_tot --surface-fade switch --theme scifi -o 'cavity_{\x1b[0mn}.png'

  # a detail of it: atoms 1, 8, 9 at the centre of a 600x500 canvas, at 150 px per Angstrom
  quickortep render a.xyz --surface a_points.tsv --surface-value q_tot --surface-mark 509,1380 \
      --center-atoms 1,8,9 --size 600x500 --scale 150 -o detail.png

Inputs: .xyz/.trj (single or multi-frame), Gaussian .log/.out, ORCA .out.
SPEC (after @ or with --frame): N (1-based), first, last, min, max (lowest/highest energy).
LIST: comma-separated 1-based atom numbers and ranges, e.g. 1,4-7,12 (numbers as in 'info').
Camera: right-handed, x right, y up, z towards the viewer; the molecule is never mirrored.
stdout: one JSON summary (suppress with --quiet); stderr: diagnostics and warnings.
Exit status: 0 success, 2 usage error (bad or inconsistent arguments), 1 other failure.
Full contract (conventions, JSON shapes, exit codes): run 'quickortep docs'";

#[derive(Parser, Debug)]
#[command(
    name = "quickortep",
    version,
    about = "quickORTEP: keyboard-driven ORTEP-style molecular structure viewer, with a headless mode for figures",
    override_usage = "quickortep <FILE>                                      (interactive X11 viewer)\n       \
                      quickortep render [OPTIONS] -o <PATH> <INPUT[@SPEC]>...  (SVG/PNG without a display)\n       \
                      quickortep info [--frame SPEC] <INPUT[@SPEC]>            (describe a file as JSON)\n       \
                      quickortep docs                                          (print the full contract)",
    after_help = TOP_EXAMPLES,
    subcommand_required = true,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Render structures to SVG and/or PNG in the viewer's style, without a display
    Render(Box<RenderArgs>),
    /// Print one JSON object describing a file: frames, energies, frequencies, atoms, bonds, bond changes along a path
    Info(InfoArgs),
    /// Print the full contract of render and info (Markdown): flags, conventions, JSON shapes, exit codes
    Docs,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum ViewArg {
    /// Principal axes of the heavy atoms: longest extent horizontal, flattest direction towards the viewer
    Auto,
    /// The file's own axes: x right, y up, z towards the viewer
    File,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum HydrogensArg {
    /// Draw every hydrogen
    All,
    /// Hide hydrogens bonded only to carbon (keeps those named in --bond or in a non-covalent contact)
    Polar,
    /// Hide every hydrogen (the viewer's 'd' toggle)
    None,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum ThemeArg {
    /// White background, black outlines (the viewer's 's' SVG export)
    Print,
    Light,
    Dark,
    Scifi,
    Matrix,
    /// The [theme] table of the config file: the viewer's own look
    Config,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum EffectsArg {
    Off,
    Highlights,
    Shadows,
    Both,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum OnOffArg {
    On,
    Off,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum SideArg {
    /// Only the near side: the points the viewer sees from outside
    Front,
    /// Only the far side: the points seen through the surface
    Back,
    /// Both; the far side is drawn dimmer
    Both,
}

/// Help of `--surface-style`: the keys with their built-in values.
fn surface_style_help() -> String {
    let d = SurfaceStyle::dark();
    [
        "Colours, sizes and opacities of the surface as KEY=VALUE items, comma-separated; repeatable. The keys are those of [surface] in quickortep.toml.".to_string(),
        "Colours (#rrggbb or R/G/B; built-in values per theme): wire_color, neutral_color, positive_color, negative_color, mark_color.".to_string(),
        format!(
            "Lengths in Angstrom: wire_width={}, dot_radius={} (a dot without a value; the smallest dot), dot_max_radius={} (the dot at the value scale), dot_rim_width={} (rim in the background colour around a dot that shows a value), mark_width={}, mark_gap={}.",
            d.wire_width, d.dot_radius, d.dot_max_radius, d.dot_rim_width, d.mark_width, d.mark_gap
        ),
        format!("Lower limits in px: wire_min_width_px={}, dot_min_radius_px={}.", d.wire_min_width_px, d.dot_min_radius_px),
        format!(
            "Opacities 0-1: wire_opacity={}, dot_opacity={}, back_opacity={} (factor for the far side), fade_floor={} (factor at fade value 0).",
            d.wire_opacity, d.dot_opacity, d.back_opacity, d.fade_floor
        ),
        format!(
            "neutral_below={} (fraction of the value scale below which a dot is neutral), wire_cutoff={} (sticks longer than this many times the median stick of their sphere are left out), zoom_limit={} (px per Angstrom: in a picture drawn at a larger scale the sticks and dots keep the pixel sizes of this scale) [default: none]",
            d.neutral_below, d.wire_cutoff, d.zoom_limit
        ),
    ]
    .join(" ")
}

#[derive(Args, Debug)]
#[command(after_help = RENDER_EXAMPLES)]
struct RenderArgs {
    /// Structure files; append @SPEC to pick a frame (e.g. irc.xyz@max). The same file may be given several times
    #[arg(value_name = "INPUT[@SPEC]", required = true)]
    inputs: Vec<String>,

    /// Frame for inputs without @SPEC: N (1-based), first, last, min, max (lowest/highest energy)
    #[arg(long, value_name = "SPEC", default_value = "last")]
    frame: FrameSpec,

    // ── Output ──
    // `{\x1b[0mn}` prints as `{n}`: clap turns a literal `{n}` into a newline,
    // and the invisible reset code (stripped when not on a terminal) prevents that.
    #[arg(
        short = 'o',
        long = "output",
        value_name = "PATH",
        required = true,
        help_heading = "Output",
        help = "Output file (required, repeatable); the extension selects .svg or .png. Placeholders: {\x1b[0mn} (input position), {name} (file stem), {frame} (frame number); with several inputs the paths must come out different, e.g. fig_{\x1b[0mn}.svg or irc-{frame}.svg. Parent directories are created"
    )]
    outputs: Vec<OutputTemplate>,

    /// Also write the layout JSON (per-atom and per-bond pixel geometry); same placeholders as -o [default: not written]
    #[arg(long, value_name = "PATH", help_heading = "Output")]
    meta: Option<OutputTemplate>,

    /// PNG pixels per SVG unit
    #[arg(long, value_name = "F", default_value_t = 2.0, allow_negative_numbers = true, help_heading = "Output")]
    png_scale: f64,

    /// PNG width in pixels (1-30000), height in proportion; overrides --png-scale. A PNG side may not exceed 30000 px [default: from --png-scale]
    #[arg(long, value_name = "N", help_heading = "Output")]
    png_width: Option<u32>,

    /// No background rectangle (PNG gets an alpha channel); fog still fades towards the theme's background colour
    #[arg(long, help_heading = "Output")]
    transparent: bool,

    /// Do not print the JSON summary on stdout
    #[arg(short = 'q', long, help_heading = "Output")]
    quiet: bool,

    // ── Canvas and scale ──
    /// Default mode: the largest common scale at which every structure fits in WxH (each side 16-20000) with padding; each canvas is then cropped to its own content plus padding
    #[arg(long, value_name = "WxH", default_value = "800x800", conflicts_with_all = ["size", "scale"], help_heading = "Canvas and scale")]
    fit: Dims,

    /// Exact canvas WxH (each side 16-20000) for every output, content centred, largest common scale that fits [default: --fit mode]
    #[arg(long, value_name = "WxH", help_heading = "Canvas and scale")]
    size: Option<Dims>,

    /// Fixed scale in px per Angstrom (> 0, at most 10000) instead of fitting (keeps separate figures on one scale); canvas cropped to content, or --size [default: fitted]
    #[arg(long, value_name = "S", allow_negative_numbers = true, help_heading = "Canvas and scale")]
    scale: Option<f64>,

    /// Padding around the content, in px (SVG units), 0-5000
    #[arg(long, value_name = "PX", default_value_t = 16.0, allow_negative_numbers = true, help_heading = "Canvas and scale")]
    pad: f64,

    /// A detail: put the centroid of these atoms at the centre of the --size canvas (what does not fit is cut off); zoom in with --scale [default: the drawing is centred]
    #[arg(long, visible_alias = "centre-atoms", value_name = "LIST", requires = "size", help_heading = "Canvas and scale")]
    center_atoms: Option<AtomList>,

    // ── Orientation ──
    /// Base view of the reference structure
    #[arg(long, value_enum, value_name = "VIEW", default_value_t = ViewArg::Auto, help_heading = "Orientation")]
    view: ViewArg,

    /// Explicit rotation, row-major, camera = M * (r - centre); must be a proper rotation; overrides --view. Nine numbers separated by commas, spaces or brackets: the summary's view_matrix can be pasted as is, quoted [default: none]
    #[arg(long, value_name = "a,b,c,d,e,f,g,h,i", allow_hyphen_values = true, conflicts_with = "plane", help_heading = "Orientation")]
    view_matrix: Option<ViewMatrix>,

    /// Best plane through these atoms in the screen, I -> J pointing right, K counter-clockwise from I -> J (use --rotate y:180 for the other side); overrides --view [default: none]
    #[arg(long, value_name = "I,J,K[,...]", help_heading = "Orientation")]
    plane: Option<PlaneAtoms>,

    /// Extra rotations after the base view, in order, about the screen axes (x right, y up, z towards the viewer; positive = counter-clockwise); repeatable [default: none]
    #[arg(long, value_name = "x:DEG,y:DEG,z:DEG", allow_hyphen_values = true, help_heading = "Orientation")]
    rotate: Vec<RotationList>,

    /// Reference input (1-based position): its view is used, and inputs with the same atoms in the same order are superposed on it (Kabsch, no reflection)
    #[arg(long = "ref", value_name = "N", default_value_t = 1, help_heading = "Orientation")]
    reference: usize,

    /// Atoms used for the superposition (at least 3) [default: all atoms]
    #[arg(long, value_name = "LIST", help_heading = "Orientation")]
    align_atoms: Option<AtomList>,

    /// Do not superpose: apply the reference's view matrix to each structure's own coordinates
    #[arg(long, help_heading = "Orientation")]
    no_align: bool,

    // ── What is drawn ──
    /// Which hydrogens to draw: all; polar = hide H bonded only to carbon, except an H named in --bond or in a non-covalent contact; none
    #[arg(long, value_enum, value_name = "WHICH", default_value_t = HydrogensArg::All, help_heading = "What is drawn")]
    hydrogens: HydrogensArg,

    /// Hide these atoms and their bonds; repeatable [default: none]
    #[arg(long, value_name = "LIST", help_heading = "What is drawn")]
    hide: Vec<AtomList>,

    /// Set the bond I-J after automatic detection, in the order given. KIND: covalent (default; thick solid), ts (thinner solid, in the theme's TS colour), nci (dashed), distance (thin line), none (remove it). @N applies it to input N only (@1,3 for several; without @: every input). Comma lists, repeatable, e.g. 1-4:ts@2,3-17:ts@2 [default: none]
    #[arg(long, value_name = "I-J[:KIND][@N]", help_heading = "What is drawn")]
    bond: Vec<BondList>,

    /// Do not draw automatically detected non-covalent contacts (H-bonds, sigma-hole); --bond I-J:nci still is
    #[arg(long, help_heading = "What is drawn")]
    no_nci: bool,

    /// Displacement vectors of normal mode N (1-based); needs frequency data for the drawn frame [default: none]
    #[arg(long, value_name = "N", help_heading = "What is drawn")]
    mode: Option<usize>,

    /// Length factor for the mode arrows, magnitude in (0, 1000]: scales the arrow length only, not the arrowhead; negative reverses them. An arrow is drawn if its scaled length is at least 0.001 A
    #[arg(long, value_name = "F", default_value_t = 1.0, allow_negative_numbers = true, help_heading = "What is drawn")]
    mode_scale: f64,

    /// Atom labels in the viewer's style (C4); bare --labels = all drawn atoms [default: no labels]
    #[arg(long, value_name = "all|LIST", num_args = 0..=1, require_equals = true, default_missing_value = "all", help_heading = "What is drawn")]
    labels: Option<LabelSel>,

    /// Selection rings on these atoms, in the theme's selection colour; repeatable [default: none]
    #[arg(long, value_name = "LIST", help_heading = "What is drawn")]
    select_atoms: Vec<AtomList>,

    /// Highlight these bonds in the theme's selection colour; repeatable [default: none]
    #[arg(long, value_name = "I-J,...", help_heading = "What is drawn")]
    select_bonds: Vec<PairList>,

    /// Draw these atoms faded towards the background, with their half of each bond, their mode arrows and labels, so that the eye goes to the rest. @N applies the list to input N only (@1,3 for several; without @: every input); repeatable [default: none]
    #[arg(long, value_name = "LIST[@N]", help_heading = "What is drawn")]
    dim: Vec<InputAtomList>,

    /// Dim every atom except these, to keep the eye on them. @N as for --dim; repeatable. With --dim as well, an atom is dimmed if either flag dims it [default: none]
    #[arg(long, value_name = "LIST[@N]", help_heading = "What is drawn")]
    focus: Vec<InputAtomList>,

    // ── Style ──
    /// Colour theme; 'config' takes the whole [theme] table of the config file
    #[arg(long, value_enum, value_name = "THEME", default_value_t = ThemeArg::Print, help_heading = "Style")]
    theme: ThemeArg,

    /// Use this quickortep.toml (sizes always come from the config; colours only with --theme config) [default: ./quickortep.toml, ~/.config/quickortep/config.toml, next to the binary]
    #[arg(long, value_name = "PATH", conflicts_with = "no_config", help_heading = "Style")]
    config: Option<PathBuf>,

    /// Ignore config files; built-in defaults only
    #[arg(long, help_heading = "Style")]
    no_config: bool,

    /// Depth fog; bare --fog uses the configured density (built-in 1.0) [default: off]
    #[arg(long, value_name = "DENSITY", num_args = 0..=1, require_equals = true, help_heading = "Style")]
    fog: Option<Option<f64>>,

    /// 3D effects on atoms
    #[arg(long, value_enum, value_name = "MODE", default_value_t = EffectsArg::Off, help_heading = "Style")]
    effects: EffectsArg,

    /// How far dimmed atoms (--dim, --focus) fade towards the theme's background colour, also with --transparent: 0 = not at all, 1 = all the way. Needs --dim or --focus [default: [dim] strength of the config file, built-in 0.65]
    #[arg(long, value_name = "F", allow_negative_numbers = true, help_heading = "Style")]
    dim_strength: Option<f64>,

    // ── Surface ──
    /// Draw a surface given as a cloud of points (e.g. a PCM cavity) over the molecule: thin sticks between neighbouring points and a dot on each point, in depth order with the atoms. FILE is text with a header line of column names and one row per point, separated by tabs or blanks; it needs the columns x y z, in Angstrom, in the coordinate frame of the structure file. @N gives the file to input N (@1,3 for several; without @: every input); one file per input, repeatable [default: no surface]
    #[arg(long, value_name = "FILE[@N]", help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface: Vec<String>,

    /// Column naming the sphere a point lies on; sticks join neighbours on the same sphere. With the column 'atom' (1-based atom numbers) the sphere's centre is that atom; with another column it is fitted to the points; 'none': no spheres, neighbours are found by distance [default: atom, else sphere, else none]
    #[arg(long, value_name = "COLUMN", help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_group: Option<String>,

    /// Draw the sticks between neighbouring points (off: dots only)
    #[arg(long, value_enum, value_name = "on|off", default_value_t = OnOffArg::On, help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_wire: OnOffArg,

    /// Column shown by the dots: a dot's area is proportional to |value| and its colour gives the sign (neutral below 2% of the value scale) [default: small neutral dots]
    #[arg(long, value_name = "COLUMN", help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_value: Option<String>,

    /// The |value| drawn as the largest dot; larger values get the same dot [default: the largest |value| over all surfaces of the call, so they share one scale; reported as surface_value_scale]
    #[arg(long, value_name = "V", allow_negative_numbers = true, help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_value_max: Option<f64>,

    /// Column with values from 0 to 1 (e.g. a switching weight): points with a low value, and the sticks at them, are drawn fainter [default: no fading]
    #[arg(long, value_name = "COLUMN", help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_fade: Option<String>,

    /// Ring around these points: numbers from the file's 'point' column (1-based rows if it has none), ranges allowed, e.g. 509,1380 or 12-15@2; @N for input N only; repeatable [default: none]
    #[arg(long, value_name = "LIST[@N]", help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_mark: Vec<PointList>,

    /// Which side of the surface is drawn. A point is on the front (near side) when the viewer sees it from outside: its line of sight does not run through the inside of a sphere of the surface
    #[arg(long, value_enum, value_name = "SIDE", default_value_t = SideArg::Both, help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_side: SideArg,

    #[arg(long, value_name = "KEY=VALUE,...", help = surface_style_help(), help_heading = "Surface (a cloud of points drawn over the molecule)")]
    surface_style: Vec<StyleItems>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "EXAMPLES:\n  quickortep info calc.log\n  quickortep info irc.xyz@max          # bond_changes: bonds formed or broken along the path\n  quickortep info irc.xyz --frame first\n\nFull contract: run 'quickortep docs'"
)]
struct InfoArgs {
    /// Structure file; append @SPEC to pick the frame whose atoms and bonds are listed
    #[arg(value_name = "INPUT[@SPEC]")]
    input: String,

    /// Frame whose atoms and bonds are listed, if INPUT has no @SPEC: N (1-based), first, last, min, max
    #[arg(long, value_name = "SPEC", default_value = "last")]
    frame: FrameSpec,
}

/// `--fog 0.8` and `--labels 1-5` (space-separated values) are rewritten to
/// `--fog=0.8` / `--labels=1-5`, but only if the next word is a valid value;
/// so a bare `--fog` or `--labels` followed by an input file keeps its
/// "no value" meaning instead of swallowing the file name.
fn join_optional_values(args: Vec<OsString>) -> Vec<OsString> {
    if args.get(1).and_then(|a| a.to_str()) != Some("render") {
        return args;
    }
    let mut out = Vec::with_capacity(args.len());
    let mut it = args.into_iter().peekable();
    let mut after_dashdash = false;
    while let Some(arg) = it.next() {
        let s = arg.to_str().map(str::to_string);
        match s.as_deref() {
            Some("--") => {
                after_dashdash = true;
                out.push(arg);
            }
            Some(flag @ ("--fog" | "--labels")) if !after_dashdash => {
                let next_ok = it.peek().and_then(|n| n.to_str()).is_some_and(|n| {
                    if flag == "--fog" {
                        n.parse::<f64>().is_ok()
                    } else {
                        n.parse::<LabelSel>().is_ok()
                    }
                });
                if next_ok {
                    let value = it.next().unwrap();
                    let mut joined = OsString::from(format!("{}=", flag));
                    joined.push(value);
                    out.push(joined);
                } else {
                    out.push(arg);
                }
            }
            _ => out.push(arg),
        }
    }
    out
}

fn flatten<T: Clone, L>(lists: &[L], get: impl Fn(&L) -> &Vec<T>) -> Vec<T> {
    lists.iter().flat_map(|l| get(l).iter().cloned()).collect()
}

/// Repeated atom-list flags, in order (still unexpanded ranges).
fn merge(lists: &[AtomList]) -> AtomList {
    let mut all = AtomList::default();
    for l in lists {
        all.extend(l);
    }
    all
}

fn to_request(a: &RenderArgs) -> Result<RenderRequest, HeadlessError> {
    let inputs = a
        .inputs
        .iter()
        .map(|s| split_input(s))
        .collect::<Result<Vec<_>, _>>()
        .map_err(HeadlessError::usage)?;
    let view = if let Some(m) = &a.view_matrix {
        ViewSpec::Matrix(m.0)
    } else if let Some(p) = &a.plane {
        ViewSpec::Plane(p.0.clone())
    } else {
        match a.view {
            ViewArg::Auto => ViewSpec::Auto,
            ViewArg::File => ViewSpec::File,
        }
    };
    Ok(RenderRequest {
        inputs,
        default_frame: a.frame,
        outputs: a.outputs.clone(),
        meta: a.meta.clone(),
        png: match a.png_width {
            Some(w) => PngSize::Width(w),
            None => PngSize::Scale(a.png_scale),
        },
        transparent: a.transparent,
        canvas: match a.size {
            Some(d) => CanvasMode::Size(d),
            None => CanvasMode::Fit(a.fit),
        },
        scale: a.scale,
        pad: a.pad,
        center_atoms: a.center_atoms.clone(),
        view,
        rotations: flatten(&a.rotate, |r: &RotationList| &r.0),
        reference: a.reference,
        align_atoms: a.align_atoms.clone(),
        no_align: a.no_align,
        draw: DrawOptions {
            hydrogens: match a.hydrogens {
                HydrogensArg::All => Hydrogens::All,
                HydrogensArg::Polar => Hydrogens::Polar,
                HydrogensArg::None => Hydrogens::None,
            },
            hide: merge(&a.hide),
            bonds: flatten(&a.bond, |l: &BondList| &l.0),
            no_nci: a.no_nci,
            mode: a.mode,
            mode_scale: a.mode_scale,
            labels: a.labels.clone(),
            select_atoms: merge(&a.select_atoms),
            select_bonds: flatten(&a.select_bonds, |l: &PairList| &l.0),
            dim: a.dim.clone(),
            focus: a.focus.clone(),
        },
        theme: match a.theme {
            ThemeArg::Print => ThemeChoice::Print,
            ThemeArg::Light => ThemeChoice::Light,
            ThemeArg::Dark => ThemeChoice::Dark,
            ThemeArg::Scifi => ThemeChoice::Scifi,
            ThemeArg::Matrix => ThemeChoice::Matrix,
            ThemeArg::Config => ThemeChoice::Config,
        },
        config: if a.no_config {
            ConfigChoice::Disabled
        } else if let Some(p) = &a.config {
            ConfigChoice::File(p.clone())
        } else {
            ConfigChoice::Search
        },
        fog: a.fog,
        dim_strength: a.dim_strength,
        effects: match a.effects {
            EffectsArg::Off => Effects3DMode::Off,
            EffectsArg::Highlights => Effects3DMode::Highlights,
            EffectsArg::Shadows => Effects3DMode::Shadows,
            EffectsArg::Both => Effects3DMode::Both,
        },
        surface: SurfaceOptions {
            files: a
                .surface
                .iter()
                .map(|s| split_surface(s))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| HeadlessError::usage(format!("--surface {}", e)))?,
            group: a.surface_group.clone(),
            wire: a.surface_wire == OnOffArg::On,
            value: a.surface_value.clone(),
            value_max: a.surface_value_max,
            fade: a.surface_fade.clone(),
            marks: a.surface_mark.clone(),
            side: match a.surface_side {
                SideArg::Front => SurfaceSide::Front,
                SideArg::Back => SurfaceSide::Back,
                SideArg::Both => SurfaceSide::Both,
            },
            style: flatten(&a.surface_style, |l: &StyleItems| &l.0),
        },
    })
}

fn report_error(cmd: &str, e: &HeadlessError) -> i32 {
    eprintln!("quickortep {}: error: {}", cmd, e);
    if matches!(e, HeadlessError::Usage(_)) {
        eprintln!("For more information, try 'quickortep {} --help'.", cmd);
    }
    e.exit_code()
}

/// Run the headless CLI on the full argument list (program name first);
/// returns the exit status.
pub fn run(args: Vec<OsString>) -> i32 {
    let cli = match Cli::try_parse_from(join_optional_values(args)) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };
    match cli.command {
        Command::Render(a) => {
            match to_request(&a).and_then(|req| super::render(&req)) {
                Ok(summary) => {
                    for w in &summary.warnings {
                        eprintln!("quickortep render: warning: {}", w);
                    }
                    if !a.quiet {
                        print!("{}", super::output::to_json(&summary));
                    }
                    0
                }
                Err(e) => report_error("render", &e),
            }
        }
        Command::Docs => {
            print!("{}", CONTRACT);
            0
        }
        Command::Info(a) => match split_input(&a.input)
            .map_err(HeadlessError::usage)
            .and_then(|input| super::info(&input, a.frame))
        {
            Ok(info) => {
                for w in &info.warnings {
                    eprintln!("quickortep info: warning: {}", w);
                }
                print!("{}", super::output::to_json(&info));
                0
            }
            Err(e) => report_error("info", &e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn join_optional_values_only_takes_valid_values() {
        let a = join_optional_values(os(&["q", "render", "--fog", "0.8", "in.xyz", "-o", "a.svg"]));
        assert_eq!(a, os(&["q", "render", "--fog=0.8", "in.xyz", "-o", "a.svg"]));
        let a = join_optional_values(os(&["q", "render", "--fog", "in.xyz", "--labels", "1-3", "-o", "a.svg"]));
        assert_eq!(a, os(&["q", "render", "--fog", "in.xyz", "--labels=1-3", "-o", "a.svg"]));
        let a = join_optional_values(os(&["q", "render", "--labels", "in.xyz"]));
        assert_eq!(a, os(&["q", "render", "--labels", "in.xyz"]));
        let a = join_optional_values(os(&["q", "info", "--fog", "1"]));
        assert_eq!(a, os(&["q", "info", "--fog", "1"]));
    }

    fn parse(v: &[&str]) -> Result<RenderRequest, clap::Error> {
        let cli = Cli::try_parse_from(join_optional_values(os(v)))?;
        match cli.command {
            Command::Render(a) => Ok(to_request(&a).expect("valid inputs")),
            Command::Info(_) | Command::Docs => panic!("expected render"),
        }
    }

    #[test]
    fn defaults_follow_the_doc() {
        let r = parse(&["q", "render", "a.xyz", "-o", "a.svg"]).unwrap();
        assert_eq!(r.canvas, CanvasMode::Fit(Dims { w: 800, h: 800 }));
        assert_eq!(r.pad, 16.0);
        assert_eq!(r.png, PngSize::Scale(2.0));
        assert_eq!(r.view, ViewSpec::Auto);
        assert_eq!(r.theme, ThemeChoice::Print);
        assert_eq!(r.effects, Effects3DMode::Off);
        assert_eq!(r.fog, None);
        assert_eq!(r.default_frame, FrameSpec::Last);
        assert_eq!(r.reference, 1);
        assert_eq!(r.draw.hydrogens, Hydrogens::All);
        assert_eq!(r.draw.labels, None);
    }

    #[test]
    fn optional_value_flags() {
        let r = parse(&["q", "render", "--fog", "--labels", "a.xyz", "-o", "a.svg"]).unwrap();
        assert_eq!(r.fog, Some(None));
        assert_eq!(r.draw.labels, Some(LabelSel::All));
        assert_eq!(r.inputs.len(), 1);
        let r = parse(&["q", "render", "a.xyz", "--fog", "0.5", "--labels=2,4", "-o", "a.svg"]).unwrap();
        assert_eq!(r.fog, Some(Some(0.5)));
        assert_eq!(r.draw.labels, Some(LabelSel::List(AtomList::from_atoms(&[2, 4]))));
    }

    #[test]
    fn repeatable_lists_are_concatenated_in_order() {
        let r = parse(&[
            "q", "render", "a.xyz", "-o", "a.svg", "--bond", "1-2:ts,3-4", "--bond", "1-2:none", "--rotate",
            "x:30", "--rotate", "y:-15,z:5", "--hide", "1-2", "--hide", "5",
        ])
        .unwrap();
        assert_eq!(r.draw.bonds.len(), 3);
        assert_eq!(r.draw.bonds[2].kind, super::super::syntax::BondKindSpec::None);
        assert_eq!(r.rotations.len(), 3);
        assert_eq!(r.draw.hide.atoms(10), vec![1, 2, 5]);
    }

    #[test]
    fn view_matrix_accepts_negative_numbers_and_overrides_view() {
        let r = parse(&["q", "render", "a.xyz", "-o", "a.svg", "--view", "file", "--view-matrix", "-1,0,0,0,-1,0,0,0,1"])
            .unwrap();
        assert_eq!(r.view, ViewSpec::Matrix([-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn usage_errors_from_clap() {
        // no -o
        assert!(parse(&["q", "render", "a.xyz"]).is_err());
        // --fit with --size
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--fit", "10x10", "--size", "10x10"]).is_err());
        // --config with --no-config
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--config", "c.toml", "--no-config"]).is_err());
        // bad mini-syntax
        let e = parse(&["q", "render", "a.xyz", "-o", "a.svg", "--bond", "3-7:double"]).unwrap_err();
        assert_eq!(e.exit_code(), 2);
        assert!(e.to_string().contains("unknown bond kind"), "{}", e);
    }

    #[test]
    fn surface_flags() {
        let r = parse(&["q", "render", "a.xyz", "-o", "a.svg"]).unwrap();
        assert_eq!(r.surface, SurfaceOptions::default());
        assert_eq!(r.center_atoms, None);
        let r = parse(&[
            "q", "render", "a.xyz", "b.xyz", "-o", "{n}.svg", "--surface", "pa.tsv@1", "--surface", "pb.tsv@2",
            "--surface-value", "q_tot", "--surface-value-max", "0.2", "--surface-fade", "switch", "--surface-group",
            "sphere", "--surface-wire", "off", "--surface-side", "front", "--surface-mark", "509,1380@1",
            "--surface-mark", "7", "--surface-style", "wire_opacity=0.3,mark-color=#ff0000", "--surface-style",
            "dot_radius=0.05", "--size", "400x300", "--scale", "120", "--center-atoms", "1,8-9",
        ])
        .unwrap();
        let s = &r.surface;
        assert_eq!(s.files.len(), 2);
        assert_eq!((s.files[0].path.as_str(), s.files[0].inputs.clone()), ("pa.tsv", Some(vec![1])));
        assert_eq!((s.files[1].path.as_str(), s.files[1].inputs.clone()), ("pb.tsv", Some(vec![2])));
        assert_eq!(s.value.as_deref(), Some("q_tot"));
        assert_eq!(s.value_max, Some(0.2));
        assert_eq!(s.fade.as_deref(), Some("switch"));
        assert_eq!(s.group.as_deref(), Some("sphere"));
        assert!(!s.wire);
        assert_eq!(s.side, SurfaceSide::Front);
        assert_eq!(s.marks.len(), 2);
        assert_eq!(s.marks[0].inputs, Some(vec![1]));
        assert_eq!(
            s.style,
            vec![
                ("wire_opacity".to_string(), "0.3".to_string()),
                ("mark_color".to_string(), "#ff0000".to_string()),
                ("dot_radius".to_string(), "0.05".to_string())
            ]
        );
        assert_eq!(r.center_atoms.as_ref().unwrap().atoms(20), vec![1, 8, 9]);
        // the British spelling works too
        let r = parse(&["q", "render", "a.xyz", "-o", "a.svg", "--size", "64x64", "--centre-atoms", "2"]).unwrap();
        assert_eq!(r.center_atoms.as_ref().unwrap().atoms(5), vec![2]);
        // --center-atoms needs --size; bad values are usage errors
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--center-atoms", "1"]).is_err());
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--surface", "p.tsv", "--surface-side", "left"]).is_err());
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--surface", "p.tsv", "--surface-wire", "maybe"]).is_err());
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--surface", "p.tsv", "--surface-mark", "x"]).is_err());
        assert!(parse(&["q", "render", "a.xyz", "-o", "a.svg", "--surface", "p.tsv", "--surface-style", "wire"]).is_err());
    }

    #[test]
    fn dispatch_words() {
        for w in ["render", "info", "docs", "--help", "-h", "--version", "-V"] {
            assert!(is_headless_command(w));
        }
        for w in ["molecule.xyz", "renders.xyz", "-v"] {
            assert!(!is_headless_command(w));
        }
    }
}

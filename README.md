# quickORTEP

A lightweight, keyboard-driven molecular structure viewer for computational chemists. Designed for interactive 3D visualization of molecules and reaction trajectories over SSH on HPC systems.

```
quickortep molecule.xyz
```

## Features

- **Single-command launch** -- one argument, instant startup
- **Vim-style keyboard controls** -- rotate, pan, zoom, navigate frames
- **Trajectory support** -- scrub through optimization paths, IRC trajectories, MD runs
- **Multiple file formats** -- XYZ, Gaussian (.log/.out), ORCA (.out)
- **ORTEP-style rendering** -- meridian arcs, tapered bonds, depth fog, 3D highlights/shadows
- **Dimming** -- fade part of a molecule towards the background to keep the eye on the rest
- **Bond-centric manipulation** -- select a bond, rotate fragments, stretch bonds, twist torsions with rigid-body semantics
- **Normal mode visualization** -- displacement vectors, frequency display, mode animation
- **Graph overlays** -- energy, bond length, angle, and dihedral plots across trajectory frames
- **Publication-quality SVG export**
- **Five color themes** -- Sci-Fi, Light, Dark, Matrix, Print
- **Fully configurable** -- TOML config file for colors, sizes, interaction parameters
- **Software-rendered** -- no GPU or OpenGL required, pure X11

## Requirements

- For the interactive viewer: an X11 display (Linux native, macOS via XQuartz, Windows via WSL + X server). The headless commands (`render`, `info`) need no display.
- Rust toolchain 1.85 or newer (the `rust-version` declared by the locked clap and resvg crates).
- No X library at build or run time: X11 is spoken by x11rb's pure-Rust connection, so the binary does not link libxcb (on macOS `otool -L` lists only libSystem and libiconv). The `LIBRARY_PATH` setting in `.cargo/config.toml` is no longer needed for it.

## Building

```bash
cargo build --release
```

The binary is at `target/release/quickortep` (about 6 MB).

## Usage

```bash
quickortep path/to/file.xyz      # XYZ or multi-frame trajectory
quickortep path/to/calc.log      # Gaussian output
quickortep path/to/calc.out      # ORCA output
```

### Keyboard Controls

| Key | Action |
|-----|--------|
| `h/j/k/l` | Rotate Y/X axes (vim-style) |
| `u/o` | Rotate Z axis |
| `H/J/K/L` | Pan |
| `n/m` | Zoom in/out |
| `[/]` | Previous/next frame |
| `{/}` | First/last frame |
| `=/-` | Jump to max/min energy frame |
| `Space` | Play/pause trajectory animation |
| `d` | Toggle hydrogens |
| `#` | Toggle atom labels |
| `b/B` | Cycle bond type / toggle bond |
| `e` | Enter bond manipulation mode |
| `p` | Cycle graph modes |
| `v` | Toggle normal mode vectors |
| `V` | Play/pause mode animation |
| `s` | Export SVG |
| `x` | Export XYZ |
| `C` | Cycle themes |
| `z` | Dim all atoms outside the selection (nothing selected: undim) |
| `Z` | Dim the selected atoms |
| `?` | Help overlay |
| `q/Esc` | Quit |

### Mouse Controls

| Gesture | Action |
|---------|--------|
| Left drag | Rotate molecule |
| Middle drag | Rotate Z |
| Right drag | Pan |
| Scroll wheel | Zoom |
| Click | Select atom/bond |
| Shift+click | Multi-select |

### Bond Manipulation Mode

Select a bond, press `e` to enter manipulation mode:

| Gesture | Action |
|---------|--------|
| Left-drag bond | Rotate manipulation plane |
| Left-drag endpoint | Rotate fragment (bond length preserved) |
| Right-drag endpoint | Stretch/compress bond |
| Left-drag substituent | Twist torsion around bond |
| `Enter` | Apply changes |
| `Esc` | Cancel and revert |

The molecule is split into two rigid fragments across the selected bond. Each gesture transforms one fragment while preserving internal geometry. Ring bonds are detected and blocked. A HUD displays bond lengths, angles, torsions, and plane snap information in real time.

## Headless rendering

`quickortep render` writes SVG and PNG figures in the viewer's style without a display (no X11 needed), for scripts and AI agents; `quickortep info` prints a JSON description of a file (frames, energies, normal modes, atoms, bonds) so atom numbers can be looked up first. Each run prints a JSON summary on stdout. The camera is right-handed, so a figure is never the mirror image of the molecule.

```bash
# SVG and PNG of the last frame (print theme, automatic view, fitted in 800x800)
quickortep render calc.log -o fig.svg -o fig.png

# reactant / TS / product at one common scale, superposed on the TS; the TS bond only in the TS
quickortep render irc.xyz@first irc.xyz@max irc.xyz@last --ref 2 --bond 3-7:ts@2 --hydrogens polar -o 'irc_{n}.png'

# normal mode 1 as arrows, sci-fi colours with depth fog, transparent background
quickortep render freq.log --mode 1 --theme scifi --fog --transparent -o mode1.png

# keep the eye on the reacting atoms: every other atom fades towards the background
quickortep render ts.xyz --focus 1-6 --bond 2-5:ts -o ts.png

# a surface given as points (a PCM cavity) as a wireframe over the molecule,
# dots sized and coloured by a column of the points file
quickortep render frame.xyz --surface points.tsv --surface-value q_tot --theme scifi -o cavity.png
```

`quickortep render --help` lists every option with its default. The full contract (flags, conventions, JSON shapes, exit codes) is in [docs/headless-render.md](docs/headless-render.md), and `quickortep docs` prints it. `quickortep info` on a trajectory or IRC lists the bonds that form or break along it (`bond_changes`).

## Configuration

Copy `quickortep.toml` to your working directory and edit as needed. All fields are optional -- omitted values use built-in defaults.

```toml
[theme]
base = "dark"
background = [20, 20, 30]

[atoms]
scale = 0.4

[bonds]
covalent_thickness = 0.18

[interaction]
rotation_increment = 5.0
```

## Architecture

~14K lines of Rust across 50 source files:

| Module | Role |
|--------|------|
| `chem/` | Atoms, molecules, bonds, NCI detection, trajectories, normal modes, cycle detection |
| `parsers/` | Gaussian, ORCA, XYZ file parsers |
| `render/` | Projection, ORTEP rendering, SVG export, z-buffer, config, fog, effects |
| `ui/` | HUD, graph viewer, selection, bond editing, bond manipulation |
| `app/` | Application state, command dispatch, event loop, rendering pipeline |
| `backend/` | X11 windowing via x11rb |
| `input/` | Keyboard and mouse handling |
| `document/` | Document layer (canonical molecular state, frame navigation) |

Dependencies: `nalgebra`, `x11rb`, `serde`, `toml`.

## License

MIT

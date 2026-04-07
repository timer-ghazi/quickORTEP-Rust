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
- **Bond-centric manipulation** -- select a bond, rotate fragments, stretch bonds, twist torsions with rigid-body semantics
- **Normal mode visualization** -- displacement vectors, frequency display, mode animation
- **Graph overlays** -- energy, bond length, angle, and dihedral plots across trajectory frames
- **Publication-quality SVG export**
- **Five color themes** -- Sci-Fi, Light, Dark, Matrix, Print
- **Fully configurable** -- TOML config file for colors, sizes, interaction parameters
- **Software-rendered** -- no GPU or OpenGL required, pure X11

## Requirements

- An X11 display (Linux native, macOS via XQuartz, Windows via WSL + X server)
- Rust toolchain (1.70+)

## Building

```bash
cargo build --release
```

The binary is at `target/release/quickortep` (~1.7 MB).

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

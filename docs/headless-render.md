# Headless rendering (`quickortep render`, `quickortep info`)

Reference for the non-interactive mode of quickORTEP: what it does, the exact
command-line contract, and the conventions it guarantees. It exists so that
scripts and AI agents can produce figures in the quickORTEP style (SVG and PNG)
without a display.

`quickortep <file>` still opens the interactive X11 viewer, unchanged. The
headless commands never connect to X11.

Text marked **[impl]** was added or changed while implementing version 0.2.0,
so that this document and the program agree; the section "Changes made during
implementation" at the end lists every such point. Text marked **[surface]**
belongs to the point-cloud surfaces (`--surface`) and the detail view
(`--center-atoms`), added afterwards. Text marked **[dim]** belongs to
dimming (`--dim`, `--focus`, `--dim-strength`), added after that.

## Principles

1. **One renderer.** Headless output goes through the same code as the viewer:
   `render::molecule_renderer::render` -> z-sorted `ZObject`s ->
   `molecule_renderer::draw_all` on a `Canvas`. Style code is never duplicated
   in the headless module; fog, 3D effects, labels and selection rings call the
   shared functions.
2. **PNG is the SVG, rasterised.** The PNG is produced in-process from the very
   SVG string that is written to disk (resvg), so raster and vector output are
   the same picture at any resolution.
3. **Deterministic.** The same inputs and flags give byte-identical SVG. No
   timestamps, no random ids, no dependence on the current directory unless a
   config file is found there (and that is reported).
4. **Machine-readable.** stdout carries one JSON summary; diagnostics go to
   stderr; exit status is 0 on success, 2 on usage errors, 1 on anything else.
   **[impl]** "Usage error" covers arguments that are malformed or contradict
   each other, and arguments that do not fit the input: an atom or frame number
   out of range, `min`/`max` on a file without energies, `--mode` on a frame
   without frequency data, an unsupported file type, two outputs that are the
   same file, an output that is a file the run reads (an input, a surface
   file or the config file), a value outside its accepted range, a drawing that would exceed
   20000 px, a normal mode with no arrow long enough to draw. Exit status 1
   means an input cannot be read or parsed (also: a non-finite coordinate in
   the drawn frame, a normal mode whose displacements are all zero or whose
   wavenumber is not a number), a config value would break rendering, an
   output cannot be written (a destination is a directory, a parent is a
   file), or rendering failed. **[impl, changed]** All or nothing: every output
   is produced in memory and every destination checked before anything is
   written; the files are then written to temporary files next to their
   destinations and renamed into place only when all of them are written, so a
   failed run replaces no existing file (temporary files and directories the
   run created are removed). The one remaining window is a failure of the
   final renames themselves, after some have succeeded. Warnings are printed
   on stderr as well as in the summary (for `render` and `info`), so `--quiet`
   does not hide them. No number in the summary or the layout JSON is ever
   non-finite; where the contract says `null`, that is the only stand-in.
5. **Right-handed.** A rendered molecule is the molecule, never its mirror
   image (see "Camera and handedness").

## Commands

```
quickortep render [OPTIONS] <INPUT>...
quickortep info   [--frame SPEC] <INPUT>
quickortep --help | --version
quickortep docs              # [impl] prints this document
quickortep <file>            # interactive viewer (unchanged)
```

**[impl]** `quickortep docs` prints this document (it is compiled into the
binary, so the contract travels with the program). `-h` and `-V` are accepted
as short forms of `--help` and
`--version`; `quickortep render --help` and `quickortep info --help` describe
every flag with its default. `quickortep` with no arguments prints a short
usage that now names the headless commands.

### Inputs and frames

`<INPUT>` is a structure file: `.xyz` / `.trj` (single or multi-frame),
Gaussian `.log` / `.out`, ORCA `.out`. Append `@SPEC` to pick a frame of that
input; `--frame SPEC` sets the default for inputs without one.

`SPEC` is a 1-based frame number, or `first`, `last` (default, as in the
viewer), `min`, `max` (lowest / highest energy frame; an error if the file has
no energies).

**[impl]** `@` is split at the last `@` when what follows is a valid `SPEC`.
An argument that names an existing file as a whole is always a file name, and
`file@...` where `file` exists but the suffix is not a valid `SPEC`
(`irc.xyz@0`) is a usage error that says which forms are accepted.

**[impl]** Energies of XYZ / TRJ frames come from the comment line: `E` or
`Energy` (any case, as a whole word) followed by a number, optionally with
`=` between them, anywhere in the line, with any spacing and with commas or
semicolons around (`E= -1107.05 coord= 25.38`, `E = -2.0`, `Energy =-1.0`,
`step 2, Energy=-1.0, done`, `E -4.5;`; ORCA trajectories: `Coordinates from
ORCA-job name E -4537.667133152314`), or a comment that is just a number.
Other words ending in e/E are not keys. Non-finite energies and wavenumbers,
from any parser (XYZ, Gaussian, ORCA), count as absent: they are not
`available` in `info`, not candidates for `@min`/`@max`, and `energy_hartree`
is `null`. A drawn frame with a non-finite coordinate (NaN, inf) is an error
(exit 1).

The same file may be given several times with different frames:
`irc.xyz@first irc.xyz@max irc.xyz@last`.

Atom numbers are **1-based everywhere** (flags, labels, JSON), in file order,
as in the viewer's labels.

### Output

| Flag | Meaning |
|------|---------|
| `-o, --output PATH` | Output file; repeatable. The extension selects the format: `.svg` or `.png`. Placeholders: `{n}` (1-based position of the input), `{name}` (input file stem), `{frame}` (1-based frame number). **[impl, changed]** With several inputs any path is accepted whose expansions all differ (so `irc-{frame}.svg` works when the frames differ); a path that two inputs would both write is a usage error whose message names the inputs and the placeholders. Parent directories are created. At least one `-o` is required. **[impl, changed]** Destinations are compared by file identity, not as strings: a path is resolved as the system will resolve it when writing (symlinks first, then `..`; parts that do not exist yet are collapsed as plain directories), and an existing file is identified by device and inode, so symlinks and hard links are recognised; a file that does not exist yet is identified by its resolved path, case-folded on macOS. Two outputs that are the same file (e.g. `-o d/a.svg --meta d/./a.svg`, `{name}` alone with the same file given twice, or `A.svg` and `a.svg` on macOS) and an output that is a file the run reads (an input structure, or the config file that was loaded) are usage errors, and nothing is written. An unknown placeholder such as `{m}` is a usage error. |
| `--meta PATH` | Also write the full layout JSON (per-atom and per-bond pixel geometry, see below). Same placeholders as `-o`. |
| `--png-scale F` | PNG pixels per SVG unit (default 2). **[impl]** Each side of a PNG may be at most 30000 px and its area at most 400 million pixels; a larger PNG is a usage error. |
| `--png-width N` | PNG width in pixels; overrides `--png-scale`. **[impl]** 1 to 30000. With several inputs every PNG gets this width, so PNGs of different canvas widths no longer share one scale (their SVGs still do). |
| `--transparent` | No background rectangle (PNG gets an alpha channel). Fog still fades towards the theme's background colour. **[impl]** Without `--transparent` the whole PNG is filled with the background colour before the SVG is drawn on it, so every pixel is opaque at any `--png-scale`. |
| `-q, --quiet` | Do not print the JSON summary. **[impl]** short form `-q` added. |

**[impl]** Labels in a PNG are rasterised with a system monospace font (the
first found of Menlo, DejaVu Sans Mono, Liberation Mono, Courier New,
Consolas, Courier, else any monospaced face); system fonts are loaded only
when the SVG contains text. The SVG itself names `font-family="monospace"`, so
the PNG of a labelled figure can differ slightly between machines while the
SVG does not.

### Canvas and scale

All inputs of one call are drawn at **one scale** (pixels per Angstrom).

| Flag | Meaning |
|------|---------|
| `--fit WxH` | Default mode, default `800x800`. The scale is the largest at which every structure fits in `WxH` with padding; each canvas is then cropped to its own content plus padding. **[impl]** Giving `--fit` together with `--size` or `--scale` is a usage error. Each side 16 to 20000 px. A fitted scale is at most 10000 px/Angstrom, and a fitted canvas never exceeds `WxH`. |
| `--size WxH` | Exact canvas for every output; content is centred, the scale is the largest at which every structure fits **[impl]** with `--pad` on every side. Each side 16 to 20000 px. |
| `--scale S` | Fix the scale to `S` px/Angstrom instead of computing it (use it to keep separately rendered figures on one scale). With `--size`, content that overflows produces a warning. **[impl]** Without `--size`, each canvas is cropped to its content plus padding at that scale. `S` must be greater than 0 and at most 10000. **[impl, added]** In any mode, a drawing whose canvas would exceed 20000 px in either dimension (content plus padding) is a usage error. |
| `--pad PX` | Padding around the content (default 16). **[impl]** 0 to 5000. |
| `--center-atoms LIST` | **[surface]** A detail: the centroid of the listed atoms (hidden or not), as it lies in the picture after the view is applied, is put at the centre of the `--size` canvas, and what does not fit is cut off without a warning. Needs `--size`; zoom in with `--scale` (without it the scale is the one at which the whole drawing fits). With several inputs each canvas is centred on its own atoms. `--centre-atoms` is accepted too. |

Sizes are in SVG user units (CSS pixels). Line widths follow the viewer's
rules at the chosen scale, so a figure looks like the viewer at that zoom.

**[impl]** The content is everything that is drawn: atoms with their outlines,
bonds with their round caps, arrows, shadows, selection rings and labels,
**[surface]** and the sticks, dots and mark rings of a surface. It is
measured by drawing the figure on a measuring canvas with the same code that
draws the SVG (a label counts as its drawn box). SVG coordinates, radii and
stroke widths are written with 2 decimals, as in the layout JSON. A tight canvas is the content plus `PX` on every side, rounded
up to whole pixels with the content centred, so the padding is the same on
opposite sides. A computed scale is rounded **down** to 4 significant digits,
so the reported `scale_px_per_angstrom` is exactly the scale used and passing
it to `--scale` reproduces the figure.

### Orientation

The view of the **reference** structure (`--ref N`, default 1) is built from a
base view plus rotations:

| Flag | Meaning |
|------|---------|
| `--view auto` | Default. Principal axes of the heavy atoms (all atoms if fewer than 3 are heavy): largest extent horizontal, second vertical, smallest towards the viewer. Axis signs are fixed deterministically. **[impl]** Rule: along each of the two in-plane axes the third moment (skewness) of the atom positions is made positive; if it vanishes (a centrosymmetric arrangement) the first atom in file order that is off-centre along that axis is put on the positive side; the third axis is x × y. For a linear arrangement the vertical axis is arbitrary but fixed. "Heavy" means every element except H. |
| `--view file` | The file's own axes: x right, y up, z towards the viewer. |
| `--view-matrix a,b,c,d,e,f,g,h,i` | Explicit rotation, row-major: `camera = M * (r - centre)`. Must be a proper rotation (orthonormal, det +1). Every summary reports the matrix that was used, so a view can be reproduced exactly. Overrides `--view`. **[impl]** Accepted if orthonormal within 1e-6 and used exactly as given (not re-orthonormalised); the summary prints it at full precision. Cannot be combined with `--plane`. **[impl, added]** Any text with exactly 9 numbers separated by commas, whitespace and/or brackets is accepted, so the summary's `view_matrix` can be pasted as is, quoted: `--view-matrix '[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]'`. |
| `--plane I,J,K[,...]` | Put the best plane through the listed atoms in the screen plane, with `I -> J` pointing right (which side faces the viewer: see the note below). Needs at least 3 atoms that are not collinear. Overrides `--view`. **[impl]** The atoms must be different, and K must not lie on the line I-J (the side would be undefined). |
| `--rotate SPEC` | Extra rotations applied after the base view, in order, about the screen axes: comma-separated `x:DEG`, `y:DEG`, `z:DEG` about the screen axes (x right, y up, z towards the viewer; positive = counter-clockwise looking down the axis towards the origin). Repeatable. |

**[impl]** `centre` is the unweighted centroid of all atoms of the structure
being drawn. It does not change the picture (the canvas is placed around the
drawn content); it only sets the zero of `depth` in the layout JSON.

`--plane` note: the plane normal has two possible directions; the one chosen
points to the side on which `K` (the third listed atom) appears
counter-clockwise from `I -> J` as seen by the viewer. Use `--rotate y:180` to
look from the other side.

Other structures of the same call:

- If a structure has the same number of atoms and the same elements in the
  same order as the reference, it is superposed on the reference (Kabsch, no
  reflection) and drawn in the reference's view. `--align-atoms LIST` restricts
  the fit to those atoms; `--no-align` turns superposition off (the reference's
  view matrix is then applied to the structure's own coordinates).
  **[impl]** `--align-atoms` needs at least 3 atoms. The aligned structure's
  `view_matrix` is the reference's matrix times the Kabsch rotation.
- Otherwise it gets its own view by the same rule as the reference, and the
  summary carries a warning. **[impl]** This also holds with `--no-align`.
  "The same rule" is the same base view (`auto`, `file`, the same matrix, or
  the plane through the same atom numbers) and the same `--rotate` list.

`LIST` syntax, wherever atoms are listed: comma-separated 1-based numbers and
ranges, e.g. `1,4-7,12`.

### Camera and handedness

The camera frame is right-handed: **x right, y up, z towards the viewer**.
Atoms with larger camera z are drawn on top. This is checked by tests on the
drawn output (which atom is on top, and where atoms land on screen), not on
intermediate values.

Implementation note: the shared renderer (and so the interactive viewer) is
right-handed as well, in the Python original's frame: screen-x right, screen-y
down, the viewer looking along +z, so smaller z is nearer
(`render::molecule_renderer::nearness`). That frame is the camera frame turned
half a turn about x, so the headless module hands the renderer `(x, -y, -z)` of
the camera frame. This mapping lives in exactly one function,
`headless::orient::camera_to_renderer`, and the handedness tests on drawn
output guard both sides; normal-mode displacement vectors go through the same
view rotation and the same mapping. (Up to version 0.1.0 the Rust renderer put
larger z on top, which made the interactive viewer show mirror images.)

**[impl]** Draw order at equal depth (shared renderer, `render::zobjects::z_sort`):
depths are compared after rounding to 1e-6 Angstrom, and at equal depth bond
segments are drawn first, then atoms, then arrowheads; remaining ties keep
their order. So a planar molecule seen face-on, whose depths differ only by
rounding noise, is always drawn the same way: the same structure given twice
gives identical SVG and PNG files.

### What is drawn

| Flag | Meaning |
|------|---------|
| `--hydrogens all\|polar\|none` | Default `all`. `polar` hides hydrogens bonded to carbon only (and keeps any hydrogen named in `--bond` or taking part in a detected or requested non-covalent contact). `none` is the viewer's `d` toggle. **[impl]** Precisely: `polar` hides an H whose covalent neighbours (after `--bond` edits) are all carbon, at least one; it keeps an H named in any `--bond` item that applies to that input (whatever the kind, `none` included) and an H in a non-covalent contact that was detected (even if `--no-nci` then removes it) or is in the final bond set. `none` hides every H; a `--bond` to a hidden atom is not drawn and gives a warning. |
| `--hide LIST` | Hide these atoms and their bonds. **[impl]** Repeatable. |
| `--bond I-J[:KIND][@N]` | Set the bond between atoms I and J; repeatable, comma-separated lists allowed. `KIND` = `covalent` (default), `ts`, `nci`, `distance`, `none` (remove). Applied after automatic detection, in the order given. **[impl]** Edits go through the viewer's `BondEditTracker`, so a later item for the same pair replaces an earlier one. How the kinds look: `covalent` thick solid, `ts` thinner solid in the theme's TS colour, `nci` dashed, `distance` a thin line. **[impl, added]** `@N` applies the item to input N only (1-based position), `@1,3` to several; without `@` it applies to every input: `--bond 1-4:ts@2,3-17:ts@2` draws the TS bonds in the middle structure of a reactant / TS / product row only. `1-4@2` (default kind) works too. Inside a comma list a bare number after an `@` item adds an input to it (a bond always has a `-`); input ranges are not accepted. An input number out of range is a usage error. Atom numbers of an item are checked only against the inputs it applies to. |
| `--no-nci` | Do not draw automatically detected non-covalent contacts (hydrogen bonds, sigma-hole contacts). Contacts requested with `--bond I-J:nci` are still drawn. |
| `--mode N` | Draw the displacement vectors of normal mode N (1-based) if the file has frequency data for the frame (error otherwise). **[impl]** "For the frame" is strict: if the file's frequency data belong to another frame (Gaussian puts them on the last one), the error names that frame (`use calc.log@38`). The viewer instead falls back to any frame's data. **[impl, changed]** A mode is drawn only if at least one drawn atom gets an arrow; the renderer draws an atom's arrow when its drawn length, displacement x \|`--mode-scale`\|, is at least 0.001 Angstrom. Otherwise the run stops instead of writing a figure without arrows: all displacements zero (an output cut off before its normal-mode table parses this way) is exit 1; arrows too short is exit 2 with a hint to raise `--mode-scale`; only hidden atoms moving enough is exit 2. A mode whose wavenumber is not a number is exit 1. See also "Known limitations". |
| `--mode-scale F` | Length factor for the vectors (default 1). **[impl]** It scales the arrow length only. **[impl, changed]** Its magnitude must be greater than 0 and at most 1000; a negative factor reverses the arrows (the phase of a mode is arbitrary). Arrowhead rule (shared renderer): an arrowhead points along its drawn shaft; its length is the configured `[vectors] arrowhead_length` in Angstrom, not multiplied by `F`; an arrow shorter than that gets a head of half its length; the head's width is its length times `arrowhead_width_ratio`, so a shortened head is also narrower (the Python original keeps the width when it shortens the head). |
| `--labels [all\|LIST]` | Atom labels in the viewer's style (`C4`). Bare `--labels` means all drawn atoms. Meant for checking a view; finished figures usually take labels from `--meta` instead. **[impl]** Labels use the viewer's label style unchanged: text in the theme's HUD colour on a box of `RenderConfig::label_bg_color`: black on light grey (240,240,240) in the `print` and `light` themes, light text on dark grey (30,30,30) in the others. The box colour is not settable in the config file. |
| `--select-atoms LIST`, `--select-bonds I-J,...` | Selection rings / highlighted bonds in the theme's selection colour, as in the viewer. **[impl]** Both repeatable; selecting a hidden atom, or a pair with no drawn bond, gives a warning. |
| `--dim LIST[@N]` | **[dim]** Draw these atoms faded towards the background, with their half of each bond, their mode arrows and labels, so that the eye goes to the rest (see "Dimming"). `@N` applies the list to input N only (`@1,3` to several; without `@`: every input), as `@N` of `--bond` does. Repeatable. Atom numbers are checked against the inputs the list applies to; a number out of range, or an input number out of range, is a usage error. |
| `--focus LIST[@N]` | **[dim]** Dim every atom except these. `@N`, repeats and checks as for `--dim`; the atoms of all `--focus` lists that apply to an input are the ones kept. With `--dim` as well, an atom is dimmed if either flag dims it. |

**[impl]** `--labels 1-5` and `--labels=1-5` both work, as do `--fog 0.8` and
`--fog=0.8`. A value is taken from the next word only if it is a valid value,
so a bare `--labels` or `--fog` followed by an input file keeps its "no value"
meaning.

Bond detection and the non-covalent rules are the viewer's
(`chem::bond_detection`, `chem::nci`); nothing is re-implemented.

### Style

| Flag | Meaning |
|------|---------|
| `--theme print\|light\|dark\|scifi\|matrix\|config` | Default `print` (white background, black outlines: what the viewer's `s` export uses). `config` takes the whole `[theme]` table of the config file, i.e. the viewer's own look. |
| `--config PATH` | Use this `quickortep.toml`. Without it the viewer's search applies (`./quickortep.toml`, `~/.config/quickortep/config.toml`, next to the binary). **[impl]** A `--config` file that cannot be read or parsed is an error (exit 1); in the search, an unreadable or unparsable file is skipped, as in the viewer, with a warning in the summary. Cannot be combined with `--no-config`. |
| `--no-config` | Ignore config files; built-in defaults only. |
| `--fog [DENSITY]` | Depth fog (off by default). Bare `--fog` uses the configured density. |
| `--effects off\|highlights\|shadows\|both` | 3D effects (default `off`). |
| `--dim-strength F` | **[dim]** How far dimmed atoms fade towards the theme's background colour: 0 = not at all, 1 = all the way. Default: `[dim] strength` of the config file, built-in 0.65. `F` outside 0 to 1, or `--dim-strength` without `--dim` or `--focus`, is a usage error. |

Config handling: geometry and sizes (atoms, bonds, vectors, labels, fog
density, shadows, highlights, **[surface]** and the sizes and opacities of
`[surface]`, **[dim]** and `[dim] strength`) always come from the config file
when one is found. Its colours
(the `[theme]` table with base theme and colour overrides, **[surface]** and
the colours of `[surface]`) are used **only** with `--theme config`; with any
named theme the colours are that theme's built-in ones. The summary reports
which config file was used.

**[impl]** Every number in the config file must be finite, and
`[bonds.covalent] segment_length` must be at least 0.01 Angstrom (bonds are
drawn as segments of that length), **[dim]** and `[dim] strength` must be
from 0 to 1; otherwise the run stops with exit 1 and a message naming the
key. With `--theme config`, an unknown `[theme] base`
falls back to `scifi`, as in the viewer, with a warning in the summary.

### Dimming

**[dim]** Dimming draws part of a molecule faded, to keep the eye on the
rest: a reaction centre, an active site, the group a slide is about. The
shared renderer does it (`render::dim`), so the interactive viewer (keys `z`
and `Z`) and `quickortep render` (`--dim`, `--focus`) draw it the same way.

- **What fades:** a dimmed atom's fill, outline and meridians, its shadow and
  highlight (`--effects`), its label, box and text (`--labels`), its
  normal-mode arrow (`--mode`), and its half of each bond.
- **Bonds:** a bond between a dimmed and an undimmed atom changes colour
  half way between the two atom spheres, each half following its own atom.
  The bond is cut into segments as it is without dimming, and the segment
  across that point is drawn as two pieces of its own width and depth. Where
  the halves meet, the nearer half is drawn over the other, ending in a round
  cap as every segment does; in a bond lying in the plane of the screen, the
  bright half. A dashed bond (`nci`) keeps its dashes: each dash follows the
  half its middle lies in, and a dash centred on the point stays bright. A
  bond between two dimmed atoms is dimmed whole.
- **How:** every colour of a dimmed object is blended `F` of the way towards
  the theme's background colour (`--dim-strength F`). Nothing becomes
  transparent: a dimmed atom stays opaque and still hides what is behind it,
  and the X11 window shows exactly what the SVG shows. With `--transparent`
  the colours still fade towards the theme's background colour (as fog does),
  so a transparent figure belongs on a background of about that colour (the
  `scifi` theme's is (8, 12, 20), close to dark slides).
- **Not dimmed:** selection rings and highlighted bonds (`--select-atoms`,
  `--select-bonds`), and a surface (`--surface`; its own fading is
  `--surface-fade`).
- **With fog:** a dimmed atom is fogged as well: first the fog, then the
  fading, both towards the background colour (the other order could change
  a colour channel by 1, from rounding).
- **Nothing moves:** canvas, scale, sizes, depths and the layout JSON are
  those of the same call without dimming; only colours change.
- **Warnings:** hidden atoms (`--hide`, `--hydrogens`) are not drawn, dimmed
  or not. For an input that a list applies to, a result with no drawn atom
  dimmed gives the warning `no drawn atom is dimmed`, and one with every drawn
  atom dimmed gives `every drawn atom is dimmed, so nothing stands out`.
- **In the viewer:** `z` dims every atom outside the selection (click,
  Shift+click; a selected bond counts as its two atoms); pressed again with
  the same selection, or with nothing selected, it undims everything, and
  with another selection it moves the focus there. `Z` dims the selected
  atoms, adding to those already dimmed. Neither changes the selection
  (graphs and bond edits use it). Dimming stays across frames (after `z`,
  every atom outside the selection is dimmed in every frame, also one that
  only some frames have), the hydrogen toggle (hidden hydrogens outside the
  focus are dimmed when shown again) and a reload that leaves the elements
  and their order the same. The HUD, also in bond edit mode, shows the
  number of drawn atoms that are dimmed, and the `s` export keeps the
  dimming. The strength is `[dim] strength` of the config file; the viewer
  ignores a value outside 0 to 1, with a warning on stderr.

### Surface (a cloud of points over the molecule)

**[surface]** A surface given as points, for instance the cavity of a PCM
calculation with one point per surface element, is drawn over the molecule as
a wireframe: a thin stick between neighbouring points and a dot on every
point. The area and the colour of a dot can show a value of its point (for
instance its polarization charge). The molecule itself is drawn exactly as
without the surface.

| Flag | Meaning |
|------|---------|
| `--surface FILE[@N]` | The points file of input N (`@1,3`: of inputs 1 and 3); without `@N`, of every input. Repeatable; an input gets at most one file, and a file given with `@N` goes before the one given for every input. `@` is split off by the rule for inputs: an argument that names an existing file as a whole is a file name. |
| `--surface-group COLUMN` | The column that says on which sphere a point lies; sticks are drawn between neighbours on the same sphere. Default: the column `atom` if the file has one, else `sphere`, else none. `none` (when no column has that name) asks for no groups. See "The wireframe". |
| `--surface-wire on\|off` | Draw the sticks (default `on`). `off`: dots only. |
| `--surface-value COLUMN` | The column the dots show: a dot's area is proportional to \|value\|, its colour gives the sign. Without it every dot is small and neutral. |
| `--surface-value-max V` | The \|value\| drawn as the largest dot (`V` > 0). Default: the largest \|value\| over all surface files of the call, so the pictures of one call share one scale. The scale used is reported as `surface_value_scale`; pass it here to give a later call the same scale. A point above `V` gets the largest dot, and the summary carries a warning with their number. |
| `--surface-fade COLUMN` | A column with values from 0 to 1 (for instance the weight of a point after switching): a point with a low value, and the sticks at it, are drawn fainter. Values outside 0 to 1 are taken as 0 or 1, with a warning. |
| `--surface-mark LIST[@N]` | A ring in the theme's mark colour around the listed points. The numbers are those of the file's `point` column, or 1-based rows if it has none; ranges as in atom lists (`509,1380`, `12-15`). `@N` applies the list to input N only. Repeatable. A number that is not a point of the file is a usage error; a marked point on a side that `--surface-side` leaves out gives a warning. |
| `--surface-side front\|back\|both` | Which side of the surface is drawn (default `both`, the far side dimmer). See "Near side and far side". |
| `--surface-style KEY=VALUE,...` | Colours, sizes and opacities, by the keys of `[surface]` in the config file (below). Repeatable; a flag goes before the file. Dashes may be written for the underscores. An unknown key or a value outside its range is a usage error. |

**The points file.** Text with a header line of column names and one row per
point. Fields are separated by tabs if the header has a tab (an empty field
then keeps its place), else by commas if it has one, else by blanks. Empty
lines and lines starting with `#` are skipped, except that a `#` line directly
before the first row is the header when that row holds only numbers
(`# x y z`). The columns `x`, `y`, `z` are required (an exact name is looked
for first, then one that differs only in case): coordinates in Angstrom **in
the coordinate frame of the structure file**. A column `point` holds the
points' numbers (whole numbers); all other columns are used only when an
option names them. Every row needs as many fields as the header, and the
numbers that are used must be finite; otherwise the run stops (exit 1) with
the line number. A column that an option names but the file does not have is
a usage error that lists the file's columns.

**The view.** The points go through the transformation of their structure's
atoms, `camera = M * (r - centre)` with the same `M` and the same `centre`
(the centroid of the atoms): the automatic view, `--plane`, `--rotate`,
`--view-matrix`, and the superposition on the reference structure. A point is
therefore drawn exactly where an atom at its coordinates would be drawn. The
surface counts as content when the picture is fitted to the canvas. When the
group column is `atom` and the points of an atom are not on a sphere about it
(their distances from it differ by more than 2 % of their mean), the summary
carries a warning that the points file may be in another frame than the
structure.

**The wireframe.** With a group column, each group is meshed by itself: the
convex hull of the unit vectors from the sphere's centre to its points, which
is the Delaunay triangulation of the points on the sphere. A hull triangle
whose plane does not have the centre on its inner side (it closes a patch
smaller than a hemisphere from below) is left out, and so is every edge longer
than `wire_cutoff` (1.6) times the median edge of that sphere: such edges span
the openings where the sphere is buried in its neighbours, which therefore
stay open. The centre is the atom's position when the group column is `atom`
(its entries are then 1-based atom numbers, checked against the input), and
the centre of the least-squares sphere through the group's points otherwise.
The points' directions are shifted by 1e-9 in a fixed way before the hull is
built, so that symmetric grids (four points in one plane) give the same
triangulation on every run. A group without a hull (fewer than 4 points, all
in one plane, or no sphere through them) and a file without a group column
are meshed by distance instead: two points are joined when no other point
lies in or on the ball that has them as a diameter (the Gabriel graph), and
they are at most `wire_cutoff` times 1.25 times the median nearest-neighbour
distance apart. The summary says which construction was used (`mesh`: `hull`,
`distance` or `off`). Both are quadratic in the number of points of a group.

**The dots.** With `--surface-value` and the value scale `V`, the radius of a
dot is `dot_max_radius * sqrt(min(|value| / V, 1))`, but at least
`dot_radius`: its area is proportional to \|value\| between the smallest dot
and the largest. The colour is `positive_color` or `negative_color` by the
sign, and `neutral_color` where \|value\| is below `neutral_below` (2 %) of
`V`, or zero. A dot that shows a sign has a thin rim in the theme's
background colour (`dot_rim_width`; also with `--transparent`), so that dots
that overlap can be told apart; where points almost coincide, the nearer dot
still covers the farther one (draw a detail, or lower `dot_max_radius`).
Without
`--surface-value` every dot has the radius `dot_radius` and the neutral
colour.

**Near side and far side.** A point is on the near side (`front`) when the
viewer sees it from outside: the straight line from the point to the viewer
does not run through the inside of any sphere of the surface for more than
0.3 Angstrom. The back of a sphere is the far side, and so is the front of a
sphere that stands behind another one; the margin of 0.3 Angstrom keeps
points in a crevice, at the limb of a sphere or just inside a neighbouring
sphere on the near side. The spheres are those of the groups (centre as for
the wireframe, radius the mean distance of the group's points from it).
Without any sphere (no group column, or no group with a centre), a point is
on the near side when its direction from the centroid of all points points
towards the viewer. A stick is on the near side when both of its points are. The far
side is drawn with its opacity multiplied by `back_opacity` (0.35);
`--surface-side front` or `back` draws one side only.

**Depth.** A dot lies at the depth of its point, a stick at the mean depth of
its two points, and both are sorted into the far-to-near drawing order of the
molecule's atoms, bond segments and arrowheads. At equal depth (rounded to
1e-6 Angstrom) the molecule's objects are drawn first, then sticks, then
dots, then mark rings. Sticks and dots are translucent (SVG `stroke-opacity`
and `fill-opacity`), so the molecule stays readable under the near side.
`--fog` and `--effects` act on the molecule only.

**Sizes.** The lengths of the style are in Angstrom, so the sticks and dots
scale with the picture like atoms and bonds, up to the scale `zoom_limit`
(50 px per Angstrom). In a picture drawn at a larger scale, such as a detail,
they keep the pixel sizes they have at that limit, like markers: points that
lie close together then separate instead of merging into one blot. The sticks
have flat ends.

**The style**, as `[surface]` in the config file or `--surface-style`
(defaults in brackets; colours as `[R, G, B]` in the file and `#rrggbb` or
`R/G/B` on the command line):

| Key | Meaning |
|-----|---------|
| `wire_color`, `neutral_color`, `positive_color`, `negative_color`, `mark_color` | Colours of the sticks, of dots without a sign, of dots with a positive and with a negative value, and of mark rings. Built in per theme. `print`, `light`: `#5c6c96`, `#46547a`, `#d60096`, `#00963c`, `#0082e6`; `scifi`, `dark`, `matrix`: `#7e92be`, `#b0bede`, `#ff40d0`, `#8cff30`, `#ffffff`. |
| `wire_width` [0.014], `wire_min_width_px` [0.5], `wire_opacity` [0.55] | Width of a stick in Angstrom, its lower limit in px, and its opacity. |
| `dot_radius` [0.028], `dot_min_radius_px` [0.9] | Radius of a dot without a value, which is also the smallest dot with one, and its lower limit in px. |
| `dot_max_radius` [0.2] | Radius of the dot whose \|value\| is the value scale. |
| `dot_opacity` [0.92], `dot_rim_width` [0.012] | Opacity of a dot; width of the rim of a dot that shows a sign (0: no rim). |
| `back_opacity` [0.35] | Factor on the opacity of the far side. |
| `fade_floor` [0.18] | Factor on the opacity of a point whose fade value is 0; it rises linearly to 1 at fade value 1. A stick takes the lower fade value of its two points. |
| `neutral_below` [0.02] | Fraction of the value scale below which a dot is neutral. |
| `mark_width` [0.03], `mark_gap` [0.07] | Width of a mark ring (at least 1 px) and its distance from the dot. |
| `wire_cutoff` [1.6] | Longest stick, in median sticks of its sphere (1 to 100). |
| `zoom_limit` [50] | Scale in px per Angstrom above which the sticks, dots and rings stop growing (up to 10000, which is no limit). |

Opacities and `neutral_below` run from 0 to 1, lengths from 0 to 100. In the
config file a value outside its range stops the run (exit 1) with a message
naming the key; the colours of `[surface]` are used only with `--theme
config`, like those of `[theme]`.

**What is written.** Surface elements that lie entirely outside the canvas
(a detail made with `--center-atoms`) are not written to the SVG. The
summary and the layout JSON describe the surface (below). The picture holds
no text. A surface file is a file the run reads: no output may replace it.

## JSON summary (stdout)

One JSON object, pretty-printed:

```json
{
  "quickortep": "0.2.0",
  "theme": "print",
  "config": "defaults",
  "scale_px_per_angstrom": 61.2,
  "renders": [
    {
      "input": "ts.xyz",
      "frame": 12,
      "frame_count": 40,
      "energy_hartree": -552.123456,
      "atoms": 33,
      "atoms_drawn": 20,
      "bonds": {"covalent": 19, "ts": 2, "nci": 1, "distance": 0},
      "canvas": [612, 418],
      "outputs": [
        {"path": "ts.svg", "format": "svg"},
        {"path": "ts.png", "format": "png", "pixels": [1224, 836]}
      ],
      "meta": "ts.json",
      "view_matrix": [[1,0,0],[0,1,0],[0,0,1]],
      "aligned_to": null,
      "align_rmsd_angstrom": null
    }
  ],
  "warnings": []
}
```

**[dim]** With `--dim` or `--focus` (for any input), every render has
`atoms_dimmed` after `atoms_drawn`: the number of drawn atoms that are dimmed
(0 for an input that no list applies to). Without these flags the key is
absent.

**[surface]** With a surface, two keys are added (they are absent without
one): `surface_value_scale` after `scale_px_per_angstrom`, only with
`--surface-value`, and `surface` at the end of the render of each input that
has a surface:

```json
{
  "scale_px_per_angstrom": 69.12,
  "surface_value_scale": 0.18225617,
  "renders": [
    {
      "input": "frame.xyz",
      "align_rmsd_angstrom": null,
      "surface": {
        "file": "points.tsv",
        "points": 1845,
        "points_drawn": 1845,
        "sticks": 4794,
        "sticks_drawn": 4794,
        "mesh": "hull",
        "group_column": "atom",
        "groups": 18,
        "value_column": "q_tot",
        "value_range": [-0.10390272, 0.18225617],
        "fade_column": "switch",
        "marked": [509, 1380]
      }
    }
  ]
}
```

`surface_value_scale` is the \|value\| drawn as the largest dot, the same
for every surface of the call. `points` and `sticks` count the file's points
and the wireframe's sticks, `points_drawn` and `sticks_drawn` those on the
side that `--surface-side` draws (elements outside the canvas of a detail
still count). `value_range` is the smallest and the largest value in the
file. `group_column`, `value_column`, `value_range` and `fade_column` are
`null` when they do not apply; `marked` lists the numbers of the marked
points.

`energy_hartree`, `meta`, `aligned_to` and `align_rmsd_angstrom` are `null`
when they do not apply. `aligned_to` is the 1-based position of the reference.
`view_matrix` is the rotation actually applied to that structure's own
coordinates (so it already includes the superposition), usable as
`--view-matrix` with `--no-align`.

**[impl]** Details:

- `theme` is the `--theme` value (`config` for `--theme config`).
- `config` is `defaults` when no file is used (also with `--no-config`),
  otherwise the absolute path of the file used.
- `input` is the path as given, without `@SPEC`; `frame` is 1-based.
- `bonds` counts the bonds that are drawn (both atoms drawn), by kind.
- `pixels` is present only for PNG outputs.
- Layout: objects one key per line; arrays of plain values on one line.
- Precision: `view_matrix` at full precision (so it reproduces the view
  exactly); `scale_px_per_angstrom` exactly as used; RMSD rounded to 1e-4 Å;
  energies as parsed from the file.

## Layout JSON (`--meta`)

Pixel coordinates are in the SVG's coordinate system (origin top-left, y down).

```json
{
  "input": "ts.xyz", "frame": 12,
  "canvas": [612, 418],
  "scale_px_per_angstrom": 61.2,
  "view_matrix": [[...],[...],[...]],
  "atoms": [
    {"index": 1, "element": "C", "drawn": true,
     "x": 101.3, "y": 220.8, "r": 18.6, "depth": 0.42,
     "label_dir": [-0.7071, -0.7071], "vector_tip": [120.4, 198.0]}
  ],
  "bonds": [
    {"atoms": [1, 2], "kind": "covalent", "length_angstrom": 1.523,
     "x1": 101.3, "y1": 220.8, "x2": 180.2, "y2": 201.5,
     "mid": [140.8, 211.2]}
  ]
}
```

`x`, `y` are atom centres, `r` the drawn radius, `depth` the camera z in
Angstrom (larger = nearer the viewer). Bond end points are the atom centres.
Hidden atoms are listed with `"drawn": false` and still carry their projected
position.

**[impl]** Details: `r` of a hidden atom is the radius it would be drawn with;
all positions and radii come from the renderer itself (the figure is rendered
once more with every atom visible). `depth` is measured from the centroid of
all atoms. `bonds` lists the drawn bonds (both atoms drawn), including a bond
seen end-on that leaves no visible segment. Pixel values are rounded to
0.01 px, `depth` and `length_angstrom` to 1e-4 Å.

**[impl, added]** Placing labels and annotations:

- `label_dir` (every atom), **[impl, changed]**: a hint, not a guarantee of
  free space: a unit vector in SVG coordinates (y down) along the bisector of
  the largest angle between the atom's drawn bonds as seen in the picture
  (bonds of any kind; a neighbour seen exactly behind the atom does not
  count). With one bond it points straight away from it; when several gaps
  are equally largest (within 1e-9 rad), the bisector nearest to "up" is
  taken. With no drawn bond it points away from the centroid of the drawn
  atoms; if the atom is at that centroid, `[0, -1]` (up). Rounded to 1e-4. A
  label then goes at `(x, y) + (r + gap) * label_dir`; other atoms or bonds
  may still be there in a crowded picture.
- `vector_tip` (only with `--mode`, then on every atom): the pixel position
  of the tip of the atom's normal-mode arrow, **[impl, changed]** projected
  from that atom's own displacement exactly as the renderer projects the
  arrow's end; `null` for an atom without a drawn arrow (hidden, or drawn
  length below 0.001 Angstrom). Without `--mode` the key is absent.

**[dim]** With `--dim` or `--focus`, every atom has `dimmed` after `drawn`:
`true` if the atom is drawn dimmed (a hidden atom is `false`). Without these
flags the key is absent.

**[surface]** With a surface, the layout has a `surface` array after `bonds`
(the key is absent without one), with one entry per drawn point, in the order
of the file:

```json
{
  "surface": [
    {"point": 509, "group": 9, "x": 312.16, "y": 281.62, "r": 10.0,
     "depth": 1.9987, "value": 0.18225617, "side": "front"}
  ]
}
```

`point` is the point's number (the file's `point` column, or its 1-based
row), `group` its entry in the group column (a number where it is a whole
number, else text; `null` without groups), `x`, `y` the centre of its dot,
`r` the dot's radius, `depth` the camera z in Angstrom from the same origin as
the atoms' `depth`, `value` its value as written in the file (`null` without
`--surface-value`), and `side` is `front` or `back`. Points on a side that
`--surface-side` leaves out are not listed; points outside the canvas of a
detail are. All of it comes from the code that draws the dots.

## `quickortep info`

Prints one JSON object describing a file, so that atom numbers, frames and
detected bonds can be looked up before rendering:

```json
{
  "input": "calc.log", "format": "gaussian",
  "frame_count": 40,
  "energies": {"available": true, "min_frame": 31, "max_frame": 12},
  "frequencies": {"available": true, "frame": 40, "modes": 93,
                  "imaginary": [{"mode": 1, "wavenumber": -412.6}],
                  "lowest": [-412.6, 31.2, 45.9]},
  "frame": 40,
  "energy_hartree": -552.123456,
  "atoms": [{"index": 1, "element": "C", "x": 0.0, "y": 0.0, "z": 0.0}],
  "bonds": [{"atoms": [1, 2], "kind": "covalent", "length_angstrom": 1.523}],
  "bond_changes": [
    {"atoms": [1, 4],
     "first":    {"frame": 1,  "length_angstrom": 3.7875, "bonded": false},
     "selected": {"frame": 12, "length_angstrom": 2.3981, "bonded": false},
     "last":     {"frame": 40, "length_angstrom": 1.8239, "bonded": true}}
  ],
  "warnings": []
}
```

`--frame SPEC` (or `file@SPEC`) chooses the frame whose atoms and bonds are
listed (default `last`).

**[impl]** Details:

- `format` is `xyz`, `gaussian` or `orca`.
- `energies.min_frame` / `max_frame` are 1-based, `null` without energies.
- `frequencies` describes the listed frame's frequency data if it has some,
  otherwise the last frame that has; `imaginary` lists the modes with negative
  wavenumber (cm⁻¹) by 1-based mode number; `lowest` holds up to three lowest
  wavenumbers in ascending order. Without frequency data:
  `{"available": false, "frame": null, "modes": 0, "imaginary": [], "lowest": []}`.
- `bonds` are the viewer's detected bonds and non-covalent contacts (no edits).
- Coordinates are in Angstrom, rounded to 1e-6; lengths to 1e-4.
- **[impl, added]** `bond_changes` helps find forming and breaking bonds along
  a path (IRC, scan, optimisation): every atom pair whose covalent bond, by the
  viewer's detection (`chem::bond_detection`, covalent radii + 0.3 Å), is
  present in some but not all of the first frame, the listed (`selected`)
  frame and the last frame, with the distance and the bonded flag at each of
  the three, sorted by atom numbers. `[]` if nothing changes. `null` for a
  single-frame file, and `null` with an entry in `warnings` if those frames
  cannot be read, have a non-finite coordinate, or do not have the same atoms
  in the same order. Non-covalent contacts are not considered.
- **[impl, added]** `warnings`: messages about the file (currently only why
  `bond_changes` is `null`); also printed on stderr.

## Known limitations

**[impl]**

- Output files with several jobs (Gaussian or ORCA): the parsers attach the
  frequency data to one geometry of the file without checking that it is the
  frequency job's own: Gaussian to the file's last geometry; ORCA to the
  optimisation cycle printed before the frequency section (the last geometry
  if the file has no optimisation cycles). So `--mode` can pair one job's
  normal mode with another job's geometry. A displacement table that is cut
  off is read as zeros for its missing part. Check `info`'s `frequencies.frame`
  and look at the arrows; when in doubt, split the file so that the frequency
  job and its geometry are alone in it.
- The frequency data must belong to the drawn frame (see `--mode`).
- XYZ / TRJ: a coordinate unit declared in the first frame's comment
  (`coord=bohr`, ...) applies to every frame; units declared in later frames
  are ignored.
- Drawing order is decided on depths rounded to 1e-6 Angstrom. Two structures
  that differ only by floating-point noise are drawn the same way, except when
  an atom's depth sits exactly on a rounding boundary.
- Fog is skipped when the depth spread of the drawing is below 0.001 Angstrom
  (the Python original fogs any non-zero spread).
- Label boxes are measured and drawn without room for descenders (element
  symbols and digits have none; a symbol such as `Mg` can touch the box edge).

- **[surface]** A surface is not drawn in the interactive viewer, only by
  `render`. Its mesh is built per group in a time that grows with the square
  of the number of points of the group, and its sides with points times
  spheres: meant for the thousands of points of a molecular cavity.
- **[surface]** The sides of a surface are decided from the spheres of the
  groups that have points in the file; a file that holds only part of a
  surface gives the sides of that part.

## Not supported (on purpose)

- The viewer's grid, axes, HUD, messages and graphs.
- PDF/EPS output (convert the SVG).
- Trajectory animation output.

## Changes made during implementation

Points where the text above was changed or made precise (all marked
**[impl]**). None of them changes the documented defaults or JSON shapes.

1. Exit status 2 also covers arguments that do not fit the input (atom/frame
   out of range, no energies for `min`/`max`, no frequency data for `--mode`,
   unsupported file type, colliding output paths). Warnings also go to stderr.
2. `-h`, `-V`, `-q` short forms; the no-argument usage names the headless
   commands and takes its version number from the package.
3. `@SPEC` splitting rule, and a usage error for a bad suffix on an existing
   file.
4. `--fit` cannot be combined with `--size` or `--scale`; `--scale` alone
   crops to content; `--size` fits with padding.
5. The computed scale is rounded down to 4 significant digits (reproducible
   with `--scale`); how the content box and the even padding are defined.
6. Sign rule of `--view auto`; definition of `centre`; `--view-matrix`
   tolerance (1e-6) and exact use; `--plane` duplicate and collinear-K errors;
   `--view-matrix` and `--plane` are exclusive.
7. `--align-atoms` needs at least 3 atoms; non-matching structures get their
   own view also with `--no-align`; what "the same rule" means.
8. Exact `--hydrogens polar` rule; warning for `--bond` to a hidden atom.
9. `--hide`, `--select-atoms`, `--select-bonds` are repeatable.
10. `--mode` is strict about the frame (the viewer is not), and the error names
    the frame that has the data; `--mode-scale` may be negative.
11. `--labels` / `--fog` values may follow with a space; a bare flag before an
    input file is not mistaken for a value.
12. How labels are coloured (theme HUD colour on the label box colour).
13. `--config` errors; `config` and `theme` values in the summary; precision of
    numbers; `pixels` only for PNG; inline arrays in the JSON layout.
14. Layout JSON: `r` of hidden atoms, origin of `depth`, which bonds are
    listed.
15. `info`: which frame `frequencies` describes, what `lowest` and `imaginary`
    hold, the shape without frequency data, `bonds` without edits.
16. PNG text rendering uses a system monospace font, loaded only when needed.

Second round (after an external review):

17. Output paths compared as files (normalised, symlinks and hard links); an
    output may not be one of the inputs.
18. `--mode` on a mode with all-zero displacements, and a drawn frame with a
    non-finite coordinate, are errors (exit 1); "Known limitations" section.
19. Ranges: `--scale` (0, 10000], `--fit`/`--size` sides 16 to 20000, `--pad`
    0 to 5000, PNG sides at most 30000 px (and 400 million pixels); a fitted
    scale is at most 10000 and a fitted canvas never exceeds the `--fit` box.
20. PNG background filled before drawing (no translucent edges).
21. Atom lists are checked against the input before ranges are expanded.
22. `--plane` with two listed atoms at the same position is an error.
23. Skipped config files and an unknown `[theme] base` appear in `warnings`;
    non-finite config numbers and a covalent `segment_length` below 0.01 stop
    the run (exit 1).
24. A label is measured as its drawn box.
25. Shared code: draw order at equal depth; arrowheads along the shaft (their
    length rule was changed again in point 29); shadow offsets keep their sign (zero stays zero);
    XYZ comment energies (`E value` anywhere, ORCA trajectories); SVG numbers
    with 2 decimals; label colours of print/light (changed by the owner).

Third round (after usability tests):

26. `--bond ...@N` applies an edit to some inputs only; help says how each
    bond kind looks.
27. `info` reports `bond_changes` (and `warnings`).
28. Layout JSON: `label_dir` on every atom, `vector_tip` with `--mode`.
29. Arrowhead length fixed in Angstrom (not scaled by `--mode-scale`); half
    the arrow if the arrow is shorter (shared renderer; the Python rule, except
    that a shortened head is also narrower).
30. Output templates: any template whose paths differ is accepted; the
    collision message names the inputs and the placeholders.
31. `quickortep docs` prints this document.

Fourth round (after a second external review):

32. Destinations compared by file identity (symlinks resolved before `..`,
    device and inode, case-folded on macOS); the config file is protected too.
33. All-or-nothing writes: temporary files, then renames.
34. `vector_tip` from each atom's own displacement.
35. `bond_changes` needs finite comparison frames; `info` warnings on stderr.
36. `--mode-scale` magnitude at most 1000; a drawing over 20000 px in any
    mode is a usage error; nothing non-finite in the JSON.
37. An arrow is drawn by its drawn length (shared renderer); a mode with no
    drawable arrow is refused with a hint.
38. Energy comments with punctuation; non-finite energies and wavenumbers
    count as absent; `--mode` on a non-finite wavenumber is an error.
39. `label_dir` is the bisector of the largest angular gap (a hint).
40. `--view-matrix` accepts the summary's JSON form.
41. More known limitations; the arrowhead rule stated on its own terms.

Point-cloud surfaces and the detail view (**[surface]**, added after the
four rounds above; nothing changes for a call without the new flags, and the
JSON gets no new keys then):

42. `--surface FILE[@N]` with `--surface-group`, `--surface-wire`,
    `--surface-value`, `--surface-value-max`, `--surface-fade`,
    `--surface-mark`, `--surface-side`, `--surface-style`; the `[surface]`
    table of the config file.
43. `--center-atoms LIST` (with `--size`, and `--scale` to zoom in).
44. Summary: `surface_value_scale`, and `surface` per render. Layout JSON:
    `surface`, one entry per drawn point.
45. Shared code: `render::surface` (the drawn elements, merged into the
    molecule's depth order around `molecule_renderer::draw_all`);
    `Canvas::draw_line_alpha`, `draw_filled_circle_alpha` and
    `draw_circle_border_alpha`, translucent primitives with opaque defaults
    (the X11 canvas is unchanged) that the SVG canvas writes with
    `stroke-opacity` / `fill-opacity`; `RenderConfig::surface`.
46. A surface file counts among the files the run reads.

Dimming (**[dim]**, added after the surfaces; nothing changes for a call
without the new flags, and the JSON gets no new keys then):

47. `--dim LIST[@N]`, `--focus LIST[@N]` and `--dim-strength F`; `[dim]
    strength` in the config file (0 to 1, built-in 0.65).
48. Summary: `atoms_dimmed` per render. Layout JSON: `dimmed` per atom.
49. Shared code: `OrtepAtom::dimmed` and `ZObject::dimmed`;
    `bond_renderer::segment_spans` and `SegmentSpan::part` (the segments of
    `segment_bond`, which is now built from them), so that
    `molecule_renderer::render` cuts a half-dimmed bond as an undimmed one
    and splits only the segment across the colour change;
    `molecule_renderer::draw_all` and `draw_labels` paint dimmed objects
    through `render::dim::Faded`, a canvas that blends every colour towards
    the background; selection overlays are painted unfaded;
    `RenderConfig::dim_strength`.
50. Viewer: `z` (dim all but the selection; again, or with nothing selected:
    undim) and `Z` (dim the selection), the selection kept; the HUDs count
    the dimmed atoms; the `s` export keeps them. A normal-mode arrow is no
    longer picked as a bond by a click (`zobjects::ARROW_SHAFT`).
51. An atom list built in code (a `RenderRequest` not made by the parser)
    that holds atom 0 is a usage error, for every list.

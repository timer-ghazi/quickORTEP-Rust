---
name: quickortep
description: Use whenever a molecular structure has to be drawn - a figure of a molecule, transition state, complex or reaction path for a slide deck, paper, report or web page, or a picture to check a geometry - from an .xyz/.trj file or a Gaussian/ORCA output. Renders ORTEP-style ball-and-stick pictures (SVG and PNG) in Qadir's quickORTEP style with the `quickortep render` command; to highlight one part (a reaction centre, an active site) it dims the rest. Use it instead of writing drawing code or using draw_xyz.py, matplotlib, RDKit or PyMOL for structure pictures.
---

# quickORTEP renders

`quickortep render` draws structures in the quickORTEP style without a display:
meridian arcs on atoms, tapered bonds, element colours. It writes SVG and PNG
(the PNG is the SVG rasterised, so they are the same picture) and prints a JSON
summary. `quickortep info` describes a file. Both are part of the quickORTEP
viewer binary, version 0.2.0 or later.

```bash
quickortep --version            # must print 0.2.0 or later
quickortep render --help        # every flag, with defaults and examples
quickortep docs                 # the full contract (JSON shapes, conventions)
```

If the command is missing or older, build it from the `quickORTEP-Rust`
repository (`agents/install.sh` builds it and installs the binary and this
skill). Do not fall back to another drawing tool without telling the user.

## The loop

1. **Look up the file**: `quickortep info calc.log` (or `file@FRAME`).
2. **Render a PNG and look at it** with your image-reading tool. Never hand
   over a view you have not looked at.
3. **Adjust** the view or what is drawn, and look again.
4. **Write the final files**: SVG for vector use, plus PNG.

```bash
quickortep info ts.xyz
quickortep render ts.xyz -o check.png                    # first look
quickortep render ts.xyz --labels -o check.png           # atom numbers on the picture
quickortep render ts.xyz --plane 3,7,9 --rotate x:-20 -o check.png
quickortep render ts.xyz --plane 3,7,9 --rotate x:-20 -o fig/ts.svg -o fig/ts.png
```

`info` prints JSON. The parts you will use:

```json
{"frame_count": 187, "frame": 86, "energy_hartree": -1107.005,
 "energies": {"available": true, "min_frame": 159, "max_frame": 86},
 "frequencies": {"available": false, "modes": 0, "imaginary": [], "lowest": []},
 "atoms": [{"index": 1, "element": "S", "x": 0.1, "y": 0.2, "z": 0.3}],
 "bonds": [{"atoms": [1, 12], "kind": "covalent", "length_angstrom": 1.857}],
 "bond_changes": [{"atoms": [1, 4],
   "first": {"frame": 1, "length_angstrom": 3.79, "bonded": false},
   "selected": {"frame": 86, "length_angstrom": 2.40, "bonded": false},
   "last": {"frame": 187, "length_angstrom": 1.82, "bonded": true}}]}
```

Atom numbers are 1-based, in file order, everywhere (flags, labels, JSON).

## Style

- **White page (paper, report, light slide): no style flags.** The default is
  the print look: white background, black outlines.
- **Dark slide or dark page: `--theme scifi --transparent`**, so the figure
  sits on the page's own background. The print look has black bonds and is
  unreadable on dark. To check such a figure, render the check PNG *without*
  `--transparent` (the theme then paints its own dark background): a
  transparent PNG shown on a viewer's white backdrop gives the wrong
  impression of its contrast.
- Leave `--fog` and `--effects` off unless the user asks for depth cues;
  `--effects both --fog` is the full 3D look.
- Do not restyle the output afterwards (no recolouring, no edited strokes).
  A different look belongs in the user's `quickortep.toml`, which the command
  finds by itself: sizes and thicknesses always apply; its colours apply only
  with `--theme config`.
- Keep text out of finished pictures (no `--labels`); label in the document,
  positioned from `--meta` (below).

## Choosing the view

The camera is right-handed: x right, y up, z towards the viewer. The command
never draws a mirror image, so **never flip or mirror its output** (image
tools, CSS `scaleX(-1)`, negative SVG scales): that turns a molecule into its
enantiomer. Change the view with the flags instead.

| Want | Flag |
|------|------|
| A sensible start (long axis horizontal, flattest side facing you) | nothing (`--view auto`) |
| A group of atoms flat in the picture | `--plane I,J,K` (I→J points right; more atoms = best plane) |
| Turn it | `--rotate y:30` about the vertical axis, `x:` tilts, `z:` spins in the page; `--rotate x:-20,y:30` applies in that order |
| The other side | `--rotate y:180` |
| The file's own axes | `--view file` |
| Exactly the view of an earlier render | `--view-matrix '[[..],[..],[..]]'` = that render's `view_matrix`, pasted as printed in its JSON summary (quoted), with `--no-align` and `--scale` = its `scale_px_per_angstrom` |

Cage-like or crowded molecules often need a tilt after the automatic view
(`--rotate x:30,y:20`) before the reacting atoms stop hiding each other.

## What is drawn

- Bonds are detected from covalent radii; hydrogen bonds and sigma-hole
  contacts are detected and drawn dashed (`--no-nci` turns that off).
- **Partial bonds of a transition state are usually not detected.** Add them:
  `--bond I-J:ts`. Kinds: `ts` (thinner solid, in the theme's TS colour),
  `nci` (dashed), `distance` (thin line), `none` (remove), no kind = covalent.
  Several: `--bond 3-7:ts,7-12:ts`.
- **Which bonds form or break:** on a path (IRC, scan, optimisation),
  `quickortep info path.xyz@max` lists `bond_changes`: every pair whose
  bonded/not-bonded status differs among the first, the selected and the last
  frame, with its length at each. Read the three lengths: a pair whose length
  at the selected frame lies clearly between its first and last values is
  forming/breaking there; one still at its starting length has not begun to
  change at that frame (leave it alone); a pair bonded only at the selected
  frame is a transient contact. Without a path, compare the `bonds` of
  reactant and product, or ask the user.
- `--hydrogens polar` hides hydrogens on carbon (the usual choice for larger
  organic structures) but keeps O–H, N–H and any hydrogen that is in a
  `--bond` or in a detected contact; `--hydrogens none` hides all;
  `--hide 12-20` hides the listed atoms.
- Frames: `file@N`, `@first`, `@last` (default), `@min`, `@max` (by energy).
  Energies and frame count are in `info`.
- Normal modes (frequency jobs): `--mode N`, numbered as in the output file.
  Take N from `info`: `frequencies.imaginary` lists each imaginary mode's
  number and wavenumber, `frequencies.lowest` the first few wavenumbers, and
  `frequencies.frame` the frame the data belong to (render that frame; it is
  normally the last). `--mode-scale 2` lengthens the arrows, a negative value
  reverses them. Arrows pointing at the viewer are seen end-on and nearly
  vanish: turn the view so the motion lies in the page.

## Drawing the eye to one part (dimming)

For a figure about one part of a molecule (a reaction centre, an –SNO
group, an active site), dim the rest instead of hiding it: the context stays
recognisable, the eye goes to the bright part. This is the way to highlight
atoms: do not recolour them or edit the output.

```bash
# keep atoms 1-6 bright, fade every other atom towards the background
quickortep render ts.xyz --focus 1-6 --bond 2-5:ts -o fig.png
# fade one spectator group only (e.g. a solvent molecule, atoms 21-29)
quickortep render complex.xyz --dim 21-29 -o fig.png
```

- `--focus LIST` dims every atom not listed; `--dim LIST` dims the listed
  atoms; with both, an atom is dimmed if either dims it. Take the numbers
  from `info`.
- A dimmed atom's fill, outline, label and arrow fade, and so does its half
  of each bond: a bond leaving the bright part changes colour in its middle.
  Rings from `--select-atoms` and surfaces are not dimmed. Nothing moves or
  changes size.
- `--dim-strength F` (0 to 1, default 0.65) sets how far the dimmed part
  fades: about 0.5 keeps more of the context, 0.8 leaves a ghost.
- The fade goes towards the theme's background colour, also with
  `--transparent`: on dark slides use `--theme scifi --transparent` as usual;
  on white pages the default print theme.
- Several inputs: `--focus 1-6@2` applies to input 2 only, as `@N` does for
  `--bond`; without `@N` a list applies to every input (fine for an IRC row,
  where the numbering is the same).
- The summary's `atoms_dimmed` (per render) and the layout's per-atom
  `dimmed` show what was dimmed; a warning says when nothing, or everything,
  was dimmed.

## Several structures that belong together

Render them in ONE call. They then share one scale, and structures with the
same atoms in the same order are superposed on the reference and drawn in its
view, so a reactant / TS / product row is directly comparable.

```bash
quickortep render irc.xyz@first irc.xyz@max irc.xyz@last --ref 2 \
    --hydrogens polar --bond 1-4:ts@2,3-17:ts@2 --size 820x470 \
    -o 'fig/irc_{n}.svg' -o 'fig/irc_{n}.png' --meta 'fig/irc_{n}.json'
```

- `--bond ...@2` applies the edit to input 2 only; without `@N` an edit
  applies to every input (a TS bond would then also appear in reactant and
  product).
- `{n}` is the input's position (1, 2, 3), `{name}` its file stem, `{frame}`
  its frame number; the resulting paths must differ.
- `--ref N` picks the structure whose view is used (usually the TS).
- If a moving fragment spoils the superposition (see `align_rmsd_angstrom`),
  fit on the rigid part: `--align-atoms 3-9`.
- Use `--size WxH` for panels that will sit side by side: every canvas is then
  the same size, so equal display widths keep the common scale. With the
  default cropping the canvases differ; then display each at a width
  proportional to its `canvas` width.
- Figures from separate calls can share a scale with `--scale S`.

## A surface of points over the molecule (PCM cavity)

When the user has a surface as a table of points (the tesserae of a PCM
cavity, with charges or other per-point values) and wants to see it on the
structure, add `--surface`. It draws a wireframe cage (thin sticks between
neighbouring points) with a dot on every point, in depth order with the
atoms: the near side over the molecule, the far side dimmer behind it. (If
`quickortep render --help` lists no `--surface`, the installed binary is
older than this feature: rebuild it.)

```bash
quickortep render a/frame.xyz b/frame.xyz --ref 1 \
    --surface a/points.tsv@1 --surface b/points.tsv@2 \
    --surface-value q_tot --surface-fade switch \
    --plane 8,1,9 --rotate z:49 --theme scifi --transparent \
    -o 'fig/cavity_{n}.svg' -o 'fig/cavity_{n}.png' --meta 'fig/cavity_{n}.json'
```

- **The file**: text with a header line and one row per point, tab- or
  blank-separated, with columns `x y z` in Angstrom **in the coordinate
  frame of the structure file** (the same frame, not merely the same
  geometry: a program may print its surface points in another orientation
  than the input). Other columns are picked by name. Read the warnings: "not
  on a sphere about it" means the points and the structure are in different
  frames.
- `FILE@N` gives a file to input N; without `@N` it goes to every input. The
  points follow their structure through the view and the superposition.
- `--surface-value COLUMN`: dot area is proportional to \|value\|, colour
  gives the sign (magenta/green on dark themes, neutral below 2 % of the
  scale). All surfaces of one call share one scale, so panels are comparable;
  the summary reports it as `surface_value_scale`. For pictures from separate
  calls pass that number as `--surface-value-max`.
- `--surface-fade COLUMN` (values 0 to 1, e.g. Gaussian's switching weight):
  points with a low value and their sticks are fainter.
- `--surface-group COLUMN`: which sphere a point is on (default `atom`, then
  `sphere`); sticks join neighbours on the same sphere, and the openings
  between intersecting spheres stay open. `--surface-wire off`: dots only.
- `--surface-side front` drops the far side; `--surface-mark 509,1380`
  puts a ring around points (numbers from the `point` column).
- **A detail**: `--center-atoms 1,8,9 --size 800x600 --scale 160` puts those
  atoms' centroid at the canvas centre and cuts off the rest. Above 50 px per
  Angstrom the dots and sticks keep their pixel size, so points that almost
  coincide separate in the detail; in the overview their dots overlap.
- Choose the view so that the region of interest is on the near side (a
  point's `side` is in `--meta`); look at the PNG as always.
- Colours, widths and opacities: `--surface-style wire_opacity=0.4,dot_max_radius=0.3`
  (keys in `render --help`), or `[surface]` in `quickortep.toml`.
- `--meta` lists every drawn point (`point`, `group`, pixel `x`, `y`, `r`,
  `depth`, `value`, `side`) for annotating; the picture itself has no text.

## Size and resolution

Sizes are in SVG units (CSS px). Default: fitted into 800x800 and cropped to
the content plus 16 px padding, so the canvas has the molecule's aspect ratio
(read `canvas` in the summary). `--fit WxH` changes the box, `--size WxH`
forces an exact canvas, `--pad PX` the margin. PNG resolution: `--png-scale 2`
(default, 2 px per unit) or `--png-width N`. For print, use the SVG or a large
`--png-width`.

## Labels and annotations

`--meta fig/ts.json` writes pixel geometry in the SVG's coordinates (origin
top-left, y down): for each atom its centre `x`,`y`, radius `r`, `depth`, and
`label_dir`, a unit vector towards its free side (away from its bonds); for
each bond its end points, `mid` point, `kind` and `length_angstrom`.

- An atom label goes at `(x, y) + (r + 6) * label_dir`, anchored on the side
  it points to. `label_dir` is a hint (the widest gap between the atom's
  bonds), not a guarantee: look at the result and nudge a label that still
  touches a bond or another atom.
- A distance label goes at the bond's `mid`, shifted a few px along the
  bond's normal.
- Overlay the labels in the document (absolutely positioned HTML over the
  image, SVG `<text>` in a wrapper `<svg>`, a slide text box), scaled by the
  same factor as the image. Give text a thin halo in the background colour if
  it can cross a bond.

## The summary

stdout is one JSON object: `scale_px_per_angstrom` and `warnings` at the top
level; per render `frame`, `atoms_drawn`, bond counts by kind, `canvas`,
output paths, `view_matrix`, `aligned_to`, `align_rmsd_angstrom`; with a
surface also `surface_value_scale` and per render `surface` (points and
sticks drawn, the value range); with `--dim` or `--focus` per render
`atoms_dimmed`. Read the warnings. Exit status 0 = written, 2 = bad
arguments (the message says what is accepted), 1 = other failure. Keep the
command line next to the figure (speaker notes, caption source, a comment),
so it can be regenerated.

## Before you hand over a figure

- You looked at the PNG: the reacting atoms are visible, nothing important is
  hidden, the molecule fills the frame.
- Partial bonds are drawn as `ts` in the structure where they are partial,
  and only there.
- Related structures came from one call (same scale and orientation).
- The style matches the background the figure will sit on.
- If part of it is dimmed: the bright part is what the figure is about, and
  the dimmed part is still recognisable (if not, lower `--dim-strength`).
- The output was not mirrored, recoloured or redrawn after rendering.

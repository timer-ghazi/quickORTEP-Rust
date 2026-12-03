//! End-to-end tests of `quickortep render --surface`: a cloud of surface
//! points drawn over the molecule. They drive the built binary on synthetic
//! points (two intersecting spheres) and check what it writes: the summary,
//! the layout JSON and the SVG. Each test runs in its own temp dir (also used
//! as HOME), so no config file is picked up from the developer's machine.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_quickortep"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .output()
        .expect("binary runs")
}

fn ok_json(dir: &Path, args: &[&str]) -> Value {
    let out = run(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "args {:?}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("stdout is one JSON object")
}

/// Exit status and stderr of a run that must fail.
fn fails(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = run(dir, args);
    let code = out.status.code().unwrap();
    assert_ne!(code, 0, "args {:?} must fail", args);
    (code, String::from_utf8_lossy(&out.stderr).to_string())
}

fn tmp() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

type P3 = [f64; 3];

/// `n` points spread evenly over the unit sphere (Fibonacci spiral).
fn fibonacci_sphere(n: usize) -> Vec<P3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|k| {
            let z = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
            let r = (1.0 - z * z).sqrt();
            let t = golden * k as f64;
            [r * t.cos(), r * t.sin(), z]
        })
        .collect()
}

fn dist(a: P3, b: P3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A rotation (about z by `c` degrees after about x by `a` degrees) and a shift.
fn moved(p: P3, a: f64, c: f64, shift: P3) -> P3 {
    let (sa, ca) = a.to_radians().sin_cos();
    let (sc, cc) = c.to_radians().sin_cos();
    let q = [p[0], ca * p[1] - sa * p[2], sa * p[1] + ca * p[2]];
    [cc * q[0] - sc * q[1] + shift[0], sc * q[0] + cc * q[1] + shift[1], q[2] + shift[2]]
}

/// One surface point of the synthetic cavity.
#[derive(Clone)]
struct Pt {
    number: usize,
    atom: usize,
    pos: P3,
    q: f64,
    switch: f64,
}

/// Two intersecting spheres: about atom 1 (S, radius 1.8) and atom 2 (O,
/// radius 1.5), each without the points buried in the other. The value `q`
/// runs from -1 to 1 along x; `switch` is small near the seam.
struct Cavity {
    atoms: Vec<(&'static str, P3)>,
    points: Vec<Pt>,
}

const CENTRES: [P3; 2] = [[0.0, 0.0, 0.0], [2.2, 0.4, 0.3]];
const RADII: [f64; 2] = [1.8, 1.5];

fn cavity() -> Cavity {
    let mut points = Vec::new();
    for (a, (centre, radius)) in CENTRES.iter().zip(RADII).enumerate() {
        let other = 1 - a;
        for u in fibonacci_sphere(if a == 0 { 130 } else { 90 }) {
            let pos = [centre[0] + radius * u[0], centre[1] + radius * u[1], centre[2] + radius * u[2]];
            let gap = dist(pos, CENTRES[other]) - RADII[other];
            if gap <= 0.0 {
                continue;
            }
            points.push(Pt { number: 0, atom: a + 1, pos, q: 0.0, switch: (gap / 0.5).min(1.0) });
        }
    }
    let (lo, hi) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.pos[0]), hi.max(p.pos[0])));
    for (k, p) in points.iter_mut().enumerate() {
        // point numbers that are not row numbers
        p.number = 1000 + k;
        p.q = 2.0 * (p.pos[0] - lo) / (hi - lo) - 1.0;
    }
    Cavity { atoms: vec![("S", CENTRES[0]), ("O", CENTRES[1])], points }
}

impl Cavity {
    /// Write `NAME.xyz` and `NAME.tsv` (columns point, atom, x, y, z, q, switch).
    fn write(&self, dir: &Path, name: &str) {
        let mut xyz = format!("{}\nsynthetic cavity\n", self.atoms.len());
        for (e, p) in &self.atoms {
            xyz.push_str(&format!("{} {:.8} {:.8} {:.8}\n", e, p[0], p[1], p[2]));
        }
        std::fs::write(dir.join(format!("{}.xyz", name)), xyz).unwrap();
        let mut tsv = String::from("point\tatom\tx\ty\tz\tq\tswitch\n");
        for p in &self.points {
            tsv.push_str(&format!(
                "{}\t{}\t{:.8}\t{:.8}\t{:.8}\t{:.8}\t{:.6}\n",
                p.number, p.atom, p.pos[0], p.pos[1], p.pos[2], p.q, p.switch
            ));
        }
        std::fs::write(dir.join(format!("{}.tsv", name)), tsv).unwrap();
    }

    /// The same cavity turned and shifted as a whole.
    fn moved(&self, a: f64, c: f64, shift: P3) -> Cavity {
        Cavity {
            atoms: self.atoms.iter().map(|(e, p)| (*e, moved(*p, a, c, shift))).collect(),
            points: self.points.iter().map(|p| Pt { pos: moved(p.pos, a, c, shift), ..p.clone() }).collect(),
        }
    }

    /// With a helium atom exactly on each of the listed points (indices into
    /// `points`): the atoms' pixel positions then say where those points
    /// must be drawn.
    fn with_markers(&self, which: &[usize]) -> Cavity {
        let mut atoms = self.atoms.clone();
        atoms.extend(which.iter().map(|&k| ("He", self.points[k].pos)));
        Cavity { atoms, points: self.points.clone() }
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

/// The entry of point `number` in a layout JSON's `surface` array.
fn surface_point(meta: &Value, number: usize) -> &Value {
    meta["surface"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["point"].as_u64() == Some(number as u64))
        .unwrap_or_else(|| panic!("point {} not in the layout", number))
}

/// The surface sticks of an SVG: `<line>` elements without round caps
/// (bond segments have them).
fn stick_lines(svg: &str) -> Vec<&str> {
    svg.lines().filter(|l| l.starts_with("<line") && !l.contains("stroke-linecap")).collect()
}

const MARKERS: [usize; 5] = [3, 40, 77, 120, 150];

// ── the option, the summary and the layout ──

#[test]
fn a_surface_is_drawn_and_reported() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    let n = c.points.len();
    let s = ok_json(
        d.path(),
        &["render", "cav.xyz", "--surface", "cav.tsv", "-o", "cav.svg", "-o", "cav.png", "--meta", "cav.json"],
    );
    // no value column: no value scale in the summary
    assert_eq!(keys(&s), ["quickortep", "theme", "config", "scale_px_per_angstrom", "renders", "warnings"]);
    assert!(s["warnings"].as_array().unwrap().is_empty(), "{}", s["warnings"]);
    let r = &s["renders"][0];
    assert_eq!(keys(r).last().unwrap(), "surface");
    let sf = &r["surface"];
    assert_eq!(
        keys(sf),
        [
            "file", "points", "points_drawn", "sticks", "sticks_drawn", "mesh", "group_column", "groups",
            "value_column", "value_range", "fade_column", "marked"
        ]
    );
    assert_eq!(sf["file"], "cav.tsv");
    assert_eq!(sf["points"], n);
    assert_eq!(sf["points_drawn"], n);
    assert_eq!(sf["mesh"], "hull");
    assert_eq!(sf["group_column"], "atom");
    assert_eq!(sf["groups"], 2);
    assert!(sf["value_column"].is_null() && sf["value_range"].is_null() && sf["fade_column"].is_null());
    let sticks = sf["sticks"].as_u64().unwrap() as usize;
    assert_eq!(sf["sticks_drawn"], sticks);
    // a triangulated surface with openings: between 2 and 3 sticks per point
    assert!(sticks > 2 * n && sticks < 3 * n, "{} sticks for {} points", sticks, n);

    let svg = std::fs::read_to_string(d.path().join("cav.svg")).unwrap();
    assert_eq!(stick_lines(&svg).len(), sticks);
    assert!(stick_lines(&svg).iter().all(|l| l.contains("stroke-opacity")), "sticks are translucent");
    assert!(!svg.contains("<text"), "no text in the picture");
    let png = std::fs::read(d.path().join("cav.png")).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

    let meta = read_json(&d.path().join("cav.json"));
    assert_eq!(keys(&meta).last().unwrap(), "surface");
    let pts = meta["surface"].as_array().unwrap();
    assert_eq!(pts.len(), n);
    assert_eq!(keys(&pts[0]), ["point", "group", "x", "y", "r", "depth", "value", "side"]);
    assert_eq!(pts[0]["point"], 1000);
    assert_eq!(pts[0]["group"], 1);
    assert!(pts[0]["value"].is_null());
    // the surface is part of the fitted picture: every dot inside the canvas, with the padding
    let (w, h) = (f(&meta["canvas"][0]), f(&meta["canvas"][1]));
    for p in pts {
        let (x, y, rr) = (f(&p["x"]), f(&p["y"]), f(&p["r"]));
        assert!(x - rr >= 15.9 && x + rr <= w - 15.9 && y - rr >= 15.9 && y + rr <= h - 15.9, "{}", p);
        assert!(p["side"] == "front" || p["side"] == "back");
    }
    // and it fills the fit box: the picture is as large as the surface allows
    assert!(w >= 798.0 || h >= 798.0, "{}x{}", w, h);
}

#[test]
fn without_a_surface_nothing_changes() {
    let d = tmp();
    cavity().write(d.path(), "cav");
    let s = ok_json(d.path(), &["render", "cav.xyz", "-o", "plain.svg", "--meta", "plain.json"]);
    assert!(s["renders"][0].get("surface").is_none());
    assert!(s.get("surface_value_scale").is_none());
    assert!(read_json(&d.path().join("plain.json")).get("surface").is_none());
    // the molecule under a surface is drawn exactly as without it: the same elements, in the same order
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--scale", "60", "-o", "with.svg", "--meta", "with.json"]);
    ok_json(d.path(), &["render", "cav.xyz", "--scale", "60", "-o", "bare.svg", "--meta", "bare.json"]);
    let (with, bare) = (read_json(&d.path().join("with.json")), read_json(&d.path().join("bare.json")));
    let shift = (f(&with["atoms"][0]["x"]) - f(&bare["atoms"][0]["x"]), f(&with["atoms"][0]["y"]) - f(&bare["atoms"][0]["y"]));
    let molecule = |name: &str| -> Vec<String> {
        std::fs::read_to_string(d.path().join(name))
            .unwrap()
            .lines()
            .filter(|l| !l.contains("-opacity") && (l.starts_with("<circle") || l.starts_with("<path") || l.contains("stroke-linecap")))
            .map(|l| l.split(' ').filter(|t| !t.starts_with("cx=") && !t.starts_with("cy=") && !t.starts_with("x1=") && !t.starts_with("y1=") && !t.starts_with("x2=") && !t.starts_with("y2=") && !t.starts_with("d=") && !t.contains('.')).collect::<Vec<_>>().join(" "))
            .collect()
    };
    assert_eq!(molecule("with.svg"), molecule("bare.svg"));
    assert!(shift.0.abs() > 1.0, "the canvas grew for the surface, so the molecule moved");
}

// ── the points go through the same transformation as the atoms ──

/// Views to test: every way of choosing one.
fn views() -> Vec<Vec<&'static str>> {
    vec![
        vec![],
        vec!["--view", "file"],
        vec!["--rotate", "x:35,y:-70,z:15"],
        vec!["--plane", "1,2,3"],
        vec!["--plane", "1,2,3", "--rotate", "y:180"],
        vec!["--view-matrix", "0,0,1,1,0,0,0,1,0"],
    ]
}

#[test]
fn points_are_drawn_where_atoms_at_the_same_place_are_drawn() {
    let d = tmp();
    let c = cavity().with_markers(&MARKERS);
    c.write(d.path(), "cav");
    for view in views() {
        let mut args = vec!["render", "cav.xyz", "--surface", "cav.tsv", "-o", "v.svg", "--meta", "v.json"];
        args.extend_from_slice(&view);
        ok_json(d.path(), &args);
        let meta = read_json(&d.path().join("v.json"));
        for (k, &which) in MARKERS.iter().enumerate() {
            let atom = &meta["atoms"][2 + k];
            assert_eq!(atom["element"], "He");
            let p = surface_point(&meta, c.points[which].number);
            assert!((f(&p["x"]) - f(&atom["x"])).abs() <= 0.011, "view {:?}: {} vs {}", view, p, atom);
            assert!((f(&p["y"]) - f(&atom["y"])).abs() <= 0.011, "view {:?}: {} vs {}", view, p, atom);
            assert!((f(&p["depth"]) - f(&atom["depth"])).abs() <= 1.1e-4, "view {:?}: {} vs {}", view, p, atom);
        }
    }
}

#[test]
fn a_turned_input_gives_the_same_picture_when_superposed() {
    let d = tmp();
    let c = cavity().with_markers(&MARKERS);
    c.write(d.path(), "a");
    // the same atoms and points, turned and shifted as a whole
    let turned = c.moved(25.0, 40.0, [3.0, -2.0, 7.5]);
    turned.write(d.path(), "b");
    let s = ok_json(
        d.path(),
        &[
            "render", "a.xyz", "b.xyz", "--surface", "a.tsv@1", "--surface", "b.tsv@2", "--surface-value", "q",
            "--rotate", "x:20,y:30", "-o", "{n}.svg", "--meta", "{n}.json",
        ],
    );
    assert_eq!(s["renders"][1]["aligned_to"], 1);
    assert!(f(&s["renders"][1]["align_rmsd_angstrom"]) < 1e-4);
    assert_eq!(s["renders"][0]["surface"]["file"], "a.tsv");
    assert_eq!(s["renders"][1]["surface"]["file"], "b.tsv");
    let (a, b) = (read_json(&d.path().join("1.json")), read_json(&d.path().join("2.json")));
    assert_eq!(a["canvas"], b["canvas"]);
    // atoms and points of the turned input land on the same pixels as those of the first
    for (pa, pb) in a["atoms"].as_array().unwrap().iter().zip(b["atoms"].as_array().unwrap()) {
        assert!((f(&pa["x"]) - f(&pb["x"])).abs() <= 0.02 && (f(&pa["y"]) - f(&pb["y"])).abs() <= 0.02, "{} {}", pa, pb);
    }
    let (sa, sb) = (a["surface"].as_array().unwrap(), b["surface"].as_array().unwrap());
    assert_eq!(sa.len(), sb.len());
    for (pa, pb) in sa.iter().zip(sb) {
        assert_eq!(pa["point"], pb["point"]);
        assert!((f(&pa["x"]) - f(&pb["x"])).abs() <= 0.02 && (f(&pa["y"]) - f(&pb["y"])).abs() <= 0.02, "{} {}", pa, pb);
        assert!((f(&pa["depth"]) - f(&pb["depth"])).abs() <= 2e-4);
        assert_eq!(pa["side"], pb["side"]);
        assert_eq!(pa["r"], pb["r"]);
    }
    // without superposition the turned input is drawn turned: its points still sit on its atoms
    ok_json(
        d.path(),
        &["render", "a.xyz", "b.xyz", "--surface", "a.tsv@1", "--surface", "b.tsv@2", "--no-align", "--view", "file", "-o", "n{n}.svg", "--meta", "n{n}.json"],
    );
    let (a, b) = (read_json(&d.path().join("n1.json")), read_json(&d.path().join("n2.json")));
    let mut differs = false;
    for (k, &which) in MARKERS.iter().enumerate() {
        for meta in [&a, &b] {
            let atom = &meta["atoms"][2 + k];
            let p = surface_point(meta, c.points[which].number);
            assert!((f(&p["x"]) - f(&atom["x"])).abs() <= 0.011 && (f(&p["y"]) - f(&atom["y"])).abs() <= 0.011);
        }
        let (pa, pb) = (surface_point(&a, c.points[which].number), surface_point(&b, c.points[which].number));
        differs |= (f(&pa["depth"]) - f(&pb["depth"])).abs() > 0.05;
    }
    assert!(differs, "the turned input must look different without superposition");
}

#[test]
fn the_file_view_puts_x_right_y_up_z_towards_the_viewer() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--view", "file", "-o", "f.svg", "--meta", "f.json"]);
    let scale = f(&s["scale_px_per_angstrom"]);
    let meta = read_json(&d.path().join("f.json"));
    // origin of the picture: atom 1 is at the file's origin
    let (ox, oy, od) = (f(&meta["atoms"][0]["x"]), f(&meta["atoms"][0]["y"]), f(&meta["atoms"][0]["depth"]));
    for p in &c.points {
        let m = surface_point(&meta, p.number);
        assert!((f(&m["x"]) - (ox + scale * p.pos[0])).abs() <= 0.02, "{}", m);
        assert!((f(&m["y"]) - (oy - scale * p.pos[1])).abs() <= 0.02, "+y is up: {}", m);
        assert!((f(&m["depth"]) - (od + p.pos[2])).abs() <= 2e-4, "+z is towards the viewer: {}", m);
    }
}

#[test]
fn the_surface_is_never_a_mirror_image() {
    // four points that do not lie in one plane: the handedness of the drawn
    // points (pixel x, pixel y flipped up, depth) is that of the file
    let d = tmp();
    let c = cavity().with_markers(&MARKERS);
    c.write(d.path(), "cav");
    let four = [5usize, 60, 110, 160];
    let triple = |v: [[f64; 3]; 4]| -> f64 {
        let e = |k: usize| [v[k][0] - v[0][0], v[k][1] - v[0][1], v[k][2] - v[0][2]];
        let (a, b, c) = (e(1), e(2), e(3));
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    let in_file = triple([c.points[four[0]].pos, c.points[four[1]].pos, c.points[four[2]].pos, c.points[four[3]].pos]);
    assert!(in_file.abs() > 0.1, "the four points must span a volume");
    for view in views() {
        let mut args = vec!["render", "cav.xyz", "--surface", "cav.tsv", "-o", "m.svg", "--meta", "m.json"];
        args.extend_from_slice(&view);
        let s = ok_json(d.path(), &args);
        let scale = f(&s["scale_px_per_angstrom"]);
        let meta = read_json(&d.path().join("m.json"));
        let drawn = four.map(|k| {
            let p = surface_point(&meta, c.points[k].number);
            [f(&p["x"]) / scale, -f(&p["y"]) / scale, f(&p["depth"])]
        });
        let in_picture = triple(drawn);
        assert!(
            (in_picture - in_file).abs() < 0.02 * in_file.abs(),
            "view {:?}: volume {} in the file, {} in the picture (a mirror image would give {})",
            view,
            in_file,
            in_picture,
            -in_file
        );
    }
}

// ── depth: the near side over the molecule, the far side behind it ──

#[test]
fn the_near_side_is_drawn_after_the_atom_and_the_far_side_before_it() {
    let d = tmp();
    // one atom with its whole sphere: the atom is at depth 0
    let points: Vec<Pt> = fibonacci_sphere(80)
        .iter()
        .enumerate()
        .map(|(k, u)| Pt { number: k + 1, atom: 1, pos: [1.8 * u[0], 1.8 * u[1], 1.8 * u[2]], q: 0.0, switch: 1.0 })
        .collect();
    let c = Cavity { atoms: vec![("S", [0.0, 0.0, 0.0])], points };
    c.write(d.path(), "one");
    ok_json(d.path(), &["render", "one.xyz", "--surface", "one.tsv", "--view", "file", "-o", "one.svg", "--meta", "one.json"]);
    let svg = std::fs::read_to_string(d.path().join("one.svg")).unwrap();
    let meta = read_json(&d.path().join("one.json"));
    let lines: Vec<&str> = svg.lines().collect();
    let atom_at = lines.iter().position(|l| l.starts_with("<circle") && l.contains("fill=\"#ffc832\"")).expect("the S atom");
    let (mut near, mut far) = (0, 0);
    for p in meta["surface"].as_array().unwrap() {
        let tag = format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\"", f(&p["x"]), f(&p["y"]), f(&p["r"]));
        let at = lines.iter().position(|l| l.starts_with(&tag)).unwrap_or_else(|| panic!("no dot {}", tag));
        let depth = f(&p["depth"]);
        if depth > 0.01 {
            assert!(at > atom_at, "a point nearer than the atom is drawn after it: {}", p);
            assert_eq!(p["side"], "front");
            assert!(!lines[at].contains("fill-opacity=\"0.3"), "the near side is not dimmed: {}", lines[at]);
            near += 1;
        } else if depth < -0.01 {
            assert!(at < atom_at, "a point behind the atom is drawn before it: {}", p);
            far += 1;
            // the back of the sphere, except a narrow band at the limb, is the far side: dimmer
            if depth < -0.5 {
                assert_eq!(p["side"], "back");
                assert!(lines[at].contains("fill-opacity=\"0.32\""), "{}", lines[at]);
            }
        }
    }
    assert!(near > 30 && far > 30, "{} near, {} far", near, far);
    // sticks too: some before the atom, some after
    let sticks: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("<line") && !l.contains("stroke-linecap")).map(|(k, _)| k).collect();
    assert!(sticks.iter().any(|&k| k < atom_at) && sticks.iter().any(|&k| k > atom_at));

    // front / back alone
    let front = ok_json(d.path(), &["render", "one.xyz", "--surface", "one.tsv", "--view", "file", "--surface-side", "front", "-o", "fr.svg", "--meta", "fr.json"]);
    let back = ok_json(d.path(), &["render", "one.xyz", "--surface", "one.tsv", "--view", "file", "--surface-side", "back", "-o", "bk.svg", "--meta", "bk.json"]);
    let (nf, nb) = (front["renders"][0]["surface"]["points_drawn"].as_u64().unwrap(), back["renders"][0]["surface"]["points_drawn"].as_u64().unwrap());
    assert_eq!(nf + nb, 80);
    assert!(nf >= 40 && nb >= 30, "{} front, {} back", nf, nb);
    let fr = read_json(&d.path().join("fr.json"));
    assert_eq!(fr["surface"].as_array().unwrap().len() as u64, nf);
    assert!(fr["surface"].as_array().unwrap().iter().all(|p| p["side"] == "front"));
    let sf = front["renders"][0]["surface"]["sticks_drawn"].as_u64().unwrap();
    let sb = back["renders"][0]["surface"]["sticks_drawn"].as_u64().unwrap();
    assert_eq!(sf + sb, front["renders"][0]["surface"]["sticks"].as_u64().unwrap());
    assert_eq!(front["renders"][0]["surface"]["sticks"], 3 * 80 - 6, "a whole sphere is a closed triangulation");
}

// ── values: one scale for the whole call ──

#[test]
fn the_dots_of_one_call_share_one_value_scale() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "big");
    // the same cavity with values a quarter as large
    let small = Cavity { atoms: c.atoms.clone(), points: c.points.iter().map(|p| Pt { q: 0.25 * p.q, ..p.clone() }).collect() };
    small.write(d.path(), "small");
    let largest = |meta: &Value| meta["surface"].as_array().unwrap().iter().map(|p| f(&p["r"])).fold(0.0, f64::max);
    let smallest = |meta: &Value| meta["surface"].as_array().unwrap().iter().map(|p| f(&p["r"])).fold(f64::INFINITY, f64::min);

    let s = ok_json(
        d.path(),
        &["render", "big.xyz", "small.xyz", "--surface", "big.tsv@1", "--surface", "small.tsv@2", "--surface-value", "q", "-o", "{n}.svg", "--meta", "{n}.json"],
    );
    assert_eq!(keys(&s)[4], "surface_value_scale");
    assert_eq!(s["surface_value_scale"], 1.0);
    assert_eq!(s["renders"][0]["surface"]["value_column"], "q");
    assert_eq!(s["renders"][0]["surface"]["value_range"], serde_json::json!([-1.0, 1.0]));
    assert_eq!(s["renders"][1]["surface"]["value_range"], serde_json::json!([-0.25, 0.25]));
    let (big, small_meta) = (read_json(&d.path().join("1.json")), read_json(&d.path().join("2.json")));
    let (r_big, r_small) = (largest(&big), largest(&small_meta));
    // area proportional to |value|: a quarter of the value, half the radius
    assert!((r_small - 0.5 * r_big).abs() <= 0.011, "{} and {}", r_big, r_small);
    assert!(smallest(&big) < 0.25 * r_big, "values near zero get the small dot");
    assert!((f(&surface_point(&big, 1000)["value"]) - c.points[0].q).abs() < 1e-8, "the value as written in the file");

    // alone, the second input is drawn on its own scale: its largest dot is as large as the first's was
    let alone = ok_json(d.path(), &["render", "small.xyz", "--surface", "small.tsv", "--surface-value", "q", "--scale", &s["scale_px_per_angstrom"].to_string(), "-o", "alone.svg", "--meta", "alone.json"]);
    assert_eq!(alone["surface_value_scale"], 0.25);
    assert!((largest(&read_json(&d.path().join("alone.json"))) - r_big).abs() <= 0.011);

    // a given scale: values of 1 on a scale of 4 give half the radius; values above the scale are capped, with a warning
    let wide = ok_json(d.path(), &["render", "big.xyz", "--surface", "big.tsv", "--surface-value", "q", "--surface-value-max", "4", "--scale", &s["scale_px_per_angstrom"].to_string(), "-o", "wide.svg", "--meta", "wide.json"]);
    assert_eq!(wide["surface_value_scale"], 4.0);
    assert!(wide["warnings"].as_array().unwrap().is_empty());
    assert!((largest(&read_json(&d.path().join("wide.json"))) - 0.5 * r_big).abs() <= 0.011);
    let narrow = ok_json(d.path(), &["render", "big.xyz", "--surface", "big.tsv", "--surface-value", "q", "--surface-value-max", "0.5", "--scale", &s["scale_px_per_angstrom"].to_string(), "-o", "narrow.svg", "--meta", "narrow.json"]);
    assert!(narrow["warnings"][0].as_str().unwrap().contains("exceed --surface-value-max 0.5"), "{}", narrow["warnings"]);
    assert!((largest(&read_json(&d.path().join("narrow.json"))) - r_big).abs() <= 0.011);
}

#[test]
fn dots_are_coloured_by_sign_and_fade_with_the_fade_column() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-value", "q", "-o", "v.svg", "--meta", "v.json"]);
    let svg = std::fs::read_to_string(d.path().join("v.svg")).unwrap();
    let meta = read_json(&d.path().join("v.json"));
    // print theme: positive #d60096, negative #00963c, neutral #46547a
    let fill_of = |p: &Value| -> String {
        let tag = format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"", f(&p["x"]), f(&p["y"]), f(&p["r"]));
        let line = svg.lines().find(|l| l.starts_with(&tag)).unwrap_or_else(|| panic!("no dot {}", tag));
        line[tag.len()..tag.len() + 7].to_string()
    };
    let (mut pos, mut neg, mut neutral) = (0, 0, 0);
    for p in meta["surface"].as_array().unwrap() {
        let v = f(&p["value"]);
        let expected = if v.abs() < 0.02 {
            neutral += 1;
            "#46547a"
        } else if v > 0.0 {
            pos += 1;
            "#d60096"
        } else {
            neg += 1;
            "#00963c"
        };
        assert_eq!(fill_of(p), expected, "{}", p);
    }
    assert!(pos > 20 && neg > 20, "{} positive, {} negative, {} neutral", pos, neg, neutral);

    // fade: more distinct opacities, and the faintest dot belongs to the point with the smallest switch
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-fade", "switch", "--surface-side", "front", "-o", "f.svg", "--meta", "f.json"]);
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-side", "front", "-o", "nf.svg"]);
    assert!(s["renders"][0]["surface"]["fade_column"].is_null());
    let faded = std::fs::read_to_string(d.path().join("f.svg")).unwrap();
    let plain = std::fs::read_to_string(d.path().join("nf.svg")).unwrap();
    let opacities = |svg: &str, key: &str| -> Vec<String> {
        let mut v: Vec<String> = svg
            .lines()
            .filter_map(|l| l.split(&format!(" {}=\"", key)).nth(1).map(|t| t.split('"').next().unwrap().to_string()))
            .collect();
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(opacities(&plain, "fill-opacity"), ["0.92"]);
    assert_eq!(opacities(&plain, "stroke-opacity"), ["0.55"]);
    assert!(opacities(&faded, "fill-opacity").len() > 5 && opacities(&faded, "stroke-opacity").len() > 5);
    let meta = read_json(&d.path().join("f.json"));
    let front: Vec<&Pt> = c.points.iter().filter(|p| meta["surface"].as_array().unwrap().iter().any(|m| m["point"].as_u64() == Some(p.number as u64))).collect();
    let faintest = front.iter().min_by(|a, b| a.switch.total_cmp(&b.switch)).unwrap();
    let m = surface_point(&meta, faintest.number);
    let tag = format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\"", f(&m["x"]), f(&m["y"]), f(&m["r"]));
    let line = faded.lines().find(|l| l.starts_with(&tag)).unwrap();
    assert!(line.contains(&format!("fill-opacity=\"{}\"", opacities(&faded, "fill-opacity")[0])), "{}", line);
}

// ── the wireframe ──

#[test]
fn the_openings_stay_open_and_the_group_column_decides_the_spheres() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    let sticks = |extra: &[&str]| -> (u64, String, Value) {
        let mut args = vec!["render", "cav.xyz", "--surface", "cav.tsv", "-o", "w.svg"];
        args.extend_from_slice(extra);
        let s = ok_json(d.path(), &args);
        let sf = &s["renders"][0]["surface"];
        (sf["sticks"].as_u64().unwrap(), sf["mesh"].as_str().unwrap().to_string(), sf["groups"].clone())
    };
    let (default, mesh, groups) = sticks(&[]);
    assert_eq!((mesh.as_str(), groups), ("hull", serde_json::json!(2)));
    // without the cut-off the hull closes both openings with long sticks
    let (closed, _, _) = sticks(&["--surface-style", "wire_cutoff=100"]);
    assert!(closed > default + 10, "{} sticks with the cut-off, {} without", default, closed);
    // no drawn stick is long: the points are about 0.3 Angstrom apart, the openings 2 to 3 across
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--view", "file", "-o", "len.svg"]);
    let scale = f(&s["scale_px_per_angstrom"]);
    let svg = std::fs::read_to_string(d.path().join("len.svg")).unwrap();
    for l in stick_lines(&svg) {
        let num = |key: &str| -> f64 { l.split(&format!(" {}=\"", key)).nth(1).unwrap().split('"').next().unwrap().parse().unwrap() };
        let len = ((num("x1") - num("x2")).powi(2) + (num("y1") - num("y2")).powi(2)).sqrt() / scale;
        assert!(len < 1.0, "a stick of {} Angstrom in projection", len);
    }

    // the sphere centres fitted to the points (any other group column) give the same wireframe
    let tsv = std::fs::read_to_string(d.path().join("cav.tsv")).unwrap().replace("\tatom\t", "\tball\t");
    std::fs::write(d.path().join("ball.tsv"), tsv).unwrap();
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "ball.tsv", "--surface-group", "ball", "-o", "b.svg"]);
    assert_eq!(s["renders"][0]["surface"]["sticks"], default);
    assert_eq!(s["renders"][0]["surface"]["group_column"], "ball");
    // no group column is found by itself: neighbours by distance
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "ball.tsv", "-o", "n.svg"]);
    assert_eq!(s["renders"][0]["surface"]["mesh"], "distance");
    assert_eq!(s["renders"][0]["surface"]["groups"], 0);
    assert!(s["renders"][0]["surface"]["group_column"].is_null());
    let by_distance = s["renders"][0]["surface"]["sticks"].as_u64().unwrap();
    assert!(by_distance > c.points.len() as u64, "{}", by_distance);
    let (none, mesh, _) = sticks(&["--surface-group", "none"]);
    assert_eq!((none, mesh.as_str()), (by_distance, "distance"));

    // no sticks at all
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-wire", "off", "-o", "off.svg"]);
    assert_eq!(s["renders"][0]["surface"]["sticks"], 0);
    assert_eq!(s["renders"][0]["surface"]["mesh"], "off");
    let svg = std::fs::read_to_string(d.path().join("off.svg")).unwrap();
    assert!(stick_lines(&svg).is_empty());
    assert_eq!(svg.matches("fill-opacity").count(), c.points.len());
}

// ── marks, style, themes ──

#[test]
fn marks_styles_and_themes() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    // print theme: the mark ring is #0082e6
    let s = ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-mark", "1003,1010-1011", "-o", "m.svg"]);
    assert_eq!(s["renders"][0]["surface"]["marked"], serde_json::json!([1003, 1010, 1011]));
    let svg = std::fs::read_to_string(d.path().join("m.svg")).unwrap();
    let rings = |svg: &str, colour: &str| svg.lines().filter(|l| l.starts_with("<circle") && l.contains("fill=\"none\"") && l.contains(&format!("stroke=\"{}\"", colour))).count();
    assert_eq!(rings(&svg, "#0082e6"), 3);
    assert!(svg.starts_with("<?xml") && svg.contains("<rect width="), "the print theme paints its white page");

    // marks for one input only
    let s = ok_json(d.path(), &["render", "cav.xyz", "cav.xyz", "--surface", "cav.tsv", "--surface-mark", "1003@2", "-o", "p{n}.svg"]);
    assert_eq!(s["renders"][0]["surface"]["marked"], serde_json::json!([]));
    assert_eq!(s["renders"][1]["surface"]["marked"], serde_json::json!([1003]));
    assert_eq!(rings(&std::fs::read_to_string(d.path().join("p1.svg")).unwrap(), "#0082e6"), 0);
    assert_eq!(rings(&std::fs::read_to_string(d.path().join("p2.svg")).unwrap(), "#0082e6"), 1);

    // a surface for one input only
    let s = ok_json(d.path(), &["render", "cav.xyz", "cav.xyz", "--surface", "cav.tsv@2", "-o", "q{n}.svg"]);
    assert!(s["renders"][0].get("surface").is_none());
    assert_eq!(s["renders"][1]["surface"]["points"], c.points.len());

    // style items: colours and numbers
    ok_json(
        d.path(),
        &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-mark", "1003", "--surface-style", "mark_color=#123456,wire_color=10/20/30", "--surface-style", "wire-opacity=0.25", "-o", "s.svg"],
    );
    let svg = std::fs::read_to_string(d.path().join("s.svg")).unwrap();
    assert_eq!(rings(&svg, "#123456"), 1);
    assert!(stick_lines(&svg).iter().all(|l| l.contains("stroke=\"#0a141e\"")));
    assert!(stick_lines(&svg).iter().any(|l| l.contains("stroke-opacity=\"0.25\"")));

    // scifi: the dark colours; transparent: no background rectangle
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-mark", "1003", "--theme", "scifi", "--transparent", "-o", "dark.svg", "-o", "dark.png"]);
    let svg = std::fs::read_to_string(d.path().join("dark.svg")).unwrap();
    assert!(!svg.contains("<rect"));
    assert!(stick_lines(&svg).iter().all(|l| l.contains("stroke=\"#7e92be\"")));
    assert_eq!(rings(&svg, "#ffffff"), 1);

    // the config file: sizes always, colours only with --theme config
    std::fs::write(d.path().join("quickortep.toml"), "[theme]\nbase = \"print\"\n[surface]\nwire_color = [1, 2, 3]\nwire_opacity = 0.4\n").unwrap();
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-side", "front", "-o", "c1.svg"]);
    let svg = std::fs::read_to_string(d.path().join("c1.svg")).unwrap();
    assert!(stick_lines(&svg).iter().all(|l| l.contains("stroke=\"#5c6c96\"") && l.contains("stroke-opacity=\"0.40\"")));
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-side", "front", "--theme", "config", "-o", "c2.svg"]);
    let svg = std::fs::read_to_string(d.path().join("c2.svg")).unwrap();
    assert!(stick_lines(&svg).iter().all(|l| l.contains("stroke=\"#010203\"") && l.contains("stroke-opacity=\"0.40\"")));
    // a flag beats the file
    ok_json(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "--surface-side", "front", "--surface-style", "wire_opacity=0.7", "-o", "c3.svg"]);
    assert!(stick_lines(&std::fs::read_to_string(d.path().join("c3.svg")).unwrap()).iter().all(|l| l.contains("stroke-opacity=\"0.70\"")));
    // a number out of range in the file stops the run
    std::fs::write(d.path().join("quickortep.toml"), "[surface]\nback_opacity = 3\n").unwrap();
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "-o", "c4.svg"]);
    assert_eq!(code, 1);
    assert!(err.contains("[surface] back_opacity") && err.contains("0 to 1"), "{}", err);
}

// ── a detail ──

#[test]
fn center_atoms_puts_their_centroid_at_the_centre_of_the_canvas() {
    let d = tmp();
    let c = cavity().with_markers(&MARKERS);
    c.write(d.path(), "cav");
    let s = ok_json(
        d.path(),
        &["render", "cav.xyz", "--surface", "cav.tsv", "--rotate", "x:20,y:30", "--center-atoms", "2,4", "--size", "300x200", "--scale", "150", "-o", "z.svg", "-o", "z.png", "--meta", "z.json"],
    );
    assert_eq!(s["scale_px_per_angstrom"], 150.0);
    assert_eq!(s["renders"][0]["canvas"], serde_json::json!([300, 200]));
    assert!(s["warnings"].as_array().unwrap().is_empty(), "a detail is cut off on purpose: {}", s["warnings"]);
    let meta = read_json(&d.path().join("z.json"));
    let (a, b) = (&meta["atoms"][1], &meta["atoms"][3]);
    assert!(((f(&a["x"]) + f(&b["x"])) / 2.0 - 150.0).abs() <= 0.011);
    assert!(((f(&a["y"]) + f(&b["y"])) / 2.0 - 100.0).abs() <= 0.011);
    // the point on atom 4 (a marker) is drawn where that atom is
    let p = surface_point(&meta, c.points[MARKERS[1]].number);
    assert!((f(&p["x"]) - f(&b["x"])).abs() <= 0.011 && (f(&p["y"]) - f(&b["y"])).abs() <= 0.011);
    // the layout lists every point, the SVG holds only what the canvas shows
    assert_eq!(meta["surface"].as_array().unwrap().len(), c.points.len());
    let svg = std::fs::read_to_string(d.path().join("z.svg")).unwrap();
    let dots = svg.matches("fill-opacity").count();
    assert!(dots > 0 && dots < c.points.len() / 2, "{} dots in the detail", dots);
    // in a detail the dots keep their marker size: the zoom limit (50 px per Angstrom) caps them
    let r = f(&p["r"]);
    assert!((r - 0.028 * 50.0).abs() <= 0.011, "radius {}", r);

    // it needs --size, and atoms that exist
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--center-atoms", "1", "-o", "e.svg"]);
    assert_eq!(code, 2);
    assert!(err.contains("--size"), "{}", err);
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--center-atoms", "40", "--size", "300x200", "-o", "e.svg"]);
    assert_eq!(code, 2);
    assert!(err.contains("--center-atoms: atom 40 out of range"), "{}", err);
    // without a surface it works just the same
    let s = ok_json(d.path(), &["render", "cav.xyz", "--center-atoms", "1", "--size", "300x200", "--scale", "90", "-o", "m.svg", "--meta", "m.json"]);
    assert!(s["warnings"].as_array().unwrap().is_empty());
    let meta = read_json(&d.path().join("m.json"));
    assert_eq!((f(&meta["atoms"][0]["x"]), f(&meta["atoms"][0]["y"])), (150.0, 100.0));
}

// ── reproducibility and errors ──

#[test]
fn two_runs_give_identical_files() {
    let d = tmp();
    cavity().write(d.path(), "cav");
    let args = |name: &str| -> Vec<String> {
        ["render", "cav.xyz", "--surface", "cav.tsv", "--surface-value", "q", "--surface-fade", "switch", "--surface-mark", "1003", "--theme", "scifi", "-o"]
            .iter()
            .map(|s| s.to_string())
            .chain([format!("{}.svg", name), "--meta".to_string(), format!("{}.json", name)])
            .collect()
    };
    for name in ["a", "b"] {
        let a = args(name);
        ok_json(d.path(), &a.iter().map(String::as_str).collect::<Vec<_>>());
    }
    assert_eq!(std::fs::read(d.path().join("a.svg")).unwrap(), std::fs::read(d.path().join("b.svg")).unwrap());
    assert_eq!(std::fs::read(d.path().join("a.json")).unwrap(), std::fs::read(d.path().join("b.json")).unwrap());
}

#[test]
fn errors_say_what_is_wrong() {
    let d = tmp();
    let c = cavity();
    c.write(d.path(), "cav");
    let usage = |args: &[&str], needle: &str| {
        let (code, err) = fails(d.path(), args);
        assert_eq!(code, 2, "args {:?}: {}", args, err);
        assert!(err.contains(needle), "args {:?}: expected '{}' in: {}", args, needle, err);
    };
    // the file
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--surface", "nope.tsv", "-o", "e.svg"]);
    assert_eq!(code, 1);
    assert!(err.contains("cannot read 'nope.tsv'"), "{}", err);
    std::fs::write(d.path().join("short.tsv"), "x\ty\tz\n1\t2\t3\n4\t5\n").unwrap();
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--surface", "short.tsv", "-o", "e.svg"]);
    assert_eq!(code, 1);
    assert!(err.contains("line 3") && err.contains("2 fields"), "{}", err);
    // columns
    std::fs::write(d.path().join("noz.tsv"), "x\ty\tw\n1\t2\t3\n").unwrap();
    usage(&["render", "cav.xyz", "--surface", "noz.tsv", "-o", "e.svg"], "no column 'z'");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-value", "charge", "-o", "e.svg"], "columns in the file: point, atom, x, y, z, q, switch");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-fade", "w", "-o", "e.svg"], "--surface-fade w");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-group", "ball", "-o", "e.svg"], "--surface-group ball");
    // an atom column that does not fit the structure
    std::fs::write(d.path().join("three.tsv"), "atom x y z\n3 1.0 0.0 0.0\n").unwrap();
    usage(&["render", "cav.xyz", "--surface", "three.tsv", "-o", "e.svg"], "is not an atom of input 1");
    // inputs, marks, style, options without a surface
    usage(&["render", "cav.xyz", "--surface", "cav.tsv@2", "-o", "e.svg"], "input 2 out of range");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface", "cav.tsv", "-o", "e.svg"], "one surface per input");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-mark", "7", "-o", "e.svg"], "point 7 not found");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-style", "wire_colour=#000000", "-o", "e.svg"], "unknown key 'wire_colour'");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-style", "dot_opacity=2", "-o", "e.svg"], "dot_opacity = 2 must be a number from 0 to 1");
    usage(&["render", "cav.xyz", "--surface-value", "q", "-o", "e.svg"], "--surface-value needs a surface");
    usage(&["render", "cav.xyz", "--surface", "cav.tsv", "--surface-value-max", "-1", "--surface-value", "q", "-o", "e.svg"], "must be a number > 0");
    assert!(!d.path().join("e.svg").exists(), "a failed run writes nothing");

    // an output may not replace the surface file
    let before = std::fs::read(d.path().join("cav.tsv")).unwrap();
    let (code, err) = fails(d.path(), &["render", "cav.xyz", "--surface", "cav.tsv", "-o", "fig.svg", "--meta", "./cav.tsv"]);
    assert_eq!(code, 2);
    assert!(err.contains("the surface file of input 1"), "{}", err);
    assert_eq!(std::fs::read(d.path().join("cav.tsv")).unwrap(), before);
    assert!(!d.path().join("fig.svg").exists());

    // points that are not on spheres about their atoms: a warning about the frame, in the summary and on stderr
    let off = c.moved(0.0, 0.0, [0.0, 0.9, 0.0]);
    off.write(d.path(), "off");
    let out = run(d.path(), &["render", "cav.xyz", "--surface", "off.tsv", "-o", "w.svg"]);
    assert_eq!(out.status.code(), Some(0));
    let s: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(s["warnings"][0].as_str().unwrap().contains("not on a sphere"), "{}", s["warnings"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("coordinate frame"));
}

#[test]
fn help_and_docs_describe_the_surface() {
    let d = tmp();
    let out = run(d.path(), &["render", "--help"]);
    let help = String::from_utf8_lossy(&out.stdout).to_string();
    for flag in [
        "--surface <FILE[@N]>", "--surface-group", "--surface-wire", "--surface-value <COLUMN>", "--surface-value-max",
        "--surface-fade", "--surface-mark", "--surface-side", "--surface-style", "--center-atoms",
    ] {
        assert!(help.contains(flag), "render --help lacks {}", flag);
    }
    assert!(help.contains("wire_cutoff=1.6") && help.contains("zoom_limit=50"), "the style keys are listed with their values");
    let docs = String::from_utf8_lossy(&run(d.path(), &["docs"]).stdout).to_string();
    for word in ["--surface FILE[@N]", "surface_value_scale", "--center-atoms", "[surface]"] {
        assert!(docs.contains(word), "the contract lacks {}", word);
    }
}

//! End-to-end tests of `quickortep render` / `quickortep info`, driving the
//! built binary on files in test_data/ and checking what it writes.
//! Each test runs in its own temp dir (also used as HOME), so no config file
//! is picked up from the developer's machine.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn data(name: &str) -> String {
    format!("{}/test_data/{}", env!("CARGO_MANIFEST_DIR"), name)
}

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

fn tmp() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (w, h)
}

/// `(fill, cx, cy, r)` of the filled circles in drawing order.
fn filled_circles(svg: &str) -> Vec<(String, f64, f64, f64)> {
    let attr = |line: &str, name: &str| -> String {
        let key = format!(" {}=\"", name);
        let start = line.find(&key).unwrap() + key.len();
        line[start..].split('"').next().unwrap().to_string()
    };
    svg.lines()
        .filter(|l| l.starts_with("<circle") && !l.contains("fill=\"none\""))
        .map(|l| {
            (
                attr(l, "fill"),
                attr(l, "cx").parse().unwrap(),
                attr(l, "cy").parse().unwrap(),
                attr(l, "r").parse().unwrap(),
            )
        })
        .collect()
}

const O_FILL: &str = "#f00000";
const S_FILL: &str = "#ffc832";
const C_FILL: &str = "#c8c8c8";
const N_FILL: &str = "#8f8fff";
const F_FILL: &str = "#daa520";

fn write_xyz(dir: &Path, name: &str, atoms: &[(&str, f64, f64, f64)]) -> PathBuf {
    let mut s = format!("{}\nhandedness test\n", atoms.len());
    for (e, x, y, z) in atoms {
        s.push_str(&format!("{} {} {} {}\n", e, x, y, z));
    }
    let p = dir.join(name);
    std::fs::write(&p, s).unwrap();
    p
}

// ── handedness, on the drawn SVG ──

#[test]
fn handedness_larger_z_on_top_and_x_to_the_right() {
    let d = tmp();
    write_xyz(d.path(), "osc.xyz", &[("O", 0.0, 0.0, 1.0), ("S", 0.0, 0.0, -1.0), ("C", 2.0, 0.0, 0.0)]);
    ok_json(d.path(), &["render", "osc.xyz", "--view", "file", "-o", "osc.svg"]);
    let svg = std::fs::read_to_string(d.path().join("osc.svg")).unwrap();
    let circles = filled_circles(&svg);
    let pos = |fill: &str| circles.iter().position(|c| c.0 == fill).unwrap();
    // O (z = +1, towards the viewer) is drawn after S (z = -1): O is on top
    assert!(pos(O_FILL) > pos(S_FILL), "O must be drawn after S: {:?}", circles);
    let (o, s, c) = (&circles[pos(O_FILL)], &circles[pos(S_FILL)], &circles[pos(C_FILL)]);
    // C (x = +2) is to the right of O and S, at the same height
    assert!(c.1 > o.1 + 50.0 && c.1 > s.1 + 50.0, "{:?}", circles);
    assert!((c.2 - o.2).abs() < 0.5);
}

#[test]
fn handedness_positive_y_is_up() {
    let d = tmp();
    write_xyz(d.path(), "ny.xyz", &[("N", 0.0, 2.0, 0.0), ("F", 0.0, -2.0, 0.0), ("C", 2.0, 0.0, 0.0)]);
    ok_json(d.path(), &["render", "ny.xyz", "--view", "file", "-o", "ny.svg"]);
    let circles = filled_circles(&std::fs::read_to_string(d.path().join("ny.svg")).unwrap());
    let get = |fill: &str| circles.iter().find(|c| c.0 == fill).unwrap().clone();
    let (n, f) = (get(N_FILL), get(F_FILL));
    assert!(n.2 < f.2 - 50.0, "atom at +y must be above (smaller pixel y): N {:?} F {:?}", n, f);
}

#[test]
fn handedness_is_preserved_by_auto_view_and_rotations() {
    // A chiral arrangement: the sign of the triple product must be the same in
    // the file and in the drawn picture (pixel x, pixel y flipped up, depth).
    let d = tmp();
    let atoms = [
        ("C", 0.0, 0.0, 0.0),
        ("F", 1.4, 0.1, 0.0),
        ("Cl", -0.6, 1.6, 0.2),
        ("Br", -0.5, -0.8, 1.7),
        ("I", -0.3, -0.9, -1.9),
    ];
    write_xyz(d.path(), "chiral.xyz", &atoms);
    let file_sign = {
        let v = |k: usize| [atoms[k].1 - atoms[0].1, atoms[k].2 - atoms[0].2, atoms[k].3 - atoms[0].3];
        let (a, b, c) = (v(1), v(2), v(3));
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        det.signum()
    };
    for extra in [&[][..], &["--rotate", "x:73,y:-41,z:200"][..], &["--plane", "2,3,4"][..]] {
        let mut args = vec!["render", "chiral.xyz", "-o", "c.svg", "--meta", "c.json"];
        args.extend_from_slice(extra);
        let summary = ok_json(d.path(), &args);
        let scale = summary["scale_px_per_angstrom"].as_f64().unwrap();
        let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("c.json")).unwrap()).unwrap();
        let p = |k: usize| {
            let a = &meta["atoms"][k];
            [
                a["x"].as_f64().unwrap() / scale,
                -a["y"].as_f64().unwrap() / scale,
                a["depth"].as_f64().unwrap(),
            ]
        };
        let v = |k: usize| {
            let (a, o) = (p(k), p(0));
            [a[0] - o[0], a[1] - o[1], a[2] - o[2]]
        };
        let (a, b, c) = (v(1), v(2), v(3));
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        assert_eq!(det.signum(), file_sign, "mirror image drawn with {:?}", extra);
    }
}

// ── outputs ──

#[test]
fn svg_and_png_are_written_and_summary_has_the_documented_shape() {
    let d = tmp();
    let input = data("IRC-ex.xyz") + "@85";
    let s = ok_json(d.path(), &["render", &input, "-o", "out/a.svg", "-o", "out/a.png", "--meta", "out/a.json"]);
    assert_eq!(
        keys(&s),
        ["quickortep", "theme", "config", "scale_px_per_angstrom", "renders", "warnings"]
    );
    assert_eq!(s["quickortep"], env!("CARGO_PKG_VERSION"));
    assert_eq!(s["theme"], "print");
    assert_eq!(s["config"], "defaults");
    assert!(s["warnings"].as_array().unwrap().is_empty());
    let r = &s["renders"][0];
    assert_eq!(
        keys(r),
        [
            "input", "frame", "frame_count", "energy_hartree", "atoms", "atoms_drawn", "bonds", "canvas", "outputs",
            "meta", "view_matrix", "aligned_to", "align_rmsd_angstrom"
        ]
    );
    assert_eq!(r["frame"], 85);
    assert_eq!(r["frame_count"], 187);
    assert!(r["energy_hartree"].as_f64().unwrap() < -1107.0);
    assert_eq!(r["atoms"], 33);
    assert_eq!(keys(&r["bonds"]), ["covalent", "ts", "nci", "distance"]);
    assert_eq!(r["meta"], "out/a.json");
    assert!(r["aligned_to"].is_null() && r["align_rmsd_angstrom"].is_null());
    let m = r["view_matrix"].as_array().unwrap();
    assert_eq!(m.len(), 3);
    let canvas = [r["canvas"][0].as_u64().unwrap() as u32, r["canvas"][1].as_u64().unwrap() as u32];
    // default --fit 800x800: the larger side fills the box
    assert!(canvas[0] <= 800 && canvas[1] <= 800 && canvas.iter().any(|&c| c >= 798), "{:?}", canvas);

    let outs = r["outputs"].as_array().unwrap();
    assert_eq!(outs[0], serde_json::json!({"path": "out/a.svg", "format": "svg"}));
    assert_eq!(outs[1]["format"], "png");
    assert_eq!(outs[1]["pixels"], serde_json::json!([canvas[0] * 2, canvas[1] * 2]));

    let svg = std::fs::read_to_string(d.path().join("out/a.svg")).unwrap();
    assert!(svg.contains(&format!("width=\"{}\" height=\"{}\"", canvas[0], canvas[1])));
    let png = std::fs::read(d.path().join("out/a.png")).unwrap();
    assert_eq!(png_size(&png), (canvas[0] * 2, canvas[1] * 2));

    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("out/a.json")).unwrap()).unwrap();
    assert_eq!(
        keys(&meta),
        ["input", "frame", "canvas", "scale_px_per_angstrom", "view_matrix", "atoms", "bonds"]
    );
    assert_eq!(keys(&meta["atoms"][0]), ["index", "element", "drawn", "x", "y", "r", "depth", "label_dir"]);
    assert_eq!(
        keys(&meta["bonds"][0]),
        ["atoms", "kind", "length_angstrom", "x1", "y1", "x2", "y2", "mid"]
    );
    assert_eq!(meta["atoms"].as_array().unwrap().len(), 33);
    // every atom lies inside the canvas with its padding
    for a in meta["atoms"].as_array().unwrap() {
        let (x, y, rr) = (a["x"].as_f64().unwrap(), a["y"].as_f64().unwrap(), a["r"].as_f64().unwrap());
        assert!(x - rr >= 15.0 && x + rr <= canvas[0] as f64 - 15.0, "{}", a);
        assert!(y - rr >= 15.0 && y + rr <= canvas[1] as f64 - 15.0, "{}", a);
    }
}

#[test]
fn png_width_and_scale() {
    let d = tmp();
    let s = ok_json(d.path(), &["render", &data("water.xyz"), "-o", "w.png", "--png-width", "300"]);
    let px = &s["renders"][0]["outputs"][0]["pixels"];
    assert_eq!(px[0], 300);
    assert_eq!(png_size(&std::fs::read(d.path().join("w.png")).unwrap()), (300, px[1].as_u64().unwrap() as u32));
    let s = ok_json(d.path(), &["render", &data("water.xyz"), "-o", "w.png", "--png-scale", "0.5"]);
    let c = &s["renders"][0]["canvas"];
    let expect = (
        (c[0].as_f64().unwrap() * 0.5).round() as u32,
        (c[1].as_f64().unwrap() * 0.5).round() as u32,
    );
    assert_eq!(png_size(&std::fs::read(d.path().join("w.png")).unwrap()), expect);
}

#[test]
fn two_runs_give_byte_identical_svg() {
    let d = tmp();
    let input = data("IRC-ex.xyz") + "@85";
    let args = |out: &'static str| {
        vec![
            "render".to_string(), input.clone(), "-o".into(), out.to_string(), "--effects".into(), "both".into(),
            "--fog".into(), "--labels".into(), "--bond".into(), "1-12:ts".into(),
        ]
    };
    for out in ["r1.svg", "r2.svg"] {
        let a = args(out);
        let refs: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
        ok_json(d.path(), &refs);
    }
    let a = std::fs::read(d.path().join("r1.svg")).unwrap();
    let b = std::fs::read(d.path().join("r2.svg")).unwrap();
    assert!(!a.is_empty());
    assert_eq!(a, b);
}

#[test]
fn reported_view_matrix_and_scale_reproduce_the_figure_exactly() {
    let d = tmp();
    let input = data("b3lyp-MeOON.log");
    let s = ok_json(d.path(), &["render", &input, "-o", "first.svg", "--rotate", "x:20,z:-35"]);
    let scale = s["scale_px_per_angstrom"].as_f64().unwrap().to_string();
    let m: Vec<String> = s["renders"][0]["view_matrix"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row.as_array().unwrap().iter().map(|v| v.as_f64().unwrap().to_string()))
        .collect();
    let m = m.join(",");
    ok_json(d.path(), &["render", &input, "-o", "again.svg", "--view-matrix", &m, "--no-align", "--scale", &scale]);
    assert_eq!(
        std::fs::read(d.path().join("first.svg")).unwrap(),
        std::fs::read(d.path().join("again.svg")).unwrap()
    );
    // the summary's JSON text for view_matrix, pasted as is
    let out = run(d.path(), &["render", &input, "-o", "first.svg", "--rotate", "x:20,z:-35"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let start = text.find("\"view_matrix\": ").unwrap() + "\"view_matrix\": ".len();
    let end = start + text[start..].find("]\n").unwrap() + 1;
    let pasted = &text[start..end];
    assert!(pasted.starts_with('[') && pasted.contains('\n'), "{}", pasted);
    ok_json(d.path(), &["render", &input, "-o", "json.svg", "--view-matrix", pasted, "--no-align", "--scale", &scale]);
    assert_eq!(
        std::fs::read(d.path().join("first.svg")).unwrap(),
        std::fs::read(d.path().join("json.svg")).unwrap()
    );
}

#[test]
fn transparent_omits_the_background_rect() {
    let d = tmp();
    let input = data("water.xyz");
    let s = ok_json(d.path(), &["render", &input, "-o", "opaque.svg"]);
    let c = &s["renders"][0]["canvas"];
    let bg = format!("<rect width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>", c[0], c[1]);
    assert!(std::fs::read_to_string(d.path().join("opaque.svg")).unwrap().contains(&bg));

    ok_json(d.path(), &["render", &input, "-o", "clear.svg", "-o", "clear.png", "--transparent"]);
    let svg = std::fs::read_to_string(d.path().join("clear.svg")).unwrap();
    assert!(!svg.contains("<rect"), "{}", svg);
    let png = resvg::tiny_skia::Pixmap::decode_png(&std::fs::read(d.path().join("clear.png")).unwrap()).unwrap();
    assert_eq!(png.pixel(0, 0).unwrap().alpha(), 0, "corner must be transparent");
    let opaque = resvg::tiny_skia::Pixmap::decode_png(&{
        ok_json(d.path(), &["render", &input, "-o", "opaque.png"]);
        std::fs::read(d.path().join("opaque.png")).unwrap()
    })
    .unwrap();
    assert_eq!(opaque.pixel(0, 0).unwrap().alpha(), 255);
}

#[test]
fn several_inputs_share_one_scale_and_use_n_naming() {
    let d = tmp();
    let irc = data("IRC-ex.xyz");
    let (a, b, c) = (format!("{}@first", irc), format!("{}@85", irc), format!("{}@last", irc));
    let s = ok_json(
        d.path(),
        &["render", &a, &b, &c, "-o", "series/s_{n}.svg", "--meta", "series/s_{n}_f{frame}.json"],
    );
    let renders = s["renders"].as_array().unwrap();
    assert_eq!(renders.len(), 3);
    let frames: Vec<u64> = renders.iter().map(|r| r["frame"].as_u64().unwrap()).collect();
    assert_eq!(frames, [1, 85, 187]);
    for (k, f) in [(1, 1), (2, 85), (3, 187)] {
        assert!(d.path().join(format!("series/s_{}.svg", k)).exists());
        assert!(d.path().join(format!("series/s_{}_f{}.json", k, f)).exists());
    }
    // superposed on the reference (input 1)
    assert!(renders[0]["aligned_to"].is_null());
    assert_eq!(renders[1]["aligned_to"], 1);
    assert_eq!(renders[2]["aligned_to"], 1);
    assert!(renders[2]["align_rmsd_angstrom"].as_f64().unwrap() > 0.0);
    // one scale: the same atom has the same drawn radius in every figure
    let radius = |k: usize| {
        let meta: Value = serde_json::from_slice(
            &std::fs::read(d.path().join(format!("series/s_{}_f{}.json", k, frames[k - 1]))).unwrap(),
        )
        .unwrap();
        assert_eq!(meta["scale_px_per_angstrom"], s["scale_px_per_angstrom"]);
        meta["atoms"][0]["r"].as_f64().unwrap()
    };
    assert_eq!(radius(1), radius(2));
    assert_eq!(radius(2), radius(3));
}

#[test]
fn name_placeholder_and_output_collisions() {
    let d = tmp();
    ok_json(d.path(), &["render", &data("water.xyz"), &data("ethanol.xyz"), "-o", "{name}.svg"]);
    assert!(d.path().join("water.svg").exists() && d.path().join("ethanol.svg").exists());
    // the same file twice: {name} alone collides
    let w = data("water.xyz");
    let out = run(d.path(), &["render", &w, &w, "-o", "{name}.svg"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("inputs 1 and 2 would both write the same file") && err.contains("{name} = file stem"), "{}", err);
}

#[test]
fn outputs_are_compared_as_files_not_strings() {
    let d = tmp();
    std::fs::create_dir(d.path().join("d")).unwrap();
    let w = data("water.xyz");
    for (o, meta) in [("d/a.svg", "d/./a.svg"), ("d/a.svg", "d/../d/a.svg"), ("./x.svg", "x.svg")] {
        let out = run(d.path(), &["render", &w, "-o", o, "--meta", meta]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{} / {}: {}", o, meta, err);
        assert!(err.contains("same file"), "{}", err);
    }
    assert!(!d.path().join("d/a.svg").exists());
}

#[test]
fn an_output_may_not_overwrite_an_input() {
    let d = tmp();
    let input = d.path().join("w.xyz");
    std::fs::copy(data("water.xyz"), &input).unwrap();
    let before = std::fs::read(&input).unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    for meta in ["w.xyz", "./w.xyz", "sub/../w.xyz"] {
        let out = run(d.path(), &["render", "w.xyz", "-o", "w.svg", "--meta", meta]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "--meta {}: {}", meta, err);
        assert!(err.contains("is input 1") && err.contains("which this run reads"), "{}", err);
    }
    assert_eq!(std::fs::read(&input).unwrap(), before, "input must be untouched");
    assert!(!d.path().join("w.svg").exists(), "nothing is written on a usage error");
}

#[test]
fn mode_with_all_zero_displacements_fails_without_writing() {
    let d = tmp();
    // ORCA output cut off after the frequency list, before the normal-mode table
    let full = std::fs::read_to_string(data("orca_freq.out")).unwrap();
    let cut: String = full.lines().take(34).map(|l| format!("{}\n", l)).collect();
    std::fs::write(d.path().join("cut.out"), cut).unwrap();
    let out = run(d.path(), &["render", "cut.out", "--mode", "1", "-o", "m.svg"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is zero"));
    assert!(!d.path().join("m.svg").exists());
    // the complete file works
    ok_json(d.path(), &["render", &data("orca_freq.out"), "--mode", "1", "-o", "full.svg"]);
}

#[test]
fn non_finite_coordinates_exit_1_and_write_nothing() {
    let d = tmp();
    std::fs::write(d.path().join("nan.xyz"), "3\nbad\nO 0 0 0\nH NaN 0 0\nH 0 inf 0\n").unwrap();
    let out = run(d.path(), &["render", "nan.xyz", "-o", "n.svg", "-o", "n.png"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("non-finite coordinate"));
    assert!(!d.path().join("n.svg").exists() && !d.path().join("n.png").exists());
    assert_eq!(run(d.path(), &["info", "nan.xyz"]).status.code(), Some(1));
}

#[test]
fn bounds_are_usage_errors_that_state_the_range() {
    let d = tmp();
    let w = data("water.xyz");
    let cases: &[(&[&str], &str)] = &[
        (&["--scale", "0"], "at most 10000"),
        (&["--scale", "10001"], "at most 10000"),
        (&["--scale", "nan"], "at most 10000"),
        (&["--fit", "15x100"], "16 to 20000"),
        (&["--size", "100x20001"], "16 to 20000"),
        (&["--pad", "-1"], "0 to 5000"),
        (&["--pad", "5001"], "0 to 5000"),
        (&["--pad", "inf"], "0 to 5000"),
        (&["--size", "20000x100", "-o", "big.png"], "at most 30000"),
        (&["--png-width", "30001", "-o", "big.png"], "1 to 30000"),
    ];
    for (extra, needle) in cases {
        let mut args = vec!["render", w.as_str(), "-o", "b.svg"];
        args.extend_from_slice(extra);
        let out = run(d.path(), &args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{:?}: {}", extra, err);
        assert!(err.contains(needle), "{:?}: expected '{}' in {}", extra, needle, err);
    }
    assert!(!d.path().join("big.png").exists());
}

#[test]
fn fitted_canvas_never_exceeds_the_fit_box() {
    let d = tmp();
    // a single drawn atom: the scale is capped at 10000 px/A, and still fits
    let s = ok_json(d.path(), &["render", &data("water.xyz"), "--hydrogens", "none", "--fit", "20000x20000", "-o", "o.svg"]);
    let c = &s["renders"][0]["canvas"];
    assert!(c[0].as_u64().unwrap() <= 20000 && c[1].as_u64().unwrap() <= 20000, "{}", c);
    assert!(s["scale_px_per_angstrom"].as_f64().unwrap() <= 10000.0);
    for (fit, w, h) in [("16x16", 16, 16), ("37x23", 37, 23), ("800x40", 800, 40)] {
        let s = ok_json(d.path(), &["render", &data("IRC-ex.xyz"), "--fit", fit, "--pad", "2", "-o", "t.svg"]);
        let c = &s["renders"][0]["canvas"];
        assert!(c[0].as_u64().unwrap() <= w && c[1].as_u64().unwrap() <= h, "{} in {}", c, fit);
    }
}

#[test]
fn png_corners_are_opaque_at_fractional_scales() {
    let d = tmp();
    let w = data("water.xyz");
    for extra in [&["--size", "101x101", "--png-scale", ".5"][..], &["--size", "101x103", "--png-width", "77"][..], &["--png-scale", "0.37"][..]] {
        let mut args = vec!["render", w.as_str(), "-o", "c.png"];
        args.extend_from_slice(extra);
        ok_json(d.path(), &args);
        let png = resvg::tiny_skia::Pixmap::decode_png(&std::fs::read(d.path().join("c.png")).unwrap()).unwrap();
        let (x1, y1) = (png.width() - 1, png.height() - 1);
        for (x, y) in [(0, 0), (x1, 0), (0, y1), (x1, y1)] {
            assert_eq!(png.pixel(x, y).unwrap().alpha(), 255, "{:?} corner ({}, {})", extra, x, y);
        }
    }
}

#[test]
fn huge_atom_ranges_are_rejected_at_once() {
    let d = tmp();
    let w = data("water.xyz");
    for flag in ["--hide", "--select-atoms", "--labels", "--align-atoms"] {
        let value = if flag == "--labels" { "--labels=1-100000000".to_string() } else { "1-100000000".to_string() };
        let mut args = vec!["render", w.as_str(), "-o", "h.svg"];
        if flag == "--labels" {
            args.push(&value);
        } else {
            args.push(flag);
            args.push(&value);
        }
        let start = std::time::Instant::now();
        let out = run(d.path(), &args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{}: {}", flag, err);
        assert!(err.contains("atom 100000000 out of range") && err.contains("1-3"), "{}: {}", flag, err);
        // generous bound: only guards against expanding the range before the check
        assert!(start.elapsed().as_secs() < 20, "{} took {:?}", flag, start.elapsed());
    }
}

#[test]
fn plane_through_coincident_atoms_is_an_error() {
    let d = tmp();
    write_xyz(d.path(), "co.xyz", &[("C", 0.0, 0.0, 0.0), ("O", 1.2, 0.0, 0.0), ("N", 0.0, 0.0, 0.0), ("F", 0.0, 1.3, 0.0)]);
    let out = run(d.path(), &["render", "co.xyz", "--plane", "1,2,3,4", "-o", "p.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("atoms 1 and 3 are at the same position"));
}

#[test]
fn config_problems_are_reported() {
    let d = tmp();
    let w = data("water.xyz");
    // an auto-discovered file that does not parse: skipped, with a warning in the summary
    std::fs::write(d.path().join("quickortep.toml"), "[atoms\nscale = 0.4\n").unwrap();
    let s = ok_json(d.path(), &["render", &w, "-o", "a.svg"]);
    assert_eq!(s["config"], "defaults");
    assert!(s["warnings"][0].as_str().unwrap().contains("config file skipped"), "{}", s["warnings"]);
    // an unknown [theme] base with --theme config: warning, scifi colours
    std::fs::write(d.path().join("quickortep.toml"), "[theme]\nbase = \"neon\"\n").unwrap();
    let s = ok_json(d.path(), &["render", &w, "-o", "a.svg", "--theme", "config"]);
    assert!(s["warnings"][0].as_str().unwrap().contains("'neon'"), "{}", s["warnings"]);
    assert!(std::fs::read_to_string(d.path().join("a.svg")).unwrap().contains("fill=\"#080c14\""));
    // values that would break rendering: exit 1 naming the key, nothing written
    for (toml, key) in [
        ("[bonds.covalent]\nsegment_length = 0.0\n", "[bonds.covalent] segment_length"),
        ("[atoms]\nscale = nan\n", "[atoms] scale"),
    ] {
        std::fs::write(d.path().join("bad.toml"), toml).unwrap();
        let out = run(d.path(), &["render", &w, "-o", "bad.svg", "--config", "bad.toml"]);
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains(key), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(!d.path().join("bad.svg").exists());
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_arguments_do_not_panic() {
    use std::os::unix::ffi::OsStrExt;
    let d = tmp();
    let bad = std::ffi::OsStr::from_bytes(b"w\xffx.xyz");
    let out = Command::new(env!("CARGO_BIN_EXE_quickortep"))
        .arg("render")
        .arg(bad)
        .args(["-o", "x.svg"])
        .current_dir(d.path())
        .env("HOME", d.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn the_same_structure_twice_gives_identical_figures() {
    // face-on planar water: depths equal up to rounding noise, which must not
    // change the drawing order
    let d = tmp();
    let w = data("water.xyz");
    ok_json(d.path(), &["render", "--no-config", &w, &w, "-o", "w-{n}.svg", "-o", "w-{n}.png"]);
    let read = |f: &str| std::fs::read(d.path().join(f)).unwrap();
    assert_eq!(read("w-1.svg"), read("w-2.svg"));
    assert_eq!(read("w-1.png"), read("w-2.png"));
}

#[test]
fn orca_trajectory_energies_allow_min_and_max() {
    let d = tmp();
    let v = ok_json(d.path(), &["info", &(data("61-PBEh-3c-CPCMinf.trj") + "@min")]);
    assert_eq!(v["energies"]["available"], true);
    assert_eq!(v["energies"]["min_frame"], 16);
    assert_eq!(v["energies"]["max_frame"], 1);
    assert_eq!(v["frame"], 16);
    assert_eq!(v["energy_hartree"].as_f64().unwrap(), -4537.729966155939);
}

#[test]
fn several_inputs_without_n_is_a_usage_error() {
    let d = tmp();
    let out = run(d.path(), &["render", &data("water.xyz"), &data("ethanol.xyz"), "-o", "fig.svg"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("{n}") && err.contains("fig.svg"), "{}", err);
    assert!(out.stdout.is_empty());
    assert!(!d.path().join("fig.svg").exists());
}

#[test]
fn nonexistent_file_exits_1_with_a_clear_message() {
    let d = tmp();
    let out = run(d.path(), &["render", "no_such_file.xyz", "-o", "x.svg"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("no_such_file.xyz") && err.contains("no such file"), "{}", err);
    let out = run(d.path(), &["info", "no_such_file.xyz"]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn usage_errors_exit_2_and_say_what_is_accepted() {
    let d = tmp();
    let irc = data("IRC-ex.xyz") + "@85";
    let cases: &[(&[&str], &str)] = &[
        (&["render", &irc, "-o", "x.svg", "--bond", "3-99"], "atom 99 out of range"),
        (&["render", &irc, "-o", "x.pdf"], ".svg or .png"),
        (&["render", &irc, "-o", "x.svg", "--bond", "3-7:double"], "covalent, ts, nci, distance, none"),
        (&["render", &irc, "-o", "x.svg", "--view-matrix", "1,0,0,0,1,0,0,0,-1"], "reflection"),
        (&["render", &data("IRC-ex.xyz"), "--frame", "999", "-o", "x.svg"], "1-187"),
        (&["render", &data("water.xyz"), "--frame", "min", "-o", "x.svg"], "no energies"),
        (&["render", &irc, "-o", "x.svg", "--plane", "1,2"], "at least 3"),
        (&["render", &irc], "--output"),
        (&["render", &irc, "-o", "x.svg", "--ref", "2"], "--ref 2"),
    ];
    for (args, needle) in cases {
        let out = run(d.path(), args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{:?}: {}", args, err);
        assert!(err.contains(needle), "{:?}: expected '{}' in: {}", args, needle, err);
    }
    let out = run(d.path(), &["render", &irc, "-o", "x.svg", "--bond", "3-99"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("has 33 atoms"));
}

#[test]
fn info_json_describes_the_file() {
    let d = tmp();
    let v = ok_json(d.path(), &["info", &data("freq.log")]);
    assert_eq!(
        keys(&v),
        [
            "input", "format", "frame_count", "energies", "frequencies", "frame", "energy_hartree", "atoms", "bonds",
            "bond_changes", "warnings"
        ]
    );
    // a single-frame file has no bond changes
    assert!(v["bond_changes"].is_null());
    assert_eq!(v["format"], "gaussian");
    assert_eq!(keys(&v["energies"]), ["available", "min_frame", "max_frame"]);
    assert_eq!(keys(&v["frequencies"]), ["available", "frame", "modes", "imaginary", "lowest"]);
    assert_eq!(v["frequencies"]["available"], true);
    assert_eq!(v["frequencies"]["frame"], v["frame_count"]);
    assert_eq!(v["frequencies"]["modes"], 15);
    assert_eq!(v["frequencies"]["imaginary"][0]["mode"], 1);
    assert!(v["frequencies"]["imaginary"][0]["wavenumber"].as_f64().unwrap() < 0.0);
    assert_eq!(v["frequencies"]["lowest"].as_array().unwrap().len(), 3);
    assert_eq!(v["atoms"].as_array().unwrap().len(), 7);
    assert_eq!(keys(&v["atoms"][0]), ["index", "element", "x", "y", "z"]);
    assert_eq!(keys(&v["bonds"][0]), ["atoms", "kind", "length_angstrom"]);

    let v = ok_json(d.path(), &["info", &(data("IRC-ex.xyz") + "@max")]);
    assert_eq!(v["frame"], v["energies"]["max_frame"]);
    assert_eq!(v["frequencies"]["available"], false);
    let v = ok_json(d.path(), &["info", "--frame", "first", &data("IRC-ex.xyz")]);
    assert_eq!(v["frame"], 1);
}

#[test]
fn bond_ts_appears_in_summary_and_meta() {
    let d = tmp();
    let input = data("IRC-ex.xyz") + "@85";
    let base = ok_json(d.path(), &["render", &input, "-o", "a.svg"]);
    let s = ok_json(d.path(), &["render", &input, "-o", "b.svg", "--meta", "b.json", "--bond", "1-12:ts"]);
    let (b0, b1) = (&base["renders"][0]["bonds"], &s["renders"][0]["bonds"]);
    assert_eq!(b0["ts"], 0);
    assert_eq!(b1["ts"], 1);
    assert_eq!(b1["covalent"].as_u64().unwrap(), b0["covalent"].as_u64().unwrap() - 1);
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("b.json")).unwrap()).unwrap();
    let ts: Vec<&Value> = meta["bonds"].as_array().unwrap().iter().filter(|b| b["kind"] == "ts").collect();
    assert_eq!(ts.len(), 1);
    assert_eq!(ts[0]["atoms"], serde_json::json!([1, 12]));
    // and it is drawn in the theme's TS colour (print: #505078)
    assert!(std::fs::read_to_string(d.path().join("b.svg")).unwrap().contains("#505078"));
    // a later edit of the same pair wins
    let s = ok_json(d.path(), &["render", &input, "-o", "c.svg", "--bond", "1-12:ts", "--bond", "1-12:none"]);
    assert_eq!(s["renders"][0]["bonds"]["ts"], 0);
    assert_eq!(s["renders"][0]["bonds"]["covalent"].as_u64().unwrap(), b0["covalent"].as_u64().unwrap() - 1);
}

#[test]
fn hydrogens_polar_and_none_reduce_atoms_drawn() {
    let d = tmp();
    let input = data("IRC-ex.xyz") + "@85";
    let drawn = |h: &str| {
        let s = ok_json(d.path(), &["render", &input, "-o", "h.svg", "--hydrogens", h]);
        s["renders"][0]["atoms_drawn"].as_u64().unwrap()
    };
    // 33 atoms: 16 heavy, 17 H, of which only H21 (on O19) is not on carbon
    assert_eq!(drawn("all"), 33);
    assert_eq!(drawn("polar"), 17);
    assert_eq!(drawn("none"), 16);
    // a hydrogen named in --bond is kept by polar
    let s = ok_json(d.path(), &["render", &input, "-o", "h.svg", "--hydrogens", "polar", "--bond", "2-22:distance"]);
    assert_eq!(s["renders"][0]["atoms_drawn"], 18);
    assert_eq!(s["renders"][0]["bonds"]["distance"], 1);
    // --hide
    let s = ok_json(d.path(), &["render", &input, "-o", "h.svg", "--hide", "1,17-20"]);
    assert_eq!(s["renders"][0]["atoms_drawn"], 28);
}

#[test]
fn detected_contacts_no_nci_and_requested_nci() {
    let d = tmp();
    // water dimer with a linear O1-H2...O4 hydrogen bond (H...O 1.9 A)
    write_xyz(
        d.path(),
        "dimer.xyz",
        &[
            ("O", 0.0, 0.0, 0.0),
            ("H", 0.9572, 0.0, 0.0),
            ("H", -0.24, 0.927, 0.0),
            ("O", 2.8572, 0.0, 0.0),
            ("H", 3.1, 0.6, 0.7),
            ("H", 3.1, 0.6, -0.7),
        ],
    );
    let nci = |extra: &[&str]| {
        let mut args = vec!["render", "dimer.xyz", "-o", "d.svg"];
        args.extend_from_slice(extra);
        ok_json(d.path(), &args)["renders"][0]["bonds"]["nci"].as_u64().unwrap()
    };
    assert_eq!(nci(&[]), 1);
    assert_eq!(nci(&["--no-nci"]), 0);
    assert_eq!(nci(&["--no-nci", "--bond", "2-4:nci"]), 1);
    assert_eq!(nci(&["--bond", "2-4:none"]), 0);
    let info = ok_json(d.path(), &["info", "dimer.xyz"]);
    let kinds: Vec<(Value, Value)> =
        info["bonds"].as_array().unwrap().iter().map(|b| (b["atoms"].clone(), b["kind"].clone())).collect();
    assert!(kinds.contains(&(serde_json::json!([2, 4]), serde_json::json!("nci"))), "{:?}", kinds);
}

#[test]
fn bad_frame_suffix_on_existing_file_is_a_usage_error() {
    let d = tmp();
    let out = run(d.path(), &["render", &(data("IRC-ex.xyz") + "@0"), "-o", "x.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("1-based"));
}

#[test]
fn mode_draws_vectors_and_needs_frequency_data() {
    let d = tmp();
    let s = ok_json(d.path(), &["render", &data("freq.log"), "--mode", "1", "-o", "m.svg"]);
    assert_eq!(s["renders"][0]["frame"], s["renders"][0]["frame_count"]);
    let svg = std::fs::read_to_string(d.path().join("m.svg")).unwrap();
    // arrows: shared renderer's vector colour, with filled arrowheads
    assert!(svg.contains("<polygon") && svg.contains("#ff3232"));
    let plain = ok_json(d.path(), &["render", &data("freq.log"), "-o", "p.svg"]);
    assert!(!std::fs::read_to_string(d.path().join("p.svg")).unwrap().contains("#ff3232"));
    drop(plain);

    // reversed arrows
    ok_json(d.path(), &["render", &data("freq.log"), "--mode", "1", "--mode-scale", "-2", "-o", "r.svg"]);
    assert!(std::fs::read_to_string(d.path().join("r.svg")).unwrap().contains("<polygon"));

    let out = run(d.path(), &["render", &data("IRC-ex.xyz"), "--mode", "1", "-o", "x.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no frequency data"));
    let out = run(d.path(), &["render", &data("freq.log"), "--mode", "99", "-o", "x.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("15 normal modes"));
}

#[test]
fn plane_puts_i_to_j_right_and_k_above() {
    let d = tmp();
    // trans-CH3SNO: C1 S2 ... N6 O7
    ok_json(d.path(), &["render", &data("trans-CH3SNO.xyz"), "--plane", "2,6,7", "-o", "p.svg", "--meta", "p.json"]);
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("p.json")).unwrap()).unwrap();
    let at = |k: usize| (meta["atoms"][k - 1]["x"].as_f64().unwrap(), meta["atoms"][k - 1]["y"].as_f64().unwrap());
    let (s, n, o) = (at(2), at(6), at(7));
    assert!(n.0 > s.0 + 10.0 && (n.1 - s.1).abs() < 0.05, "S -> N must point right: {:?} {:?}", s, n);
    // O is counter-clockwise from S -> N: above the line (smaller pixel y)
    assert!(o.1 < s.1, "{:?} {:?}", s, o);
}

#[test]
fn size_gives_exact_canvas() {
    let d = tmp();
    let s = ok_json(d.path(), &["render", &data("ethanol.xyz"), "--size", "640x360", "-o", "e.svg", "-o", "e.png"]);
    assert_eq!(s["renders"][0]["canvas"], serde_json::json!([640, 360]));
    assert_eq!(png_size(&std::fs::read(d.path().join("e.png")).unwrap()), (1280, 720));
    // a fixed scale that overflows the canvas warns
    let s = ok_json(d.path(), &["render", &data("ethanol.xyz"), "--size", "100x100", "--scale", "200", "-o", "e.svg"]);
    assert!(s["warnings"][0].as_str().unwrap().contains("overflows"));
}

#[test]
fn quiet_prints_nothing_and_help_and_version_work() {
    let d = tmp();
    let out = run(d.path(), &["render", &data("water.xyz"), "-o", "q.svg", "--quiet"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    let out = run(d.path(), &["--version"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("quickortep {}", env!("CARGO_PKG_VERSION")));
    let out = run(d.path(), &["render", "--help"]);
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("EXAMPLES") && help.contains("irc_{n}_f{frame}.png") && help.contains("[default: 800x800]"));
}

// ── round 3 ──

#[test]
fn bond_edits_can_target_one_input() {
    let d = tmp();
    let irc = data("IRC-ex.xyz");
    let (a, b, c) = (format!("{}@first", irc), format!("{}@max", irc), format!("{}@last", irc));
    let ts = |s: &Value, k: usize| s["renders"][k]["bonds"]["ts"].as_u64().unwrap();
    let s = ok_json(
        d.path(),
        &["render", &a, &b, &c, "--ref", "2", "--bond", "1-4:ts@2,3-17:ts@2", "-o", "r_{n}.svg", "--meta", "r_{n}.json"],
    );
    assert_eq!([ts(&s, 0), ts(&s, 1), ts(&s, 2)], [0, 2, 0]);
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("r_2.json")).unwrap()).unwrap();
    let ts_pairs: Vec<&Value> = meta["bonds"].as_array().unwrap().iter().filter(|b| b["kind"] == "ts").map(|b| &b["atoms"]).collect();
    assert_eq!(ts_pairs, [&serde_json::json!([1, 4]), &serde_json::json!([3, 17])]);
    // several inputs, and the default kind with @
    let s = ok_json(d.path(), &["render", &a, &b, &c, "--bond", "1-4:ts@1,3", "-o", "r_{n}.svg"]);
    assert_eq!([ts(&s, 0), ts(&s, 1), ts(&s, 2)], [1, 0, 1]);
    let base = ok_json(d.path(), &["render", &a, &b, "-o", "q_{n}.svg"]);
    let s = ok_json(d.path(), &["render", &a, &b, "--bond", "1-4@2", "-o", "q_{n}.svg"]);
    let cov = |s: &Value, k: usize| s["renders"][k]["bonds"]["covalent"].as_u64().unwrap();
    assert_eq!(cov(&s, 0), cov(&base, 0));
    assert_eq!(cov(&s, 1), cov(&base, 1) + 1);
    // without @ it applies to every input
    let s = ok_json(d.path(), &["render", &a, &b, &c, "--bond", "1-4:ts", "-o", "r_{n}.svg"]);
    assert_eq!([ts(&s, 0), ts(&s, 1), ts(&s, 2)], [1, 1, 1]);
    // input out of range
    let out = run(d.path(), &["render", &a, &b, "--bond", "1-4:ts@3", "-o", "r_{n}.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("input 3 out of range (2 inputs given: 1-2)"));
}

#[test]
fn any_template_with_distinct_paths_is_accepted() {
    let d = tmp();
    let irc = data("IRC-ex.xyz");
    let s = ok_json(d.path(), &["render", &(irc.clone() + "@first"), &(irc.clone() + "@last"), "-o", "irc-{frame}.svg"]);
    assert_eq!(s["renders"][1]["outputs"][0]["path"], "irc-187.svg");
    assert!(d.path().join("irc-1.svg").exists() && d.path().join("irc-187.svg").exists());
    // the same frame twice collides, and the message names the inputs
    let out = run(d.path(), &["render", &(irc.clone() + "@5"), &(irc + "@5"), "-o", "irc-{frame}.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("inputs 1 and 2 would both write"));
}

#[test]
fn info_reports_bond_changes_along_a_path() {
    let d = tmp();
    let v = ok_json(d.path(), &["info", &(data("IRC-ex.xyz") + "@max")]);
    let changes = v["bond_changes"].as_array().unwrap();
    let pairs: Vec<&Value> = changes.iter().map(|c| &c["atoms"]).collect();
    assert_eq!(
        pairs,
        [&serde_json::json!([1, 4]), &serde_json::json!([3, 17]), &serde_json::json!([19, 21]), &serde_json::json!([21, 25])]
    );
    let c = &changes[0];
    assert_eq!(keys(c), ["atoms", "first", "selected", "last"]);
    assert_eq!(keys(&c["first"]), ["frame", "length_angstrom", "bonded"]);
    assert_eq!((c["first"]["frame"].as_u64(), c["selected"]["frame"].as_u64(), c["last"]["frame"].as_u64()), (Some(1), Some(86), Some(187)));
    assert_eq!((c["first"]["bonded"].as_bool(), c["last"]["bonded"].as_bool()), (Some(false), Some(true)));
    assert!((c["last"]["length_angstrom"].as_f64().unwrap() - 1.8239).abs() < 1e-3);
    // frames with different atoms: no bond changes, a warning instead
    std::fs::write(d.path().join("mixed.xyz"), "2\na\nH 0 0 0\nH 0.74 0 0\n3\nb\nO 0 0 0\nH 0.96 0 0\nH -0.24 0.93 0\n").unwrap();
    let v = ok_json(d.path(), &["info", "mixed.xyz"]);
    assert!(v["bond_changes"].is_null());
    assert!(v["warnings"][0].as_str().unwrap().contains("do not have the same atoms"), "{}", v["warnings"]);
    // a path where nothing changes: empty list
    let v = ok_json(d.path(), &["info", &data("trajectory.xyz")]);
    assert_eq!(v["bond_changes"], serde_json::json!([]));
}

#[test]
fn meta_has_label_directions_and_vector_tips() {
    let d = tmp();
    ok_json(d.path(), &["render", &data("water.xyz"), "-o", "w.svg", "--meta", "w.json"]);
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("w.json")).unwrap()).unwrap();
    let dir = |k: usize| {
        let v = &meta["atoms"][k]["label_dir"];
        (v[0].as_f64().unwrap(), v[1].as_f64().unwrap())
    };
    for k in 0..3 {
        let (x, y) = dir(k);
        assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-3, "unit vector");
        assert!(meta["atoms"][k].get("vector_tip").is_none(), "no vector_tip without --mode");
    }
    // O sits above its two H in the picture: its free side is up (y down in SVG)
    assert!(dir(0).1 < -0.99);
    // each H points away from the O
    let ax = |k: usize, c: &str| meta["atoms"][k][c].as_f64().unwrap();
    for k in [1, 2] {
        let (x, y) = dir(k);
        let away = (ax(k, "x") - ax(0, "x"), ax(k, "y") - ax(0, "y"));
        assert!(x * away.0 + y * away.1 > 0.0, "H{} label towards the O", k + 1);
    }

    ok_json(d.path(), &["render", &data("freq.log"), "--mode", "1", "--hide", "4", "-o", "m.svg", "--meta", "m.json"]);
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("m.json")).unwrap()).unwrap();
    let svg = std::fs::read_to_string(d.path().join("m.svg")).unwrap();
    assert!(meta["atoms"][3]["vector_tip"].is_null(), "hidden atom has no arrow");
    let tip = &meta["atoms"][2]["vector_tip"];
    let (tx, ty) = (tip[0].as_f64().unwrap(), tip[1].as_f64().unwrap());
    // the tip is the first point of a drawn arrowhead polygon
    assert!(svg.contains(&format!("<polygon points=\"{:.2},{:.2} ", tx, ty)), "tip {} {} not in SVG", tx, ty);
}

#[test]
fn docs_prints_the_contract() {
    let d = tmp();
    let out = run(d.path(), &["docs"]);
    assert_eq!(out.status.code(), Some(0));
    let doc = std::fs::read_to_string(format!("{}/docs/headless-render.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), doc);
    let help = String::from_utf8_lossy(&run(d.path(), &["render", "--help"]).stdout).to_string();
    assert!(help.trim_end().ends_with("run 'quickortep docs'"), "{}", &help[help.len() - 200..]);
    assert!(help.contains("ts (thinner solid") && help.contains("nci (dashed)") && help.contains("@N applies it to input N"));
    let top = String::from_utf8_lossy(&run(d.path(), &["--help"]).stdout).to_string();
    assert!(top.contains("quickortep docs"));
}

// ── round 4 ──

#[cfg(unix)]
#[test]
fn files_the_run_reads_are_never_overwritten() {
    let d = tmp();
    std::fs::create_dir_all(d.path().join("real/deep")).unwrap();
    std::os::unix::fs::symlink(d.path().join("real/deep"), d.path().join("link")).unwrap();
    std::fs::copy(data("water.xyz"), d.path().join("real/input.xyz")).unwrap();
    let before = std::fs::read(d.path().join("real/input.xyz")).unwrap();
    // `..` after a symlink: the OS resolves link/new/../.. to real, not to .
    let out = run(d.path(), &["render", "real/input.xyz", "-o", "out.svg", "--meta", "link/new/../../input.xyz"]);
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read(d.path().join("real/input.xyz")).unwrap(), before);
    assert!(!d.path().join("out.svg").exists() && !d.path().join("real/deep/new").exists());
    // the config file is read too
    std::fs::write(d.path().join("style.toml"), "[atoms]\nscale = 0.4\n").unwrap();
    let out = run(d.path(), &["render", "real/input.xyz", "-o", "out.svg", "--config", "style.toml", "--meta", "style.toml"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("the config file"));
    assert_eq!(std::fs::read_to_string(d.path().join("style.toml")).unwrap(), "[atoms]\nscale = 0.4\n");
    // also an auto-discovered config file
    std::fs::write(d.path().join("quickortep.toml"), "[atoms]\nscale = 0.4\n").unwrap();
    let out = run(d.path(), &["render", "real/input.xyz", "-o", "out.svg", "--meta", "./quickortep.toml"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_failing_run_replaces_no_earlier_output() {
    let d = tmp();
    std::fs::write(d.path().join("old.svg"), "old").unwrap();
    std::fs::create_dir(d.path().join("blocked.svg")).unwrap();
    let out = run(d.path(), &["render", &data("water.xyz"), "-o", "old.svg", "-o", "blocked.svg"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is a directory"));
    assert_eq!(std::fs::read_to_string(d.path().join("old.svg")).unwrap(), "old");
    let names: Vec<String> =
        std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().all(|n| !n.contains(".tmp")), "temporary files left: {:?}", names);
    // a parent that is a file
    std::fs::write(d.path().join("plain"), "x").unwrap();
    let out = run(d.path(), &["render", &data("water.xyz"), "-o", "old.svg", "-o", "plain/x.png"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(d.path().join("old.svg")).unwrap(), "old");
}

#[test]
fn vector_tips_come_from_each_atom_s_own_vector() {
    // both H project to the same point in this view, but move differently
    let d = tmp();
    ok_json(
        d.path(),
        &["render", &data("orca_freq.out"), "--mode", "3", "--view", "file", "--rotate", "x:90", "--scale", "100", "-o", "o.svg", "--meta", "o.json"],
    );
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("o.json")).unwrap()).unwrap();
    let svg = std::fs::read_to_string(d.path().join("o.svg")).unwrap();
    let at = |k: usize, key: &str| meta["atoms"][k][key].clone();
    assert!((at(1, "x").as_f64().unwrap() - at(2, "x").as_f64().unwrap()).abs() < 0.1);
    assert!((at(1, "y").as_f64().unwrap() - at(2, "y").as_f64().unwrap()).abs() < 0.1);
    assert_ne!(at(1, "vector_tip"), at(2, "vector_tip"));
    for k in 0..3 {
        let t = at(k, "vector_tip");
        let tip = format!("<polygon points=\"{:.2},{:.2} ", t[0].as_f64().unwrap(), t[1].as_f64().unwrap());
        assert!(svg.contains(&tip), "tip of atom {} is not a drawn arrow tip: {}", k + 1, tip);
    }
}

#[test]
fn bond_changes_need_finite_comparison_frames_and_warnings_reach_stderr() {
    let d = tmp();
    let frame = |c: &str, x: &str| format!("2\n{}\nH 0 0 0\nH {} 0 0\n", c, x);
    std::fs::write(d.path().join("nanpath.xyz"), frame("a", "NaN") + &frame("b", "0.74") + &frame("c", "3.0")).unwrap();
    let out = run(d.path(), &["info", "nanpath.xyz@2"]);
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["bond_changes"].is_null());
    assert!(v["warnings"][0].as_str().unwrap().contains("frame 1 has a non-finite coordinate"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("warning: bond_changes not computed"));
}

#[test]
fn mode_scale_and_canvas_bounds() {
    let d = tmp();
    for f in ["1001", "1e308", "-2000"] {
        let out = run(d.path(), &["render", &data("freq.log"), "--mode", "1", "--mode-scale", f, "-o", "x.svg"]);
        assert_eq!(out.status.code(), Some(2), "{}", f);
        assert!(String::from_utf8_lossy(&out.stderr).contains("at most 1000"));
    }
    // two atoms 500000 A apart at a fixed scale: the canvas would exceed 20000 px
    std::fs::write(d.path().join("far.xyz"), "2\nfar\nH 0 0 0\nH 500000 0 0\n").unwrap();
    let out = run(d.path(), &["render", "far.xyz", "--scale", "10000", "-o", "far.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("at most 20000"));
    assert!(!d.path().join("far.svg").exists());
    // fitting chooses a scale that works
    let s = ok_json(d.path(), &["render", "far.xyz", "-o", "far.svg", "--meta", "far.json"]);
    assert!(s["renders"][0]["canvas"][0].as_u64().unwrap() <= 800);
    let meta = std::fs::read_to_string(d.path().join("far.json")).unwrap();
    assert!(!meta.contains("null") && !meta.contains("NaN") && !meta.contains("inf"), "{}", meta);
}

fn small_mode_orca(dir: &std::path::Path) {
    // ORCA mode 6 (`--mode 1`) with every displacement below 0.001 A
    let full = std::fs::read_to_string(data("orca_freq.out")).unwrap();
    let small = full
        .replace("0.070000  -0.050000", "0.000070  -0.050000")
        .replace("-0.560000   0.390000", "-0.000560   0.390000")
        .replace("-0.560000  -0.390000", "-0.000560  -0.390000");
    assert_ne!(small, full);
    std::fs::write(dir.join("small.out"), small).unwrap();
}

#[test]
fn a_small_mode_is_drawn_when_magnified_and_refused_when_invisible() {
    let d = tmp();
    small_mode_orca(d.path());
    let out = run(d.path(), &["render", "small.out", "--mode", "1", "-o", "s.svg"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("use a larger --mode-scale"));
    assert!(!d.path().join("s.svg").exists());
    ok_json(d.path(), &["render", "small.out", "--mode", "1", "--mode-scale", "10", "-o", "s.svg", "--meta", "s.json"]);
    assert!(std::fs::read_to_string(d.path().join("s.svg")).unwrap().contains("<polygon"));
    let meta: Value = serde_json::from_slice(&std::fs::read(d.path().join("s.json")).unwrap()).unwrap();
    let tips = meta["atoms"].as_array().unwrap().iter().filter(|a| !a["vector_tip"].is_null()).count();
    assert_eq!(tips, 2, "both H move 0.0056 A at scale 10; O moves 0.0007 A, not drawn");
}

#[test]
fn non_finite_energies_and_wavenumbers_are_absent() {
    let d = tmp();
    let full = std::fs::read_to_string(data("orca_freq.out")).unwrap();
    let nan = full.replace("-76.123456789", "NaN").replace("   6:      1648.50 cm**-1", "   6:      NaN cm**-1");
    assert_ne!(nan, full);
    std::fs::write(d.path().join("nan.out"), nan).unwrap();
    let v = ok_json(d.path(), &["info", "nan.out"]);
    assert_eq!(v["energies"], serde_json::json!({"available": false, "min_frame": null, "max_frame": null}));
    assert!(v["energy_hartree"].is_null());
    assert_eq!(v["frequencies"]["lowest"], serde_json::json!([3832.17, 3942.53]));
    let out = run(d.path(), &["render", "nan.out", "--mode", "1", "-o", "n.svg"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a number"));
    assert_eq!(run(d.path(), &["render", "nan.out@min", "-o", "n.svg"]).status.code(), Some(2));
    // energies in XYZ comments with punctuation
    std::fs::write(d.path().join("e.xyz"), "1\nstep 2, Energy=-1.5, done\nH 0 0 0\n1\nE = -2.0;\nH 0 0 0\n").unwrap();
    let v = ok_json(d.path(), &["info", "e.xyz@min"]);
    assert_eq!(v["energy_hartree"], -2.0);
    assert_eq!(v["energies"]["max_frame"], 1);
}

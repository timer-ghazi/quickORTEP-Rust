//! `quickortep render --dim / --focus / --dim-strength`: atoms (with their
//! half of each bond, their arrows and labels) drawn faded towards the
//! background, so that the eye goes to the rest.

use std::path::Path;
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

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

/// Fill colours of the filled circles (the atoms), in drawing order.
fn fills(svg: &str) -> Vec<String> {
    svg.lines()
        .filter(|l| l.starts_with("<circle") && !l.contains("fill=\"none\""))
        .map(|l| l.split("fill=\"").nth(1).unwrap().split('"').next().unwrap().to_string())
        .collect()
}

fn dimmed_flags(meta: &Value) -> Vec<bool> {
    meta["atoms"].as_array().unwrap().iter().map(|a| a["dimmed"].as_bool().expect("dimmed flag")).collect()
}

// ethanol.xyz: 1 C, 2 C, 3 O, 4-9 H; print theme, white background.
const ETHANOL: &str = "ethanol.xyz";
const C: &str = "#c8c8c8";
const O: &str = "#f00000";
// half way to white: C (200,200,200) -> 227; O (240,0,0) -> (247,127,127)
const C_HALF: &str = "#e3e3e3";
const O_HALF: &str = "#f77f7f";

#[test]
fn dim_fades_the_listed_atoms_and_reports_them() {
    let d = tempfile::tempdir().unwrap();
    let j = ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), "--dim", "1,3", "--dim-strength", "0.5", "-o", "a.svg", "--meta", "a.json",
    ]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 2);
    let f = fills(&read(d.path(), "a.svg"));
    assert!(f.contains(&C_HALF.to_string()) && f.contains(&C.to_string()), "{:?}", f);
    assert!(f.contains(&O_HALF.to_string()) && !f.contains(&O.to_string()), "{:?}", f);
    let meta: Value = serde_json::from_str(&read(d.path(), "a.json")).unwrap();
    assert_eq!(dimmed_flags(&meta), [true, false, true, false, false, false, false, false, false]);
}

#[test]
fn focus_fades_every_other_atom() {
    let d = tempfile::tempdir().unwrap();
    let j = ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), "--focus", "1-3", "-o", "a.svg", "--meta", "a.json",
    ]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 6);
    let f = fills(&read(d.path(), "a.svg"));
    assert_eq!(f.iter().filter(|c| *c == C).count(), 2, "{:?}", f);
    assert!(f.contains(&O.to_string()), "{:?}", f);
    let meta: Value = serde_json::from_str(&read(d.path(), "a.json")).unwrap();
    assert_eq!(dimmed_flags(&meta), [false, false, false, true, true, true, true, true, true]);
}

#[test]
fn dim_and_focus_add_up() {
    let d = tempfile::tempdir().unwrap();
    let j = ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), "--focus", "1-3", "--dim", "2", "-o", "a.svg", "--meta", "a.json",
    ]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 7);
    let meta: Value = serde_json::from_str(&read(d.path(), "a.json")).unwrap();
    assert_eq!(dimmed_flags(&meta), [false, true, false, true, true, true, true, true, true]);
}

#[test]
fn dimming_keys_appear_next_to_drawn_and_only_when_asked_for() {
    let d = tempfile::tempdir().unwrap();
    let plain = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "-o", "p.svg", "--meta", "p.json"]);
    assert!(plain["renders"][0].get("atoms_dimmed").is_none());
    let meta: Value = serde_json::from_str(&read(d.path(), "p.json")).unwrap();
    assert!(meta["atoms"][0].get("dimmed").is_none());

    let j = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--dim", "9", "-o", "a.svg", "--meta", "a.json"]);
    let k = keys(&j["renders"][0]);
    let at = k.iter().position(|x| x == "atoms_drawn").unwrap();
    assert_eq!(k[at + 1], "atoms_dimmed", "{:?}", k);
    let meta: Value = serde_json::from_str(&read(d.path(), "a.json")).unwrap();
    let k = keys(&meta["atoms"][0]);
    let at = k.iter().position(|x| x == "drawn").unwrap();
    assert_eq!(k[at + 1], "dimmed", "{:?}", k);
}

#[test]
fn a_list_with_at_n_applies_to_that_input_only() {
    let d = tempfile::tempdir().unwrap();
    // water has 3 atoms: atom 5 is checked against ethanol (input 1) only
    let j = ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), &data("water.xyz"), "--focus", "1-3@1", "--dim", "5@1", "-o", "{n}.svg",
    ]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 6);
    assert_eq!(j["renders"][1]["atoms_dimmed"], 0, "the key is there for every input of the call");
}

#[test]
fn bad_lists_and_strengths_are_usage_errors() {
    let d = tempfile::tempdir().unwrap();
    let cases: [(&[&str], &str); 8] = [
        (&["--focus", "1-12"], "--focus: atom 12 out of range"),
        (&["--dim", "0"], "atom numbers are 1-based"),
        (&["--dim", "2@3"], "--dim 2@3: input 3 out of range"),
        (&["--focus", "1@0"], "input positions after @ are 1-based"),
        (&["--dim", "1", "--dim-strength", "1.5"], "--dim-strength 1.5: must be a number from 0 to 1"),
        (&["--dim", "1", "--dim-strength", "-0.1"], "--dim-strength -0.1: must be a number from 0 to 1"),
        (&["--dim", "1", "--dim-strength", "nan"], "--dim-strength NaN: must be a number from 0 to 1"),
        (&["--dim-strength", "0.5"], "--dim-strength needs --dim LIST or --focus LIST"),
    ];
    for (extra, needle) in cases {
        let mut args = vec!["render", "--no-config"];
        let e = data(ETHANOL);
        args.push(&e);
        args.extend_from_slice(extra);
        args.extend_from_slice(&["-o", "x.svg"]);
        let out = run(d.path(), &args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{:?}: {}", extra, stderr);
        assert!(stderr.contains(needle), "{:?}: {}", extra, stderr);
        assert!(!d.path().join("x.svg").exists());
    }
}

#[test]
fn the_strength_comes_from_the_config_file_and_the_flag_wins() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("half.toml"), "[dim]\nstrength = 0.5\n").unwrap();
    ok_json(d.path(), &["render", "--config", "half.toml", &data(ETHANOL), "--dim", "1", "-o", "a.svg"]);
    let f = fills(&read(d.path(), "a.svg"));
    assert!(f.contains(&C_HALF.to_string()), "{:?}", f);

    ok_json(d.path(), &[
        "render", "--config", "half.toml", &data(ETHANOL), "--dim", "1", "--dim-strength", "1", "-o", "b.svg",
    ]);
    let f = fills(&read(d.path(), "b.svg"));
    assert_eq!(f.iter().filter(|c| *c == C).count(), 1, "atom 1 is all background now: {:?}", f);
    assert!(!f.contains(&C_HALF.to_string()), "{:?}", f);

    ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--dim", "1", "-o", "c.svg"]);
    // built-in 0.65: 200 + 55 * 0.65 = 235.75 -> 235
    assert!(fills(&read(d.path(), "c.svg")).contains(&"#ebebeb".to_string()));
}

#[test]
fn a_strength_outside_0_to_1_in_the_config_file_stops_the_run() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bad.toml"), "[dim]\nstrength = 2.0\n").unwrap();
    let out = run(d.path(), &["render", "--config", "bad.toml", &data(ETHANOL), "-o", "a.svg"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{}", stderr);
    assert!(stderr.contains("[dim] strength"), "{}", stderr);
}

#[test]
fn nothing_or_everything_dimmed_gives_a_warning() {
    let d = tempfile::tempdir().unwrap();
    // atom 4 is a hydrogen, hidden by --hydrogens none
    let j = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--hydrogens", "none", "--dim", "4", "-o", "a.svg"]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 0);
    let w = j["warnings"].to_string();
    assert!(w.contains("no drawn atom is dimmed"), "{}", w);

    let j = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--hydrogens", "none", "--focus", "4", "-o", "b.svg"]);
    assert_eq!(j["renders"][0]["atoms_dimmed"], 3);
    let w = j["warnings"].to_string();
    assert!(w.contains("every drawn atom is dimmed"), "{}", w);

    let j = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--focus", "1-3", "-o", "c.svg"]);
    assert_eq!(j["warnings"].as_array().unwrap().len(), 0, "{}", j["warnings"]);
}

#[test]
fn a_transparent_figure_fades_towards_the_theme_background() {
    let d = tempfile::tempdir().unwrap();
    ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), "--theme", "scifi", "--transparent", "--dim", "1", "--dim-strength", "0.5",
        "-o", "a.svg",
    ]);
    // C half way to the sci-fi background (8,12,20): (104,106,110)
    let f = fills(&read(d.path(), "a.svg"));
    assert!(f.contains(&"#686a6e".to_string()), "{:?}", f);
}

#[test]
fn help_names_the_dimming_flags() {
    let d = tempfile::tempdir().unwrap();
    let out = run(d.path(), &["render", "--help"]);
    let help = String::from_utf8_lossy(&out.stdout);
    for flag in ["--dim <LIST[@N]>", "--focus <LIST[@N]>", "--dim-strength <F>"] {
        assert!(help.contains(flag), "{} missing from:\n{}", flag, help);
    }
}

#[test]
fn dimming_moves_nothing() {
    // same canvas, scale and layout as without dimming (only colours change)
    let d = tempfile::tempdir().unwrap();
    let a = ok_json(d.path(), &["render", "--no-config", &data(ETHANOL), "--labels", "-o", "a.svg", "--meta", "a.json"]);
    let b = ok_json(d.path(), &[
        "render", "--no-config", &data(ETHANOL), "--labels", "--focus", "1,3", "-o", "b.svg", "--meta", "b.json",
    ]);
    assert_eq!(a["scale_px_per_angstrom"], b["scale_px_per_angstrom"]);
    assert_eq!(a["renders"][0]["canvas"], b["renders"][0]["canvas"]);
    let ma: Value = serde_json::from_str(&read(d.path(), "a.json")).unwrap();
    let mut mb: Value = serde_json::from_str(&read(d.path(), "b.json")).unwrap();
    for atom in mb["atoms"].as_array_mut().unwrap() {
        atom.as_object_mut().unwrap().remove("dimmed");
    }
    assert_eq!(ma, mb);
}

#[test]
fn dimming_moves_nothing_with_one_segment_per_bond() {
    // a tilted bond drawn as one long segment: cutting it differently for the
    // colour change would change its width and depth, and so the fitted scale
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("tilted.xyz"), "2\ntilted\nC -1 0 -1\nC 1 0 1\n").unwrap();
    std::fs::write(
        d.path().join("long.toml"),
        "[atoms]\nscale = 0.12\n[bonds.covalent]\nsegment_length = 4.0\nthickness = 0.8\n",
    )
    .unwrap();
    let common = [
        "render", "tilted.xyz", "tilted.xyz", "--no-align", "--view", "file", "--config", "long.toml", "--bond", "1-2",
        "--fit", "400x120",
    ];
    let mut plain: Vec<&str> = common.to_vec();
    plain.extend(["-o", "a-{n}.svg"]);
    let mut dimmed: Vec<&str> = common.to_vec();
    dimmed.extend(["--dim", "1@2", "--dim-strength", "0", "-o", "b-{n}.svg"]);
    let a = ok_json(d.path(), &plain);
    let b = ok_json(d.path(), &dimmed);
    assert_eq!(a["scale_px_per_angstrom"], b["scale_px_per_angstrom"]);
    for i in 0..2 {
        assert_eq!(a["renders"][i]["canvas"], b["renders"][i]["canvas"], "input {}", i + 1);
    }
}

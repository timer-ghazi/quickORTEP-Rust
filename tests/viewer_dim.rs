//! Dimming in the interactive viewer: `z` dims every atom outside the
//! selection (pressed again, it undims everything), `Z` dims the selected
//! atoms. Drives the viewer's own key bindings, commands and frame rendering
//! (`AppState`), and its SVG export, without a window.

use quickortep::app::AppState;
use quickortep::chem::trajectory::Trajectory;
use quickortep::command::Command;
use quickortep::input::keyboard::keysym_to_command;
use quickortep::render::config::RenderConfig;
use quickortep::render::svg::SvgCanvas;

const Z: u32 = 0x7a; // z
const SHIFT_Z: u32 = 0x5a; // Z

fn viewer(name: &str) -> AppState {
    let path = format!("{}/test_data/{}", env!("CARGO_MANIFEST_DIR"), name);
    let parsed = quickortep::parsers::load_file(&path).unwrap();
    let trajectory = Trajectory::new(parsed.raw_frames, parsed.metadata, &path);
    let mut app = AppState::new(trajectory, &path, RenderConfig::print()).unwrap();
    app.show_grid = false;
    app
}

fn press(app: &mut AppState, keysym: u32) {
    let cmd = keysym_to_command(keysym, keysym == SHIFT_Z, 5.0, 10.0, 1.05).expect("the key is bound");
    app.dispatch(cmd);
}

fn dimmed(app: &AppState) -> Vec<usize> {
    app.snapshot.atoms.iter().enumerate().filter(|(_, a)| a.dimmed).map(|(i, _)| i).collect()
}

fn frame_svg(app: &mut AppState) -> String {
    let mut canvas = SvgCanvas::new(700, 700);
    app.render(&mut canvas);
    canvas.to_svg_string()
}

// ethanol.xyz: atoms 0 C, 1 C, 2 O, 3-8 H (0-based)

#[test]
fn z_dims_every_atom_outside_the_selection_and_z_again_undims() {
    let mut app = viewer("ethanol.xyz");
    app.selection.selected_atoms = vec![0, 1, 2];
    press(&mut app, Z);
    assert_eq!(dimmed(&app), vec![3, 4, 5, 6, 7, 8]);
    assert!(app.selection.selected_atoms.is_empty(), "the selection is used up");
    press(&mut app, Z);
    assert!(dimmed(&app).is_empty());
}

#[test]
fn a_selected_bond_counts_as_its_two_atoms() {
    let mut app = viewer("ethanol.xyz");
    app.selection.selected_bonds = vec![(1, 2)];
    press(&mut app, Z);
    assert_eq!(dimmed(&app), vec![0, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn shift_z_dims_the_selected_atoms_and_adds_up() {
    let mut app = viewer("ethanol.xyz");
    app.selection.selected_atoms = vec![3];
    press(&mut app, SHIFT_Z);
    assert_eq!(dimmed(&app), vec![3]);
    app.selection.selected_atoms = vec![4, 5];
    press(&mut app, SHIFT_Z);
    assert_eq!(dimmed(&app), vec![3, 4, 5]);
    // z undims everything once something is dimmed
    press(&mut app, Z);
    assert!(dimmed(&app).is_empty());
}

#[test]
fn without_a_selection_nothing_is_dimmed_and_a_hint_is_shown() {
    let mut app = viewer("ethanol.xyz");
    let before = app.messages.len();
    press(&mut app, Z);
    press(&mut app, SHIFT_Z);
    assert!(dimmed(&app).is_empty());
    assert_eq!(app.messages.len(), before + 2);
}

#[test]
fn dimming_is_kept_across_frames_and_the_hydrogen_toggle() {
    let mut app = viewer("IRC-ex.xyz");
    assert!(app.doc.frame_count() > 1);
    app.selection.selected_atoms = vec![0];
    press(&mut app, SHIFT_Z);
    app.dispatch(Command::FirstFrame);
    assert_eq!(dimmed(&app), vec![0]);
    app.dispatch(Command::ToggleHydrogens);
    app.dispatch(Command::ToggleHydrogens);
    assert_eq!(dimmed(&app), vec![0]);
}

#[test]
fn the_viewer_draws_dimmed_atoms_faded_and_counts_them() {
    let mut app = viewer("ethanol.xyz");
    app.config.dim_strength = 0.5;
    app.selection.selected_atoms = vec![0];
    press(&mut app, SHIFT_Z);
    let svg = frame_svg(&mut app);
    // carbon (200,200,200) half way to white; the other carbon unchanged
    assert!(svg.contains("fill=\"#e3e3e3\"/>"), "{}", svg);
    assert!(svg.contains("fill=\"#c8c8c8\"/>"));
    assert!(svg.contains("Dimmed: 1"), "the HUD says how many atoms are dimmed");
}

#[test]
fn the_svg_export_keeps_the_dimming() {
    let mut app = viewer("ethanol.xyz");
    app.config.dim_strength = 0.5;
    app.selection.selected_atoms = vec![0];
    press(&mut app, SHIFT_Z);
    let svg = app.export_svg_document();
    assert!(svg.contains("fill=\"#e3e3e3\"/>"), "{}", svg);
    assert!(svg.contains("fill=\"#c8c8c8\"/>"));
}

#[test]
fn the_help_lists_the_dimming_keys() {
    let mut app = viewer("ethanol.xyz");
    app.dispatch(Command::ToggleHelp);
    let svg = frame_svg(&mut app);
    assert!(svg.contains("z =&gt; dim all but the selection"), "help text");
    assert!(svg.contains("Z =&gt; dim the selected atoms"), "help text");
}

#[test]
fn z_with_a_new_selection_moves_the_focus() {
    let mut app = viewer("ethanol.xyz");
    app.selection.selected_atoms = vec![0, 1, 2];
    press(&mut app, Z);
    app.selection.selected_atoms = vec![2, 8];
    press(&mut app, Z);
    assert_eq!(dimmed(&app), vec![0, 1, 3, 4, 5, 6, 7]);
    // nothing selected now: z undims
    press(&mut app, Z);
    assert!(dimmed(&app).is_empty());
}

#[test]
fn the_hud_counts_only_drawn_dimmed_atoms() {
    let mut app = viewer("ethanol.xyz");
    app.selection.selected_atoms = vec![0];
    press(&mut app, Z); // dims C1, O2 and the six H
    app.dispatch(Command::ToggleHydrogens); // H hidden: C1 and O2 drawn dimmed
    let svg = frame_svg(&mut app);
    assert!(svg.contains("Dimmed: 2"), "{}", svg);
    app.dispatch(Command::ToggleHydrogens); // H back, still dimmed
    assert_eq!(dimmed(&app), vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

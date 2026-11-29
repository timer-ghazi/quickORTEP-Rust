//! The interactive viewer must show the molecule, not its mirror image.
//!
//! Drives the viewer's own frame rendering (`AppState::render`) into an SVG
//! canvas, with the view as it is when a file is opened (no rotation), and
//! checks the drawn output. Screen axes are x right, y down, so a right-handed
//! picture has the viewer looking along +z: the atom with the smaller z is
//! nearer and is drawn later (on top). This is the Python original's behaviour.

use quickortep::app::AppState;
use quickortep::chem::trajectory::Trajectory;
use quickortep::render::config::RenderConfig;
use quickortep::render::svg::SvgCanvas;

fn viewer_svg(xyz: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("probe.xyz");
    std::fs::write(&path, xyz).unwrap();
    let path = path.to_str().unwrap();
    let parsed = quickortep::parsers::load_file(path).unwrap();
    let trajectory = Trajectory::new(parsed.raw_frames, parsed.metadata, path);
    let mut app = AppState::new(trajectory, path, RenderConfig::print()).unwrap();
    app.show_grid = false;
    let mut canvas = SvgCanvas::new(700, 700);
    app.render(&mut canvas);
    canvas.to_svg_string()
}

/// Byte offset of the filled circle of the given colour.
fn fill_position(svg: &str, hex: &str) -> usize {
    svg.find(&format!("fill=\"{}\"/>", hex))
        .unwrap_or_else(|| panic!("no filled circle with colour {} in the viewer output", hex))
}

#[test]
fn viewer_draws_the_smaller_z_atom_on_top() {
    // O at z = +1 (Rasmol #f00000), S at z = -1 (#ffc832), same x and y.
    let svg = viewer_svg("3\nstack\nO 0.0 0.0 1.0\nS 0.0 0.0 -1.0\nC 3.0 0.0 0.0\n");
    assert!(
        fill_position(&svg, "#ffc832") > fill_position(&svg, "#f00000"),
        "S (z = -1) must be drawn after O (z = +1)"
    );
}

#[test]
fn viewer_keeps_x_right_and_y_down() {
    // F at +x (#daa520), Cl at +y (#00ff00), C at the origin (#c8c8c8).
    let svg = viewer_svg("3\naxes\nC 0.0 0.0 0.0\nF 2.0 0.0 0.0\nCl 0.0 2.0 0.0\n");
    let centre = |hex: &str| -> (f64, f64) {
        let at = fill_position(&svg, hex);
        let tag = &svg[svg[..at].rfind("<circle").unwrap()..at];
        let num = |key: &str| -> f64 {
            let from = tag.find(key).unwrap() + key.len();
            tag[from..].split('"').next().unwrap().parse().unwrap()
        };
        (num("cx=\""), num("cy=\""))
    };
    let (c, f, cl) = (centre("#c8c8c8"), centre("#daa520"), centre("#00ff00"));
    assert!(f.0 > c.0, "+x must be to the right");
    assert!(cl.1 > c.1, "+y must be downwards on screen");
}

#[allow(dead_code)]
mod chem;
#[allow(dead_code)]
mod parsers;
#[allow(dead_code)]
mod render;
#[allow(dead_code)]
mod backend;
#[allow(dead_code)]
mod command;
#[allow(dead_code)]
mod input;

use render::canvas::Canvas;
use render::color::Color;
use render::config::RenderConfig;
use render::molecule_renderer;
use render::ortep::OrtepMolecule;
use render::projection::ViewState;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && args[1] == "--test-window" {
        test_window();
    } else if args.len() > 1 {
        view_file(&args[1]);
    } else {
        println!("quickORTEP v0.1.0");
        println!("Usage: quickortep <file.xyz>");
        println!("       quickortep --test-window  (X11 drawing test)");
    }
}

fn view_file(path: &str) {
    let result = match parsers::load_file(path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Error loading file: {}", e);
            std::process::exit(1);
        }
    };

    let mut trajectory = chem::trajectory::Trajectory::new(
        result.raw_frames,
        result.metadata,
        path,
    );

    let last_frame = trajectory.frame_count() - 1;
    let molecule = match trajectory.get_frame_cloned(last_frame) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error reading frame: {}", e);
            std::process::exit(1);
        }
    };

    println!(
        "Loaded: {} ({} atoms, {} frames)",
        path,
        molecule.atom_count(),
        trajectory.frame_count()
    );

    let ortep = OrtepMolecule::from_molecule(&molecule);
    let config = RenderConfig::default();

    let title = format!(
        "quickORTEP - {}",
        std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
    );

    let mut win = match backend::x11::X11Backend::new(700, 700, &title) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Failed to open X11 window: {}", e);
            std::process::exit(1);
        }
    };

    let mut view = ViewState::new(700, 700);

    // Auto-fit: find bounding box and adjust scale
    if !ortep.atoms.is_empty() {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for atom in &ortep.atoms {
            min_x = min_x.min(atom.x);
            max_x = max_x.max(atom.x);
            min_y = min_y.min(atom.y);
            max_y = max_y.max(atom.y);
        }
        let span = (max_x - min_x).max(max_y - min_y).max(1.0);
        view.scale = 600.0 / (span + 2.0);

        let cx = (min_x + max_x) / 2.0;
        let cy = (min_y + max_y) / 2.0;
        view.offset_x = 350.0 - cx * view.scale;
        view.offset_y = 350.0 - cy * view.scale;
    }

    win.clear(config.background);
    let objects = molecule_renderer::render(&ortep, &view, &config);
    molecule_renderer::draw_all(&objects, &mut win, &config, view.scale);

    let info = format!(
        "Atoms: {}  Frame: {}/{}",
        molecule.atom_count(),
        last_frame + 1,
        trajectory.frame_count()
    );
    win.draw_text(10.0, 690.0, &info, Color::new(0, 200, 200), 12.0);

    win.flush();

    println!("Press any key in the window to close.");

    while let Ok(event) = win.wait_event() {
        match event {
            x11rb::protocol::Event::KeyPress(_) => break,
            x11rb::protocol::Event::DestroyNotify(_) => break,
            x11rb::protocol::Event::Expose(_) => win.flush(),
            _ => {}
        }
    }
}

fn test_window() {
    println!("Opening X11 test window...");

    let mut win = match backend::x11::X11Backend::new(700, 700, "quickORTEP - Drawing Test") {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Failed to open X11 window: {}", e);
            std::process::exit(1);
        }
    };

    let bg = Color::new(10, 15, 30);
    win.clear(bg);

    win.draw_filled_circle(200.0, 200.0, 30.0, Color::new(200, 200, 200));
    win.draw_filled_circle(350.0, 150.0, 25.0, Color::new(240, 0, 0));
    win.draw_filled_circle(350.0, 350.0, 25.0, Color::new(48, 80, 248));
    win.draw_filled_circle(500.0, 200.0, 15.0, Color::WHITE);

    win.draw_circle_border(200.0, 200.0, 30.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(350.0, 150.0, 25.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(350.0, 350.0, 25.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(500.0, 200.0, 15.0, Color::new(0, 200, 200), 2.0);

    win.draw_line(230.0, 200.0, 325.0, 155.0, 3.0, Color::new(0, 200, 200));
    win.draw_line(230.0, 210.0, 340.0, 325.0, 3.0, Color::new(0, 200, 200));
    win.draw_line(375.0, 155.0, 485.0, 200.0, 3.0, Color::new(0, 200, 200));

    win.draw_filled_triangle(
        [(550.0, 400.0), (530.0, 420.0), (530.0, 380.0)],
        Color::new(0, 255, 100),
    );
    win.draw_line(450.0, 400.0, 530.0, 400.0, 2.0, Color::new(0, 255, 100));

    win.draw_arc(200.0, 200.0, 30.0, 12.0, 180.0, 360.0, 2.0, Color::new(0, 200, 200));
    win.draw_arc(200.0, 200.0, 12.0, 30.0, 270.0, 450.0, 2.0, Color::new(0, 200, 200));

    win.draw_filled_rect(20.0, 600.0, 300.0, 80.0, Color::BLACK);
    win.draw_text(30.0, 630.0, "quickORTEP Drawing Test", Color::new(0, 200, 200), 14.0);
    win.draw_text(30.0, 650.0, "Press any key to close", Color::WHITE, 14.0);

    win.flush();
    println!("Window open. Press any key in the window to close.");

    while let Ok(event) = win.wait_event() {
        match event {
            x11rb::protocol::Event::KeyPress(_) => break,
            x11rb::protocol::Event::DestroyNotify(_) => break,
            x11rb::protocol::Event::Expose(_) => win.flush(),
            _ => {}
        }
    }
}

#[allow(dead_code)]
mod chem;
#[allow(dead_code)]
mod parsers;
#[allow(dead_code)]
mod render;
#[allow(dead_code)]
mod backend;

use render::canvas::Canvas;
use render::color::Color;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && args[1] == "--test-window" {
        test_window();
    } else {
        println!("quickORTEP v0.1.0");
        println!("Usage: quickortep <file.xyz>");
        println!("       quickortep --test-window  (X11 drawing test)");
    }
}

fn test_window() {
    println!("Opening X11 test window...");

    let mut win = match backend::x11::X11Backend::new(700, 700, "quickORTEP - Drawing Test") {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Failed to open X11 window: {}", e);
            eprintln!("Make sure an X11 server is running (XQuartz on macOS, X11 on Linux).");
            std::process::exit(1);
        }
    };

    let bg = Color::new(10, 15, 30);
    win.clear(bg);

    // Filled circles (atoms)
    win.draw_filled_circle(200.0, 200.0, 30.0, Color::new(200, 200, 200));
    win.draw_filled_circle(350.0, 150.0, 25.0, Color::new(240, 0, 0));
    win.draw_filled_circle(350.0, 350.0, 25.0, Color::new(48, 80, 248));
    win.draw_filled_circle(500.0, 200.0, 15.0, Color::WHITE);

    // Circle borders
    win.draw_circle_border(200.0, 200.0, 30.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(350.0, 150.0, 25.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(350.0, 350.0, 25.0, Color::new(0, 200, 200), 2.0);
    win.draw_circle_border(500.0, 200.0, 15.0, Color::new(0, 200, 200), 2.0);

    // Lines (bonds)
    win.draw_line(230.0, 200.0, 325.0, 155.0, 3.0, Color::new(0, 200, 200));
    win.draw_line(230.0, 210.0, 340.0, 325.0, 3.0, Color::new(0, 200, 200));
    win.draw_line(375.0, 155.0, 485.0, 200.0, 3.0, Color::new(0, 200, 200));

    // Filled triangle (arrowhead)
    win.draw_filled_triangle(
        [(550.0, 400.0), (530.0, 420.0), (530.0, 380.0)],
        Color::new(0, 255, 100),
    );
    win.draw_line(450.0, 400.0, 530.0, 400.0, 2.0, Color::new(0, 255, 100));

    // Arc (ORTEP meridians)
    win.draw_arc(200.0, 200.0, 30.0, 12.0, 180.0, 360.0, 2.0, Color::new(0, 200, 200));
    win.draw_arc(200.0, 200.0, 12.0, 30.0, 270.0, 450.0, 2.0, Color::new(0, 200, 200));

    // HUD background
    win.draw_filled_rect(20.0, 600.0, 300.0, 80.0, Color::new(0, 0, 0));

    // Text
    win.draw_text(30.0, 630.0, "quickORTEP Drawing Test", Color::new(0, 200, 200), 14.0);
    win.draw_text(30.0, 650.0, "Press any key to close", Color::WHITE, 14.0);
    win.draw_text(30.0, 670.0, "Atoms: C(gray) O(red) N(blue) H(white)", Color::GRAY, 12.0);

    win.flush();

    println!("Window open. Press any key in the window to close.");

    while let Ok(event) = win.wait_event() {
        match event {
            x11rb::protocol::Event::KeyPress(_) => break,
            x11rb::protocol::Event::DestroyNotify(_) => break,
            x11rb::protocol::Event::Expose(_) => {
                win.flush();
            }
            _ => {}
        }
    }

    println!("Window closed.");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        println!("quickORTEP v0.1.0");
        println!("Usage: quickortep <file.xyz>");
        std::process::exit(0);
    }

    let path = &args[1];

    let (config_file_data, config_source) = quickortep::render::config_file::load();
    println!("{}", config_source);
    let config = quickortep::render::config_file::resolve(&config_file_data);

    let result = match quickortep::parsers::load_file(path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Error loading file: {}", e);
            std::process::exit(1);
        }
    };

    let trajectory = quickortep::chem::trajectory::Trajectory::new(
        result.raw_frames,
        result.metadata,
        path,
    );

    println!("Loaded: {} ({} frames)", path, trajectory.frame_count());

    let title = format!(
        "quickORTEP - {}",
        std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
    );

    let window = match quickortep::backend::x11::X11Backend::new(
        config.window_width, config.window_height, &title,
    ) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Failed to open X11 window: {}", e);
            std::process::exit(1);
        }
    };

    let app_state = match quickortep::app::AppState::new(trajectory, path, config) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    quickortep::app::event_loop::run(app_state, window);
}

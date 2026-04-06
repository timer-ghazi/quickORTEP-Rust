use super::*;

pub fn run(mut app: AppState, mut window: X11Backend) {
    let target_fps = 60;
    let frame_duration = Duration::from_secs_f64(1.0 / target_fps as f64);
    let mut mouse_state = MouseState::default();

    // Create the application message channel and spawn the animation timer.
    let (sender, receiver) = mpsc::channel::<AppMessage>();
    let animation_control = crate::app_message::spawn_animation_timer(sender.clone(), app.config.animation_tick_rate);
    app.animation_control = Some(animation_control);

    app.render(&mut window);

    loop {
        let frame_start = Instant::now();

        while let Ok(Some(event)) = window.poll_event() {
            match event {
                Event::KeyPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    let keysym = window.keycode_to_keysym(e.detail, shift);
                    if let Some(cmd) = keyboard::keysym_to_command(
                        keysym, shift,
                        app.config.rotation_increment_deg,
                        app.config.pan_increment,
                        app.config.key_zoom_factor,
                    ) {
                        if matches!(cmd, Command::Quit) {
                            return;
                        }
                        app.dispatch(cmd);
                    }
                }
                Event::ButtonPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    if let Some(cmd) = mouse::handle_button_press(
                        &mut mouse_state, e.event_x, e.event_y, e.detail, shift,
                        app.config.mouse_zoom_factor,
                    ) {
                        app.dispatch(cmd);
                    }
                }
                Event::ButtonRelease(_) => {
                    if let Some(cmd) = mouse::handle_button_release(&mut mouse_state) {
                        app.dispatch(cmd);
                    }
                }
                Event::MotionNotify(ref e) => {
                    if let Some(cmd) = mouse::handle_motion(
                        &mut mouse_state, e.event_x, e.event_y,
                        app.config.mouse_rotation_sensitivity,
                    ) {
                        app.dispatch(cmd);
                    }
                }
                Event::Expose(_) => {
                    app.needs_redraw = true;
                }
                _ => {}
            }
        }

        // Drain the application message channel.
        while let Ok(msg) = receiver.try_recv() {
            match msg {
                AppMessage::AnimationTick => {
                    app.handle_animation_tick();
                }
                AppMessage::UserCommand(cmd) => {
                    if matches!(cmd, Command::Quit) {
                        return;
                    }
                    app.dispatch(cmd);
                }
            }
        }

        // Prune expired messages
        let had_messages = !app.messages.is_empty();
        app.messages.prune();
        if had_messages && app.messages.is_empty() {
            app.needs_redraw = true;
        }

        if app.needs_redraw {
            app.render(&mut window);
            app.needs_redraw = false;
        }

        let elapsed = frame_start.elapsed();
        if elapsed < frame_duration {
            std::thread::sleep(frame_duration - elapsed);
        }
    }
}

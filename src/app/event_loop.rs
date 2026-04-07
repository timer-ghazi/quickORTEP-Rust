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

                    // In manipulation mode, try manip keys first, then
                    // fall through to normal keys (rotation, zoom, etc.)
                    if app.show_help && keysym == 0xff1b {
                        // Escape while help is up: dismiss help
                        app.show_help = false;
                        app.needs_redraw = true;
                    } else if app.manip.is_some() {
                        if let Some(cmd) = keyboard::keysym_to_manip_command(keysym) {
                            app.dispatch(cmd);
                        } else if let Some(cmd) = keyboard::keysym_to_command(
                            keysym, shift,
                            app.config.rotation_increment_deg,
                            app.config.pan_increment,
                            app.config.key_zoom_factor,
                        ) {
                            // Block quit/escape in manip mode (Escape is handled above)
                            if !matches!(cmd, Command::Quit) {
                                app.dispatch(cmd);
                            }
                        }
                    } else {
                        if let Some(cmd) = keyboard::keysym_to_command(
                            keysym, shift,
                            app.config.rotation_increment_deg,
                            app.config.pan_increment,
                            app.config.key_zoom_factor,
                        ) {
                            if matches!(cmd, Command::Quit) {
                                if app.show_help {
                                    app.show_help = false;
                                    app.needs_redraw = true;
                                } else {
                                    return;
                                }
                            } else {
                                app.dispatch(cmd);
                            }
                        }
                    }
                }
                Event::ButtonPress(ref e) => {
                    let shift = e.state.contains(KeyButMask::SHIFT);

                    // In manip mode, try to classify a manipulation gesture first
                    let manip_gesture = if app.manip.is_some() {
                        let hit = selection::hit_test(
                            e.event_x as f64,
                            e.event_y as f64,
                            &app.zobjects,
                            3.0,
                        );
                        let classification = {
                            let manip = app.manip.as_ref().unwrap();
                            bond_manip::classify_gesture(
                                &hit,
                                e.detail,
                                manip,
                                &app.doc.molecule.bond_matrix,
                            )
                        };
                        if let Some((gesture, side, substituent)) = classification {
                            let manip = app.manip.as_mut().unwrap();
                            manip.gesture = gesture;
                            manip.dragged_side = side;
                            manip.dragged_substituent = substituent;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    // Always use the normal mouse press handler for tracking
                    // (handles scroll zoom, sets dragging state, etc.)
                    if let Some(cmd) = mouse::handle_button_press(
                        &mut mouse_state, e.event_x, e.event_y, e.detail, shift,
                        app.config.mouse_zoom_factor,
                    ) {
                        // Only dispatch zoom commands if a manip gesture is active
                        // (rotate/pan commands would conflict with manipulation)
                        if !manip_gesture || matches!(cmd, Command::Zoom { .. }) {
                            app.dispatch(cmd);
                        }
                    }
                }
                Event::ButtonRelease(_) => {
                    // Reset manip gesture if active
                    if let Some(ref mut manip) = app.manip {
                        if manip.gesture != bond_manip::GestureMode::None {
                            manip.gesture = bond_manip::GestureMode::None;
                            manip.dragged_substituent = None;
                            app.needs_redraw = true;
                        }
                    }
                    // Always run normal release handler (for click detection, etc.)
                    if let Some(cmd) = mouse::handle_button_release(&mut mouse_state) {
                        app.dispatch(cmd);
                    }
                }
                Event::MotionNotify(ref e) => {
                    // If a manip gesture is active, route to manipulation
                    let has_active_gesture = app.manip.as_ref()
                        .map_or(false, |m| m.gesture != bond_manip::GestureMode::None);

                    if has_active_gesture && mouse_state.dragging {
                        let dx = (e.event_x - mouse_state.last_x) as f64;
                        let dy = (e.event_y - mouse_state.last_y) as f64;
                        mouse_state.last_x = e.event_x;
                        mouse_state.last_y = e.event_y;

                        if dx.abs() < 0.5 && dy.abs() < 0.5 {
                            continue;
                        }

                        let mut manip = app.manip.take().unwrap();
                        let result = bond_manip::process_drag(
                            &mut app.doc.molecule.atoms,
                            &mut manip,
                            dx, dy,
                            app.config.mouse_rotation_sensitivity,
                            &app.doc.molecule.bond_matrix,
                        );
                        app.manip = Some(manip);

                        match result {
                            bond_manip::DragResult::AtomsChanged => {
                                app.refresh_snapshot();
                                app.needs_redraw = true;
                            }
                            bond_manip::DragResult::PlaneChanged => {
                                app.needs_redraw = true;
                            }
                            bond_manip::DragResult::NoChange => {}
                        }
                    } else {
                        // No active manip gesture — normal rotate/pan/zoom
                        if let Some(cmd) = mouse::handle_motion(
                            &mut mouse_state, e.event_x, e.event_y,
                            app.config.mouse_rotation_sensitivity,
                        ) {
                            app.dispatch(cmd);
                        }
                    }
                }
                Event::Expose(_) => {
                    app.needs_redraw = true;
                }
                ref ev if window.is_close_event(ev) => {
                    return;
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
